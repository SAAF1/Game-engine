//! Balls that fly into things made of pieces. At 400 m/s one goes 6.7 m in a step, through several pieces, and physics
//! would only see the old, whole thing. So before the step it goes through them here, piece by piece, as far as it gets.

use super::*;
use crate::blows::{Blow, End};
use std::f64::consts::TAU;

/// What is slower than this only bumps into things, which is for physics, m/s.
const SLOW: f64 = 3.0;
/// So many pieces at most strike one ball in a step.
const STRIKES: usize = 64;
/// It is looked for around the middle of a ball too, so far out as a part of its radius, in so many places.
const RIM: f64 = 0.95;
const AROUND: usize = 8;
/// Looks a little further than a step, as in `expect_hits`.
const FURTHER: f64 = 1.1;
/// What touches isn't hit again, m.
const CLEAR: f64 = 1e-3;
/// What differs by less is as near, m.
const AS_NEAR: f64 = 1e-6;

/// A ball whose way in this step is only partly left.
struct Late {
    body: BodyId,
    /// Its speed beyond what it goes with in this step, m/s.
    rest: DVec3,
}

/// What balls did before the step.
#[derive(Default)]
pub(super) struct Flown {
    pub impacts: Vec<Impact>,
    late: Vec<Late>,
}

/// What a ball meets first.
struct Ahead {
    hit: RayHit,
    /// How far its middle gets until then, m.
    far: f64,
    thing: Option<Sequence>,
}

impl<P: PhysicsApi> Runner<P> {
    /// Lets each ball go through what it breaks, and says what it hit. Costs nothing as long as nothing has pieces.
    pub(super) fn fly_through(&mut self) -> Result<Flown, SimError> {
        let mut flown = Flown::default();
        if self.made_of.is_empty() {
            return Ok(flown);
        }
        let balls: Vec<BodyId> = self.flights.values().iter().filter_map(|flight| flight.body).collect();
        for i in 0..self.flights.values().len() {
            if let Some(body) = self.flights.values()[i].body {
                self.fly_one(i, body, &balls, &mut flown)?;
            }
        }
        Ok(flown)
    }

    fn fly_one(&mut self, i: usize, ball: BodyId, balls: &[BodyId], flown: &mut Flown) -> Result<(), SimError> {
        let state = self.physics.body(ball)?;
        let (Some(mass), radius) = (state.mass, self.flights.values()[i].radius) else { return Ok(()) };
        let mut velocity = state.motion.linear;
        // Where its front is, how much of the step is left, and where there is room for all of it.
        let (mut front, mut left, mut room) = (state.pose.position, DT, state.pose.position);
        let (mut struck, mut goes_on) = (false, true);
        // How wide it strikes what is right behind, as it drives what it broke out of one piece into the next.
        let mut wide = 2.0 * radius;
        for _ in 0..STRIKES {
            let speed = velocity.length();
            let Some(way) = velocity.try_normalize().filter(|_| speed > SLOW) else { break };
            let reach = speed * left * FURTHER + radius;
            let Some(Ahead { hit, far, thing }) = self.first_met(front, way * reach, radius, balls) else { break };
            let Some(thing) = thing else { break };
            let at = self.physics.body(hit.body)?;
            let carried = at.motion.at(hit.point, at.center_of_mass);
            let into = velocity - carried;
            if into.dot(hit.normal).abs() < SLOW {
                break;
            }
            if !struck {
                // The same as without this: where it was to hit is asked before anything has changed.
                self.expect_hit(i, balls)?;
            }
            // Something loose gives way, so only a part of the blow is left to break it with. That part is the one that a
            // ball of less weight brings.
            let weighs = at.mass.map_or(mass, |other| mass * other / (mass + other));
            if far > 2.0 * radius {
                wide = 2.0 * radius;
            }
            let blow = Blow {
                velocity: at.pose.rotation.inverse() * into,
                mass: weighs,
                wide,
                blunt: wide / 2.0,
                edge: DVec3::ZERO,
                high: 0.0,
            };
            let place = at.pose.point_to_local(hit.point);
            let Some((piece, behind)) = self.behind(thing, place, blow.velocity) else { break };
            let by = self.flights.nth(i).map(|ball| self.register.at(ball).name);
            let name = self.register.at(thing);
            let (object, lasting) = (name.text.clone(), name.name);
            let whom = Whom::Named(lasting);
            let Answer::Struck(outcome) = self.strike_piece(&whom, place, blow, by)? else { break };
            let after = at.pose.rotation * outcome.velocity;
            let push = (into - after) * weighs;

            let normal = if hit.normal.dot(into) > 0.0 { -hit.normal } else { hit.normal };
            let id = self.flights.values()[i].id;
            let target = Target { object: object.clone(), local: place };
            self.flights.values_mut()[i].hit.get_or_insert(target);
            match flown.impacts.iter_mut().find(|impact| impact.projectile == id && impact.object == object) {
                Some(known) => known.impulse += push.length(),
                None => flown.impacts.push(Impact {
                    projectile: id,
                    object,
                    point: hit.point,
                    normal,
                    impulse: push.length(),
                    piece: Some(piece),
                    names: by.map(|ball| [ball, lasting]),
                }),
            }

            // Where its middle was as it touched. Between two that are close behind each other there is no room for it.
            if !struck || far > 2.0 * radius {
                let slope = -normal.dot(way);
                let back = if slope > 0.1 { radius / slope } else { radius };
                room = front + way * (far - back - CLEAR).max(0.0);
            }
            struck = true;
            wide = outcome.back.max(wide);
            left = (left - far / speed).max(0.0);
            velocity -= push / mass;
            goes_on = outcome.end == End::Through && velocity.dot(way) > 0.0 && (velocity - carried).dot(way) > 0.0;
            if !goes_on {
                break;
            }
            front += way * (far + behind + CLEAR);
        }
        if !struck {
            return Ok(());
        }
        let way = velocity.normalize_or_zero();
        let position = if goes_on { front + way * radius } else { room };
        let mut now = velocity;
        // Physics moves it for a whole step. It goes only as far as it gets in what is left, unless it hits something then.
        if goes_on && self.first_met(front, velocity * left * FURTHER + way * 2.0 * radius, radius, balls).is_none() {
            now = velocity * (left / DT).min(1.0);
            flown.late.push(Late { body: ball, rest: velocity - now });
        }
        self.physics.set_pose(ball, Pose { position, ..state.pose })?;
        self.physics.set_motion(ball, Motion { linear: now, ..state.motion })?;
        Ok(())
    }

