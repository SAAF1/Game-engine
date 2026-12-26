mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

fn close(a: DVec3, b: DVec3, tolerance: f64) {
    assert!((a - b).length() <= tolerance, "{a} is not within {tolerance} of {b}");
}

/// Cancels gravity, so only the forces under test act.
fn hold_up(world: &mut World, id: BodyId, mass: f64) {
    let point = world.body(id).unwrap().center_of_mass;
    world.add_force(id, ForceAt { force: DVec3::Y * mass * GRAVITY, point }).unwrap();
}

#[test]
fn a_3500_tonne_hull_answers_a_known_force() {
    let mut world = World::new();
    let hull = world.add_body(&test_hull(BodyKind::Dynamic)).unwrap();
    close(world.body(hull).unwrap().center_of_mass, DVec3::new(0.0, -5.0, 0.0), 1e-5);
    let push = DVec3::new(7.0e6, 0.0, 0.0);
    for _ in 0..60 {
        hold_up(&mut world, hull, 3.5e6);
        let point = world.body(hull).unwrap().center_of_mass;
        world.add_force(hull, ForceAt { force: push, point }).unwrap();
        world.step().unwrap();
    }
    // 7 MN on 3,500 t is 2 m/s2, for one second.
    let state = world.body(hull).unwrap();
    close(state.motion.linear, DVec3::new(2.0, 0.0, 0.0), 1e-3);
    close(state.motion.angular, DVec3::ZERO, 1e-5);
    // A force lasts one step only.
    hold_up(&mut world, hull, 3.5e6);
    world.step().unwrap();
    close(world.body(hull).unwrap().motion.linear, state.motion.linear, 1e-4);
}

/// The answers come from plain Newton, which knows nothing about the internal mass unit.
#[test]
fn scaling_does_not_show_in_the_results() {
    for mass in [0.2, 20.0, 900_000.0] {
        let mut world = World::new();
        let mut desc = body(BodyKind::Dynamic, Layer::Hull, cuboid(1.0, 1.0, 1.0), Pose::IDENTITY, mass);
        desc.motion.linear = DVec3::X;
        let id = world.add_body(&desc).unwrap();
        // One newton-second per kilogram, one metre off centre. A 2 m cube has I = 2/3 m.
        world.add_impulse(id, ForceAt { force: DVec3::Y * mass, point: DVec3::X }).unwrap();
        let motion = world.body(id).unwrap().motion;
        close(motion.linear, DVec3::new(1.0, 1.0, 0.0), 1e-5);
        close(motion.angular, DVec3::new(0.0, 0.0, 1.5), 1e-5);
        // Torque from a force, over one step.
        hold_up(&mut world, id, mass);
        let center = world.body(id).unwrap().center_of_mass;
        world.add_force(id, ForceAt { force: DVec3::Y * mass, point: center + DVec3::X }).unwrap();
        world.step().unwrap();
        close(world.body(id).unwrap().motion.angular, DVec3::new(0.0, 0.0, 1.5 + 1.5 * DT), 1e-4);
    }
}

#[test]
fn impacts_are_in_newton_seconds() {
    let mut world = World::new();
    let floor = world.add_body(&floor()).unwrap();
    let desc = body(BodyKind::Dynamic, Layer::Prop, Shape::Sphere { radius: 0.5 }, at(0.0, 2.0, 0.0), 30.0);
    let ball = world.add_body(&desc).unwrap();
    let mut blows = Vec::new();
    for _ in 0..120 {
        let falling = -world.body(ball).unwrap().motion.linear.y;
        world.step().unwrap();
        for contact in world.contacts() {
            assert_eq!((contact.a, contact.b), (floor, ball));
            close(contact.normal, DVec3::Y, 1e-3);
            if contact.started {
                blows.push((contact.impulse, 30.0 * (falling + GRAVITY * DT)));
            }
        }
    }
    let [(blow, expected)] = blows[..] else { panic!("expected one blow, got {blows:?}") };
    assert!((blow - expected).abs() < 0.01 * expected, "{blow} N s instead of {expected}");
}

