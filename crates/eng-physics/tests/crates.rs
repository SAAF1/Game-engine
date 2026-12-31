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
    for tick in 0..ticks(10.0) {
        world.step().unwrap();
        let deepest = world.contacts().iter().map(|c| c.depth).fold(0.0, f64::max);
        assert!(tick < 60 || deepest <= 0.0015, "resting {deepest} m deep");
    }
    for (i, id) in crates.into_iter().enumerate() {
        let state = world.body(id).unwrap();
        assert!(state.asleep, "crate {i} is awake");
        let sunk = 0.4 + 0.8 * (i % 5) as f64 - state.pose.position.y;
        // At most 1.5 mm for each crate below and the deck.
        assert!(sunk.abs() < 0.0015 * (i % 5 + 1) as f64, "crate {i} moved {sunk} m");
    }
}

/// A crate that starts 10 mm deep in the floor is pushed out again, except for the slop.
#[test]
fn bodies_may_overlap_by_a_millimetre() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(0.0, 0.39, 0.0), 20.0);
    let id = world.add_body(&desc).unwrap();
    for _ in 0..ticks(3.0) {
        world.step().unwrap();
    }
    let depth = 0.4 - world.body(id).unwrap().pose.position.y;
    assert!((0.0005..=0.0015).contains(&depth), "resting {depth} m deep");
}

/// Lift and drag of calm water on the test hull, with the numbers the ocean lane uses. Written out
/// here because this crate doesn't know about waves.
fn float(world: &mut World, hull: BodyId) {
    const DRAG: DVec3 = DVec3::new(0.15, 0.8, 0.15);
    let state = world.body(hull).unwrap();
    let share = 3.5e6 / 60.0;
    for (ix, iz) in (0..4).flat_map(|ix| (0..15).map(move |iz| (ix, iz))) {
        let (dx, dz) = (14.0 / 4.0, 56.0 / 15.0);
        let bottom = DVec3::new((ix as f64 + 0.5) * dx - 7.0, -9.0, (iz as f64 + 0.5) * dz - 28.0);
        let up = state.pose.rotation * DVec3::Y;
        let bottom = state.pose.point_to_world(bottom);
        let wet = (-bottom.y / up.y).clamp(0.0, 9.0);
        let point = bottom + up * wet / 2.0;
        let lift = 1025.0 * GRAVITY * dx * dz * wet;
        let drag = -state.motion.at(point, state.center_of_mass) * DRAG * share;
        world.add_force(hull, ForceAt { force: DVec3::Y * lift + drag, point }).unwrap();
    }
}

/// The fastest any crate moves over the deck of a hull floating in calm water, m/s, from 5 s on.
fn restless(first: f64, second: f64, z: f64, seconds: f64) -> f64 {
    let mut world = World::new();
    let hull = world.add_body(&test_hull(BodyKind::Dynamic)).unwrap();
    let up = 9.0 - 4.36;
    world.set_pose(hull, at(0.0, up, 0.0)).unwrap();
    let crates = add_crates(&mut world);
    for (i, id) in crates.iter().enumerate() {
        let x = if i < 5 { first } else { second };
        world.set_pose(*id, at(x, up + 0.4 + 0.8 * (i % 5) as f64, z)).unwrap();
    }
    let mut fastest: f64 = 0.0;
    for tick in 0..ticks(seconds) {
        float(&mut world, hull);
        world.step().unwrap();
        let deck = world.body(hull).unwrap();
        for id in &crates {
            let body = world.body(*id).unwrap();
            let speed = (body.motion.linear - deck.motion.at(body.center_of_mass, deck.center_of_mass)).length();
            if tick >= ticks(5.0) {
                fastest = fastest.max(speed);
            }
        }
    }
    fastest
}

#[test]
fn crates_stay_put_on_a_hull_in_calm_water() {
    let places = [(-2.0, 2.0, 0.0), (3.0, 5.0, 0.0), (-5.0, -4.0, 20.0), (0.0, 1.0, -24.0), (5.0, 6.0, 25.0)];
    side_by_side(places, |(first, second, z)| {
        let fastest = restless(first, second, z, 20.0) * 1e3;
        println!("calm water, crates at {first}, {second}, {z}: up to {fastest:.2} mm/s");
        assert!(fastest <= 5.0);
    });
}

