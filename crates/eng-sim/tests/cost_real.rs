//! What it costs with real physics that things come and go, are put away, come back and get another body.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::*;
use std::time::Instant;

/// So many lie about, and everything happens to so many of them in one step.
const THINGS: usize = 1000;
const EACH: usize = 100;
/// Steps after which whatever came sleeps.
const SETTLE: usize = 120;
/// How often as much as physics alone takes for as many that come, so it holds on a slow computer too. When this was
/// measured, that was 1.6 ms, and the slowest of them, another body for each, took 1.1 times as much.
const LIMIT: f64 = 2.5;

/// Whatever else the computer does can only make it slower.
fn time<T>(least: &mut f64, what: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = what();
    *least = least.min(start.elapsed().as_secs_f64() * 1000.0);
    result
}

fn place(i: usize) -> DVec3 {
    DVec3::new((i % 50) as f64 * 2.0 - 49.0, 0.4, (i / 50) as f64 * 2.0 - 40.0)
}

fn ask(sim: &mut Sim, least: &mut f64, events: impl Iterator<Item = Event>) {
    events.for_each(|event| sim.order(event).unwrap());
    time(least, || sim.step().unwrap());
    let done = |answer: &Answer| matches!(answer, Answer::Done | Answer::Added(_) | Answer::Changed(_));
    assert!(sim.answers().iter().all(done), "{:?}", sim.answers());
}

#[test]
fn whatever_comes_goes_or_changes_costs_little_more_than_in_physics_alone() {
    // Whatever else the computer does can only make it slower, so once is enough.
    assert!((0..3).any(|_| fits()), "over what it may cost, three times");
}

fn fits() -> bool {
    let mut sim = sim("cost-real", |scene| scene.duration = 1000.0);
    let crates: Vec<_> = (0..THINGS + EACH).map(|i| thing(&sim, &format!("crate {i}"), place(i))).collect();
    for some in crates[..THINGS].chunks(EACH) {
        let at = sim.time();
        ask(&mut sim, &mut 0.0, some.iter().map(|one| Event::Add { at, object: one.clone().into(), joints: vec![] }));
    }
    let [mut quiet, mut comes, mut goes, mut away, mut back, mut change] = [f64::INFINITY; 6];
    let mut alone = World::new();
    alone.add_body(&sim.scenario().objects[0].body).unwrap();
    let bodies: Vec<_> = crates.iter().map(|one| one.body.clone()).collect();
    alone.add_bodies(&bodies[..THINGS]);
    let [mut plain, mut enters] = [f64::INFINITY; 2];
    for _ in 0..6 {
        steps(&mut sim, SETTLE);
        time(&mut quiet, || sim.step().unwrap());
        let at = sim.time();
        ask(
            &mut sim,
            &mut comes,
            crates[THINGS..].iter().map(|one| Event::Add { at, object: one.clone().into(), joints: vec![] }),
        );
        let named = |i: usize| Whom::from(&*crates[i].name);
        steps(&mut sim, SETTLE);
        let at = sim.time();
        ask(&mut sim, &mut goes, (THINGS..THINGS + EACH).map(|i| Event::Vanish { at, object: named(i), drop: false }));
        let at = sim.time();
        ask(&mut sim, &mut away, (0..EACH).map(|i| Event::Away { at, object: named(i), holder: None, place: None }));
        let at = sim.time();
        ask(&mut sim, &mut back, (0..EACH).map(|i| Event::Back { at, object: named(i), place: None, motion: None }));
        steps(&mut sim, SETTLE);
        let at = sim.time();
        let to = NewBody {
            shape: crates[0].body.shape.clone(),
            mass: 20.0,
            center_of_mass: None,
            float: None,
            lost_ladders: vec![],
            lost_joints: vec![],
            pieces: vec![],
        };
        ask(&mut sim, &mut change, (0..EACH).map(|i| Event::Change { at, object: named(i), to: to.clone().into() }));

        (0..SETTLE).for_each(|_| alone.step().unwrap());
        time(&mut plain, || alone.step().unwrap());
        let ids: Vec<_> = time(&mut enters, || {
            let ids = alone.add_bodies(&bodies[THINGS..]).into_iter().map(Result::unwrap).collect();
            alone.step().unwrap();
            ids
        });
        alone.remove_bodies(&ids).unwrap();
    }
    let unit = enters - plain;
    let times = [comes, goes, away, back, change].map(|ms| (ms - quiet) / unit);
    println!(
        "{EACH} that come take physics alone {unit:.3} ms more than a quiet step. That many times it takes the simulation \
         when {EACH} come, go, are put away, come back and change: {times:.2?}"
    );
    times.iter().all(|times| *times < LIMIT)
}
