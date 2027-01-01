//! What it costs when many things let go at once, `docs/specs/BREAKING.md`, part c2. In a file of its own, so that no other
//! test of this crate runs beside it.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::letting_go::{Section, Way};
use eng_sim::*;
use std::path::Path;
use std::time::Instant;

const MANY: usize = 20;
/// The most that so many may cost together in their step, ms.
const MOST: f64 = 0.5;
/// How many steps each time is the shortest of.
const STEPS: usize = 60;

/// An oak stick, held at its left end.
const STICK: &str = r#"(
    pieces: [(name: "stick", of: "oak", solid: [((position: (0, 0, 0), rotation: (0, 0, 0, 1)),
        Box(half: (1.5, 0.02, 0.05)))], grain: Some((1, 0, 0)))],
    fastenings: [
        (a: "stick", b: "ground", by: "bolt", at: (-1.45, -0.02, 0), toward: (0, -1, 0), area: 0.002, pull: 1e6, slide: 1e6),
        (a: "stick", b: "ground", by: "bolt", at: (-1.1, -0.02, 0), toward: (0, -1, 0), area: 0.002, pull: 1e6, slide: 1e6),
    ],
)"#;

/// Sticks with a weight on a rope at the end of each.
fn sticks() -> Sim {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::write(folder.join("cost-stick.pieces.ron"), STICK).unwrap();
    let mut sim = sim("cost-cuts", |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials").into());
        for i in 0..MANY {
            let place = DVec3::new(i as f64 * 2.0 - 20.0, 6.0, 10.0);
            let mut stick =
                Object { name: format!("stick {i}"), pieces: Some("cost-stick".into()), ..scene.objects[1].clone() };
            (stick.body.kind, stick.body.shape, stick.body.mass) = (BodyKind::Static, Shape::FromModel, 0.0);
            stick.body.pose.position = place;
            let mut load = Object { name: format!("load {i}"), ..scene.objects[1].clone() };
            load.body.shape = Shape::Box { half: Vec3::splat(0.1) };
            load.body.pose.position = place + DVec3::new(1.5, -3.0, 0.0);
            load.body.mass = 30.0;
            scene.objects.extend([stick, load]);
        }
    });
    let joints = (0..MANY).map(|i| Joint {
        name: format!("rope {i}"),
        a: format!("stick {i}").into(),
        b: format!("load {i}").into(),
        at: DVec3::X * 1.5,
        kind: Tie::Rope { to: DVec3::ZERO, longest: 3.0, gives: 0.03 },
        grip: 0.0,
        drive: Turns::Off,
        effort: 0.0,
        strength: Some(Strength { pull: 1e4, bend: None }),
        touch: None,
        made: Some(Made { of: "hemp".into(), section: Section::Round(0.02), long: None, way: Way::Pulled }),
    });
    order(&mut sim, joints.map(|joint| Event::Join { at: 0.0, joint }).collect());
    steps(&mut sim, 200);
    sim
}

/// The next step with all that is read from it for the picture, ms.
fn step(sim: &mut Sim) -> f64 {
    let start = Instant::now();
    sim.step().unwrap();
    std::hint::black_box((sim.frame().bent(), sim.frame().let_go().count()));
    start.elapsed().as_secs_f64() * 1000.0
}

/// Whatever else the computer does can only make a step longer, so the shortest of many counts.
#[test]
fn twenty_things_let_go_at_once_for_little() {
    let [mut loaded, mut cut, mut swinging] = [f64::MAX; 3];
    for _ in 0..10 {
        let mut sim = sticks();
        assert_eq!(sim.frame().bent().len(), MANY);
        loaded = (0..STEPS).map(|_| step(&mut sim)).fold(loaded, f64::min);
        let at = sim.time();
        for i in 0..MANY {
            sim.order(Event::Cut { at, joint: format!("rope {i}").as_str().into(), along: 1.0, by: None }).unwrap();
        }
        cut = cut.min(step(&mut sim));
        let frame = sim.frame();
        assert_eq!([frame.broken.len(), frame.swinging.len(), frame.remains.len()], [MANY, MANY, 2 * MANY]);
        swinging = (0..3).map(|_| step(&mut sim)).fold(swinging, f64::min);
    }
    println!(
        "{MANY} sticks: {loaded:.3} ms a step under their loads, {cut:.3} when all are cut, {swinging:.3} swinging"
    );
    assert!(cut - loaded < MOST, "{:.3} ms", cut - loaded);
}