/// Overlaps in metres, one for each contact and step.
#[derive(Default)]
struct Depths(Vec<f64>);

impl Depths {
    /// 99th percentile and maximum, millimetres.
    fn summary(&mut self) -> (f64, f64) {
        self.0.sort_by(f64::total_cmp);
        let at = |i: usize| self.0.get(i).map_or(0.0, |d| d * 1e3);
        (at(self.0.len() * 99 / 100), at(self.0.len().saturating_sub(1)))
    }
}

/// Returns the 99th percentiles while moving and once settled, millimetres.
/// `start` is where in the roll the deck begins, seconds. Its stacks topple differently each time.
fn rolling_deck(start: f64, seconds: f64) -> [f64; 2] {
    let mut world = World::new();
    let deck = world.add_body(&test_hull(BodyKind::Kinematic)).unwrap();
    let crates = add_crates(&mut world);
    let tilt = rolling(start);
    world.set_pose(deck, tilt).unwrap();
    for id in &crates {
        let position = tilt.point_to_world(world.body(*id).unwrap().pose.position);
        world.set_pose(*id, Pose { position, rotation: tilt.rotation }).unwrap();
    }
    let (mut early, mut settled, mut moving, mut hits, mut sliding) =
        (Depths::default(), Depths::default(), Depths::default(), Depths::default(), Depths::default());
    let mut deep_since: BTreeMap<(BodyId, BodyId), u32> = BTreeMap::new();
    let mut last_hit: BTreeMap<BodyId, u32> = BTreeMap::new();
    let mut longest = 0;
    let mut spent = std::time::Duration::ZERO;
    for tick in 1..=ticks(seconds) {
        let t = f64::from(tick) * DT;
        world.move_kinematic(deck, rolling(start + t)).unwrap();
        let clock = std::time::Instant::now();
        world.step().unwrap();
        spent += clock.elapsed();
        let deck = world.body(deck).unwrap();
        // Speed over the deck.
        let moves = |id: BodyId| {
            let body = world.body(id).unwrap();
            crates.contains(&id)
                && (body.motion.linear - deck.motion.at(body.center_of_mass, deck.center_of_mass)).length() > 0.1
        };
        for c in world.contacts().iter().filter(|c| c.started && c.impulse > 1.0) {
            last_hit.extend([(c.a, tick), (c.b, tick)]);
        }
        // Jolt also lists pairs with a small gap between them, which would flatter the result.
        for c in world.contacts().iter().filter(|c| c.depth > -1e-4) {
            let depth = c.depth.max(0.0);
            if t < 5.0 { &mut early } else { &mut settled }.0.push(depth);
            if moves(c.a) || moves(c.b) {
                moving.0.push(depth);
                // Within 0.1 s of a blow, or well after it.
                let just_hit = [c.a, c.b].iter().any(|id| last_hit.get(id).is_some_and(|hit| tick - hit < 6));
                if just_hit { &mut hits } else { &mut sliding }.0.push(depth);
            }
        }
        let deep = world.contacts().iter().filter(|c| c.depth > 0.02).map(|c| (c.a, c.b));
        deep_since = deep.map(|pair| (pair, deep_since.get(&pair).map_or(1, |n| n + 1))).collect();
        longest = longest.max(deep_since.values().copied().max().unwrap_or(0));
        for id in &crates {
            let p = deck.pose.point_to_local(world.body(*id).unwrap().pose.position);
            assert!(p.y > 0.3 && p.x.abs() < 7.0 && p.z.abs() < 28.0, "{id:?} left the deck at {t:.2} s: {p}");
        }
    }
    let all = [&mut moving, &mut hits, &mut sliding, &mut early, &mut settled].map(|d| (d.summary(), d.0.len()));
    let line = |((p99, max), n): ((f64, f64), usize)| format!("{p99:.2} / {max:.1} ({n})");
    println!(
        "from {start} s, {seconds} s, p99 / max mm (contacts): moving {}, of which just hit {}, sliding {}; first 5 s {}; \
         settled {}; longest over 20 mm {:.3} s; {:.0} us per step",
        line(all[0]),
        line(all[1]),
        line(all[2]),
        line(all[3]),
        line(all[4]),
        f64::from(longest) * DT,
        spent.as_secs_f64() * 1e6 / f64::from(ticks(seconds))
    );
    assert!(f64::from(longest) * DT <= 0.25);
    [all[0].0.0, all[4].0.0]
}

