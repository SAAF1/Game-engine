//! What people do on a [`Rail`]: take hold, climb, get off at an end, let go.
//!
//! The place where someone holds on is kept in the space of the ladder's body, just like the spot
//! where someone stands. So they stay put on it, whatever the body does.

use crate::character::{Character, Ground, STEP, SeenFrom, solid};
use crate::ladder::{Rail, Spot};
use crate::units::*;
use crate::*;
use oxijolt::{ExtendedUpdateSettings, PhysicsWorld, QueryFilter, RayCast};
use std::collections::BTreeMap;

/// How far from their place on the ladder people can take hold of it, metres.
const REACH: f64 = 0.6;
/// How much they may already be past that place, metres. More means they are behind the ladder.
const BEHIND: f64 = 0.15;
/// How fast they get to that place, m/s.
const APPROACH: f64 = 1.4;
/// They start to climb once they are this close to it, metres. It must be less than the air around
/// the capsule, or they scrape along the edge of the floor.
const CLOSE: f64 = 0.02;
/// Nobody can take hold of a ladder that goes by faster than this, m/s: a fall of 0.8 m.
const CATCH: f64 = 4.0;
/// The feet go this far above the floor at the top before they go over it, metres.
const LIP: f64 = 0.02;
/// Without a floor at the top, the feet stop this far below it, metres. The hands need something.
const HANDS: f64 = 1.0;
/// How far onto the floor at the top there must be something to stand on, metres.
const LANDING: f64 = 0.2;
/// Someone who can't get to the ladder for this many steps gives up.
const PATIENCE: u32 = 10;

pub struct Ladder {
    pub body: oxijolt::BodyId,
    pub desc: LadderDesc,
}

pub struct Hold {
    pub ladder: LadderId,
    pub body: oxijolt::BodyId,
    /// The middle of the round end of the capsule, in the space of the ladder's body.
    pub point: DVec3,
    /// They have been at the ladder, not only on the way to it.
    pub reached: bool,
    /// For how many steps something has been in the way to it.
    pub stuck: u32,
}

impl Character {
    /// The nearest ladder in reach that leads where they want to go.
    pub fn take_hold(
        &mut self,
        world: &PhysicsWorld,
        ladders: &BTreeMap<LadderId, Ladder>,
        up: DVec3,
        speed: f64,
    ) -> Option<Hold> {
        let feet = point_out(world.character(self.jolt).ok()?.position());
        let mut best: Option<(f64, Hold, DVec3)> = None;
        for (id, ladder) in ladders {
            let Ok(body) = world.body(ladder.body) else { continue };
            let ground = Ground::of(&body);
            let Some(rail) = Rail::new(&ladder.desc, &ground.pose, up, self.radius, self.height) else { continue };
            let spot = rail.spot(feet);
            let carried = ground.motion.at(feet, ground.center);
            let far = libm::hypot(spot.out, spot.side);
            let slow = (self.velocity - carried).length() < CATCH;
            let wanted = if self.footing.is_none() {
                true
            } else if speed > 0.0 {
                spot.height < rail.top - STEP
            } else {
                speed < 0.0 && spot.height > STEP
            };
            if !slow || !wanted || !in_reach(&rail, spot) || best.as_ref().is_some_and(|(least, ..)| far >= *least) {
                continue;
            }
            let middle = feet + up * self.height / 2.0;
            if !is_blocked(world, middle, middle + rail.back(spot)) {
                let point = ground.pose.point_to_local(feet + up * self.radius);
                best = Some((far, Hold { ladder: *id, body: ladder.body, point, reached: false, stuck: 0 }, carried));
            }
        }
        let (_, hold, carried) = best?;
        self.carried = Some(carried);
        self.footing = None;
        Some(hold)
    }

