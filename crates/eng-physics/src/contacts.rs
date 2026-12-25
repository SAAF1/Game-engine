//! Turns Jolt's contact events into our list.

use crate::units::*;
use crate::*;
use oxijolt::{ContactEvent, ContactManifold, ContactSettings, PhysicsWorld, SubShapeIdPair};
use std::collections::{HashMap, HashSet};

/// Rounds of collision detection and solving in each `DT`. With one, a crate that falls over at 5 m/s
/// is 8 cm into the deck before Jolt notices.
pub const COLLISION_STEPS: u32 = 4;
/// Bodies closer than this still touch, metres. Resting things hover by rounding, and a contact that
/// opens this little between two rolls of the ship isn't a new hit when it closes.
const TOUCH_GAP: f64 = 0.002;
/// Slowest hit that bounces, m/s. Jolt's default.
const MIN_BOUNCE_SPEED: f64 = 1.0;
/// Less than this is rounding, m/s.
const NO_CHANGE: f64 = 1e-3;
/// After this many the number no longer changes much.
const BLOW_ROUNDS: u32 = 20;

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

impl Approach {
    /// A hit comes at any moment of the step, and until then the body went on as it was. Afterwards it moved
    /// as it does now, so the place where it ended up tells when that was.
    fn center_at_the_hit(&self, body: &oxijolt::BodyRef<'_>) -> DVec3 {
        let after = vec_out(body.linear_velocity());
        let change = self.motion.linear - after;
        let time = if change.length() < NO_CHANGE {
            // Nothing has hit it, but something is near. That was seen in the last round, or it would have.
            DT * (1.0 - 1.0 / f64::from(COLLISION_STEPS))
        } else {
            let moved = point_out(body.center_of_mass_position()) - self.center;
            (moved - after * DT).dot(change) / change.length_squared()
        };
        self.center + self.motion.linear * time.clamp(0.0, DT)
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
            let closing = closing_speed(world, &manifold, before);
            if gap > 0.0 && closing * DT / f64::from(COLLISION_STEPS) < gap && !(known && gap < TOUCH_GAP) {
                if !seen.contains_key(&pair) {
                    self.touching.remove(&pair);
                }
                continue;
            }
            let started = self.touching.insert(pair);
            let blow = if started && !settings.is_sensor() { blow(world, &manifold, &settings, before) } else { 0.0 };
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
fn closing_speed(world: &PhysicsWorld, manifold: &ContactManifold, before: &Before) -> f64 {
    let point = middle(manifold);
    let speed = |id| {
        let (Some(b), Ok(body)) = (before.get(&id), world.body(id)) else { return DVec3::ZERO };
        // A swept body hits far from where it started, so only its own speed counts.
        if b.swept { b.motion.linear } else { b.motion.at(point, b.center_at_the_hit(&body)) }
    };
    (speed(manifold.pair.body1) - speed(manifold.pair.body2)).dot(vec_out(manifold.normal))
}

/// The impulse of a new contact along its normal in newton-seconds, as if only these two bodies touched. Jolt
/// has an estimate too, but only in the step where bodies come near each other, which can be before they
/// touch, and it is up to 80 times too small for a cannonball.
fn blow(world: &PhysicsWorld, manifold: &ContactManifold, settings: &ContactSettings, before: &Before) -> f64 {
    let normal = vec_out(manifold.normal);
    let bodies = [(manifold.pair.body1, -1.0), (manifold.pair.body2, 1.0)];
    let point = middle(manifold);
    // How the second body moves at the point as seen from the first, m/s.
    let mut speed = DVec3::ZERO;
    let mut movable = Vec::new();
    for (id, side) in bodies {
        let (Some(approach), Ok(body)) = (before.get(&id), world.body(id)) else { continue };
        let center = approach.center_at_the_hit(&body);
        speed += side * approach.motion.at(point, center);
        let Some(mass) = approach.mass else { continue };
        if approach.swept {
            // Its place at the moment of the hit isn't known, but its change of momentum is.
            let change = vec_out(body.linear_velocity()) - approach.motion.linear;
            return (mass * change.dot(side * normal)).max(0.0);
        }
        let lever = point - center;
        let rows = body.inverse_inertia().unwrap_or_default().map(|row| Vec3::from(row).as_dvec3() / KG_PER_UNIT);
        movable.push((mass, lever, rows));
    }
    if movable.is_empty() {
        return 0.0;
    }
    // What a push at the point changes about that speed.
    let give = |push: DVec3| {
        let one = |(mass, lever, rows): &(f64, DVec3, [DVec3; 3])| {
            let twist = lever.cross(push);
            push / *mass + DVec3::from(rows.map(|row| row.dot(twist))).cross(*lever)
        };
        movable.iter().map(one).sum::<DVec3>()
    };
    let closing = -speed.dot(normal);
    let bounce = if closing > MIN_BOUNCE_SPEED { f64::from(settings.combined_restitution()) } else { 0.0 };
    let friction = f64::from(settings.combined_friction());
    let (along, across) = normal.any_orthonormal_pair();
    // Friction and the push of the hit change each other, so they are worked out in turns, as Jolt does.
    let (mut push, mut drag) = (0.0, DVec3::ZERO);
    for _ in 0..BLOW_ROUNDS {
        for axis in [along, across] {
            let now = speed + give(normal * push + drag);
            drag -= axis * now.dot(axis) / axis.dot(give(axis));
        }
        drag = drag.clamp_length_max(friction * push);
        let now = speed + give(normal * push + drag);
        push = (push - (now.dot(normal) - bounce * closing) / normal.dot(give(normal))).max(0.0);
    }
    push
}

fn contact(world: &PhysicsWorld, manifold: &ContactManifold, impulse: f64, started: bool) -> Option<Contact> {
    let id = |body| world.body(body).ok().map(|b| BodyId(b.user_data())).filter(|id| id.0 != 0);
    let (a, b) = (id(manifold.pair.body1)?, id(manifold.pair.body2)?);
    let normal = vec_out(manifold.normal);
    let (a, b, normal) = if a < b { (a, b, normal) } else { (b, a, -normal) };
    Some(Contact { a, b, point: middle(manifold), normal, depth: manifold.penetration_depth.into(), impulse, started })
}
