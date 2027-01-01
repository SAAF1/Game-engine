//! Hears what a physics world does: things that hit each other, and people walking.

use crate::bank::{Bank, Steps};
use crate::*;
use eng_physics::{BodyState, CharacterId, Contact, PhysicsApi};
use std::collections::{BTreeMap, BTreeSet};

/// A hit changes the speed of a thing by at least this, m/s: a fall of a good centimetre. Less is settling.
const HIT: f64 = 0.35;
/// What already lay on the same side has to come down at least this fast, m/s. Off a kerb of 8 cm it does. Rolling
/// over the edges of triangles and between planks, things hop, and come down with up to 0.66.
const DROP: f64 = 0.75;
/// A change of this much is a hit in any case, m/s: something comes down a slope and meets flatter ground. Rolling on
/// the flat gives up to 1.24.
const BEND: f64 = 1.3;
/// For so many steps after it last touched something, a thing still counts as lying there.
const HOP: u64 = 9;
/// How much of a new contact's direction goes into what a thing counts as lying on, in each step. Little, because the
/// contact tilts for a moment at every edge that something rolls over.
const TURNS: f64 = 0.05;
/// How far off the surface sounds start, metres. More than rays leave out at their end, so that the surface itself
/// can muffle what happens on its other side.
const LIFT: f64 = 0.15;

/// The speed at which [`Steps::stride_m`] and the loudness of a footstep hold, m/s.
const STROLL: f64 = 1.5;
/// Slower feet shuffle without a sound, m/s.
const SHUFFLE: f64 = 0.2;
/// After this many steps in the air, feet land with a sound of their own.
const JUMP: u32 = 15;
/// The loudest footstep against one at [`STROLL`].
const STAMP: f64 = 4.0;

/// Makes [`Event`]s from a physics world. Give it what each body is made of, then call [`Foley::listen`] after
/// every physics step.
#[derive(Clone, Debug)]
pub struct Foley {
    steps: Option<Steps>,
    /// Every material the bank mentions.
    known: Vec<String>,
    materials: BTreeMap<BodyId, String>,
    feet: BTreeMap<CharacterId, Feet>,
    /// Things that can be pushed, and their speed after the last step once it is known.
    loose: BTreeMap<BodyId, Option<DVec3>>,
    /// Where things were touched of late: the way from the thing to the other, on average, and when.
    touched: BTreeMap<BodyId, Vec<(DVec3, u64)>>,
    /// The hits that sounded in the last step: the thing that fell, and the way to what it hit.
    sounded: Vec<(BodyId, DVec3)>,
    /// Contacts of the last step whose hit hadn't begun yet.
    waiting: Vec<Hit>,
    now: u64,
    /// The last tick anybody listened to.
    tick: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
struct Feet {
    /// Where they were, in the world.
    last: Option<DVec3>,
    /// What they stand on and where, in its own space.
    footing: Option<(Option<BodyId>, DVec3)>,
    /// Share of a stride since the last footstep.
    stride: f64,
    /// Steps since they last stood.
    air: u32,
    /// Their speed in the air, m/s.
    flight: DVec3,
}

/// A new contact, and how fast the two bodies were before it.
#[derive(Clone, Copy, Debug)]
struct Hit {
    contact: Contact,
    before: [Option<DVec3>; 2],
    /// If one of them already lay on something on that side: the way to it.
    lay: [Option<DVec3>; 2],
    /// Steps since then.
    steps: u32,
    /// Seen in the step before this one, so there is no more waiting.
    waited: bool,
}

/// The strongest blow between a falling thing and one material in this step.
struct Blow {
    strength: f64,
    contact: Contact,
}

impl Foley {
    pub fn new(bank: &Bank) -> Self {
        let pairs = bank.impacts.iter().flat_map(|i| [&i.between.0, &i.between.1]);
        let known = pairs.chain(bank.steps.iter().flat_map(|s| s.on.keys())).cloned().collect();
        let (materials, feet, loose, touched, sounded, waiting) = Default::default();
        Self { steps: bank.steps.clone(), known, materials, feet, loose, touched, sounded, waiting, now: 0, tick: None }
    }

    /// Says what a body is made of. Refuses a material that the bank never mentions, because that is a typing mistake.
    ///
    /// **Weak spot:** callers have lists of their own for this (`*.surfaces.ron`), beside the material that a thing breaks
    /// as. Don't start another such list. See "Known weak spots" in `docs/LATER.md`.
    pub fn made_of(&mut self, body: BodyId, material: &str) -> Result<(), AudioError> {
        self.check(material)?;
        self.materials.insert(body, material.into());
        self.loose.entry(body).or_default();
        Ok(())
    }

