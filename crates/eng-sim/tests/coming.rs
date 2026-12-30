//! Things that come and go while a scene runs. These are the tests of part 2 of `docs/specs/COME-AND-GO.md`, written before
//! it: they fail until `Add` is an event. Whoever builds that takes the `ignore` away.

use eng_core::*;
use eng_physics::*;
use eng_sim::*;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// A field with people who stand about. `events` are written as in a scenario, and get a crate to add.
fn land(name: &str, people: usize, seconds: f64, events: impl Fn(&Object) -> String) -> PathBuf {
    let scenarios = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
    let mut scene = Scenario::load(&scenarios.join("land.scenario.ron")).unwrap();
    let (mut ground, person) = (scene.objects[0].clone(), scene.characters[0].clone());
    ground.body.shape = Shape::Box { half: Vec3::new(200.0, 0.5, 200.0) };
    ground.body.pose = Pose { position: DVec3::Y * -0.5, rotation: DQuat::IDENTITY };
    let mut thing = Object { name: "crate".into(), ..ground.clone() };
    (thing.body.kind, thing.body.layer) = (BodyKind::Dynamic, Layer::Prop);
    (thing.body.shape, thing.body.mass) = (Shape::Box { half: Vec3::splat(0.3) }, 30.0);
    thing.body.pose.position = DVec3::new(50.0, 1.0, 0.0);
    scene.objects = vec![ground];
    scene.characters = (0..people)
        .map(|i| {
            let position = DVec3::new(-10.0 - (i % 80) as f64, 0.0, (i / 80) as f64);
            let value = CharacterDesc { position, ..person.value };
            Person { name: format!("person {i}"), value, ..person.clone() }
        })
        .collect();
    (scene.duration, scene.events) = (seconds, Vec::new());
    let text = ron::to_string(&scene).unwrap();
    let whole = text.replace("events:[]", &format!("events:[{}]", events(&thing)));
    assert_ne!(text, whole);
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.scenario.ron"));
    std::fs::write(&path, whole).unwrap();
    path
}

/// Crate number `i`, on one of ten places.
fn add(thing: &Object, i: usize, step: usize) -> String {
    let mut thing = Object { name: format!("crate {i}"), ..thing.clone() };
    thing.body.pose.position.x += (i % 10) as f64;
    format!("Add(at:{:?},object:{}),", step as f64 * DT, ron::to_string(&thing).unwrap())
}

fn vanish(i: usize, step: usize) -> String {
    format!("Vanish(at:{:?},object:\"crate {i}\"),", step as f64 * DT)
}

/// Milliseconds, the middle one of these steps.
fn step_time(sim: &mut Sim, steps: usize) -> f64 {
    let mut times: Vec<f64> = (0..steps)
        .map(|_| {
            let start = Instant::now();
            sim.step().unwrap();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[steps / 2]
}

#[test]
#[ignore = "fails until part 2 of COME-AND-GO is built"]
fn a_thousand_crates_come_and_go_in_a_minute_and_leave_nothing() {
    // The first comes after 5 s. Each stays for 2 s.
    let path = land("thousand", 20, 75.0, |thing| {
        let all = (0..1000).map(|i| (300 + i * 3600 / 1000, i));
        all.map(|(step, i)| add(thing, i, step) + &vanish(i, step + 120)).collect()
    });
    let once = || {
        let mut sim = Sim::load(&path).unwrap();
        let things = sim.register().entries().len();
        let before = step_time(&mut sim, 290);
        step_time(&mut sim, 1500);
        let there = sim.frame().objects.len();
        assert!((30..50).contains(&there), "{there} objects");
        step_time(&mut sim, 2400);
        let after = step_time(&mut sim, 290);
        assert_eq!(sim.register().entries().len(), things, "what was born and has gone leaves nothing");
        assert_eq!(sim.frame().objects.len(), 1);
        assert!(after < 1.5 * before + 0.05, "{before:.3} ms a step before, {after:.3} ms after");
        sim.physics().save().unwrap()
    };
    assert!(once() == once(), "the same orders give the same end");
}

/// Today a new crate makes everyone who rests look round, however far away.
#[test]
#[ignore = "fails until part 2 of COME-AND-GO is built"]
fn a_crate_far_away_doesnt_disturb_a_resting_crowd() {
    let path = land("crowd-rests", 3200, 20.0, |thing| (0..120).map(|i| add(thing, i, 900 + i)).collect());
    let mut sim = Sim::load(&path).unwrap();
    step_time(&mut sim, 700);
    let quiet = step_time(&mut sim, 120);
    step_time(&mut sim, 80);
    let coming = step_time(&mut sim, 120);
    // It was 0.75 and 3.7 ms when this was written, and 1.5 with a repair that was only tried.
    assert!(coming < 2.5 * quiet, "{quiet:.2} ms a step when nothing comes, {coming:.2} ms with a crate in each");
}
