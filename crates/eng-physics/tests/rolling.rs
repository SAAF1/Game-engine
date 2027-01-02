//! Wheels, barrels, logs and pillars: what `Shape::Cylinder` has to do. Every number comes from a sum on paper.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;
use std::f64::consts::{FRAC_PI_2, TAU};

/// Radius of the wheel, metres. It is 0.08 m wide.
const WHEEL: f64 = 0.35;
/// The world takes 5 % of the spin of loose things away each second. A `Layer::Hull` keeps all of it, so there nothing
/// but weight and friction acts.
const LAYERS: [(Layer, f64); 2] = [(Layer::Hull, 0.0), (Layer::Prop, 0.05)];

fn cylinder(half_height: f32, radius: f32) -> Shape {
    Shape::Cylinder { half_height, radius }
}

/// Turns the axis from Y to Z, so that it rolls along X.
fn on_its_side() -> DQuat {
    DQuat::from_rotation_x(FRAC_PI_2)
}

/// With this speed along X, and turning to match.
fn wheel(layer: Layer, speed: f64) -> BodyDesc {
    let pose = Pose { position: DVec3::Y * WHEEL, rotation: on_its_side() };
    let motion = Motion { linear: DVec3::X * speed, angular: -DVec3::Z * speed / WHEEL };
    BodyDesc { motion, ..body(BodyKind::Dynamic, layer, cylinder(0.04, WHEEL as f32), pose, 20.0) }
}

/// A plane through the origin that goes down along +X, and the body, which is given as if the plane were level.
fn on_slope(degrees: f64, friction: f32, desc: &BodyDesc) -> (World, BodyId, DQuat) {
    let tilt = DQuat::from_rotation_z(-degrees.to_radians());
    let turned = |pose: Pose| Pose { position: tilt * pose.position, rotation: tilt * pose.rotation };
    let mut world = World::new();
    world.add_body(&BodyDesc { pose: turned(floor().pose), friction, ..floor() }).unwrap();
    let id = world.add_body(&BodyDesc { pose: turned(desc.pose), friction, ..desc.clone() }).unwrap();
    (world, id, tilt)
}

fn near(name: &str, is: f64, wanted: f64, most: f64) {
    assert!((is - wanted).abs() <= most, "{name}: {is}, not {wanted} (give or take {most})");
}

/// Rolling without slipping: along the slope m v' = m g sin - F, and about the axis F r = I (w' + air w), w = v / r.
/// I is share * m r^2, 1/2 for a solid cylinder, so v' = (g sin - share air v) / (1 + share). The first terms of the
/// answer are good to 0.4 %, as `slowing` is small. The 3 % are for that, for the steps and for an overlap of 1 mm.
fn check_rolling(degrees: f64, desc: &BodyDesc, share: f64, air: f64, t: f64) {
    let (mut world, id, tilt) = on_slope(degrees, 0.8, desc);
    run(&mut world, ticks(t));
    let now = world.body(id).unwrap();
    let (place, start) = (tilt.inverse() * now.pose.position, desc.motion.linear.x);
    let speed = (tilt.inverse() * now.motion.linear).x;
    let (pull, slowing) = (GRAVITY * degrees.to_radians().sin() / (1.0 + share), share * air / (1.0 + share));
    let far = start * t * (1.0 - slowing * t / 2.0) + pull * t * t / 2.0 * (1.0 - slowing * t / 3.0);
    let fast = start * (1.0 - slowing * t) + pull * t * (1.0 - slowing * t / 2.0);
    let name = format!("{:?}, {degrees} degrees", desc.layer);
    near(&format!("{name}: distance"), place.x, far, 0.03 * far);
    near(&format!("{name}: speed"), speed, fast, if start > 0.0 { 0.01 } else { 0.03 } * fast);
    // No slip, and it stays on the plane and goes straight.
    near(&format!("{name}: rim speed"), -now.motion.angular.z * WHEEL, speed, 0.01 * speed);
    near(&format!("{name}: height"), place.y, WHEEL, 0.003);
    near(&format!("{name}: sideways"), place.z, 0.0, 0.01 * far);
}