/// Gate 6: p99 while a crate moves faster than 0.1 m/s over the deck, and once settled.
fn check([moving, settled]: [f64; 2]) {
    assert!(moving <= 10.0, "{moving} mm while moving");
    assert!(settled <= 5.0, "{settled} mm once settled");
}

#[test]
fn crates_on_a_rolling_deck() {
    side_by_side([0.0, 1.0, 2.3, 3.7, 5.0, 6.1, 7.9, 9.0], |start| check(rolling_deck(start, 30.0)));
}

#[test]
#[ignore = "long: run with --ignored"]
fn crates_on_a_rolling_deck_for_ten_minutes() {
    check(rolling_deck(0.0, 600.0));
}

/// Slower than Jolt turns anything.
#[test]
fn nothing_creeps_on_a_deck_that_is_turned_slowly() {
    for speed in [1e-6, 1e-5, 2e-4] {
        let mut world = World::new();
        let turned = |tick: u32| Pose {
            position: DVec3::ZERO,
            rotation: DQuat::from_rotation_y(0.8 + speed * f64::from(tick) * DT),
        };
        let deck = world.add_body(&BodyDesc { pose: turned(0), ..test_hull(BodyKind::Kinematic) }).unwrap();
        let place = DVec3::new(4.0, 0.4, 24.0);
        let place = Pose { position: turned(0).point_to_world(place), rotation: turned(0).rotation };
        let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), place, 20.0);
        let id = world.add_body(&desc).unwrap();
        let mut on_deck = |from: f64, to: f64| {
            for tick in ticks(from) + 1..=ticks(to) {
                world.move_kinematic(deck, turned(tick)).unwrap();
                world.step().unwrap();
            }
            let deck = world.body(deck).unwrap().pose;
            deck.point_to_local(world.body(id).unwrap().pose.position)
        };
        let crept = (on_deck(0.0, 5.0) - on_deck(5.0, 65.0)).length();
        assert!(crept < 0.001, "{} mm in a minute at {speed} rad/s", crept * 1e3);
    }
}

/// A ship aground, and what lies on her, cost nothing once they are still.
#[test]
fn ships_aground_fall_asleep() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let mut ids = Vec::new();
    for i in 0..20 {
        let i = f64::from(i);
        let tilt = DQuat::from_rotation_x(0.02 * i) * DQuat::from_rotation_z(0.03 * i);
        let place = DVec3::new((i % 5.0) * 5.0 - 10.0, 1.0 + 0.1 * i, (i / 5.0).floor() * 5.0 - 8.0);
        let pose = Pose { position: place, rotation: tilt };
        ids.push(world.add_body(&body(BodyKind::Dynamic, Layer::Hull, cuboid(1.5, 0.5, 2.0), pose, 5000.0)).unwrap());
        let above = at(place.x, place.y + 1.5, place.z);
        ids.push(world.add_body(&body(BodyKind::Dynamic, Layer::Prop, cuboid(0.3, 0.3, 0.3), above, 20.0)).unwrap());
    }
    for _ in 0..ticks(20.0) {
        world.step().unwrap();
    }
    let awake = ids.iter().filter(|id| !world.body(**id).unwrap().asleep).count();
    assert_eq!(awake, 0, "of {} are still awake", ids.len());
}

/// Of boxes with their sides in line, Jolt at times says how far they reach sideways.
#[test]
fn a_crate_that_just_lies_there_is_never_metres_deep() {
    let mut world = World::new();
    world.add_body(&body(BodyKind::Static, Layer::World, cuboid(60.0, 1.0, 60.0), at(0.0, -1.0, 0.0), 0.0)).unwrap();
    let places = (0..40).flat_map(|x| (0..60).map(move |z| (f64::from(x) * 1.25 - 5.0, f64::from(z) * 1.25 - 24.0)));
    let crates: Vec<_> =
        places.map(|(x, z)| body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(x, 0.4, z), 20.0)).collect();
    world.add_bodies(&crates);
    for _ in 0..20 {
        world.step().unwrap();
        let deepest = world.contacts().iter().map(|c| c.depth).fold(0.0, f64::max);
        assert!(world.contacts().len() >= crates.len() && deepest < 0.01, "{deepest} m");
    }
}
