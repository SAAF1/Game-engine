//! Every hit is reported, and no contact claims to be deeper than it is. Sound and damage listen to these.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;

/// A slower hit may go unreported, m/s.
const HARD: f64 = 1.0;

/// Plays 5 s. Returns how many hits there were, those that no new contact came with, and the deepest contact.
/// `tip` is how far the end of the thing is from its middle, along its own y.
fn watch(mut world: World, id: BodyId, tip: f64) -> (usize, Vec<usize>, f64) {
    let mut steps = Vec::new();
    let mut deepest = 0.0f64;
    for _ in 0..300 {
        let before = world.body(id).unwrap().motion;
        world.step().unwrap();
        let now = world.body(id).unwrap();
        let sideways = (now.motion.angular - before.angular).reject_from(now.pose.rotation * DVec3::Y);
        let kick = (now.motion.linear - before.linear + DVec3::Y * GRAVITY * DT).length();
        steps.push((kick.max(sideways.length() * tip), world.contacts().iter().any(|c| c.started)));
        deepest = world.contacts().iter().fold(deepest, |most, c| most.max(c.depth));
    }
    let hits: Vec<_> = (1..steps.len() - 1).filter(|i| steps[*i].0 > HARD).collect();
    // The report may come a step before or after most of the kick.
    let silent = hits.iter().copied().filter(|i| !steps[i - 1..=i + 1].iter().any(|step| step.1)).collect();
    (hits.len(), silent, deepest)
}

fn ground(planks: bool) -> BodyDesc {
    let plank = |i: i32| {
        let x = f64::from(i) * 0.5;
        (DVec3::new(x, -1.0, -20.0), DVec3::new(x + 0.5, 0.0, 20.0))
    };
    if !planks {
        return body(BodyKind::Static, Layer::World, cuboid(100.0, 1.0, 100.0), at(0.0, -1.0, 0.0), 0.0);
    }
    boxes(BodyKind::Static, Layer::World, &(-40..40).map(plank).collect::<Vec<_>>())
}

#[test]
fn things_that_fall_over_are_heard() {
    // A pole, a mast of 10 m, a plank, a cupboard and a crate: half their size.
    for half in [[0.05, 2.0, 0.05], [0.15, 5.0, 0.15], [0.1, 1.5, 0.02], [0.4, 1.0, 0.3], [0.4, 0.4, 0.4]] {
        let mut hits = 0;
        for planks in [false, true] {
            for case in 0..60 {
                let [x, y, z] = half.map(|h: f32| f64::from(h));
                let mut world = World::new();
                world.add_body(&ground(planks)).unwrap();
                let shape = cuboid(half[0], half[1], half[2]);
                let mut thing = body(BodyKind::Dynamic, Layer::Prop, shape, at(0.1, y, 0.0), 40.0);
                thing.friction = if case % 2 == 0 { 0.6 } else { 0.2 };
                let id = world.add_body(&thing).unwrap();
                (0..12).for_each(|_| world.step().unwrap());
                let push = (3.0 * GRAVITY * y * 0.15).sqrt() * 0.5
                    + 2.5 * x
                    + 0.1 * f64::from(case % 20)
                    + 0.033 * f64::from(case / 20);
                let motion = Motion { linear: DVec3::X * push, angular: DVec3::NEG_Z * push / y };
                world.set_motion(id, motion).unwrap();
                let (all, silent, deepest) = watch(world, id, y - z);
                let what = format!("{half:?}, planks {planks}, case {case}");
                assert!(silent.is_empty(), "{what}: nothing reported at steps {silent:?}");
                // A crate that lay flat on the floor claimed a metre once. Where two planks meet, 10 cm for a step still
                // happen, along a direction that points into the next plank.
                assert!(planks || deepest < 0.1, "{what}: {deepest} m deep");
                hits += all;
            }
        }
        assert!(hits >= 30, "{half:?}: only {hits} hits");
    }
}

#[test]
fn things_that_fall_down_stairs_are_heard() {
    let step = |i: i32| {
        let (x, y) = (f64::from(i) * 0.28, -0.18 * f64::from(i + 1));
        (DVec3::new(x, y - 1.0, -2.0), DVec3::new(x + 0.28, y, 2.0))
    };
    let mut stairs: Vec<_> = (0..12).map(step).collect();
    stairs.push((DVec3::new(-6.0, -1.0, -2.0), DVec3::new(0.0, 0.0, 2.0)));
    stairs.push((DVec3::new(3.36, -3.5, -4.0), DVec3::new(40.0, -2.34, 4.0)));
    let lying = DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2);
    let things = [
        ("barrel", Shape::Capsule { half_height: 0.3, radius: 0.25 }, 0.25, lying),
        ("ball", Shape::Sphere { radius: 0.12 }, 0.12, DQuat::IDENTITY),
        ("crate", cuboid(0.3, 0.3, 0.3), 0.3, DQuat::IDENTITY),
    ];
    for (name, shape, radius, rotation) in things {
        let mut hits = 0;
        for case in 0..24 {
            let speed = 0.6 + 0.1 * f64::from(case);
            let mut world = World::new();
            world.add_body(&boxes(BodyKind::Static, Layer::World, &stairs)).unwrap();
            let position = DVec3::new(-0.3 - 0.01 * f64::from(case), radius + 0.001, 0.0);
            let pose = Pose { position, rotation };
            let mut thing = body(BodyKind::Dynamic, Layer::Prop, shape.clone(), pose, 40.0);
            thing.motion.linear.x = speed;
            if name != "crate" {
                thing.motion.angular = DVec3::NEG_Z * speed / radius;
            }
            let id = world.add_body(&thing).unwrap();
            let (all, silent, _) = watch(world, id, 0.0);
            assert!(silent.is_empty(), "{name} at {speed} m/s: nothing reported at steps {silent:?}");
            hits += all;
        }
        assert!(hits >= 30, "{name}: only {hits} hits");
    }
}

