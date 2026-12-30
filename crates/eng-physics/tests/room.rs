//! Things and people that appear only where there is room.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

fn crate_at(x: f64, y: f64, z: f64) -> BodyDesc {
    body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(x, y, z), 20.0)
}

fn person(position: DVec3) -> CharacterDesc {
    CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }
}

fn fits(world: &mut World, descs: &[BodyDesc]) -> Vec<bool> {
    let answers = world.add_where_free(descs);
    let fits = |answer: &Result<BodyId, PhysicsError>| match answer {
        Ok(_) => true,
        Err(PhysicsError::NoRoom) => false,
        Err(error) => panic!("{error}"),
    };
    answers.iter().map(fits).collect()
}

fn with_floor() -> World {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    world
}

#[test]
fn a_thing_needs_room() {
    let mut world = with_floor();
    let lies = [crate_at(0.0, 0.4, 0.0), crate_at(3.0, 0.39, 0.0), crate_at(6.0, 0.2, 0.0)];
    assert_eq!(fits(&mut world, &lies), [true, true, false]);
    let near = [crate_at(0.5, 0.5, 0.0), crate_at(0.0, 1.2, 0.0), crate_at(0.0, 1.1, 5.0)];
    assert_eq!(fits(&mut world, &near), [false, true, true]);
    // A corner of a turned crate reaches further.
    let mut turned = crate_at(0.95, 0.42, 0.0);
    assert_eq!(fits(&mut world, &[turned.clone()]), [true]);
    turned.pose = Pose { position: DVec3::new(-0.88, 0.42, 0.0), rotation: DQuat::from_rotation_y(0.785) };
    assert_eq!(fits(&mut world, &[turned]), [false]);
    // Whatever makes no sense is refused for that, not for lack of room.
    let bad = BodyDesc { mass: -1.0, ..crate_at(20.0, 0.4, 0.0) };
    assert!(matches!(world.add_where_free(&[bad])[0], Err(PhysicsError::Invalid(_))));
}

/// Each is checked against those before it that found room, and only those.
#[test]
fn many_need_room_from_each_other() {
    let mut world = with_floor();
    let row = [0.0, 0.5, 1.0, 9.0, 1.5, 9.1, 20.0].map(|x| crate_at(x, 0.4, 0.0));
    assert_eq!(fits(&mut world, &row), [true, false, true, true, false, false, true]);
    // The same in one go as one by one.
    let mut dice = Dice::new(1);
    let mut any = || crate_at(dice.between(-20.0, 20.0), 0.4, dice.between(-20.0, 20.0));
    let descs: Vec<_> = (0..800).map(|_| any()).collect();
    let together = fits(&mut with_floor(), &descs);
    let mut world = with_floor();
    let one_by_one: Vec<_> = descs.iter().flat_map(|desc| fits(&mut world, &[desc.clone()])).collect();
    assert_eq!(together, one_by_one);
    let count = together.iter().filter(|fits| **fits).count();
    assert!((300..700).contains(&count), "{count}");
}

/// The hollow of a hull is free, its walls aren't.
#[test]
fn inside_a_hull() {
    let mut world = World::new();
    world.add_body(&test_hull(BodyKind::Static)).unwrap();
    let inside = [crate_at(0.0, -5.0, 0.0), crate_at(6.9, -5.0, 0.0), crate_at(0.0, 0.1, 5.0), crate_at(0.0, 0.4, 9.0)];
    assert_eq!(fits(&mut world, &inside), [true, false, false, true]);
    // Nor does a hull appear around something.
    let hull = body(BodyKind::Static, Layer::Hull, cuboid(1.0, 1.0, 1.0), at(0.0, -5.0, 0.0), 0.0);
    assert_eq!(fits(&mut world, &[hull]), [false]);
}

/// Also from people who rest, whose solid body isn't in physics, on a ship that has moved on since.
#[test]
fn people_need_room_and_keep_theirs() {
    let mut world = World::new();
    let deck = body(BodyKind::Kinematic, Layer::Hull, cuboid(7.0, 0.5, 28.0), at(0.0, -0.5, 0.0), 1000.0);
    let deck = world.add_body(&deck).unwrap();
    let who = world.add_character(&person(DVec3::new(0.0, 0.01, 0.0))).unwrap();
    (0..ticks(3.0)).for_each(|_| world.step().unwrap());
    let place = |step: u32| at(f64::from(step) * DT * 2.0, -0.5, 0.0);
    for step in 1..=ticks(5.0) {
        world.move_kinematic(deck, place(step)).unwrap();
        world.step().unwrap();
    }
    let feet = world.character(who).unwrap().position;
    assert!(feet.x > 9.0 && world.character(who).unwrap().resting, "{feet}");
    let beside = |x: f64| crate_at(feet.x + x, 0.41, feet.z);
    assert_eq!(fits(&mut world, &[beside(0.0), beside(0.6), beside(0.72)]), [false, false, true]);
    // Something right above the head, and something in it.
    let above = |y: f64| crate_at(feet.x, feet.y + y, feet.z);
    assert_eq!(fits(&mut world, &[above(2.1), above(2.25)]), [false, true]);
    // Shot and shards fly past people in physics, so they aren't in the way.
    let shard = BodyDesc { layer: Layer::Debris, ..beside(-0.1) };
    assert_eq!(fits(&mut world, &[shard]), [true]);

    let mut fits = |x: f64, y: f64| {
        let answer = world.add_character_where_free(&person(feet + DVec3::new(x, y, 3.0)), DVec3::ZERO);
        assert!(!matches!(answer, Err(PhysicsError::Invalid(_))));
        answer.is_ok()
    };
    assert_eq!(
        [(0.0, 0.0), (0.5, 0.0), (0.65, 0.0), (-3.0, -0.2)].map(|(x, y)| fits(x, y)),
        [true, false, true, false]
    );
    // On somebody's shoulders there is none, above the head there is.
    assert_eq!([1.0, 1.85].map(|y| fits(0.0, y)), [false, true]);
}

#[test]
fn somebody_can_start_moving() {
    let mut world = with_floor();
    let velocity = DVec3::new(3.0, 4.0, 0.0);
    let who = world.add_character_where_free(&person(DVec3::Y * 2.0), velocity).unwrap();
    world.step().unwrap();
    let now = world.character(who).unwrap();
    assert!((now.velocity - velocity).length() < 0.3, "{now:?}");
    (0..ticks(0.3)).for_each(|_| world.step().unwrap());
    let now = world.character(who).unwrap();
    assert!(now.position.x > 0.7 && now.position.y > 2.6, "{now:?}");
}
