//! What it costs when many things let go at once, `docs/specs/BREAKING.md`, part c2. In a file of its own, so that no other
//! test of this crate runs beside it.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::letting_go::{Section, Way};
use eng_sim::*;
use std::time::Instant;

const ROPES: usize = 20;
/// The most that so many may cost together in their step, ms.
const MOST: f64 = 0.5;

/// Ropes with a weight on each, all cut in one step. How long that took, and how long a step took before it, ms.
fn cuts() -> (f64, f64, Sim) {
    let mut sim = sim("cost-cuts", |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials").into());
    });
    let mut orders = vec![];
    for i in 0..ROPES {
        let place = DVec3::new(i as f64 * 2.0 - 20.0, 6.0, 10.0);
        let [mut hook, mut load] = [("hook", 0.0), ("load", 3.0)].map(|(name, below)| {
            let mut block = thing(&sim, &format!("{name} {i}"), place - DVec3::Y * below);
            block.body.shape = Shape::Box { half: Vec3::splat(0.1) };
            block
        });
        (hook.body.kind, load.body.mass) = (BodyKind::Static, 50.0);
        let joint = Joint {
            name: format!("rope {i}"),
            a: format!("hook {i}").into(),
            b: format!("load {i}").into(),
            at: DVec3::ZERO,
            kind: Tie::Rope { to: DVec3::ZERO, longest: 3.0, gives: 0.03 },
            grip: 0.0,
            drive: Turns::Off,
            effort: 0.0,
            strength: Some(Strength { pull: 1e4, bend: None }),
            touch: None,
            made: Some(Made { of: "hemp".into(), section: Section::Round(0.02), long: None, way: Way::Pulled }),
        };
        orders.extend([add(&sim, hook), add(&sim, load), Event::Join { at: 0.0, joint }]);
    }
    order(&mut sim, orders);
    steps(&mut sim, 120);
    let step = |sim: &mut Sim| {
        let start = Instant::now();
        sim.step().unwrap();
        start.elapsed().as_secs_f64() * 1000.0
    };
    let before = (0..60).map(|_| step(&mut sim)).fold(f64::MAX, f64::min);
    let at = sim.time();
    for i in 0..ROPES {
        sim.order(Event::Cut { at, joint: format!("rope {i}").as_str().into(), along: 1.0, by: None }).unwrap();
    }
    (step(&mut sim), before, sim)
}

/// Whatever else the computer does can only make a step longer, so the shortest of many counts.
#[test]
fn twenty_things_let_go_at_once_for_little() {
    let mut best = (f64::MAX, f64::MAX);
    for _ in 0..20 {
        let (cut, before, sim) = cuts();
        assert_eq!((sim.frame().broken.len(), sim.frame().remains.len()), (ROPES, 2 * ROPES));
        best = (best.0.min(cut), best.1.min(before));
    }
    println!("a step took {:.3} ms and {:.3} ms with {ROPES} cuts", best.1, best.0);
    assert!(best.0 - best.1 < MOST, "{:.3} ms", best.0 - best.1);
}