/// Things with many corners that sink in are seen as deep as they are, or nobody would notice them sinking.
#[test]
fn a_real_overlap_is_not_hidden() {
    for corners in [8, 15, 16, 24, 32] {
        for (radius, tilt) in [(3.0f64, 35.0f64), (1.0, 35.0), (3.0, 10.0), (3.0, 80.0)] {
            let around = (0..corners).map(|i| std::f64::consts::TAU * f64::from(i) / f64::from(corners));
            let points: Vec<_> = around
                .flat_map(|a| {
                    [-1.0, 1.0].map(|side| DVec3::new(a.cos() * radius, side * 2.0 * radius, a.sin() * radius))
                })
                .collect();
            let turn = 180.0 / f64::from(corners);
            let rotation = DQuat::from_rotation_x(tilt.to_radians()) * DQuat::from_rotation_y(f64::to_radians(turn));
            let lowest = |pose: &Pose| points.iter().map(|p| pose.point_to_world(*p).y).fold(f64::MAX, f64::min);
            let mut pose = Pose { position: DVec3::ZERO, rotation };
            pose.position.y = 0.05 - lowest(&pose);
            let shape = Shape::Hull { points: points.iter().map(|p| p.as_vec3()).collect() };
            let mut world = World::new();
            world.add_body(&ground(false)).unwrap();
            let id = world.add_body(&body(BodyKind::Dynamic, Layer::Prop, shape, pose, 50_000.0)).unwrap();
            for step in 0..120 {
                world.step().unwrap();
                let real = -lowest(&world.body(id).unwrap().pose);
                let seen = world.contacts().iter().map(|c| c.depth).fold(0.0, f64::max);
                let what = format!("{corners} corners, {radius} m, {tilt} degrees, step {step}");
                // Jolt itself says up to 2 cm too little for these.
                assert!(seen > real - 0.025, "{what}: {real} m deep, but {seen} is reported");
            }
        }
    }
}

/// The first of a row is hit, and the blow goes through all of them in one step.
#[test]
fn a_blow_goes_on_through_a_row() {
    let rows: [&[f64]; 5] = [&[20.0; 4], &[20.0, 200.0, 2.0, 20.0], &[50.0, 2.0, 2.0], &[20.0; 10], &[5.0, 50.0, 50.0]];
    for masses in rows {
        for gap in [0.0005, 0.005] {
            let mut world = World::new();
            world.add_body(&ground(false)).unwrap();
            let row = masses.iter().enumerate().map(|(i, mass)| {
                let place = at(i as f64 * (0.8 + gap), 0.4, 0.0);
                world.add_body(&body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), place, *mass)).unwrap()
            });
            let row: Vec<_> = row.collect();
            // They lie there for a while first.
            for step in 0..60 {
                world.step().unwrap();
                let started = world.contacts().iter().any(|c| c.started && c.impulse > 0.0);
                assert!(step < 5 || !started, "{masses:?}: a hit in step {step}, but nothing moves");
            }
            let mut first = world.body(row[0]).unwrap().pose;
            first.position.x -= 1.0;
            world.set_pose(row[0], first).unwrap();
            world.set_motion(row[0], Motion { linear: DVec3::X * 20.0, angular: DVec3::ZERO }).unwrap();
            let speeds =
                |world: &World| row.iter().map(|id| world.body(*id).unwrap().motion.linear.x).collect::<Vec<_>>();
            let mut hit = false;
            for _ in 0..12 {
                let before = speeds(&world);
                world.step().unwrap();
                let after = speeds(&world);
                if hit || after.last().unwrap() - before.last().unwrap() < 0.1 {
                    continue;
                }
                hit = true;
                // Each pair passes on what all behind it got together.
                for pair in 1..row.len() {
                    let real: f64 = (pair..row.len()).map(|i| masses[i] * (after[i] - before[i])).sum();
                    let of_pair = |c: &&Contact| c.started && (c.a, c.b) == (row[pair - 1], row[pair]);
                    let told: f64 = world.contacts().iter().filter(of_pair).map(|c| c.impulse).sum();
                    let what = format!("{masses:?}, {gap} m apart, pair {pair}");
                    assert!((told / real - 1.0).abs() < 0.15, "{what}: {told} N s reported, {real} passed on");
                }
            }
            assert!(hit, "{masses:?}, {gap} m apart: nothing got through");
        }
    }
}