    /// Refuses a material that the bank never mentions.
    pub(crate) fn check(&self, material: &str) -> Result<(), AudioError> {
        if self.known.iter().any(|known| known == material) {
            return Ok(());
        }
        Err(AudioError::Invalid(format!("the sounds never mention the material `{material}`")))
    }

    /// How many bodies and people are in any of its lists. Each counts once, for a thing that falls asleep leaves some of
    /// them.
    pub(crate) fn remembers(&self) -> usize {
        let Self { materials, feet, loose, touched, sounded, waiting, steps: _, known: _, now: _, tick: _ } = self;
        let mut bodies: BTreeSet<BodyId> =
            materials.keys().chain(loose.keys()).chain(touched.keys()).copied().collect();
        bodies.extend(sounded.iter().map(|(body, _)| *body));
        bodies.extend(waiting.iter().flat_map(|hit| [hit.contact.a, hit.contact.b]));
        bodies.len() + feet.len()
    }

    /// Call when a body is gone for good.
    pub fn forget(&mut self, body: BodyId) {
        self.materials.remove(&body);
        self.loose.remove(&body);
    }

    /// What can be heard of the last physics step, always in the same order. `people` are those whose feet count.
    ///
    /// Nothing for a `tick` that was already listened to, so a paused world stays silent.
    ///
    /// The events have the ids [`Event::id`] gives for `tick` and 0, 1, 2 and so on. Your own can go on from there.
    pub fn listen(&mut self, world: &impl PhysicsApi, people: &[CharacterId], tick: u64) -> Vec<Event> {
        if self.tick.replace(tick) == Some(tick) {
            return Vec::new();
        }
        self.now += 1;
        let mut heard = self.impacts(world);
        let mut left: BTreeSet<_> = people.iter().copied().collect();
        self.feet.retain(|id, _| left.contains(id));
        // In the order they were given, and who is named twice counts once.
        for person in people {
            if left.remove(person) {
                heard.extend(self.footstep(world, *person));
            }
        }
        let event = |(place, (position, kind, bodies, mass))| {
            let id = Event::id(tick, place as u64);
            Event { id, position, kind, bodies, mass }
        };
        heard.into_iter().enumerate().map(event).collect()
    }