#[test]
fn removing_bodies_mid_run_is_safe() {
    let mut world = World::new();
    let floor = world.add_body(&floor()).unwrap();
    let crates = add_crates(&mut world);
    for i in 0..300 {
        if i % 20 == 10 && i / 20 < 10 {
            let gone = crates[i / 20];
            world.remove_body(gone).unwrap();
            assert!(matches!(world.body(gone), Err(PhysicsError::NotFound)));
            assert!(matches!(world.remove_body(gone), Err(PhysicsError::NotFound)));
        }
        world.step().unwrap();
        assert!(world.contacts().iter().all(|c| world.body(c.a).is_ok() && world.body(c.b).is_ok()));
    }
    // The ground can go too, even with a sleeping crate on it.
    let last = add_crates(&mut world)[0];
    for _ in 0..ticks(5.0) {
        world.step().unwrap();
    }
    assert!(world.body(last).unwrap().asleep);
    world.remove_body(floor).unwrap();
    for _ in 0..60 {
        world.step().unwrap();
    }
    assert!(world.body(last).unwrap().pose.position.y < -1.0, "the crate should have woken and fallen");
}

#[test]
fn a_kinematic_body_arrives_and_stops() {
    let mut world = World::new();
    let deck = world.add_body(&test_hull(BodyKind::Kinematic)).unwrap();
    let target = rolling(0.1);
    world.move_kinematic(deck, target).unwrap();
    for _ in 0..3 {
        world.step().unwrap();
        let pose = world.body(deck).unwrap().pose;
        close(pose.position, target.position, 1e-4);
        assert!(pose.rotation.angle_between(target.rotation) < 1e-4);
    }
    assert_eq!(world.body(deck).unwrap().motion, Motion::default());
}

#[test]
fn rays_skip_sensors_and_ignored_bodies() {
    let mut world = World::new();
    let floor = world.add_body(&floor()).unwrap();
    let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.5, 0.5, 0.5), at(0.0, 2.0, 0.0), 10.0);
    let crate_ = world.add_body(&desc).unwrap();
    let sensor = body(BodyKind::Static, Layer::Sensor, cuboid(0.5, 0.5, 0.5), at(0.0, 5.0, 0.0), 0.0);
    world.add_body(&sensor).unwrap();
    let (from, to) = (DVec3::Y * 10.0, DVec3::Y * -10.0);
    let hit = world.cast_ray(from, to, &[]).unwrap();
    assert_eq!(hit.body, crate_);
    close(hit.point, DVec3::Y * 2.5, 1e-4);
    close(hit.normal, DVec3::Y, 1e-5);
    assert!((hit.distance - 7.5).abs() < 1e-4);
    assert_eq!(world.cast_ray(from, to, &[crate_]).unwrap().body, floor);
    assert!(world.cast_ray(from, to, &[crate_, floor]).is_none());
}

#[test]
fn layers_decide_what_touches() {
    let mut world = World::new();
    let zone = body(BodyKind::Static, Layer::Sensor, cuboid(1.0, 1.0, 1.0), at(0.0, 5.0, 0.0), 0.0);
    let zone = world.add_body(&zone).unwrap();
    let splinter = |x| body(BodyKind::Dynamic, Layer::Debris, cuboid(0.2, 0.2, 0.2), at(x, 5.0, 0.0), 1.0);
    world.add_body(&splinter(0.0)).unwrap();
    world.add_body(&splinter(0.1)).unwrap();
    world.step().unwrap();
    assert!(world.contacts().is_empty(), "splinters ignore each other and sensors");
    let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.2, 0.2, 0.2), at(0.0, 5.9, 0.9), 1.0);
    let prop = world.add_body(&desc).unwrap();
    world.step().unwrap();
    assert!(world.contacts().iter().any(|c| (c.a, c.b) == (zone, prop) && c.started && c.impulse == 0.0));
    assert!((world.body(prop).unwrap().motion.linear.y + GRAVITY * DT).abs() < 1e-4, "sensors don't push");
}

#[test]
fn bad_input_is_refused() {
    let mut world = World::new();
    let mut try_add = |shape, kind, mass| world.add_body(&body(kind, Layer::Prop, shape, Pose::IDENTITY, mass));
    let mesh = || Shape::Mesh { vertices: vec![Vec3::ZERO, Vec3::X, Vec3::Z], triangles: vec![[0, 2, 1]] };
    assert!(try_add(Shape::FromModel, BodyKind::Static, 1.0).is_err());
    assert!(try_add(mesh(), BodyKind::Kinematic, 1.0).is_err());
    assert!(try_add(mesh(), BodyKind::Static, 0.0).is_ok());
    for mass in [0.0, -1.0, f64::NAN, 10_100_000.0] {
        assert!(try_add(cuboid(1.0, 1.0, 1.0), BodyKind::Dynamic, mass).is_err(), "{mass} kg");
    }
    assert!(try_add(cuboid(1.0, 1.0, 1.0), BodyKind::Dynamic, 10_000_000.0).is_ok());
}

