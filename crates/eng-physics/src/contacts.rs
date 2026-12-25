//! Turns Jolt's contact events into our list.

use crate::units::*;
use crate::*;
use oxijolt::{ContactEvent, ContactManifold, PhysicsWorld, SubShapeIdPair};
use std::collections::{HashMap, HashSet};

/// How a swept body was about to move before the step: its mass in kilograms and velocity.
pub type Swept = HashMap<oxijolt::BodyId, (f64, DVec3)>;

#[derive(Default)]
pub struct Contacts {
    pub list: Vec<Contact>,
    /// Pairs that touch, so a contact that starts again after a sleep isn't reported as new.
    /// Only looked up, never walked in an order that matters.
    touching: HashSet<SubShapeIdPair>,
    /// The part of `touching` that Jolt stopped reporting because a body fell asleep.
    sleeping: HashSet<SubShapeIdPair>,
}

impl Contacts {
    pub fn update(&mut self, world: &mut PhysicsWorld, swept: &Swept) {
        self.list.clear();
        let mut seen = HashSet::new();
        for event in world.take_events().contacts {
            let (manifold, impulse) = match event {
                ContactEvent::Added { manifold, estimate, .. } => {
                    let impulse = estimate.map_or(0.0, |estimate| {
                        swept_impulse(world, &manifold, swept)
                            .unwrap_or_else(|| impulse_out(estimate.contact_impulses.iter().sum()))
                    });
                    (manifold, impulse)
                }
                ContactEvent::Persisted { manifold, .. } => (manifold, 0.0),
                ContactEvent::Removed(pair) => {
                    if self.touching.contains(&pair) && !seen.contains(&pair) {
                        if is_asleep(world, &pair) {
                            self.sleeping.insert(pair);
                        } else {
                            self.touching.remove(&pair);
                        }
                    }
                    continue;
                }
            };
            // Jolt also reports bodies that are only near each other. Those count once they are
            // about to hit, which is when the estimate pushes them apart.
            let known = self.touching.contains(&manifold.pair);
            if manifold.penetration_depth < 0.0 && impulse <= 0.0 && !known {
                continue;
            }
            seen.insert(manifold.pair);
            let started = self.touching.insert(manifold.pair);
            self.list.extend(contact(world, &manifold, impulse, started));
        }
        let touching = &mut self.touching;
        self.sleeping.retain(|pair| {
            let asleep = is_asleep(world, pair);
            if !asleep && !seen.contains(pair) {
                touching.remove(pair);
            }
            asleep
        });
        // Jolt's order depends on its own ids, which it reuses. Ours are never reused. The sort is
        // stable, so contacts of one pair keep Jolt's order, which doesn't depend on threads.
        self.list.sort_by_key(|c| (c.a, c.b));
    }
}

/// Whether nothing in the pair is awake. False if either body is gone.
fn is_asleep(world: &PhysicsWorld, pair: &SubShapeIdPair) -> bool {
    [pair.body1, pair.body2].iter().all(|id| world.body(*id).is_ok_and(|b| !b.is_active()))
}

/// The blow to a swept body, from how much the step changed its momentum. Jolt's estimate is wrong
/// for these: it measures from the body's place at the end of the step, which at 400 m/s can be
/// metres from the hit, and so reports as little as a hundredth of the real impulse.
fn swept_impulse(world: &PhysicsWorld, manifold: &ContactManifold, swept: &Swept) -> Option<f64> {
    let pair = manifold.pair;
    let normal = vec_out(manifold.normal);
    [(pair.body1, -normal), (pair.body2, normal)].into_iter().find_map(|(id, pushed_along)| {
        let (mass, before) = swept.get(&id)?;
        let after = vec_out(world.body(id).ok()?.linear_velocity());
        Some((mass * (after - *before).dot(pushed_along)).max(0.0))
    })
}

fn contact(world: &PhysicsWorld, manifold: &ContactManifold, impulse: f64, started: bool) -> Option<Contact> {
    let id = |body| world.body(body).ok().map(|b| BodyId(b.user_data())).filter(|id| id.0 != 0);
    let (a, b) = (id(manifold.pair.body1)?, id(manifold.pair.body2)?);
    let sum: DVec3 = manifold.points.iter().map(|p| point_out(p.point_on1) + point_out(p.point_on2)).sum();
    let normal = vec_out(manifold.normal);
    let (a, b, normal) = if a < b { (a, b, normal) } else { (b, a, -normal) };
    Some(Contact {
        a,
        b,
        point: sum / (2 * manifold.points.len().max(1)) as f64,
        normal,
        depth: manifold.penetration_depth.into(),
        impulse,
        started,
    })
}
