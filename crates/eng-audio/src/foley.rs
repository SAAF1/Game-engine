//! Hears what a physics world does: things that hit each other, and people walking.

use crate::bank::{Bank, Steps};
use crate::*;
use eng_physics::{CharacterId, Contact, PhysicsApi};
use std::collections::BTreeMap;

/// Slower than this, things only settle, m/s. A step of gravity alone gives a thing that rests 0.16.
const SETTLING: f64 = 0.2;
/// Two things that hit again this soon are still in the same landing, steps...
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
    /// The last blow between two bodies: when and how strong.
    blows: BTreeMap<(BodyId, BodyId), (u64, f64)>,
    now: u64,
}

#[derive(Clone, Copy, Debug)]
struct Feet {
    /// What they stand on and where, in its own space.
    footing: Option<(Option<BodyId>, DVec3)>,
    /// Share of a stride since the last footstep.
    stride: f64,
    /// Steps since they last stood.
    air: u32,
    /// Fastest way down since then, m/s.
    fall: f64,
}

impl Foley {
    pub fn new(bank: &Bank) -> Self {
        let pairs = bank.impacts.iter().flat_map(|i| [&i.between.0, &i.between.1]);
        let known = pairs.chain(bank.steps.iter().flat_map(|s| s.on.keys())).cloned().collect();
        let (materials, feet, blows) = Default::default();
        Self { steps: bank.steps.clone(), known, materials, feet, blows, now: 0 }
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
    }

    /// What can be heard of the last physics step, always in the same order. `people` are those whose feet count.
    ///
    /// The events have the ids [`Event::id`] gives for `tick` and 0, 1, 2 and so on. Your own can go on from there.
    pub fn listen(&mut self, world: &impl PhysicsApi, people: &[CharacterId], tick: u64) -> Vec<Event> {
        self.now += 1;
        let mut heard = self.impacts(world);
        self.feet.retain(|id, _| people.contains(id));
        for person in people {
            heard.extend(self.footstep(world, *person));
        }
        let event =
            |(place, (position, kind, bodies))| Event { id: Event::id(tick, place as u64), position, kind, bodies };
        heard.into_iter().enumerate().map(event).collect()
    }

    fn impacts(&mut self, world: &impl PhysicsApi) -> Vec<Noise> {
        // Things often touch at several points. Each point's blow is reckoned as if it took all of the hit, so the
        // strongest one is the hit, not their sum.
        let mut hits: BTreeMap<(BodyId, BodyId), Contact> = BTreeMap::new();
        for contact in world.contacts().iter().filter(|c| c.started) {
            let hit = hits.entry((contact.a, contact.b)).or_insert(*contact);
            if contact.impulse > hit.impulse {
                *hit = *contact;
            }
        }
        let now = self.now;
        self.blows.retain(|_, (then, _)| now - *then <= LANDING);
        let mut heard = Vec::new();
        for (pair, hit) in hits {
            // Something a hit destroyed is gone by now. It still made the sound.
            let mass = |id| world.body(id).map_or(0.0, |body| body.mass.unwrap_or(f64::INFINITY));
            let (a, b) = (mass(hit.a), mass(hit.b));
            let moved = 1.0 / (1.0 / a + 1.0 / b);
            if hit.impulse < SETTLING * moved {
                continue;
            }
            if self.blows.get(&pair).is_some_and(|(_, last)| hit.impulse < HARDER * last) {
                continue;
            }
            self.blows.insert(pair, (now, hit.impulse));
            // The lighter one rings all round. The heavier one is the wall, floor or ground that hides the hit from
            // those behind it.
            let (maker, away) = if b <= a { (hit.b, hit.normal) } else { (hit.a, -hit.normal) };
            let position = hit.point + away * (LIFT + hit.depth.max(0.0) / 2.0);
            let materials = [hit.a, hit.b].map(|id| self.materials.get(&id).cloned().unwrap_or_default());
            heard.push((position, Kind::Impact { materials, impulse: hit.impulse }, vec![maker]));
        }
        heard
    }

    fn footstep(&mut self, world: &impl PhysicsApi, person: CharacterId) -> Option<Noise> {
        let steps = self.steps.as_ref()?;
        let state = world.character(person).ok()?;
        let feet = self.feet.entry(person).or_insert(Feet { footing: None, stride: 0.5, air: 0, fall: 0.0 });
        if !state.grounded {
            // Whoever climbs doesn't fall.
            let climbs = state.ladder.is_some();
            let (air, fall) = if climbs { (0, 0.0) } else { (feet.air + 1, feet.fall.max(-state.velocity.y)) };
            // On the way down stairs feet lose the ground for a moment. That isn't a new start.
            let stride = if climbs || air >= JUMP { 0.5 } else { feet.stride };
            *feet = Feet { footing: None, stride, air, fall };
            return None;
        }
        let ground = state.ground.and_then(|id| Some((id, world.body(id).ok()?.pose)));
        let (on, pose) = ground.map_or((None, Pose::IDENTITY), |(id, pose)| (Some(id), pose));
        let here = pose.point_to_local(state.position);
        // The way over the ground, wherever that went meanwhile. Up and down doesn't count, or stairs would.
        let way = match feet.footing {
            Some((before, there)) if before == on => pose.rotation * (here - there),
            _ => DVec3::ZERO,
        };
        let speed = way.x.hypot(way.z) / DT;
        let landed = feet.air >= JUMP;
        let strength = if landed { feet.fall.max(speed) } else { speed } / STROLL;
        let mut stride = feet.stride;
        if feet.footing.is_some_and(|(before, _)| before == on) {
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
        *feet = Feet { footing: Some((on, here)), stride, air: 0, fall: 0.0 };
        let material = on.and_then(|id| self.materials.get(&id));
        let sound = material.and_then(|m| steps.on.get(m)).unwrap_or(&steps.other).clone();
        let kind = Kind::Named { sound, strength: strength.clamp(0.0, STAMP) };
        sounds.then(|| (state.position + DVec3::Y * LIFT, kind, vec![]))
    }
}

/// Where, what, and what makes it.
type Noise = (DVec3, Kind, Vec<BodyId>);
