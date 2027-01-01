//! Walls and a fence that something strikes: part d of `docs/specs/BREAKING.md`. Every number comes from
//! `docs/research/breaking/expected-wall.ron`, written before the code.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::blows::{Blow, Outcome};
use eng_sim::*;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

const MATERIALS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials");
/// Where a wall stands, away from the crates of the field.
const PLACE: Pose = Pose { position: DVec3::new(0.0, 0.0, 10.0), rotation: DQuat::IDENTITY };
/// Lime mortar, Pa.
const PULL: f64 = 0.08e6;
const SLIDE: f64 = 0.11e6;
const JOINT: f64 = 0.01;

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

/// The list of a wall in courses, `leaves` thick, its face towards +z at 0. Stones of each course lie over the joints below.
struct Wall {
    of: &'static str,
    /// Of one stone: along, up and through, m.
    stone: DVec3,
    leaves: usize,
    long: f64,
    high: f64,
}

impl Wall {
    fn brick(leaves: usize) -> Self {
        Self { of: "brick", stone: DVec3::new(0.215, 0.065, 0.1025), leaves, long: 4.0, high: 2.5 }
    }

    fn stone() -> Self {
        Self { of: "stone", stone: DVec3::new(0.4, 0.2, 0.2), leaves: 1, long: 4.0, high: 2.5 }
    }

    fn list(&self, mortar: f64) -> String {
        let (mut pieces, mut joints) = (String::new(), String::new());
        let cell = self.stone + DVec3::splat(JOINT);
        let (many, courses) = ((self.long / cell.x).round() as i64, (self.high / cell.y).round() as i64);
        // Each stone by its leaf, its course, and from where to where it goes.
        let mut all: Vec<(i64, i64, f64, f64)> = Vec::new();
        for (leaf, course) in (0..self.leaves as i64).flat_map(|leaf| (0..courses).map(move |course| (leaf, course))) {
            let shift = if (leaf + course) % 2 == 0 { 0.0 } else { 0.5 };
            let ends = (0..=many).map(|i| ((i as f64 - shift).max(0.0), (i as f64 + 1.0 - shift).min(many as f64)));
            let middle = many as f64 / 2.0;
            all.extend(
                ends.filter(|(a, b)| b - a > 0.1)
                    .map(|(a, b)| (leaf, course, (a - middle) * cell.x, (b - middle) * cell.x)),
            );
        }
        let name = |i: usize| format!("s/{i}");
        for (i, (leaf, course, from, to)) in all.iter().enumerate() {
            let half = DVec3::new(to - from - JOINT, self.stone.y, self.stone.z) / 2.0;
            let at = DVec3::new((from + to) / 2.0, (*course as f64 + 0.5) * cell.y, -half.z - *leaf as f64 * cell.z);
            let shape = format!("Box(half: ({}, {}, {}))", half.x, half.y, half.z);
            let solid = format!("((position: ({}, {}, {}), rotation: (0, 0, 0, 1)), {shape})", at.x, at.y, at.z);
            writeln!(pieces, "(name: {:?}, of: {:?}, solid: [{solid}]),", name(i), self.of).unwrap();
            let mut joint = |b: &str, at: DVec3, way: &str, area: f64| {
                let holds = format!("pull: {}, slide: {}", PULL * mortar * area, SLIDE * mortar * area);
                let face = format!("at: ({}, {}, {}), toward: {way}, area: {area}", at.x, at.y, at.z);
                writeln!(joints, "(a: {:?}, b: {b:?}, by: \"mortar\", {face}, {holds}),", name(i)).unwrap();
            };
            if *course == 0 {
                let area = 4.0 * half.x * half.z;
                joint("ground", DVec3::new(at.x, 0.0, at.z), "(0, -1, 0)", area);
            }
            for (k, (other, above, a, b)) in all.iter().enumerate() {
                let (low, high) = (from.max(*a), to.min(*b));
                let (over, x) = (high - low - JOINT, (low + high) / 2.0);
                if other == leaf && *above == course + 1 && over > 0.0 {
                    let up = DVec3::new(x, at.y + cell.y / 2.0, at.z);
                    joint(&name(k), up, "(0, 1, 0)", over * self.stone.z);
                } else if other == leaf && above == course && (a - to).abs() < 1e-9 {
                    joint(&name(k), DVec3::new(*to, at.y, at.z), "(1, 0, 0)", self.stone.y * self.stone.z);
                } else if *other == leaf + 1 && above == course && over > 0.0 {
                    let behind = DVec3::new(x, at.y, at.z - cell.z / 2.0);
                    joint(&name(k), behind, "(0, 0, -1)", over * self.stone.y);
                }
            }
        }
        format!("(pieces: [{pieces}], fastenings: [{joints}])")
    }
}