    fn impacts(&mut self, world: &impl PhysicsApi) -> Vec<Noise> {
        let mut blows: BTreeMap<(BodyId, String), Blow> = BTreeMap::new();
        let mut hits = std::mem::take(&mut self.waiting);
        for contact in world.contacts().iter().filter(|c| c.started) {
            let before = [contact.a, contact.b].map(|id| self.loose.get(&id).copied().flatten());
            let lay = [(contact.a, contact.normal), (contact.b, -contact.normal)]
                .map(|(id, way)| self.touched.get(&id)?.iter().map(|(old, _)| *old).find(|old| same_side(*old, way)));
            hits.push(Hit { contact: *contact, before, lay, steps: 1, waited: false });
        }
        let sounded = std::mem::take(&mut self.sounded);
        for mut hit in hits {
            // What sounded in the last step already took its share, so only the change since then is left.
            let ways = [(hit.contact.a, 1.0), (hit.contact.b, -1.0)];
            let took = |(id, side): (BodyId, f64)| {
                let way = side * hit.contact.normal;
                sounded.iter().find(|(fell, old)| *fell == id && same_side(*old, way)).map(|(_, old)| *old)
            };
            if hit.steps > 1 && ways.into_iter().any(|way| took(way).is_some()) {
                hit.before = ways.map(|(id, _)| self.loose.get(&id).copied().flatten());
                (hit.steps, hit.lay) = (1, ways.map(took));
            }
            let Some((strength, falling)) = blow(world, &hit) else {
                self.waiting.push(Hit { waited: true, steps: 2, ..hit });
                continue;
            };
            if strength <= 0.0 {
                continue;
            }
            let contact = &hit.contact;
            let struck = if falling == contact.a { contact.b } else { contact.a };
            // Things often touch at several points, and lie on several planks. Each of them gets the whole blow here, so
            // the strongest one is the hit, not their sum.
            let blow = blows.entry((falling, self.material(struck))).or_insert(Blow { strength, contact: *contact });
            if strength > blow.strength {
                *blow = Blow { strength, contact: *contact };
            }
        }
        // One landing on several materials shares its blow among them.
        let mut whole: BTreeMap<BodyId, (f64, f64)> = BTreeMap::new();
        for ((falling, _), blow) in &blows {
            let (most, sum) = whole.entry(*falling).or_default();
            (*most, *sum) = (most.max(blow.strength), *sum + blow.strength);
        }
        let now = self.now;
        let mut heard = Vec::new();
        for (key, Blow { strength, contact }) in blows {
            let (falling, struck) = key;
            let (most, sum) = whole[&falling];
            // The falling thing rings all round. What it hit is the wall, floor or ground that hides the hit from those
            // behind it, so the sound starts on the falling thing's side.
            let away = if falling == contact.b { contact.normal } else { -contact.normal };
            let position = contact.point + away * (LIFT + contact.depth.max(0.0) / 2.0);
            let kind = Kind::Impact { materials: [self.material(falling), struck], impulse: strength * most / sum };
            let mass = world.body(falling).ok().and_then(|body| body.mass);
            heard.push((position, kind, vec![falling], mass));
            self.sounded.push((falling, -away));
        }
        // Those that collisions can't move need no watching. Those nobody declared are watched from their first contact.
        for contact in world.contacts().iter().filter(|c| c.started) {
            for id in [contact.a, contact.b] {
                if !self.materials.contains_key(&id) {
                    self.loose.entry(id).or_default();
                }
            }
        }
        for contact in world.contacts() {
            for (id, way) in [(contact.a, contact.normal), (contact.b, -contact.normal)] {
                if !self.loose.contains_key(&id) {
                    continue;
                }
                let all = self.touched.entry(id).or_default();
                match all.iter_mut().find(|(old, _)| same_side(*old, way)) {
                    Some((old, then)) => (*old, *then) = (old.lerp(way, TURNS).normalize_or(way), now),
                    None => all.push((way, now)),
                }
            }
        }
        self.touched.retain(|_, all| {
            all.retain(|(_, then)| now - *then <= HOP);
            !all.is_empty()
        });
        self.loose.retain(|id, speed| {
            let body = world.body(*id).ok().filter(|body| body.mass.is_some());
            *speed = body.map(|body| body.motion.linear);
            speed.is_some()
        });
        heard
    }

    pub(crate) fn material(&self, body: BodyId) -> String {
        self.materials.get(&body).cloned().unwrap_or_default()
    }