/// A crate slides up to a wall it starts 10 mm away from.
#[test]
fn a_near_miss_is_not_a_hit() {
    let run = |speed: f64| {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let wall = body(BodyKind::Static, Layer::World, cuboid(0.5, 2.0, 2.0), at(0.91, 2.0, 0.0), 0.0);
        let wall = world.add_body(&wall).unwrap();
        let mut desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(0.0, 0.4, 0.0), 20.0);
        desc.motion.linear.x = speed;
        desc.friction = 0.0;
        world.add_body(&desc).unwrap();
        let mut hits = Vec::new();
        for _ in 0..60 {
            world.step().unwrap();
            let on_wall = world.contacts().iter().filter(|c| c.a == wall || c.b == wall);
            hits.extend(on_wall.map(|c| (c.started, c.impulse)));
        }
        hits
    };
    assert!(run(0.0).is_empty(), "nothing touched the wall");
    let hits = run(0.2);
    let (started, impulse) = hits[0];
    assert!(started && (impulse - 4.0).abs() < 0.2, "0.2 m/s and 20 kg make 4 N s, not {impulse}");
    assert!(hits[1..].iter().all(|hit| *hit == (false, 0.0)), "one hit only: {hits:?}");
}

#[test]
fn contacts_come_in_order_even_when_jolt_reuses_a_slot() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let block = |x| body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(x, 0.4, 0.0), 20.0);
    let ids: Vec<_> = (0..6).map(|i| world.add_body(&block(f64::from(i))).unwrap()).collect();
    let check = |world: &mut World, count| {
        world.step().unwrap();
        let pairs: Vec<_> = world.contacts().iter().map(|c| (c.a, c.b)).collect();
        assert_eq!(pairs.len(), count);
        assert!(pairs.is_sorted() && pairs.iter().all(|(a, b)| a < b), "{pairs:?}");
    };
    check(&mut world, 6);
    // The new ones get the old ones' places in Jolt, but the highest ids here.
    world.remove_body(ids[1]).unwrap();
    world.remove_body(ids[3]).unwrap();
    world.add_body(&block(1.0)).unwrap();
    world.add_body(&block(3.0)).unwrap();
    check(&mut world, 6);
}

#[test]
fn waking_up_is_not_a_new_contact() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(0.0, 0.4, 0.0), 20.0);
    let id = world.add_body(&desc).unwrap();
    for _ in 0..ticks(3.0) {
        world.step().unwrap();
    }
    assert!(world.body(id).unwrap().asleep && world.contacts().is_empty());
    let point = world.body(id).unwrap().center_of_mass;
    world.add_impulse(id, ForceAt { force: DVec3::X * 2.0, point }).unwrap();
    for _ in 0..10 {
        world.step().unwrap();
        assert!(!world.contacts().is_empty() && world.contacts().iter().all(|c| !c.started));
    }
    // After it really left the floor, landing is new.
    world.set_pose(id, at(0.0, 1.0, 0.0)).unwrap();
    let landed = (0..60).any(|_| {
        world.step().unwrap();
        world.contacts().iter().any(|c| c.started && c.impulse > 50.0)
    });
    assert!(landed);
}

#[test]
fn set_pose_replaces_a_pending_move() {
    let mut world = World::new();
    let deck = world.add_body(&test_hull(BodyKind::Kinematic)).unwrap();
    world.move_kinematic(deck, at(1.0, 0.0, 0.0)).unwrap();
    world.set_pose(deck, at(5.0, 0.0, 0.0)).unwrap();
    world.step().unwrap();
    close(world.body(deck).unwrap().pose.position, DVec3::X * 5.0, 1e-9);
}

/// Characters have a mass and a strength too, which need the same scaling as everything else.
#[test]
fn people_weigh_and_push_in_real_units() {
    let person = |z| CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 0.0, z) };
    let mut world = World::new();
    let raft = body(BodyKind::Dynamic, Layer::Hull, cuboid(5.0, 0.5, 5.0), at(0.0, -0.5, 0.0), 1000.0);
    let raft = world.add_body(&raft).unwrap();
    world.add_character(&person(0.0)).unwrap();
    for _ in 0..60 {
        hold_up(&mut world, raft, 1000.0);
        world.step().unwrap();
    }
    let sinking = world.body(raft).unwrap().motion.linear.y;
    assert!((sinking + 0.08 * GRAVITY).abs() < 0.02, "{sinking} m/s after a second under 80 kg");

    // Friction holds the light crate with 157 N and the heavy one with 1,570 N.
    for (mass, moves) in [(20.0, true), (200.0, false)] {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(0.0, 0.4, -1.0), mass);
        let id = world.add_body(&desc).unwrap();
        let person = world.add_character(&person(0.0)).unwrap();
        world.set_character_input(person, CharacterInput { walk: -DVec3::Z * 1.4, ..Default::default() }).unwrap();
        for _ in 0..ticks(2.0) {
            world.step().unwrap();
        }
        let moved = -1.0 - world.body(id).unwrap().pose.position.z;
        assert_eq!(moved > 0.1, moves, "{mass} kg moved {moved} m");
    }
}