/// Pine planks side by side, nailed to two rails behind them, and those to posts in the ground.
fn fence() -> String {
    let (mut pieces, mut nails) = (String::new(), String::new());
    let mut piece = |name: &str, at: DVec3, half: DVec3, grain: &str| {
        let shape = format!("Box(half: ({}, {}, {}))", half.x, half.y, half.z);
        let solid = format!("((position: ({}, {}, {}), rotation: (0, 0, 0, 1)), {shape})", at.x, at.y, at.z);
        writeln!(pieces, "(name: {name:?}, of: \"pine\", solid: [{solid}], grain: Some({grain})),").unwrap();
    };
    let mut nail = |a: &str, b: &str, at: DVec3, way: &str, holds: f64| {
        let face = format!("at: ({}, {}, {}), toward: {way}, area: 0.005", at.x, at.y, at.z);
        writeln!(nails, "(a: {a:?}, b: {b:?}, by: \"nails\", {face}, pull: {holds}, slide: {holds}),").unwrap();
    };
    for i in 0..27 {
        let (name, x) = (format!("plank/{i}"), (i as f64 - 13.0) * 0.152);
        piece(&name, DVec3::new(x, 0.95, -0.0125), DVec3::new(0.075, 0.9, 0.0125), "(0, 1, 0)");
        for (rail, y) in [0.35, 1.45].into_iter().enumerate() {
            nail(&name, &format!("rail/{rail}"), DVec3::new(x, y, -0.025), "(0, 0, -1)", 1000.0);
        }
    }
    for (rail, y) in [0.35, 1.45].into_iter().enumerate() {
        piece(&format!("rail/{rail}"), DVec3::new(0.0, y, -0.045), DVec3::new(2.1, 0.04, 0.02), "(1, 0, 0)");
    }
    for (i, x) in [-2.0, 2.0].into_iter().enumerate() {
        let name = format!("post/{i}");
        piece(&name, DVec3::new(x, 0.95, -0.115), DVec3::new(0.05, 0.95, 0.05), "(0, 1, 0)");
        nail(&name, "ground", DVec3::new(x, 0.0, -0.115), "(0, -1, 0)", 50000.0);
        for (rail, y) in [0.35, 1.45].into_iter().enumerate() {
            nail(&format!("rail/{rail}"), &name, DVec3::new(x, y, -0.065), "(0, 0, -1)", 3000.0);
        }
    }
    format!("(pieces: [{pieces}], fastenings: [{nails}])")
}

fn stand(test: &str, text: &str, pose: Pose) -> Sim {
    stand_with(test, text, pose, |_| ())
}

fn stand_with(test: &str, text: &str, pose: Pose, more: impl Fn(&mut Scenario)) -> Sim {
    let list = format!("wall-{test}");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron"));
    std::fs::write(path, text).unwrap();
    sim(&list, |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(MATERIALS.into());
        let mut it = Object { name: "it".into(), pieces: Some(list.clone()), ..scene.objects[1].clone() };
        (it.body.kind, it.body.shape, it.body.mass) = (BodyKind::Static, Shape::FromModel, 0.0);
        it.body.pose = pose;
        scene.objects.push(it);
        more(scene);
    })
}

fn it() -> Name {
    Name::made("it")
}

fn striker(name: &str, speed: f64) -> Blow {
    let (mass, wide, high) = match name {
        "car" => (1300.0, 1.8, 0.5),
        "ram" => (60.0, 0.3, 0.3),
        _ => panic!("{name}"),
    };
    Blow { velocity: DVec3::NEG_Z * speed, mass, wide, blunt: 0.0, edge: DVec3::X, high }
}

const RADIUS: f64 = 0.056;

/// Shoots a ball of 5 kg from a place in the space of the wall.
fn shoot(sim: &mut Sim, from: DVec3, velocity: DVec3) {
    let event = Event::Launch {
        at: sim.time(),
        from: "it".into(),
        offset: from,
        direction: velocity.normalize(),
        speed: velocity.length(),
        radius: RADIUS,
        mass: 5.0,
    };
    assert!(matches!(order(sim, vec![event])[..], [Answer::Added(_)]));
}

fn strike(sim: &mut Sim, place: DVec3, blow: Blow) -> Outcome {
    let event = Event::Strike { at: sim.time(), object: "it".into(), place, blow, by: None };
    let answer = order(sim, vec![event]).remove(0);
    if let Answer::Struck(outcome) = answer { outcome } else { panic!("{answer:?}") }
}

/// Every piece that isn't part of the wall any more.
fn out(sim: &Sim) -> BTreeSet<u32> {
    sim.openings(it()).iter().map(|hole| hole.piece.piece).collect()
}

/// Whether nothing holds any of it to the ground any more, so that it all came apart or goes along.
fn is_swept_away(sim: &Sim) -> bool {
    let frame = sim.frame();
    let it = frame.objects.iter().find(|object| object.name == "it").filter(|_| !frame.gone.contains(&"it".into()));
    it.is_none_or(|it| it.value.position.distance(PLACE.position) > 1e-3)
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

/// The same with a body of its own that runs into it, and strikes through what physics reports.
#[test]
fn a_car_or_a_ram_strikes_as_a_body_too() {
    let mut wrong = Vec::new();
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
        if !fits || (after > 0.0 && out < row.struck.0 && !is_swept_away(&sim)) {
            wrong.push(line);
        }
    }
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

fn ball_at(sim: &Sim) -> DVec3 {
    sim.frame().projectiles.last().unwrap().position
}
