//! Turns Jolt's contact events into our list.

use crate::units::*;
use crate::*;
use oxijolt::{ContactEvent, ContactManifold, PhysicsWorld, SubShapeIdPair};
use std::collections::{HashMap, HashSet};

/// Rounds of collision detection and solving in each `DT`. With one, a crate that falls over at 5 m/s
/// is 8 cm into the deck before Jolt notices.
pub const COLLISION_STEPS: u32 = 4;
/// Bodies closer than this still touch, metres. Resting things hover by rounding, and a contact that
/// opens this little between two rolls of the ship isn't a new hit when it closes.
const TOUCH_GAP: f64 = 0.002;
/// Slowest hit that bounces, m/s. Jolt's default.
const MIN_BOUNCE_SPEED: f64 = 1.0;

/// How the moving bodies were about to move before the step.
pub type Before = HashMap<oxijolt::BodyId, Approach>;

pub struct Approach {
    /// Including the gravity of this step.
    pub motion: Motion,
    pub center: DVec3,
    /// Kilograms. `None` if collisions can't move it.
    pub mass: Option<f64>,
    /// Checked along its whole path, so it may hit something far from where the step ends.
    pub swept: bool,
}

/// Two bodies, and which part of each touches the other.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pair {
    pub bodies: [oxijolt::BodyId; 2],
    pub parts: [u32; 2],
}

impl From<SubShapeIdPair> for Pair {
    fn from(pair: SubShapeIdPair) -> Self {
        Self { bodies: [pair.body1, pair.body2], parts: [pair.sub_shape1.to_raw(), pair.sub_shape2.to_raw()] }
    }
}

#[derive(Default)]
pub struct Contacts {
    pub list: Vec<Contact>,
    /// Pairs that touch, so a contact that starts again after a sleep isn't reported as new.
    /// Only looked up, never walked in an order that matters.
    pub touching: HashSet<Pair>,
    /// The part of `touching` that Jolt stopped reporting because a body fell asleep.
    pub sleeping: HashSet<Pair>,
}

impl Contacts {
    pub fn update(&mut self, world: &mut PhysicsWorld, before: &Before) {
        // Where each pair is in `found`. A pair comes up once for every collision step.
        let mut seen = HashMap::new();
        let mut found: Vec<Contact> = Vec::new();
        let touched_before = self.touching.clone();
        // How often each pair came together, less how often it parted. Something quick can do both
        // within a step, and Jolt doesn't say in which order.
        let mut changes: HashMap<Pair, i32> = HashMap::new();
        for event in world.take_events().contacts {
            let (manifold, settings, added) = match event {
                ContactEvent::Added { manifold, settings, .. } => (manifold, settings, true),
                ContactEvent::Persisted { manifold, settings } => (manifold, settings, false),
                ContactEvent::Removed(pair) => {
                    *changes.entry(pair.into()).or_default() -= 1;
                    continue;
                }
            };
            if added {
                *changes.entry(manifold.pair.into()).or_default() += 1;
            }
            let pair = Pair::from(manifold.pair);
            let known = self.touching.contains(&pair);
            // Jolt also reports bodies that are only near each other, up to 20 mm apart.
            let gap = -f64::from(manifold.penetration_depth);
            let closing = closing_speed(&manifold, before);
            if gap > 0.0 && closing * DT / f64::from(COLLISION_STEPS) < gap && !(known && gap < TOUCH_GAP) {
                if !seen.contains_key(&pair) {
                    self.touching.remove(&pair);
                }
                continue;
            }
            let started = self.touching.insert(pair);
            let blow = if started && !settings.is_sensor() {
                blow(world, &manifold, closing, settings.combined_restitution().into(), before)
            } else {
                0.0
            };
            let Some(new) = contact(world, &manifold, blow, started) else { continue };
            match seen.get(&pair) {
                None => {
                    seen.insert(pair, found.len());
                    found.push(new);
                }
                // Where it first hit, but the deepest it got, so nothing within a step goes unseen.
                Some(&i) => found[i].depth = found[i].depth.max(new.depth),
            }
        }
        for (pair, change) in changes {
            if !self.touching.contains(&pair) {
                continue;
            }
            if is_asleep(world, &pair) {
                self.sleeping.insert(pair);
                continue;
            }
            let near = world.were_bodies_in_contact(pair.bodies[0], pair.bodies[1]).unwrap_or(false);
            if !near || change < 0 || (change == 0 && !touched_before.contains(&pair)) {
                self.touching.remove(&pair);
            }
        }
        let touching = &mut self.touching;
        self.sleeping.retain(|pair| {
            let asleep = is_asleep(world, pair);
            if !asleep && !seen.contains_key(pair) {
                touching.remove(pair);
            }
            asleep
        });
        // Jolt's order depends on its own ids, which it reuses. Ours are never reused. The sort is
        // stable, so contacts of one pair keep Jolt's order, which doesn't depend on threads.
        self.list = found;
        self.list.sort_by_key(|c| (c.a, c.b));
    }
}