    /// One step on a ladder. False if they lost it, and have yet to move in this step.
    pub fn climb(
        &mut self,
        world: &mut PhysicsWorld,
        seen: &SeenFrom,
        ladders: &BTreeMap<LadderId, Ladder>,
        mut hold: Hold,
        speed: f64,
    ) -> Result<bool, PhysicsError> {
        let before = point_out(world.character(self.jolt).map_err(invalid)?.position());
        self.board(world, hold.body);
        let up = self.stand_up(world)?;
        let ladder = ladders.get(&hold.ladder);
        let Some((ladder, body)) = ladder.and_then(|l| Some((l, world.body(l.body).ok()?))) else { return Ok(false) };
        let ground = Ground::of(&body);
        let start = ground.pose.point_to_world(hold.point) - up * self.radius;
        let now = ground.motion.at(start, ground.center);
        let rail_at = |height| Rail::new(&ladder.desc, &ground.pose, up, self.radius, height);
        let mut rail = rail_at(self.height);
        // Where the ladder leans over them, they have to hold on further out before they can get up.
        let wanted = self.wanted_height();
        if let Some(further) = rail_at(wanted).filter(|_| wanted > self.height) {
            let to = start + further.back(further.spot(start));
            if self.fits(world, start, to, up, wanted)? {
                rail = Some(further);
            }
        }
        let Some(rail) = rail.filter(|_| !self.slips(now)) else {
            self.gave_up = true;
            return Ok(false);
        };
        if self.held_down(world, before, start, hold.body, up)?.is_some() {
            // It goes on through something that they can't, and is torn out of their hands.
            self.gave_up = true;
            return Ok(false);
        }
        let carried = self.carried.map_or(now, |felt| self.follow(felt, now));
        self.carried = Some(carried);

        let spot = rail.spot(start);
        let at_top = spot.height > rail.top - LIP / 2.0;
        let past_edge = |spot: Spot| spot.out < -rail.to_edge() - CLOSE;
        let floor = speed > 0.0 && spot.height > rail.top - HANDS - STEP && self.landing(world, &rail, up, spot.across);
        let getting_off = at_top && floor;
        let on_the_way = libm::hypot(spot.out, spot.side) > CLOSE;
        let mut rise = 0.0;
        let velocity = if getting_off {
            -rail.out * speed
        } else if at_top && spot.out < -CLOSE && speed >= 0.0 {
            DVec3::ZERO // Half way onto the floor.
        } else {
            if !on_the_way {
                let highest = if floor { rail.top + LIP } else { rail.top - HANDS };
                rise = speed * DT / rail.climb(1.0).length();
                rise = rise.clamp((-STEP - spot.height).min(0.0), (highest - spot.height).max(0.0));
            }
            (rail.back(spot).clamp_length_max(APPROACH * DT) + rail.climb(rise)) / DT
        };

        let still = velocity.length() < 1e-3;
        seen.set_ground(Some((ground.motion, ground.center)));
        if still {
            seen.set_planted(Some(hold.body));
        }
        let settings = ExtendedUpdateSettings::default()
            .walk_stairs_step_up(vec_in(if at_top && !still { up * STEP } else { DVec3::ZERO }))
            .stick_to_floor_step_down(vec_in(DVec3::ZERO));
        world.character_mut(self.jolt).map_err(invalid)?.set_position(point_in(start)).map_err(invalid)?;
        self.change_height(world, up)?;
        self.glide(world, velocity, &settings)?;
        let feet = point_out(world.character(self.jolt).map_err(invalid)?.position());
        let over_floor = getting_off && past_edge(rail.spot(feet));
        if over_floor {
            self.step_down(world, up, &settings)?;
        }
        if self.limit_shove(world, seen, (start, velocity * DT), up, !still)? && over_floor {
            self.footing = self.find_footing(world)?;
        }
        seen.set_ground(None);
        seen.set_planted(None);
        self.push(world, carried + velocity)?;

        let after = point_out(world.character(self.jolt).map_err(invalid)?.position());
        let moved = self.shown(world, (after - before) / DT, carried + velocity)?;
        let climbing = velocity.y;
        self.velocity =
            DVec3 { y: moved.y.clamp(carried.y + climbing.min(0.0), carried.y + climbing.max(0.0)), ..moved };
        self.pull_together(world)?;

        let now = rail.spot(after);
        let blocked = |wanted: DVec3| (after - start).dot(wanted.normalize_or_zero()) < 0.2 * wanted.length();
        if rise < 0.0 && (now.height < STEP + LIP || blocked(rail.climb(rise))) {
            self.footing = self.find_footing(world)?;
        }
        if self.footing.is_some() {
            return Ok(true);
        }
        hold.reached |= !on_the_way;
        hold.stuck = if on_the_way && !hold.reached && !still && blocked(velocity * DT) { hold.stuck + 1 } else { 0 };
        let lost = hold.stuck > PATIENCE && !at_top;
        let far = REACH + STEP;
        if lost || now.out > far || now.out < -rail.to_edge() - far || now.side.abs() > far {
            self.gave_up = true;
            return Ok(true);
        }
        if !(still && after.distance(start) < 1e-3) {
            hold.point = ground.pose.point_to_local(after + up * self.radius);
        }
        self.hold = Some(hold);
        Ok(true)
    }

    /// Whether the ladder leads to a floor in front of them. Loose things are none, and neither are steep ones.
    fn landing(&self, world: &PhysicsWorld, rail: &Rail, up: DVec3, across: f64) -> bool {
        let spot = rail.onto_floor(LANDING, across);
        let from = spot + up * (STEP + LIP);
        let ray = RayCast::new(point_in(from), vec_in(spot - up * STEP - from));
        let fixed = [Layer::World, Layer::Hull].map(layers::object_layer);
        // All hits come in a fixed order. Jolt's own closest one of several at the same distance can be another after
        // loading a save.
        let hits = world.cast_ray_all(&ray, &QueryFilter::new().object_layers(&fixed)).unwrap_or_default();
        let steepest = world.character(self.jolt).map_or(1.0, |me| me.cos_max_slope_angle().into());
        hits.first().is_some_and(|hit| hit.fraction > 0.0 && vec_out(hit.normal).y >= steepest)
    }
}

fn in_reach(rail: &Rail, spot: Spot) -> bool {
    let above = spot.height > rail.top - STEP / 2.0;
    let least = if above { -rail.to_edge() - REACH } else { -BEHIND };
    (-STEP..rail.top + STEP).contains(&spot.height) && (least..REACH).contains(&spot.out) && spot.side.abs() < REACH
}

/// Whether anything solid is between two places.
fn is_blocked(world: &PhysicsWorld, from: DVec3, to: DVec3) -> bool {
    if from.distance(to) < 1e-6 {
        return false;
    }
    let ray = RayCast::new(point_in(from), vec_in(to - from));
    world.cast_ray(&ray, &QueryFilter::new().object_layers(&solid())).is_ok_and(|hit| hit.is_some())
}
