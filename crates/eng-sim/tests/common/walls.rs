//! Walls and a fence for the tests of part d of `docs/specs/BREAKING.md`, and what strikes them.
#![allow(dead_code, reason = "not every test needs all of it")]

use crate::common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::blows::{Blow, Outcome};
use eng_sim::*;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::{Path, PathBuf};

pub const MATERIALS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials");
/// Where a wall stands, away from the crates of the field.
pub const PLACE: Pose = Pose { position: DVec3::new(0.0, 0.0, 10.0), rotation: DQuat::IDENTITY };
/// Lime mortar, Pa.
pub const PULL: f64 = 0.08e6;
pub const SLIDE: f64 = 0.11e6;
pub const JOINT: f64 = 0.01;

/// The list of a wall in courses, `leaves` thick, its face towards +z at 0. Stones of each course lie over the joints below.
pub struct Wall {
    pub of: &'static str,
    /// Of one stone: along, up and through, m.
    pub stone: DVec3,
    pub leaves: usize,
    pub long: f64,
    pub high: f64,
}

impl Wall {
    pub fn brick(leaves: usize) -> Self {
        Self { of: "brick", stone: DVec3::new(0.215, 0.065, 0.1025), leaves, long: 4.0, high: 2.5 }
    }

    pub fn stone() -> Self {
        Self { of: "stone", stone: DVec3::new(0.4, 0.2, 0.2), leaves: 1, long: 4.0, high: 2.5 }
    }

    pub fn list(&self, mortar: f64) -> String {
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
pub fn fence() -> String {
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

pub fn stand(test: &str, text: &str, pose: Pose) -> Sim {
    stand_with(test, text, pose, |_| ())
}

pub fn stand_with(test: &str, text: &str, pose: Pose, more: impl Fn(&mut Scenario)) -> Sim {
    stand_at(test, text, pose, more).0
}

/// With its scenario file.
pub fn stand_at(test: &str, text: &str, pose: Pose, more: impl Fn(&mut Scenario)) -> (Sim, PathBuf) {
    let list = format!("wall-{test}");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron"));
    std::fs::write(path, text).unwrap();
    sim_at(&list, |scene| {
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

pub fn it() -> Name {
    Name::made("it")
}

pub const RADIUS: f64 = 0.056;

/// Shoots a ball of 5 kg from a place in the space of the wall.
pub fn shoot(sim: &mut Sim, from: DVec3, velocity: DVec3) {
    let event = launch_of(sim.time(), from, velocity, 5.0);
    assert!(matches!(order(sim, vec![event])[..], [Answer::Added(_)]));
}

pub fn launch_of(at: f64, from: DVec3, velocity: DVec3, mass: f64) -> Event {
    Event::Launch {
        at,
        from: "it".into(),
        offset: from,
        direction: velocity.normalize(),
        speed: velocity.length(),
        radius: RADIUS,
        mass,
    }
}

pub fn strike(sim: &mut Sim, place: DVec3, blow: Blow) -> Outcome {
    let event = Event::Strike { at: sim.time(), object: "it".into(), place, blow, by: None };
    let answer = order(sim, vec![event]).remove(0);
    if let Answer::Struck(outcome) = answer { outcome } else { panic!("{answer:?}") }
}

/// Every piece that isn't part of the wall any more.
pub fn out(sim: &Sim) -> BTreeSet<u32> {
    sim.openings(it()).iter().map(|hole| hole.piece.piece).collect()
}

/// Whether nothing holds any of it to the ground any more, so that it all came apart or goes along.
pub fn is_swept_away(sim: &Sim) -> bool {
    let frame = sim.frame();
    let it = frame.objects.iter().find(|object| object.name == "it").filter(|_| !frame.gone.contains(&"it".into()));
    it.is_none_or(|it| it.value.position.distance(PLACE.position) > 1e-3)
}

pub fn ball_at(sim: &Sim) -> DVec3 {
    sim.frame().projectiles.last().unwrap().position
}

/// Every thing that came off something, and is there. The wall itself, which has another body since, isn't one.
pub fn loose(sim: &Sim) -> Vec<String> {
    let born = sim.frame().there().iter().filter(|born| matches!(born.what, Thing::Object(_)));
    born.map(|born| born.text().to_string()).filter(|name| name != "it").collect()
}

pub fn state(sim: &Sim, name: &str) -> BodyState {
    let place = sim.frame().objects.iter().position(|object| object.name == name).unwrap();
    sim.physics().body(sim.bodies()[place]).unwrap()
}