    fn footstep(&mut self, world: &impl PhysicsApi, person: CharacterId) -> Option<Noise> {
        let steps = self.steps.as_ref()?;
        let state = world.character(person).ok()?;
        let new = Feet { last: None, footing: None, stride: 0.5, air: 0, flight: DVec3::ZERO };
        let feet = self.feet.entry(person).or_insert(new);
        let last = feet.last.replace(state.position);
        if !state.grounded {
            feet.footing = None;
            feet.flight = state.velocity;
            // Whoever climbs doesn't fall.
            feet.air = if state.ladder.is_some() { 0 } else { feet.air + 1 };
            // On the way down stairs feet lose the ground for a moment. That isn't a new start.
            if state.ladder.is_some() || feet.air >= JUMP {
                feet.stride = 0.5;
            }
            return None;
        }
        let ground = state.ground.and_then(|id| Some((id, world.body(id).ok()?)));
        let (on, pose) = ground.as_ref().map_or((None, Pose::IDENTITY), |(id, body)| (Some(*id), body.pose));
        let drift = ground.map_or(DVec3::ZERO, |(_, body)| body.motion.at(state.position, body.center_of_mass));
        let here = pose.point_to_local(state.position);
        // The way over the ground, wherever that went meanwhile. Up and down doesn't count, or stairs would.
        let way = match (feet.footing, last) {
            (Some((before, there)), _) if before == on => pose.rotation * (here - there),
            // From one plank to the next.
            (Some(_), Some(last)) => state.position - last - drift * DT,
            _ => DVec3::ZERO,
        };
        let speed = way.x.hypot(way.z) / DT;
        let landed = feet.air >= JUMP;
        let strength = if landed { speed.max((drift - feet.flight).y).max(STROLL) } else { speed } / STROLL;
        let mut stride = feet.stride;
        if feet.footing.is_some() {
            // Faster people take longer strides, and also more of them: both grow with the root of the speed.
            stride =
                if speed < SHUFFLE { 0.5 } else { stride + (speed / STROLL).sqrt() * STROLL * DT / steps.stride_m };
        }
        let sounds = landed || stride >= 1.0;
        if landed {
            stride = 0.0;
        } else if sounds {
            stride %= 1.0;
        }
        *feet = Feet { footing: Some((on, here)), stride, air: 0, ..*feet };
        let material = on.and_then(|id| self.materials.get(&id));
        let sound = material.and_then(|m| steps.on.get(m)).unwrap_or(&steps.other).clone();
        let kind = Kind::Named { sound, strength: strength.clamp(0.0, STAMP) };
        sounds.then(|| (state.position + DVec3::Y * LIFT, kind, vec![], None))
    }
}

/// Where, what, what makes it, and the mass of what fell.
type Noise = (DVec3, Kind, Vec<BodyId>, Option<f64>);

fn same_side(a: DVec3, b: DVec3) -> bool {
    a.dot(b) > 0.7
}

/// How hard a new contact really was, newton-seconds, and which of the two fell on the other. `None` if it has to
/// wait for the next step.
///
/// Physics estimates a blow for every new contact, also for each triangle or part that something rolls onto. What a
/// hit really gave is the change of the thing's own speed. Contacts can be reported just before the two touch, and
/// then that change comes in the next step.
fn blow(world: &impl PhysicsApi, hit: &Hit) -> Option<(f64, BodyId)> {
    let Contact { a, b, point, normal, impulse, .. } = hit.contact;
    let (Ok(body_a), Ok(body_b)) = (world.body(a), world.body(b)) else {
        // Something the hit destroyed is gone by now, but it still made the sound.
        return Some((impulse, if world.body(a).is_err() { a } else { b }));
    };
    let [mass_a, mass_b] = [&body_a, &body_b].map(|body| body.mass.unwrap_or(f64::INFINITY));
    let moved = 1.0 / (1.0 / mass_a + 1.0 / mass_b);
    if !moved.is_finite() {
        return Some((0.0, a));
    }
    let estimate = if impulse < HIT * moved { 0.0 } else { impulse };
    if [&body_a, &body_b].iter().zip(hit.before).any(|(body, before)| body.mass.is_some() && before.is_none()) {
        // One of them is new, so nobody knows how it came here.
        return Some((estimate, if mass_b <= mass_a { b } else { a }));
    }
    let gravity = DVec3::NEG_Y * GRAVITY * DT * f64::from(hit.steps);
    // How much a body's speed along the normal changed, and how much of its speed the hit took. What can't be pushed
    // never fell. Gravity isn't in here, or whatever carries a thing that rests or rolls would count as a hit.
    let change = |body: &BodyState, before: Option<DVec3>| {
        before.map_or((0.0, 0.0), |before| {
            let now = body.motion.linear;
            let change = (now - before).dot(normal);
            (change.abs(), before.dot(normal).abs() - now.dot(normal).abs())
        })
    };
    let ((of_a, lost_a), (of_b, lost_b)) = (change(&body_a, hit.before[0]), change(&body_b, hit.before[1]));
    // Whoever is stopped by the other fell on it, even if it threw the other about more. When nobody is stopped, as
    // when a deck comes up under a crate, it is the one that was thrown about more.
    let a_fell = if lost_a.max(lost_b) >= HIT { lost_a > lost_b } else { of_a > of_b };
    let (falling, mass, change) = if a_fell { (a, mass_a, of_a) } else { (b, mass_b, of_b) };
    // How fast it came down on what it lay on. Not towards the edge it rolls into, because it always runs against that.
    // What can't be pushed keeps its speed, so that needs no memory.
    let was =
        |body: &BodyState, before: Option<DVec3>| before.unwrap_or_else(|| body.motion.at(point, body.center_of_mass));
    let closing = was(&body_a, hit.before[0]) - was(&body_b, hit.before[1]);
    let (lay, closing) = if a_fell { (hit.lay[0], closing) } else { (hit.lay[1], -closing) };
    let rolls = lay.is_some_and(|way| closing.dot(way) < DROP);
    if (rolls && change < BEND) || change < HIT {
        return if hit.waited || estimate == 0.0 { Some((0.0, falling)) } else { None };
    }
    // What the hit gave is the change and what gravity did meanwhile.
    let (body, before) = if a_fell { (&body_a, hit.before[0]) } else { (&body_b, hit.before[1]) };
    let given = body.motion.linear - before.unwrap_or_default() - gravity;
    let strength = mass * given.dot(normal).abs();
    // Only the first part of the blow has come.
    if !hit.waited && strength < 0.8 * estimate { None } else { Some((strength, falling)) }
}
