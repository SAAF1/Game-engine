//! Ground that is too steep, and ground that moves away.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

const MAN: CharacterDesc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::ZERO };

/// Down towards +z, through the origin.
fn slope(degrees: f64) -> BodyDesc {
    let rotation = DQuat::from_rotation_x(degrees.to_radians());
    let pose = Pose { position: rotation * -DVec3::Y * 0.5, rotation };
    body(BodyKind::Static, Layer::World, cuboid(20.0, 0.5, 40.0), pose, 0.0)
}

#[test]
fn people_slide_down_ground_too_steep_to_stand_on() {
    for degrees in [20.0, 35.0, 45.0, 49.0, 51.0, 55.0, 60.0, 70.0] {
        for uphill in [0.0, 1.4] {
            let mut world = World::new();
            world.add_body(&slope(degrees)).unwrap();
            let who = world.add_character(&CharacterDesc { position: DVec3::Y * 0.2, ..MAN }).unwrap();
            world.set_character_input(who, CharacterInput { walk: -DVec3::Z * uphill, ..Default::default() }).unwrap();
            (0..ticks(0.5)).for_each(|_| world.step().unwrap());
            let start = world.character(who).unwrap();
            (0..ticks(1.0)).for_each(|_| world.step().unwrap());
            let end = world.character(who).unwrap();
            let went = end.position.distance(start.position);
            let faster = end.velocity.length() - start.velocity.length();
            println!("{degrees} degrees, uphill at {uphill}: went {went:.2} m, {faster:.2} m/s faster");
            if degrees < 50.0 {
                assert!(end.grounded && (uphill > 0.0 || went < 0.001), "{end:?}");
                assert!(end.position.y >= start.position.y - 0.001);
                continue;
            }
            let slant = f64::to_radians(degrees);
            let expected = GRAVITY * (slant.sin() - 0.6 * slant.cos());
            assert!(!end.grounded && end.position.y < start.position.y - 1.0, "climbed it: {end:?}");
            assert!((faster - expected).abs() < 0.1 * expected, "{faster} m/s faster in a second, not {expected}");
        }
    }
}

/// Down a slide and onto level ground: they come to a stop on their feet.
#[test]
fn a_slide_ends_on_level_ground() {
    let mut world = World::new();
    world.add_body(&slope(60.0)).unwrap();
    let floor = body(BodyKind::Static, Layer::World, cuboid(20.0, 0.5, 40.0), at(0.0, -5.5, 30.0), 0.0);
    world.add_body(&floor).unwrap();
    let who = world.add_character(&CharacterDesc { position: DVec3::Y * 0.2, ..MAN }).unwrap();
    let mut last = world.character(who).unwrap();
    for _ in 0..ticks(5.0) {
        world.step().unwrap();
        let now = world.character(who).unwrap();
        assert!(now.velocity.length() < 10.0 && now.position.y < 0.3, "{now:?}");
        if last.position.y < -4.99 && now.position.y < -4.99 {
            let jerk = ((now.velocity - last.velocity) * DVec3::new(1.0, 0.0, 1.0)).length();
            assert!(jerk < 0.2, "from {last:?} to {now:?}");
        }
        last = now;
    }
    assert!(last.grounded && last.velocity.length() < 1e-6 && last.position.z > 3.0, "{last:?}");
}

/// Two steep slopes that meet hold someone up. They can still jump and get out.
#[test]
fn a_steep_valley_holds_people() {
    let mut world = World::new();
    let wall = |side: f64| {
        let rotation = DQuat::from_rotation_x(side * 55f64.to_radians());
        let pose = Pose { position: rotation * -DVec3::Y * 0.5, rotation };
        body(BodyKind::Static, Layer::World, cuboid(5.0, 0.5, 1.2), pose, 0.0)
    };
    world.add_body(&wall(1.0)).unwrap();
    world.add_body(&wall(-1.0)).unwrap();
    let who = world.add_character(&CharacterDesc { position: DVec3::Y * 0.6, ..MAN }).unwrap();
    (0..ticks(2.0)).for_each(|_| world.step().unwrap());
    let rest = world.character(who).unwrap().position;
    (0..ticks(2.0)).for_each(|_| world.step().unwrap());
    let state = world.character(who).unwrap();
    assert!(state.position.distance(rest) < 0.01 && state.velocity.length() < 0.2, "{rest} {state:?}");
    world.set_character_input(who, CharacterInput { jump: true, ..Default::default() }).unwrap();
    world.step().unwrap();
    world.set_character_input(who, CharacterInput::default()).unwrap();
    let mut top = rest.y;
    for _ in 0..ticks(1.0) {
        world.step().unwrap();
        top = top.max(world.character(who).unwrap().position.y);
    }
    assert!((0.35..0.55).contains(&(top - rest.y)), "jumped {} m", top - rest.y);
}

