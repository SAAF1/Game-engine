//! Hears what a physics world does: things that hit each other, and people walking.

use crate::bank::{Bank, Steps};
use crate::*;
use eng_physics::{BodyState, CharacterId, Contact, PhysicsApi};
use std::collections::BTreeMap;

/// Slower than this, things only settle or roll over a bump, m/s. A step of gravity gives a thing that rests 0.16.
const HIT: f64 = 0.3;
/// Something that hits the same material again this soon is still in the same landing, steps...
const LANDING: u64 = 15;
/// ...unless the new blow is this many times as strong.
const HARDER: f64 = 2.0;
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
    /// The bodies after the last step.
    before: BTreeMap<BodyId, BodyState>,
    /// The last blow of a falling thing against a material: when and how strong.
    blows: BTreeMap<(BodyId, String), (u64, f64)>,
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

/// The strongest blow between a falling thing and one material in this step.
struct Blow {
    strength: f64,
    contact: Contact,
}

impl Foley {
    pub fn new(bank: &Bank) -> Self {
        let pairs = bank.impacts.iter().flat_map(|i| [&i.between.0, &i.between.1]);
        let known = pairs.chain(bank.steps.iter().flat_map(|s| s.on.keys())).cloned().collect();
        let (materials, feet, before, blows) = Default::default();
        Self { steps: bank.steps.clone(), known, materials, feet, before, blows, now: 0, tick: None }
    }

    /// Says what a body is made of. Refuses a material that the bank never mentions, because that is a typing mistake.
    pub fn made_of(&mut self, body: BodyId, material: &str) -> Result<(), AudioError> {
        if !self.known.iter().any(|known| known == material) {
            return Err(AudioError::Invalid(format!("the sounds never mention the material `{material}`")));
        }
        self.materials.insert(body, material.into());
        Ok(())
    }

    /// Call when a body is gone for good.
    pub fn forget(&mut self, body: BodyId) {
        self.materials.remove(&body);
        self.before.remove(&body);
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
        self.feet.retain(|id, _| people.contains(id));
        for (i, person) in people.iter().enumerate() {
            if people[..i].contains(person) {
                continue;
            }
            heard.extend(self.footstep(world, *person));
        }
        let event =
            |(place, (position, kind, bodies))| Event { id: Event::id(tick, place as u64), position, kind, bodies };
        heard.into_iter().enumerate().map(event).collect()
    }

    fn impacts(&mut self, world: &impl PhysicsApi) -> Vec<Noise> {
        let mut blows: BTreeMap<(BodyId, String), Blow> = BTreeMap::new();
        for contact in world.contacts().iter().filter(|c| c.started) {
            let (strength, falling) = self.blow(world, contact);
            if strength <= 0.0 {
                continue;
            }
            let struck = if falling == contact.a { contact.b } else { contact.a };
            // Things often touch at several points, and lie on several planks. Each point's blow is reckoned as if it
            // took all of the hit, so the strongest one is the hit, not their sum.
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
        self.blows.retain(|_, (then, _)| now - *then <= LANDING);
        let mut heard = Vec::new();
        for (key, Blow { strength, contact }) in blows {
            if self.blows.get(&key).is_some_and(|(_, last)| strength < HARDER * last) {
                continue;
            }
            self.blows.insert(key.clone(), (now, strength));
            let (falling, struck) = key;
            let (most, sum) = whole[&falling];
            // The falling thing rings all round. What it hit is the wall, floor or ground that hides the hit from those
            // behind it, so the sound starts on the falling thing's side.
            let away = if falling == contact.b { contact.normal } else { -contact.normal };
            let position = contact.point + away * (LIFT + contact.depth.max(0.0) / 2.0);
            let kind = Kind::Impact { materials: [self.material(falling), struck], impulse: strength * most / sum };
            heard.push((position, kind, vec![falling]));
        }
        self.before = self.materials.keys().filter_map(|id| Some((*id, world.body(*id).ok()?))).collect();
        heard
    }

    fn material(&self, body: BodyId) -> String {
        self.materials.get(&body).cloned().unwrap_or_default()
    }

    /// How hard a new contact really was, newton-seconds, and which of the two was thrown about more by it.
    ///
    /// Physics reports a blow for every new triangle or part that something rolls onto. It reckons with the place
    /// where a thing began the step, but a rolling thing touches up to a step's way after the one it ends at. So a hit
    /// counts only if the two also come together when seen from there.
    fn blow(&self, world: &impl PhysicsApi, contact: &Contact) -> (f64, BodyId) {
        let Contact { a, b, point, normal, impulse, .. } = *contact;
        let now = [a, b].map(|id| world.body(id).ok());
        let before = [a, b].map(|id| self.before.get(&id));
        // Something the hit destroyed is gone by now, but it still made the sound.
        let known = |i: usize| now[i].as_ref().or(before[i]);
        let (Some(body_a), Some(body_b)) = (known(0), known(1)) else {
            return (impulse, if known(0).is_none() { a } else { b });
        };
        let mass = |body: &BodyState| body.mass.unwrap_or(f64::INFINITY);
        let moved = 1.0 / (1.0 / mass(body_a) + 1.0 / mass(body_b));
        if !moved.is_finite() {
            return (0.0, a);
        }
        let lighter = if mass(body_b) <= mass(body_a) { b } else { a };
        let [Some(old_a), Some(old_b)] = before else {
            // One of them is new, so nobody knows how it came here.
            return (if impulse < HIT * moved { 0.0 } else { impulse }, lighter);
        };
        let towards = |body: &BodyState, center: DVec3| body.motion.at(point, center).dot(normal);
        let next = |body: &BodyState| body.center_of_mass + body.motion.linear * DT;
        let from_start = towards(old_a, old_a.center_of_mass) - towards(old_b, old_b.center_of_mass);
        let from_next = towards(old_a, next(body_a)) - towards(old_b, next(body_b));
        let closing = from_start.min(from_next);
        let blow = if closing < HIT { 0.0 } else { impulse.min(2.0 * moved * closing) };
        // The hit may only begin in this step. Even then gravity has moved the one that falls.
        let change = |old: &BodyState, new: &BodyState| {
            (towards(new, new.center_of_mass) - towards(old, new.center_of_mass)).abs()
        };
        let (of_a, of_b) = (change(old_a, body_a), change(old_b, body_b));
        let falling = match (&now[0], &now[1]) {
            (None, _) => a,
            (_, None) => b,
            _ if of_a > of_b => a,
            _ if of_a < of_b => b,
            _ => lighter,
        };
        (blow, falling)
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
        sounds.then(|| (state.position + DVec3::Y * LIFT, kind, vec![]))
    }
}

/// Where, what, and what makes it.
type Noise = (DVec3, Kind, Vec<BodyId>);
