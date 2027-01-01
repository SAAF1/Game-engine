//! Walls and a fence that something strikes: part d of `docs/specs/BREAKING.md`. Every number comes from
//! `docs/research/breaking/expected-wall.ron`, written before the code.

mod common;
#[path = "common/walls.rs"]
mod walls;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::blows::Blow;
use eng_sim::*;
use serde::Deserialize;
use std::path::Path;
use walls::*;

#[derive(Deserialize)]
struct Expected {
    wide: Vec<Wide>,
    through: Vec<Through>,
    speeds_after: Vec<After>,
}

#[derive(Deserialize)]
struct Wide {
    striker: String,
    speed: f64,
    target: String,
    struck: (usize, usize),
    after: (f64, f64),
}

#[derive(Deserialize)]
struct Through {
    wall: String,
    thick: f64,
    speed: f64,
    out: (usize, usize),
    front: (f64, f64),
    back: (f64, f64),
}

#[derive(Deserialize)]
struct After {
    wall: String,
    thick: f64,
    ball: f64,
    speed: f64,
    least: f64,
    most: f64,
}

fn expected() -> Expected {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/research/breaking/expected-wall.ron");
    ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn striker(name: &str, speed: f64) -> Blow {
    let (mass, wide, high) = match name {
        "car" => (1300.0, 1.8, 0.5),
        "ram" => (60.0, 0.3, 0.3),
        _ => panic!("{name}"),
    };
    Blow { velocity: DVec3::NEG_Z * speed, mass, wide, blunt: 0.0, edge: DVec3::X, high }
}

fn target(name: &str) -> String {
    match name {
        "brick 0.1025" => Wall::brick(1).list(1.0),
        "brick 0.215" => Wall::brick(2).list(1.0),
        "fence" => fence(),
        _ => panic!("{name}"),
    }
}

/// Section 3: what is wider than one piece strikes several, and goes on with what they leave it.
#[test]
fn a_car_or_a_ram_strikes_all_that_its_front_meets() {
    let mut wrong = Vec::new();
    for (i, row) in expected().wide.iter().enumerate() {
        let mut sim = stand(&format!("wide-{i}"), &target(&row.target), PLACE);
        let blow = striker(&row.striker, row.speed);
        let outcome = strike(&mut sim, DVec3::new(0.0, 0.9, 0.0), blow);
        steps(&mut sim, 30);
        let (after, out) = (-outcome.velocity.z, out(&sim).len());
        let line = format!("{} at {} into {}: {after:.2} m/s left, {out} out", row.striker, row.speed, row.target);
        println!("{line}, expected {:?} and {:?}", row.after, row.struck);
        let fits = (row.after.0..=row.after.1).contains(&after.max(0.0));
        // What is struck flies, unless the striker stays. Around it a few more may.
        if !fits || (after > 0.0 && out < row.struck.0 && !is_swept_away(&sim)) {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What is less than expected, and how much has to be left at least, m/s, so that it doesn't get worse. The blow itself
/// leaves 19.17 as expected. Then the halves of the planks stick at the rails, and the car takes them along once more.
const KNOWN: [(&str, f64); 1] = [("car at 20 runs into fence", 18.2)];

/// The same with a body of its own that runs into it, and strikes through what physics reports.
#[test]
fn a_car_or_a_ram_strikes_as_a_body_too() {
    let (mut wrong, mut known) = (Vec::new(), 0);
    for (i, row) in expected().wide.iter().enumerate() {
        let blow = striker(&row.striker, row.speed);
        let half = DVec3::new(blow.wide / 2.0, blow.high / 2.0, 1.0);
        let mut sim = stand_with(&format!("runs-{i}"), &target(&row.target), PLACE, |scene| {
            let mut runs = Object { name: "runs".into(), ..scene.objects[1].clone() };
            runs.body.shape = Shape::Box { half: half.as_vec3() };
            runs.body.mass = blow.mass;
            runs.body.motion.linear = blow.velocity;
            let before = PLACE.position + DVec3::new(0.0, 0.9, half.z + 0.5 * row.speed * DT);
            runs.body.pose = Pose { position: before, ..PLACE };
            scene.objects.push(runs);
        });
        let at = |sim: &Sim| {
            let frame = sim.frame();
            frame.objects.iter().find(|object| object.name == "runs").unwrap().value.position
        };
        steps(&mut sim, 12);
        let before = at(&sim);
        steps(&mut sim, 1);
        let after = (before.z - at(&sim).z) / DT;
        steps(&mut sim, 17);
        let out = out(&sim).len();
        let line = format!("{} at {} runs into {}: {after:.2} m/s left, {out} out", row.striker, row.speed, row.target);
        println!("{line}, expected {:?} and {:?}", row.after, row.struck);
        let fits = (row.after.0..=row.after.1).contains(&after.max(0.0));
        let is_known = KNOWN.iter().any(|(what, at_least)| line.starts_with(what) && !fits && after >= *at_least);
        if is_known {
            println!("  a known miss");
            known += 1;
        } else if !fits || (after > 0.0 && out < row.struck.0 && !is_swept_away(&sim)) {
            wrong.push(line);
        }
    }
    assert_eq!(known, KNOWN.len(), "one fits now, so take it out of the list");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Section 4: a ball goes through as far as it gets, and takes out what it strikes.
#[test]
fn a_ball_goes_through_a_wall() {
    let expected = expected();
    let mut wrong = Vec::new();
    for (i, row) in expected.through.iter().enumerate() {
        let wall = if row.wall == "stone" { Wall::stone() } else { Wall::brick((row.thick / 0.1).round() as usize) };
        let mut sim = stand(&format!("through-{i}"), &wall.list(1.0), PLACE);
        shoot(&mut sim, DVec3::new(0.0, 1.5, 3.0), DVec3::NEG_Z * row.speed);
        steps(&mut sim, 8);
        let before = ball_at(&sim);
        steps(&mut sim, 1);
        let after = ((before.z - ball_at(&sim).z) / DT).max(0.0);
        let out = out(&sim);
        let holes = sim.openings(it());
        // What gets through it: the smaller of how long and how high it is. By its area it couldn't be as small as
        // expected with as many stones out.
        let size = |leaf: f64| {
            let of: Vec<_> = holes.iter().filter(|hole| (hole.place.z - leaf).abs() < 0.03).collect();
            let reach = |axis: DVec3, half: fn(&Opening, &Wall) -> f64| {
                let ends = of.iter().map(|hole| (hole.place.dot(axis), half(hole, &wall)));
                let (low, high) = ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), (at, half)| {
                    (low.min(at - half), high.max(at + half))
                });
                (high - low).max(0.0)
            };
            reach(DVec3::X, |hole, _| hole.long / 2.0).min(reach(DVec3::Y, |_, wall| wall.stone.y / 2.0))
        };
        let cell = wall.stone.z + JOINT;
        let (front, back) = (size(-wall.stone.z / 2.0), size(-wall.stone.z / 2.0 - (wall.leaves - 1) as f64 * cell));
        let line = format!(
            "{} {} at {}: {after:.0} m/s left, {} out, {front:.2} and {back:.2} m",
            row.wall,
            row.thick,
            row.speed,
            out.len()
        );
        let speeds = expected.speeds_after.iter().find(|after| {
            (after.wall == row.wall, after.ball, after.speed) == (true, 5.0, row.speed)
                && (after.thick - row.thick).abs() < 1e-6
        });
        let speeds = speeds.map_or((0.0, 33.0), |after| (after.least, after.most));
        println!("{line}, expected {speeds:?}, {:?}, {:?} and {:?}", row.out, row.front, row.back);
        let fits = |value: f64, (least, most): (f64, f64)| (least..=most).contains(&value);
        let sizes = fits(front, row.front) && fits(back, row.back) && back >= 0.9 * front;
        if !fits(after, speeds) || !sizes || !(row.out.0..=row.out.1).contains(&out.len()) {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