/// 5 degrees, 3 s: 9.81 * 0.0872 * 2/3 = 0.570 m/s^2, so 2.565 m and 1.71 m/s (1.7 % less far for a loose thing).
/// Rolling needs a friction of tan(5) / 3 = 0.03, and has 0.8.
/// 1 degree, 10 s: 0.114 m/s^2, so 5.71 m (5.39 m for a loose thing). It must not fall asleep while it is still slow.
/// On the level a wheel that turns to match doesn't rub, so friction does no work and it keeps its 3 m/s for ever.
/// A loose one only loses what the air takes: v' = -v air / 3, which leaves 2.76 m/s after 5 s.
#[test]
fn a_wheel_rolls_down_slopes_and_on_over_level_ground() {
    for (layer, air) in LAYERS {
        for (degrees, speed, seconds) in [(5.0, 0.0, 3.0), (0.0, 3.0, 5.0), (1.0, 0.0, 10.0)] {
            check_rolling(degrees, &wheel(layer, speed), 0.5, air, seconds);
        }
    }
}

/// Friction slows it by u g and turns it up by 2 u g / r. At u = 0.5 it has 2.51 m/s and a rim speed of 0.98 m/s after
/// 0.1 s, give or take one step of friction, 0.08 m/s. They meet at 2/3 of 3 m/s after 3 / (3 u g) = 0.204 s, whatever
/// the friction, and then it rolls.
#[test]
fn a_sliding_wheel_ends_up_rolling_at_two_thirds_of_its_speed() {
    let desc = BodyDesc { motion: Motion { linear: DVec3::X * 3.0, ..Motion::default() }, ..wheel(Layer::Hull, 0.0) };
    let (mut world, id, _) = on_slope(0.0, 0.5, &desc);
    for (steps, speed, rim, most) in [(6, 2.51, 0.98, 0.08), (54, 2.0, 2.0, 0.04)] {
        run(&mut world, steps);
        let motion = world.body(id).unwrap().motion;
        near("speed", motion.linear.x, speed, most);
        near("rim speed", -motion.angular.z * WHEEL, rim, most);
    }
}

/// A pillar tips once its middle, 1 m up, is beyond its edge, 0.25 m out: at atan(0.25 / 1) = 14.04 degrees.
/// 11 and 16 leave room for an edge that is rounded by up to 5 cm, like those of our boxes: atan(0.20 / 0.95) = 11.9.
/// Each time it comes down flat it loses about a sixth of its energy, so from 11 it rocks for a while. At 16, 2 degrees
/// too far grow by e in 1 / 2.7 s, so after 2 s it is down. All start with an edge on the ground.
#[test]
fn a_pillar_stands_comes_back_or_falls() {
    for (degrees, seconds, up, height, most) in
        [(0.0, 5.0, 1.0, 1.0, 1e-6), (11.0, 20.0, 1.0, 1.0, 1.5e-4), (16.0, 6.0, 0.0, 0.25, 0.02)]
    {
        let angle = f64::to_radians(degrees);
        let position = DVec3::Y * (angle.cos() + 0.25 * angle.sin());
        let pose = Pose { position, rotation: DQuat::from_rotation_z(angle) };
        let (mut world, id, _) = on_slope(0.0, 0.8, &loose(cylinder(1.0, 0.25), pose, 400.0));
        run(&mut world, ticks(seconds));
        let now = world.body(id).unwrap();
        near(&format!("upright, from {degrees} degrees"), (now.pose.rotation * DVec3::Y).y, up, most);
        near(&format!("height, from {degrees} degrees"), now.pose.position.y, height, 0.004);
        if up == 1.0 {
            near("its speed", now.motion.linear.length() + now.motion.angular.length(), 0.0, 0.02);
            near("it moved", now.pose.position.distance(DVec3::Y), 0.0, 0.002 + 0.02 * degrees);
        }
    }
}