#[test]
fn every_bounce_is_a_new_hit() {
    for (height, restitution, sideways) in
        [(5.0, 0.9, 0.0), (2.0, 0.8, 0.0), (1.3, 0.95, 0.0), (9.0, 0.7, 0.0), (5.0, 0.9, 4.0), (1.3, 0.95, 8.0)]
    {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let mut desc = body(BodyKind::Dynamic, Layer::Prop, Shape::Sphere { radius: 0.2 }, at(0.0, height, 0.0), 10.0);
        desc.restitution = restitution;
        desc.motion.linear.x = sideways;
        let ball = world.add_body(&desc).unwrap();
        let speed = |world: &World| world.body(ball).unwrap().motion.linear.y;
        let mut bounces = 0;
        for _ in 0..ticks(6.0) {
            let before = speed(&world);
            world.step().unwrap();
            let after = speed(&world);
            // Slower ones don't bounce in Jolt.
            if before < -1.5 && after > 0.0 {
                bounces += 1;
                let hits: Vec<_> = world.contacts().iter().filter(|c| c.started).collect();
                let [hit] = hits[..] else { panic!("bounce {bounces} from {height} m gave {hits:?}") };
                let blow = 10.0 * (after - before);
                // The hit can come early or late in the step, so gravity's share isn't exact.
                let leeway = 0.02 * blow + 2.0 * 10.0 * GRAVITY * DT;
                assert!((hit.impulse - blow).abs() < leeway, "{} N s instead of {blow}", hit.impulse);
            }
        }
        assert!(bounces >= 3, "only {bounces} bounces");
    }
}

/// Something holds up a ball that spins fast and flies just above the floor, without ever touching it.
#[test]
fn skimming_over_the_floor_is_not_a_hit() {
    for (gap, speed) in (2..40).flat_map(|i| [4.0, 12.0, 30.0].map(|speed| (0.0005 * f64::from(i), speed))) {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let ball = Shape::Sphere { radius: 0.2 };
        let mut desc = body(BodyKind::Dynamic, Layer::Prop, ball, at(-20.0, 0.2 + gap, 0.0), 10.0);
        desc.motion = Motion { linear: DVec3::X * speed, angular: DVec3::new(0.0, 9.0, -44.0) };
        let id = world.add_body(&desc).unwrap();
        for _ in 0..ticks(1.0) {
            let point = world.body(id).unwrap().center_of_mass;
            world.add_force(id, ForceAt { force: DVec3::Y * 10.0 * GRAVITY, point }).unwrap();
            world.step().unwrap();
            assert!(!world.contacts().iter().any(|c| c.started), "a hit {gap} m above the floor at {speed} m/s");
        }
    }
}

/// Tumbled crates that fly sideways and land on a corner or an edge. Friction and the lever change the blow a lot.
#[test]
fn the_blow_of_a_tumbled_crate_is_right() {
    for (sideways, friction) in [(0.0, 0.0), (0.0, 0.5), (4.0, 0.5), (8.0, 0.2)] {
        let mut off: Vec<f64> = Vec::new();
        for i in 0..60 {
            let i = f64::from(i);
            let mut world = World::new();
            world.add_body(&BodyDesc { friction, ..floor() }).unwrap();
            let turn = DQuat::from_rotation_x(0.2 * i) * DQuat::from_rotation_y(0.3 * i);
            let place = Pose { position: DVec3::Y * (2.0 + 0.13 * i), rotation: turn };
            let mut desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.3, 0.3, 0.3), place, 10.0);
            (desc.motion.linear.x, desc.friction, desc.restitution) = (sideways, friction, 0.6);
            let id = world.add_body(&desc).unwrap();
            let speed = |world: &World| world.body(id).unwrap().motion.linear.y;
            off.push(loop {
                let before = speed(&world);
                world.step().unwrap();
                if let Some(hit) = world.contacts().iter().find(|c| c.started) {
                    break hit.impulse / (10.0 * (speed(&world) - before + GRAVITY * DT)) - 1.0;
                }
            });
        }
        off.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        let highest = off.iter().copied().fold(f64::MIN, f64::max);
        println!(
            "{sideways} m/s sideways, friction {friction}: half within {:.3}, highest {highest:.3}",
            off[30].abs()
        );
        assert!(off[30].abs() < 0.02 && off[39].abs() < 0.05, "{off:?}");
        // Some hit with a second corner in the same step, and only the first is reported. So it may be less.
        assert!(highest < 0.1, "{highest}");
    }
}

