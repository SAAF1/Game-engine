//! Lets go of a ship in calm water and times how each movement dies out: heave, pitch, roll, speed ahead and speed
//! aside. She is the cooked test ship: 345 t, 29 m long, 7.7 m wide and 2.9 m deep, like a small brig.

use eng_assets::AssetManifest;
use eng_core::*;
use eng_ocean::{Afloat, FlatWater, HullFloat, Slices, buoyancy, hull_water};
use eng_physics::*;
use std::path::Path;

const MASS: f64 = 344_723.0;

struct Ship {
    world: World,
    id: BodyId,
    float: HullFloat,
    /// Where she floats at rest.
    rest: f64,
}

impl Ship {
    /// Starts `lift` metres too high, turned by `turn` (pitch and roll, degrees), and moving.
    fn new(lift: f64, turn: (f64, f64), motion: Motion) -> Self {
        Self::balanced(lift, turn, motion, None)
    }

    /// The same with her centre of mass at height `weight`, if given, instead of where her file has it.
    fn balanced(lift: f64, turn: (f64, f64), motion: Motion, weight: Option<f64>) -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/cooked/test_ship/test_ship.model.ron");
        let model = AssetManifest::load(&path).unwrap();
        // She is made for one drag. Here the water works on her shape, as on ships cooked without that.
        let slices = Some(Slices { bow: -14.999, stern: 14.999, count: 24 });
        let float = HullFloat { drag_vertical: 0.0, drag_horizontal: 0.0, slices, ..model.float.unwrap() };
        let rest = -float.waterline(MASS).unwrap();
        let rotation = DQuat::from_rotation_x(turn.0.to_radians()) * DQuat::from_rotation_z(turn.1.to_radians());
        // She turns about her centre of mass, so that nothing else starts to move.
        let center = model.center_of_mass.unwrap();
        let center = center.with_y(weight.unwrap_or(center.y));
        let position = DVec3::Y * (rest + lift) + center - rotation * center;
        let mut world = World::new();
        let id = world
            .add_body(&BodyDesc {
                kind: BodyKind::Dynamic,
                layer: Layer::Hull,
                shape: model.colliders.unwrap(),
                pose: Pose { position, rotation },
                motion,
                mass: MASS,
                center_of_mass: Some(center),
                friction: 0.8,
                restitution: 0.0,
                continuous: false,
            })
            .unwrap();
        Self { world, id, float, rest }
    }

    /// `push` is a force in her own space, at her centre of mass.
    fn step(&mut self, push: DVec3) -> BodyState {
        let body = self.world.body(self.id).unwrap();
        let mut forces = Vec::new();
        let (pose, center) = (body.pose, body.center_of_mass);
        buoyancy(&FlatWater::default(), &self.float, MASS, &pose, center, &body.motion, 0.0, &mut forces);
        forces.push(ForceAt { force: pose.rotation * push, point: center });
        let inverse_inertia = self.world.inverse_inertia(self.id).unwrap();
        let afloat = Afloat { mass: MASS, inverse_inertia, pose, center_of_mass: center, motion: body.motion };
        hull_water(&FlatWater::default(), &self.float, &afloat, 0.0, &mut forces);
        for force in forces {
            self.world.add_force(self.id, force).unwrap();
        }
        self.world.step().unwrap();
        self.world.body(self.id).unwrap()
    }
}

/// Seconds for one swing, and how much holds it back, as a share of what would stop it without a swing.
/// From the first two extremes after the start.
fn swing(name: &str, mut ship: Ship, seconds: f64, of: impl Fn(&BodyState, &Ship) -> f64) -> (f64, f64) {
    let mut last: Vec<f64> = Vec::new();
    for _ in 0..(seconds / DT) as usize {
        let body = ship.step(DVec3::ZERO);
        last.push(of(&body, &ship));
    }
    let turns: Vec<(f64, f64)> = (1..last.len() - 1)
        .filter(|&i| (last[i] - last[i - 1]) * (last[i + 1] - last[i]) < 0.0)
        .map(|i| (i as f64 * DT, last[i]))
        .collect();
    let half = |i: usize| (turns[i + 1].0 - turns[i].0, (turns[i].1 / turns[i + 1].1).abs().ln());
    let (time, decrement) = half(0);
    let held = decrement / decrement.hypot(std::f64::consts::PI);
    println!("{name}: a swing takes {:.2} s, held back {:.1}% of critical", 2.0 * time, held * 100.0);
    (2.0 * time, held)
}