/// Across a slope of 40 degrees a barrel rolls without slipping only if the friction is over tan(40) / 3 = 0.28.
/// With 0.1 it slips: 9.81 (sin - 0.1 cos) = 5.55 m/s^2, and its rim gains 2 * 0.1 * 9.81 cos = 1.50 m/s^2.
/// With its axis down a slope of 30 degrees it can't roll, and with 0.3 it slides: 9.81 (sin - 0.3 cos) = 2.36 m/s^2.
#[test]
fn a_barrel_slides_where_friction_is_too_weak() {
    for (name, rotation, degrees, friction, gains, rim) in [
        ("across", on_its_side(), 40.0, 0.1, 5.554, 1.503),
        ("along", DQuat::from_rotation_z(FRAC_PI_2), 30.0, 0.3, 2.356, 0.0),
    ] {
        let pose = Pose { position: DVec3::Y * 0.3, rotation };
        let barrel = body(BodyKind::Dynamic, Layer::Hull, cylinder(0.45, 0.3), pose, 100.0);
        let (mut world, id, tilt) = on_slope(degrees, friction, &barrel);
        run(&mut world, ticks(1.0));
        let now = world.body(id).unwrap();
        near(&format!("{name}: speed"), (tilt.inverse() * now.motion.linear).x, gains, 0.03 * gains + 0.01);
        near(&format!("{name}: distance"), (tilt.inverse() * now.pose.position).x, gains / 2.0, 0.02 * gains + 0.01);
        near(&format!("{name}: rim speed"), -now.motion.angular.z * 0.3, rim, 0.05 * rim + 0.01);
    }
}

/// About its axis I = m r^2 / 2, across it m (3 r^2 + h^2) / 12 with the full height h. For 60 kg, r = 0.5 and h = 0.6
/// that is 7.5 and 5.55 kg m2.
#[test]
fn it_has_the_mass_and_the_outline_of_a_cylinder() {
    let pose = Pose { position: v(1.0, 2.0, 3.0), rotation: on_its_side() };
    let desc = loose(cylinder(0.3, 0.5), pose, 60.0);
    near("middle", center_of_mass(&desc).unwrap().length(), 0.0, 1e-6);
    let mut world = World::new();
    let id = world.add_body(&desc).unwrap();
    assert_eq!(world.body(id).unwrap().mass, Some(60.0));
    let ease = world.inverse_inertia(id).unwrap();
    for (axis, inertia) in [(DVec3::X, 5.55), (DVec3::Y, 5.55), (DVec3::Z, 7.5)] {
        near(&format!("inertia about {axis}"), 1.0 / axis.dot(ease * axis), inertia, 0.001 * inertia);
    }
    // Rays find it round all about (16 flat sides would be up to 1 cm further in) and flat up to its edge.
    world.set_pose(id, Pose::IDENTITY).unwrap();
    for i in 0..64 {
        let out = DQuat::from_rotation_y(TAU * f64::from(i) / 64.0) * DVec3::X;
        let level = |y: f64| world.cast_ray(out * 2.0 + DVec3::Y * y, out * -2.0 + DVec3::Y * y, &[]);
        let down = |x: f64| world.cast_ray(out * x + DVec3::Y * 2.0, out * x - DVec3::Y * 2.0, &[]);
        near("its side", level(0.29).expect("its side").distance, 1.5, 0.0005);
        near("its top", down(0.49).expect("its top").distance, 1.7, 0.0005);
        assert!(level(0.31).is_none() && down(0.51).is_none(), "it is too big towards {out}");
    }
}

/// Bodies may overlap by 1 mm at rest. 5 tonnes each.
#[test]
fn weight_does_not_sink_in() {
    for (half, radius, middle, turned) in [(0.5, 0.3, 0.5, 0.0), (0.01, 0.35, 0.01, 0.0), (0.5, 0.3, 0.3, FRAC_PI_2)] {
        let rotation = DQuat::from_rotation_x(turned);
        let desc = loose(cylinder(half, radius), Pose { position: DVec3::Y * middle, rotation }, 5000.0);
        let (mut world, id, _) = on_slope(0.0, 0.8, &desc);
        run(&mut world, ticks(3.0));
        near(&format!("{:?}", desc.shape), world.body(id).unwrap().pose.position.y, middle, 0.002);
    }
}

