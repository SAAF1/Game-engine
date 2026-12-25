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
