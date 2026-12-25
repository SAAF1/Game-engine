//! Gate 6 on a static and on a rolling deck. The floating hull is tested in `eng-sim`.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;
use std::collections::BTreeMap;

#[test]
fn crates_on_a_static_deck_fall_asleep() {
    let mut world = World::new();
    world.add_body(&test_hull(BodyKind::Static)).unwrap();
    let crates = add_crates(&mut world);
    for _ in 0..ticks(10.0) {
        world.step().unwrap();
    }
    for (i, id) in crates.into_iter().enumerate() {
        let state = world.body(id).unwrap();
        assert!(state.asleep, "crate {i} is awake");
        let sunk = 0.4 + 0.8 * (i % 5) as f64 - state.pose.position.y;
        assert!(sunk.abs() < 0.007, "crate {i} moved {sunk} m");
    }
}

/// 99th percentile and maximum, metres.
fn summary(mut depths: Vec<f64>) -> (f64, f64) {
    depths.sort_by(f64::total_cmp);
    (depths[depths.len() * 99 / 100], *depths.last().unwrap())
}

/// `start` is where in the roll the deck begins, seconds. Its stacks topple differently each time.
fn rolling_deck(start: f64, seconds: f64) {
    let mut world = World::new();
    let deck = world.add_body(&test_hull(BodyKind::Kinematic)).unwrap();
    let crates = add_crates(&mut world);
    let tilt = rolling(start);
    world.set_pose(deck, tilt).unwrap();
    for id in &crates {
        let position = tilt.point_to_world(world.body(*id).unwrap().pose.position);
        world.set_pose(*id, Pose { position, rotation: tilt.rotation }).unwrap();
    }
    let (mut early, mut settled) = (Vec::new(), Vec::new());
    let mut deep_since: BTreeMap<(BodyId, BodyId), u32> = BTreeMap::new();
    let mut longest = 0;
    for tick in 1..=ticks(seconds) {
        let t = f64::from(tick) * DT;
        world.move_kinematic(deck, rolling(start + t)).unwrap();
        world.step().unwrap();
        let depths = if t < 5.0 { &mut early } else { &mut settled };
        depths.extend(world.contacts().iter().map(|c| c.depth.max(0.0)));
        let deep = world.contacts().iter().filter(|c| c.depth > 0.02).map(|c| (c.a, c.b));
        deep_since = deep.map(|pair| (pair, deep_since.get(&pair).map_or(1, |n| n + 1))).collect();
        longest = longest.max(deep_since.values().copied().max().unwrap_or(0));
        for id in &crates {
            let p = world.body(deck).unwrap().pose.point_to_local(world.body(*id).unwrap().pose.position);
            assert!(p.y > 0.3 && p.x.abs() < 7.0 && p.z.abs() < 28.0, "{id:?} left the deck at {t:.2} s: {p}");
        }
    }
    let ((early_p99, early_max), (p99, max)) = (summary(early), summary(settled));
    println!(
        "rolling deck from {start} s, {seconds} s: first 5 s p99 {:.2} mm, max {:.2} mm; after that p99 {:.2} mm, max {:.2} mm; \
         longest over 20 mm: {:.3} s",
        early_p99 * 1e3,
        early_max * 1e3,
        p99 * 1e3,
        max * 1e3,
        f64::from(longest) * DT
    );
    assert!(early_p99 <= 0.010 && p99 <= 0.005);
    assert!(f64::from(longest) * DT <= 0.25);
}

#[test]
fn crates_on_a_rolling_deck() {
    for start in [0.0, 1.0, 2.3, 3.7, 5.0, 6.1, 7.9, 9.0] {
        rolling_deck(start, 30.0);
    }
}

#[test]
#[ignore = "long: run with --ignored"]
fn crates_on_a_rolling_deck_for_ten_minutes() {
    rolling_deck(0.0, 600.0);
}