/// From a floor that moves onto one that stands still or moves some other way, and nobody's speed
/// changes faster than feet can grip.
#[test]
fn stepping_off_a_moving_floor() {
    let mut worst = 0.0f64;
    for (from, to) in [(1.2, 0.0), (0.0, 1.2), (3.0, 0.0), (-1.4, 1.4), (6.0, 0.0), (0.7, 0.7)] {
        let mut world = World::new();
        for (x, speed) in [(-10.0, from), (10.0, to)] {
            let mut floor = body(BodyKind::Kinematic, Layer::World, cuboid(10.0, 0.5, 100.0), at(x, -0.5, 0.0), 1000.0);
            floor.motion.linear.z = speed;
            world.add_body(&floor).unwrap();
        }
        let who = world.add_character(&CharacterDesc { position: -DVec3::X * 2.0, ..MAN }).unwrap();
        world.set_character_input(who, CharacterInput { walk: DVec3::X * 1.4, ..Default::default() }).unwrap();
        world.step().unwrap();
        let mut last = world.character(who).unwrap();
        for _ in 0..ticks(3.0) {
            world.step().unwrap();
            let now = world.character(who).unwrap();
            let real = (now.position - last.position) / DT;
            worst = worst.max((real.z - last.velocity.z).abs());
            assert!(now.position.y.abs() < 0.01, "{now:?}");
            last = CharacterState { velocity: real, ..now };
        }
        assert!(last.grounded && (last.velocity.z - to).abs() < 0.01 && last.position.x > 1.5, "{last:?}");
    }
    println!("stepping between floors: speed changes by at most {worst:.3} m/s in a step");
    assert!(worst < 0.18);
}

/// A steep ramp on a rolling deck, which people can stand on only now and then.
#[test]
fn ramps_on_a_rolling_deck() {
    let fastest = many(200, |case| {
        let mut dice = Dice::new(case);
        let degrees = dice.between(30.0, 75.0);
        let mut world = World::new();
        let floor = (at(0.0, -0.1, 0.0), cuboid(12.0, 0.1, 12.0));
        let rotation = DQuat::from_rotation_x(f64::to_radians(degrees));
        let ramp = (Pose { position: rotation * -DVec3::Y * 0.5, rotation }, cuboid(3.0, 0.5, 3.0));
        let mut deck = body(
            BodyKind::Kinematic,
            Layer::Hull,
            Shape::Compound { parts: vec![floor, ramp] },
            at(0.0, 0.0, 0.0),
            1e6,
        );
        let (mut time, roll) = (dice.between(0.0, 70.0), dice.between(0.0, 20.0));
        deck.pose = rocking(time, roll);
        let high = f64::to_radians(degrees).sin() * 1.5;
        let position = deck.pose.point_to_world(DVec3::new(0.0, high + 0.4, -high / f64::to_radians(degrees).tan()));
        let deck = world.add_body(&deck).unwrap();
        let who = world.add_character(&CharacterDesc { position, ..MAN }).unwrap();
        let mut fastest = 0.0f64;
        let mut before = world.body(deck).unwrap().pose.point_to_local(position);
        for tick in 0..ticks(15.0) {
            if dice.chance(0.03) {
                let walk = DVec3::new(dice.between(-1.5, 1.5), 0.0, dice.between(-1.5, 1.5));
                world
                    .set_character_input(who, CharacterInput { walk, jump: dice.chance(0.3), ..Default::default() })
                    .unwrap();
            }
            time += DT;
            world.move_kinematic(deck, rocking(time, roll)).unwrap();
            world.step().unwrap();
            let state = world.character(who).unwrap();
            let feet = world.body(deck).unwrap().pose.point_to_local(state.position);
            assert!(feet.y < 4.5 && feet.y > -0.05, "case {case}, step {tick}: at {feet}, {degrees} degrees");
            fastest = fastest.max(DVec3 { y: state.velocity.y.max(0.0), ..state.velocity }.length());
            assert!(feet.distance(before) < 0.34, "case {case}, step {tick}: from {before} to {feet}");
            if feet.x.abs().max(feet.z.abs()) > 11.0 {
                break;
            }
            before = feet;
        }
        fastest
    });
    let fastest = fastest.into_iter().fold(0.0, f64::max);
    println!("200 ramps on a rolling deck: at most {fastest:.1} m/s");
    assert!(fastest < 13.0);
}