    /// Gives the balls that were late their speed again, after the step.
    pub(super) fn catch_up(&mut self, flown: &Flown) -> Result<(), SimError> {
        for Late { body, rest } in &flown.late {
            let Motion { linear, angular } = self.physics.body(*body)?.motion;
            self.physics.set_motion(*body, Motion { linear: linear + *rest, angular })?;
        }
        Ok(())
    }

    /// The first thing in the way of a ball, which may also be beside its middle.
    fn first_met(&self, from: DVec3, way: DVec3, radius: f64, balls: &[BodyId]) -> Option<Ahead> {
        let look = |aside: DVec3| {
            let hit = self.physics.cast_ray(from + aside, from + aside + way, balls)?;
            let thing = self.register.whose(hit.body).filter(|thing| self.made_of.contains_key(thing));
            Some(Ahead { far: hit.distance, hit, thing })
        };
        let middle = look(DVec3::ZERO);
        if middle.as_ref().is_some_and(|ahead| ahead.thing.is_some()) {
            return middle;
        }
        // Around it in the directions of what is there, so that it makes no difference which way all of it faces.
        let around = |turned: DQuat| {
            let (one, other) = (turned.inverse() * way.normalize_or_zero()).any_orthonormal_pair();
            (0..AROUND).filter_map(move |i| {
                let (up, side) = (TAU * i as f64 / AROUND as f64).sin_cos();
                look(turned * (one * side + other * up) * radius * RIM)
            })
        };
        // Of those that are as near as each other, the one that comes first.
        let nearest = |one: Ahead, other: Ahead| if other.far < one.far - AS_NEAR { other } else { one };
        let first = around(DQuat::IDENTITY).reduce(nearest);
        let turned = first.as_ref().and_then(|ahead| self.physics.body(ahead.hit.body).ok()).map(|at| at.pose.rotation);
        let first = turned.and_then(|turned| around(turned).reduce(nearest));
        middle.into_iter().chain(first).reduce(nearest)
    }

    /// Which piece of a thing is struck there, and how far it is through that, m.
    fn behind(&self, thing: Sequence, place: DVec3, velocity: DVec3) -> Option<(PieceName, f64)> {
        let (_, whole, parts) = self.parts_of(thing)?;
        let way = velocity.normalize_or_zero();
        let unit = whole.nearest(&parts, place + way * CLEAR)?;
        Some((whole.name(unit), whole.leaves(unit, place, way)))
    }
}
