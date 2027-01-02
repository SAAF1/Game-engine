//! What joints cost the whole step, `docs/specs/JOINTS.md`. In a file of its own, so that no other test of this crate runs beside
//! it.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::*;
use std::time::Instant;

const PAIRS: usize = 1000;
const TIMES: usize = 100;
/// Milliseconds that sleeping joints may cost while something else is awake.
const SLEEPING: f64 = 0.2;
/// And what working one of them may cost.
const WORKING: f64 = 0.2;

/// Pairs of boxes that lie asleep on a field, while a stone falls far above them.
fn pairs(joined: bool) -> Sim {
    let mut sim = sim(if joined { "joined-pairs" } else { "loose-pairs" }, |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
    });
    let block = |name: String, position: DVec3| {
        let mut object = thing(&sim, &name, position);
        (object.body.shape, object.body.mass) = (Shape::Box { half: Vec3::splat(0.4) }, 20.0);
        add(&sim, object)
    };
    let mut orders = vec![];
    for i in 0..PAIRS {
        let place = DVec3::new((i % 40) as f64 * 2.8 - 56.0, 0.4, (i / 40) as f64 * 2.8 - 35.0);
        orders.push(block(format!("a {i}"), place));
        orders.push(block(format!("b {i}"), place + DVec3::X * 0.9));
        let hinge = Joint {
            name: format!("hinge {i}"),
            a: format!("a {i}").into(),
            b: format!("b {i}").into(),
            at: DVec3::X * 0.45,
            kind: Tie::Hinge { axis: DVec3::Y, limits: None },
            grip: 0.0,
            drive: Turns::Off,
            effort: 1.0,
            strength: Some(Strength { pull: 1e6, bend: Some(1e6) }),
            touch: None,
            made: None,
        };
        orders.extend(joined.then_some(Event::Join { at: 0.0, joint: hinge }));
    }
    let stone = block("stone".into(), DVec3::Y * 9000.0);
    assert!(order(&mut sim, orders).iter().all(|answer| matches!(answer, Answer::Added(_))));
    steps(&mut sim, 300);
    let Event::Add { object, joints, .. } = stone else { unreachable!() };
    let at = sim.time();
    order(&mut sim, vec![Event::Add { at, object, joints }]);
    assert_eq!(sim.frame().joints.len(), if joined { PAIRS } else { 0 });
    sim
}

fn step(sim: &mut Sim) -> f64 {
    let start = Instant::now();
    sim.step().unwrap();
    start.elapsed().as_secs_f64() * 1000.0
}

/// Whatever else the computer does can only make a step longer, so the shortest of many counts.
fn costs(joined: &mut Sim, loose: &mut Sim) -> (f64, f64) {
    let [mut with, mut without, mut working] = [f64::MAX; 3];
    for i in 0..TIMES {
        without = without.min(step(loose));
        with = with.min(step(joined));
        // Whoever draws it still has the last frame.
        let _seen = joined.frame().clone();
        let drive = Some(Turns::Place(if i % 2 == 0 { 0.0 } else { 1.0 }));
        let work = Event::Work { at: joined.time(), joint: "hinge 500".into(), drive, effort: None, grip: None };
        joined.order(work).unwrap();
        working = working.min(step(joined));
    }
    (with - without, working - with)
}

#[test]
fn sleeping_joints_and_one_that_is_worked_cost_little() {
    let (mut joined, mut loose) = (pairs(true), pairs(false));
    let fits = (0..5).any(|_| {
        let (sleeping, working) = costs(&mut joined, &mut loose);
        println!("{PAIRS} sleeping joints: {sleeping:.3} ms, working one of them: {working:.3} ms");
        sleeping < SLEEPING && working < WORKING
    });
    assert!(fits, "over what joints may cost, five times");
}
