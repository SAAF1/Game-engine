//! Loose water that left its object and flies on until it meets the sea.

use eng_core::*;
use eng_ocean::{WaterSurface, pieces::Tank};
use eng_physics::BodyState;

/// Without a sea it is gone after as many seconds.
const LASTS: f64 = 5.0;

/// A piece of water that left an object, in the world. Nothing holds it up and it pushes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flying {
    /// Which object it left, by its number in the scenario, and which of its pieces it was. No two have both alike.
    pub from: usize,
    pub id: u32,
    pub place: DVec3,
    pub speed: DVec3,
    /// Millilitres.
    pub amount: u32,
    /// How white it is, 0 to 1.
    pub air: f32,
    /// It has met the sea in this step, and is gone in the next.
    pub landed: bool,
    /// Seconds until it is worth looking for the sea again, for that takes long.
    waits: f64,
}

/// Moves all of it on by a step, up to `time`.
pub(crate) fn step(flying: &mut Vec<Flying>, sea: Option<&dyn WaterSurface>, time: f64) {
    flying.retain(|water| !water.landed);
    for water in flying {
        water.speed.y -= GRAVITY * DT;
        water.place += water.speed * DT;
        water.waits -= DT;
        if water.waits < DT {
            water.look(sea, time);
        }
    }
}

/// Adds what has just left the tank of object number `from`.
pub(crate) fn add(
    flying: &mut Vec<Flying>,
    from: usize,
    tank: &Tank,
    body: &BodyState,
    sea: Option<&dyn WaterSurface>,
    time: f64,
) {
    flying.extend(tank.left().iter().map(|piece| {
        let place = body.pose.point_to_world((piece.place + tank.cells().corner).as_dvec3());
        let speed = body.pose.rotation * piece.speed.as_dvec3() + body.motion.at(place, body.center_of_mass);
        let (id, amount, air) = (piece.id, piece.amount, piece.air);
        let mut water = Flying { from, id, place, speed, amount, air, landed: false, waits: LASTS };
        if sea.is_some() {
            water.look(sea, time);
        }
        water
    }));
}

impl Flying {
    /// Whether it is in the sea, and if not, when it would be if the sea there went on as now.
    fn look(&mut self, sea: Option<&dyn WaterSurface>, time: f64) {
        let Some(sea) = sea else {
            self.landed = true;
            return;
        };
        let here = sea.sample(self.place.x, self.place.z, time);
        let above = self.place.y - here.height;
        self.landed = above <= 0.0;
        let rises = self.speed.y - here.velocity.y;
        self.waits = (rises + (rises * rises + 2.0 * GRAVITY * above.max(0.0)).sqrt()) / GRAVITY;
    }
}