fn pitch(body: &BodyState) -> f64 {
    (body.pose.rotation * DVec3::NEG_Z).y.asin()
}

fn roll(body: &BodyState) -> f64 {
    (body.pose.rotation * DVec3::X).y.asin()
}

fn heaves() -> (f64, f64) {
    swing("heave from 0.3 m", Ship::new(0.3, (0.0, 0.0), Motion::default()), 12.0, |b, s| b.pose.position.y - s.rest)
}

fn pitches() -> (f64, f64) {
    swing("pitch from 3 degrees", Ship::new(0.0, (3.0, 0.0), Motion::default()), 12.0, |b, _| pitch(b))
}

fn rolls(from: f64) -> (f64, f64) {
    let name = format!("roll from {from} degrees");
    swing(&name, Ship::new(0.0, (0.0, from), Motion::default()), 25.0, |b, _| roll(b))
}

/// The speed left after each of the times, from `velocity`.
fn runs_out(name: &str, velocity: DVec3, times: &[f64]) -> Vec<f64> {
    let mut ship = Ship::new(0.0, (0.0, 0.0), Motion { linear: velocity, ..Default::default() });
    let (mut left, mut tick) = (Vec::new(), 0);
    for time in times {
        while f64::from(tick) * DT < *time {
            ship.step(DVec3::ZERO);
            tick += 1;
        }
        left.push(ship.world.body(ship.id).unwrap().motion.linear.length());
    }
    println!("{name}, {:.1} m/s: after {times:?} s {left:.2?} m/s left", velocity.length());
    left
}

/// The README says where the ranges come from.
fn within(what: &str, value: f64, range: std::ops::RangeInclusive<f64>) {
    assert!(range.contains(&value), "{what} is {value:.3}, a real brig has {range:?}");
}

#[test]
fn speed_runs_out_like_a_real_brigs() {
    let ahead = runs_out("ahead", DVec3::NEG_Z * 5.0, &[30.0, 60.0]);
    within("speed ahead after 30 s", ahead[0], 2.9..=4.0);
    within("speed ahead after 60 s", ahead[1], 2.1..=3.2);
    let aside = runs_out("aside", DVec3::X * 1.0, &[10.0, 60.0]);
    within("speed aside after 10 s", aside[0], 0.5..=0.8);
    within("speed aside after 60 s", aside[1], 0.1..=0.35);
}

#[test]
fn swings_die_out_like_a_real_brigs() {
    let (time, held) = heaves();
    within("seconds for a heave", time, 3.4..=4.8);
    within("damping of heave", held, 0.2..=0.45);
    let (time, held) = pitches();
    within("seconds for a pitch", time, 3.2..=4.8);
    within("damping of pitch", held, 0.2..=0.45);
    rolls(3.0);
    let (time, held) = rolls(10.0);
    within("seconds for a roll", time, 6.0..=8.5);
    within("damping of roll", held, 0.02..=0.1);
}

/// With the ballast of the detailed ship. Nothing but her shape and weights decides whether she comes back.
#[test]
fn with_low_ballast_she_comes_back_from_her_side_but_can_turn_over() {
    let from = |heel: f64| Ship::balanced(0.0, (0.0, heel), Motion::default(), Some(-0.338));
    let (time, held) = swing("low ballast, roll from 10 degrees", from(10.0), 25.0, |b, _| roll(b));
    within("seconds for a roll", time, 5.0..=6.5);
    within("damping of roll", held, 0.02..=0.1);
    let upright = |heel: f64| {
        let mut ship = from(heel);
        for _ in 0..(90.0 / DT) as usize {
            ship.step(DVec3::ZERO);
        }
        let up = (ship.world.body(ship.id).unwrap().pose.rotation * DVec3::Y).y;
        println!("low ballast, let go at {heel} degrees: after 90 s her mast points {up:.2} up");
        up
    };
    assert!(upright(85.0) > 0.9);
    assert!(upright(115.0) < -0.5);
}
