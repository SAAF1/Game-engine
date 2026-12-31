//! The stopwatch only looks on, and the fingerprint notices whatever is different.

mod common;

use common::{launch, order, scenario};
use eng_core::*;
use eng_ocean::pieces::Put;
use eng_sim::*;
use std::time::{Duration, Instant};

/// The public test hull in a storm, with this much water in its hold, millilitres.
fn wet(x: f32, speed: f32, amount: u32) -> Sim {
    let mut sim = Sim::load(&scenario("loose_water.scenario.ron")).unwrap();
    let (place, half) = (Vec3::new(x, -0.1, 7.5), Vec3::new(1.0, 0.125, 2.0));
    let put = Put { place, half, speed: Vec3::X * speed, amount, air: 0.0, over: 0.0 };
    assert_eq!(sim.pour("ship", &put), amount);
    sim
}

#[test]
fn the_stopwatch_changes_nothing() {
    let [mut plain, mut again, mut timed] = [(); 3].map(|()| wet(0.0, 0.0, 1_000_000));
    timed.time_parts();
    assert!(timed.parts().is_none(), "there was no step yet");
    let mut loose = Duration::ZERO;
    for step in 0..240 {
        for sim in [&mut plain, &mut again] {
            sim.step().unwrap();
            assert!(sim.parts().is_none(), "nobody asked for it");
        }
        let start = Instant::now();
        timed.step().unwrap();
        let whole = start.elapsed();
        let parts = timed.parts().expect("it stays on");
        for (part, took) in Part::ALL.iter().zip(parts.took) {
            assert_eq!(parts.took(*part), took, "{part:?}");
        }
        // Holds however busy the computer is: no moment may count twice.
        let sum: Duration = parts.took.iter().sum();
        assert!(sum <= whole, "parts of {sum:?} in a step of {whole:?}");
        loose += parts.took(Part::Loose);
        if step % 40 == 0 {
            assert_eq!(plain.fingerprint().unwrap(), timed.fingerprint().unwrap(), "after step {step}");
        }
    }
    assert!(loose > Duration::ZERO);
    // Nobody took a fingerprint of this one on the way.
    let end = again.fingerprint().unwrap();
    assert_eq!([plain, timed].map(|sim| sim.fingerprint().unwrap()), [end; 2]);
}

#[test]
fn questions_to_the_sea_are_counted_step_by_step() {
    let mut raft = Sim::load(&scenario("raft.scenario.ron")).unwrap();
    let mut land = common::field();
    raft.time_parts();
    land.time_parts();
    // A ball flies from the second second on.
    for step in 0..180 {
        raft.step().unwrap();
        land.step().unwrap();
        // Four columns ask two or three times each, and a few things look whether they fall in.
        let asked = raft.parts().unwrap().asked;
        assert!((8..=40).contains(&asked), "{asked} questions in step {step}");
        assert_eq!(land.parts().unwrap().asked, 0, "there is no sea");
    }
}

#[test]
fn the_fingerprint_sees_places_turns_and_speeds() {
    let print = |name: &str, change: &dyn Fn(&mut Scenario)| common::sim(name, change).fingerprint().unwrap();
    let usual = print("parts_usual", &|_| {});
    assert_eq!(usual, print("parts_again", &|_| {}));
    // Before any step, so that one difference can't show through another.
    type Change<'a> = (&'a str, &'a dyn Fn(&mut Scenario));
    let changes: [Change; 5] = [
        ("parts_place", &|scene| scene.objects[1].body.pose.position.x += 1e-6),
        ("parts_turn", &|scene| scene.objects[1].body.pose.rotation = DQuat::from_rotation_y(1e-3)),
        ("parts_speed", &|scene| scene.objects[2].body.motion.linear.x = 1e-3),
        ("parts_spin", &|scene| scene.objects[2].body.motion.angular.y = 1e-3),
        ("parts_person", &|scene| scene.characters[0].value.position.x += 1e-6),
    ];
    for (name, change) in changes {
        assert_ne!(usual, print(name, change), "{name}");
    }
    // What was thrown during play counts too. The field can't move, so only the ball differs.
    let thrown = |name: &str, speed: f64| {
        let mut sim = common::sim(name, |_| {});
        let ball = launch(&sim, "field", DVec3::Y * 20.0, speed);
        order(&mut sim, vec![ball]);
        assert_eq!(sim.flights().len(), 1);
        sim.fingerprint().unwrap()
    };
    assert_ne!(thrown("parts_ball", 10.0), thrown("parts_faster_ball", 10.01));
}

#[test]
fn the_fingerprint_sees_every_piece_of_water() {
    let print = |x: f32, speed: f32, amount: u32| wet(x, speed, amount).fingerprint().unwrap();
    let usual = print(0.0, 0.0, 100_000);
    assert_eq!(usual, print(0.0, 0.0, 100_000));
    // None, less, a little beside it, and as much in the same place but moving.
    for (x, speed, amount) in [(0.0, 0.0, 0), (0.0, 0.0, 99_999), (0.01, 0.0, 100_000), (0.0, 0.01, 100_000)] {
        assert_ne!(usual, print(x, speed, amount), "{amount} ml at {x} m with {speed} m/s");
    }
}