/// A tumbling crate comes down on one corner after another, also while it still rests on the last one. Whatever changes
/// its speed by more than 1 m/s is reported, and nothing is reported as much harder than it was.
#[test]
fn every_kick_of_a_tumbling_crate_is_reported() {
    let (mut kicks, mut reports, mut too_much) = (0, 0, 0);
    let mut worst: f64 = 0.0;
    for (sideways, friction) in [(0.0, 0.0), (4.0, 0.5), (20.0, 0.0)] {
        for i in (0..60).map(f64::from) {
            let mut world = World::new();
            world.add_body(&BodyDesc { friction, shape: cuboid(400.0, 1.0, 400.0), ..floor() }).unwrap();
            let turn = DQuat::from_rotation_x(0.2 * i) * DQuat::from_rotation_y(0.3 * i);
            let place = Pose { position: DVec3::Y * (1.5 + 0.02 * i), rotation: turn };
            let mut desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.3, 0.3, 0.3), place, 10.0);
            let spin = DVec3::new((i * 1.3).sin() * 6.0, (i * 0.7).cos() * 3.0, (i * 2.1).sin() * 6.0);
            desc.motion = Motion { linear: DVec3::X * sideways, angular: spin };
            (desc.friction, desc.restitution) = (friction, 0.5);
            let id = world.add_body(&desc).unwrap();
            let speed = |world: &World| world.body(id).unwrap().motion.linear.y;
            // What it got in each step, N s, and what was reported.
            let steps: Vec<(f64, Option<f64>)> = (0..240)
                .map(|_| {
                    let before = speed(&world);
                    world.step().unwrap();
                    let got = 10.0 * (speed(&world) - before + GRAVITY * DT);
                    (got.max(0.0), world.contacts().iter().find(|c| c.started).map(|c| c.impulse))
                })
                .collect();
            // Jolt may spread a hit over two steps.
            for three in steps.windows(3) {
                let [(_, earlier), (got, now), (rest, _)] = three else { unreachable!() };
                if *got > 10.0 {
                    kicks += 1;
                    assert!(earlier.is_some() || now.is_some(), "a blow of {got} N s was never reported");
                }
                if let Some(blow) = now {
                    reports += 1;
                    let excess = blow - 1.3 * (got + rest);
                    worst = worst.max(excess);
                    too_much += u32::from(excess > 5.0);
                }
            }
        }
    }
    println!("{kicks} kicks, {reports} reports, {too_much} of them much too hard, by up to {worst:.1} N s");
    assert!(kicks > 500 && too_much * 200 < reports && worst < 15.0);
}

/// A plank lands on its end, so most of the blow goes into turning it.
#[test]
fn an_off_centre_hit_is_softer() {
    let mut world = World::new();
    let post = body(BodyKind::Static, Layer::World, cuboid(0.1, 0.5, 0.5), at(0.95, -0.5, 0.0), 0.0);
    world.add_body(&post).unwrap();
    let mut desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(1.0, 0.1, 0.1), at(0.0, 0.3, 0.0), 12.0);
    desc.motion.linear.y = -3.0;
    let plank = world.add_body(&desc).unwrap();
    let hit = (0..30).find_map(|_| {
        let falling = -world.body(plank).unwrap().motion.linear.y + GRAVITY * DT;
        world.step().unwrap();
        world.contacts().iter().find(|c| c.started).map(|c| (c.impulse, c.point.x, falling))
    });
    let (impulse, x, falling) = hit.unwrap();
    // The moment of inertia of a 2 m x 0.2 m plank about its middle.
    let inertia = 12.0 * (4.0 + 0.04) / 12.0;
    let expected = falling / (1.0 / 12.0 + x * x / inertia);
    assert!(x > 0.8 && (impulse - expected).abs() < 0.03 * expected, "{impulse} N s instead of {expected} at {x}");
}