/// Whether nothing in the pair is awake. False if either body is gone.
fn is_asleep(world: &PhysicsWorld, pair: &Pair) -> bool {
    pair.bodies.iter().all(|id| world.body(*id).is_ok_and(|b| !b.is_active()))
}

fn middle(manifold: &ContactManifold) -> DVec3 {
    let sum: DVec3 = manifold.points.iter().map(|p| point_out(p.point_on1) + point_out(p.point_on2)).sum();
    sum / (2 * manifold.points.len().max(1)) as f64
}

/// How fast the two bodies approached each other at the contact, m/s.
fn closing_speed(manifold: &ContactManifold, before: &Before) -> f64 {
    let point = middle(manifold);
    let speed = |id| {
        before.get(&id).map_or(DVec3::ZERO, |b| {
            // A swept body hits far from where it started, so only its own speed counts.
            if b.swept { b.motion.linear } else { b.motion.at(point, b.center) }
        })
    };
    (speed(manifold.pair.body1) - speed(manifold.pair.body2)).dot(vec_out(manifold.normal))
}

/// The impulse of a new contact in newton-seconds, as if only these two bodies touched. Jolt has an
/// estimate too, but only in the step where bodies come near each other, which can be before they
/// touch, and it is up to 80 times too small for a cannonball.
fn blow(world: &PhysicsWorld, manifold: &ContactManifold, closing: f64, restitution: f64, before: &Before) -> f64 {
    let normal = vec_out(manifold.normal);
    let bodies = [(manifold.pair.body1, -normal), (manifold.pair.body2, normal)];
    let point = middle(manifold);
    // How far one newton-second moves the two apart, m/s.
    let mut give = 0.0;
    for (id, pushed_along) in bodies {
        let (Some(approach), Ok(body)) = (before.get(&id), world.body(id)) else { continue };
        let Some(mass) = approach.mass else { continue };
        if approach.swept {
            // Its place at the moment of the hit isn't known, but its change of momentum is.
            let change = vec_out(body.linear_velocity()) - approach.motion.linear;
            return (mass * change.dot(pushed_along)).max(0.0);
        }
        let lever = (point - approach.center).cross(normal);
        let rows = body.inverse_inertia().unwrap_or_default().map(|row| Vec3::from(row).as_dvec3());
        let turn = DVec3::new(rows[0].dot(lever), rows[1].dot(lever), rows[2].dot(lever)) / KG_PER_UNIT;
        give += 1.0 / mass + turn.dot(lever);
    }
    let bounce = if closing > MIN_BOUNCE_SPEED { restitution } else { 0.0 };
    if give > 0.0 { closing.max(0.0) * (1.0 + bounce) / give } else { 0.0 }
}

fn contact(world: &PhysicsWorld, manifold: &ContactManifold, impulse: f64, started: bool) -> Option<Contact> {
    let id = |body| world.body(body).ok().map(|b| BodyId(b.user_data())).filter(|id| id.0 != 0);
    let (a, b) = (id(manifold.pair.body1)?, id(manifold.pair.body2)?);
    let normal = vec_out(manifold.normal);
    let (a, b, normal) = if a < b { (a, b, normal) } else { (b, a, -normal) };
    Some(Contact { a, b, point: middle(manifold), normal, depth: manifold.penetration_depth.into(), impulse, started })
}