/// A wheel that rolls, and two barrels that fall on each other.
#[test]
fn a_saved_world_rolls_on_exactly_the_same() {
    let (mut world, wheel, _) = on_slope(0.0, 0.8, &wheel(Layer::Prop, -3.0));
    let barrel = |x: f64, y: f64, angle: f64| {
        let pose = Pose { position: v(x, y, 0.1), rotation: DQuat::from_rotation_z(angle) };
        loose(cylinder(0.45, 0.3), pose, 100.0)
    };
    let [a, b] = [barrel(4.0, 1.5, 1.2), barrel(4.2, 2.8, 0.4)].map(|desc| world.add_body(&desc).unwrap());
    run(&mut world, 90);
    let Loaded { world: mut other, exact } = World::load(&world.save().unwrap(), &|_| None).unwrap();
    assert!(exact);
    run(&mut world, 180);
    run(&mut other, 180);
    // Written out, every bit of a number counts.
    let all = |world: &World| format!("{:?} {:?}", [wheel, a, b].map(|id| world.body(id).unwrap()), world.contacts());
    assert_eq!(all(&world), all(&other));
    assert!(world.body(wheel).unwrap().motion.linear.x < -2.5, "the wheel doesn't roll");
}

#[test]
fn a_cylinder_without_a_size_is_refused() {
    let bad = [0.0, -0.5, f32::NAN, f32::INFINITY];
    for shape in bad.into_iter().flat_map(|bad| [cylinder(bad, 0.5), cylinder(0.5, bad)]) {
        for shape in [shape.clone(), Shape::Compound { parts: vec![(Pose::IDENTITY, shape)] }] {
            let answer = World::new().add_body(&loose(shape.clone(), Pose::IDENTITY, 10.0));
            assert!(matches!(answer, Err(PhysicsError::Invalid(_))), "{shape:?}: {answer:?}");
        }
    }
}

/// Two wheels on an axle of the same wood, all turned on their side within one body. By volume / pi the wheels are
/// 2 * 0.35^2 * 0.08 = 0.0196 and the axle is 0.05^2 * 0.92 = 0.0023, so
/// I = (0.0196 * 0.35^2 + 0.0023 * 0.05^2) / 2 = 0.449 m r^2. That makes 2.66 m in 3 s on 5 degrees.
#[test]
fn a_pair_of_wheels_in_one_body_rolls() {
    let part = |z: f64, shape| (Pose { position: DVec3::Z * z, rotation: on_its_side() }, shape);
    let wheel = cylinder(0.04, WHEEL as f32);
    let parts = vec![part(-0.5, wheel.clone()), part(0.5, wheel), part(0.0, cylinder(0.46, 0.05))];
    let pair = body(BodyKind::Dynamic, Layer::Hull, Shape::Compound { parts }, at(0.0, WHEEL, 0.0), 50.0);
    near("middle", center_of_mass(&pair).unwrap().length(), 0.0, 1e-5);
    let (world, id, _) = on_slope(5.0, 0.8, &pair);
    near("inertia", 1.0 / world.inverse_inertia(id).unwrap().z_axis.z, 0.4486 * 50.0 * WHEEL * WHEEL, 0.02);
    check_rolling(5.0, &pair, 0.4486, 0.0, 3.0);
}

/// `cargo test --release -p eng-physics --test rolling cost -- --ignored --nocapture`
#[test]
#[ignore = "only prints times"]
fn cost_of_200_beside_hulls_of_16_sides() {
    // The hulls lie on a flat side.
    let corner = |i: i32| DQuat::from_rotation_y((f64::from(i) + 0.5) * TAU / 16.0) * DVec3::X * 0.3;
    let ends = |i: i32| [-0.45, 0.45].map(|y| (corner(i) + DVec3::Y * y).as_vec3());
    let hull = Shape::Hull { points: (0..16).flat_map(ends).collect() };
    for (name, shape, height) in [("cylinders", cylinder(0.45, 0.3), 0.3), ("hulls", hull, 0.3 * (TAU / 32.0).cos())] {
        let mut best = f64::MAX;
        for _ in 0..20 {
            let mut world = World::new();
            world.add_body(&floor()).unwrap();
            for i in 0..200 {
                let mut pose = at(f64::from(i % 20) - 10.0, height, f64::from(i / 20) * 1.5 - 7.0);
                pose.rotation = on_its_side();
                world.add_body(&loose(shape.clone(), pose, 100.0)).unwrap();
            }
            // Nothing sleeps before half a second has passed, so all 25 steps are with everybody awake.
            run(&mut world, 5);
            let start = std::time::Instant::now();
            run(&mut world, 20);
            best = best.min(start.elapsed().as_secs_f64() * 1000.0 / 20.0);
        }
        println!("200 {name}: {best:.3} ms per step");
    }
}
