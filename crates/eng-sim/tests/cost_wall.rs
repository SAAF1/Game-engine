//! What it costs when something strikes a wall, `docs/specs/BREAKING.md`, part d. In a file of its own, so that no other
//! test of this crate runs beside it.

mod common;
#[path = "common/walls.rs"]
mod walls;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::*;
use std::time::Instant;
use walls::*;

/// The most that one hit may add to its step, ms. A car knocks out some 140 bricks at once. Moving those costs about 5 ms
/// in every step while they tumble, and the step of the hit about twice that. It has to stay within one picture.
const MOST_FOR_A_BALL: f64 = 1.5;
const MOST_FOR_A_CAR: f64 = 16.0;
const TRIES: usize = 8;

fn millis(sim: &mut Sim) -> f64 {
    let start = Instant::now();
    sim.step().unwrap();
    start.elapsed().as_secs_f64() * 1000.0
}

/// How much longer the dearest step of a hit takes than one before it. The least of some tries.
fn added(name: &str, pieces: usize, is_car: bool) {
    let most = if is_car { MOST_FOR_A_CAR } else { MOST_FOR_A_BALL };
    let (mut best, mut out_of_it) = (f64::MAX, 0);
    for i in 0..TRIES {
        let wall = Wall { high: 3.0, long: 7.0, ..Wall::brick(2) };
        let list = wall.list(1.0);
        assert!(list.matches("(name:").count() >= pieces, "{}", list.matches("(name:").count());
        let mut sim = stand_with(&format!("cost-{name}-{i}"), &list, PLACE, |scene| {
            let mut car = Object { name: "car".into(), ..scene.objects[1].clone() };
            car.body.shape = Shape::Box { half: Vec3::new(0.9, 0.25, 2.0) };
            car.body.mass = 1300.0;
            car.body.friction = 0.0;
            car.body.pose = Pose { position: PLACE.position + DVec3::new(0.0, 0.3, 14.0), ..PLACE };
            // It gets there after 48 steps.
            car.body.motion.linear = if is_car { DVec3::NEG_Z * 15.0 } else { DVec3::ZERO };
            scene.objects.push(car);
        });
        steps(&mut sim, 30);
        let plain = (0..5).map(|_| millis(&mut sim)).fold(f64::MAX, f64::min);
        if !is_car {
            shoot(&mut sim, DVec3::new(i as f64 * 0.31 - 1.0, 1.5, 3.0), DVec3::NEG_Z * 320.0);
        }
        let dearest = (0..60).map(|_| millis(&mut sim)).fold(0.0, f64::max);
        out_of_it = out(&sim).len();
        best = best.min(dearest - plain);
    }
    println!("{name}: {out_of_it} out, {best:.3} ms more than a step without, {most:.1} allowed");
    assert!(out_of_it > 0 && best < most, "{name}: {best:.3} ms");
}

#[test]
fn a_hit_on_a_great_wall_stays_cheap() {
    added("a ball", 2000, false);
    added("a car", 2000, true);
}
