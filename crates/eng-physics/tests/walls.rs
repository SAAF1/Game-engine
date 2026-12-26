//! Walls and ships are solid to people, however fast either of them moves.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;

/// How far the feet may get into something, metres.
const DEEP: f64 = 0.02;
const RADIUS: f64 = 0.3;

fn person(world: &mut World, x: f64, y: f64, z: f64) -> CharacterId {
    let position = DVec3::new(x, y, z);
    world.add_character(&CharacterDesc { height: 1.8, radius: RADIUS, mass: 80.0, position }).unwrap()
}

fn input(world: &mut World, id: CharacterId, walk: DVec3, jump: bool) {
    world.set_character_input(id, CharacterInput { walk, jump, ..Default::default() }).unwrap();
}

/// Half a metre thick. Its near side is at z = -2.75.
fn wall() -> BodyDesc {
    body(BodyKind::Static, Layer::World, cuboid(30.0, 3.0, 0.25), at(0.0, 3.0, -3.0), 0.0)
}

#[test]
fn a_wall_stops_a_runner_from_any_side() {
    for speed in [4.0, 6.5, 10.0, 30.0] {
        for degrees in [0.0f64, 20.0, 45.0, 70.0] {
            let mut world = World::new();
            world.add_body(&floor()).unwrap();
            world.add_body(&wall()).unwrap();
            let id = person(&mut world, 0.0, 0.0, 0.0);
            let (sin, cos) = degrees.to_radians().sin_cos();
            input(&mut world, id, DVec3::new(sin, 0.0, -cos) * speed, false);
            let mut z = f64::MAX;
            for _ in 0..300 {
                world.step().unwrap();
                let at = world.character(id).unwrap().position;
                if at.x > 28.0 {
                    break;
                }
                z = z.min(at.z);
            }
            assert!(z > -2.75 + RADIUS - DEEP, "{speed} m/s at {degrees} degrees: got to {z}");
        }
    }
}

/// A corner takes both directions away.
#[test]
fn a_corner_stops_a_runner() {
    for speed in [4.0, 6.5, 10.0, 30.0] {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        world.add_body(&wall()).unwrap();
        let side = body(BodyKind::Static, Layer::World, cuboid(0.25, 3.0, 10.0), at(3.0, 3.0, 0.0), 0.0);
        world.add_body(&side).unwrap();
        let id = person(&mut world, 0.0, 0.0, 0.0);
        input(&mut world, id, DVec3::new(0.6, 0.0, -0.8) * speed, false);
        for _ in 0..300 {
            world.step().unwrap();
            let at = world.character(id).unwrap().position;
            assert!(at.z > -2.75 + RADIUS - DEEP && at.x < 2.75 - RADIUS + DEEP, "{speed} m/s: got to {at}");
        }
    }
}

/// A wall 0.5 m thick that starts just above a deck, so that the deck passes under it. Its near side is at z = 0.
fn wall_over_deck(world: &mut World) {
    world.add_body(&body(BodyKind::Static, Layer::World, cuboid(30.0, 3.0, 0.25), at(0.0, 3.05, -0.25), 0.0)).unwrap();
}

/// A deck takes them along to the wall and on under it. They don't walk; some jump.
#[test]
fn a_wall_stops_someone_who_is_carried() {
    for speed in [1.5, 2.0, 4.0, 6.5, 10.0] {
        // In the air, just landed, and standing when they get there.
        for jump in [Some(20), Some(70), None] {
            let mut world = World::new();
            wall_over_deck(&mut world);
            let deck = body(BodyKind::Kinematic, Layer::Hull, cuboid(4.0, 0.2, 60.0), at(0.0, -0.2, 0.0), 1e5);
            let deck = world.add_body(&deck).unwrap();
            let from = 1.0 + speed;
            let id = person(&mut world, 0.0, 0.0, from);
            for tick in 1..=240 {
                input(&mut world, id, DVec3::ZERO, jump == Some(tick - 1));
                world.move_kinematic(deck, at(0.0, -0.2, -speed * f64::from(tick) * DT)).unwrap();
                world.step().unwrap();
                let z = world.character(id).unwrap().position.z;
                assert!(z > RADIUS - DEEP, "{speed} m/s, jump {jump:?}: got to {z} after {tick} steps");
            }
            assert!(world.character(id).unwrap().position.z < RADIUS + 0.7, "{speed} m/s: never got there");
        }
    }
}

/// A hull 1 m thick comes along a dock. She pushes people who stand, walk against her, or are in the air.
#[test]
fn a_moving_hull_takes_people_along() {
    for speed in [1.0, 2.0, 4.0, 10.0] {
        for (walk, jumps) in [(0.0, false), (0.0, true), (-1.4, false), (1.4, false)] {
            let mut world = World::new();
            world.add_body(&floor()).unwrap();
            let hull = body(BodyKind::Kinematic, Layer::Hull, cuboid(5.0, 2.0, 0.5), at(0.0, 2.05, -2.0), 1e5);
            let hull = world.add_body(&hull).unwrap();
            let id = person(&mut world, 0.0, 0.0, 0.0);
            for tick in 1..=240 {
                input(&mut world, id, DVec3::new(0.0, 0.0, walk), jumps);
                let z = -2.0 + speed * f64::from(tick) * DT;
                world.move_kinematic(hull, at(0.0, 2.05, z)).unwrap();
                world.step().unwrap();
                let person = world.character(id).unwrap().position;
                let gap = person.z - z - 0.5 - RADIUS;
                assert!(gap > -DEEP, "{speed} m/s, walking {walk}, jumps {jumps}: {gap} m after {tick} steps");
                assert!(gap < 4.0 && person.y < 1.0, "{speed} m/s, walking {walk}, jumps {jumps}: thrown to {person}");
            }
        }
    }
}

/// On a ladder that a ship takes along to a wall.
#[test]
fn a_wall_stops_someone_on_a_ladder() {
    for speed in [1.5, 2.0, 4.0, 6.5, 10.0] {
        for climb in [0.0, 1.0] {
            let mut world = World::new();
            wall_over_deck(&mut world);
            let deck = body(BodyKind::Kinematic, Layer::Hull, cuboid(4.0, 0.2, 60.0), at(0.0, -0.2, 0.0), 1e5);
            let deck = world.add_body(&deck).unwrap();
            let from = 1.0 + speed;
            let foot = DVec3::new(0.0, 0.2, from);
            let ladder = LadderDesc { bottom: foot, top: foot + DVec3::Y * 4.0, facing: DVec3::Z, width: 0.6 };
            world.add_ladder(deck, &ladder).unwrap();
            let id = person(&mut world, 0.0, 0.0, from + RADIUS + 0.1);
            let mut held = false;
            for tick in 1..=240 {
                // Up at first, because nobody takes hold just to stay.
                let climb = CharacterInput { climb: Some(if tick < 40 { 1.0 } else { climb }), ..Default::default() };
                world.set_character_input(id, climb).unwrap();
                world.move_kinematic(deck, at(0.0, -0.2, -speed * f64::from(tick) * DT)).unwrap();
                world.step().unwrap();
                let person = world.character(id).unwrap();
                held |= person.ladder.is_some();
                let z = person.position.z;
                assert!(z > RADIUS - DEEP, "{speed} m/s, {climb:?}: got to {z} after {tick} steps");
            }
            assert!(held, "{speed} m/s: never held the ladder");
        }
    }
}

/// A hull comes from the side to someone on a ladder that stands still.
#[test]
fn a_moving_hull_takes_people_off_a_ladder() {
    for speed in [1.0, 2.0, 4.0, 10.0] {
        for climb in [0.0, 1.0] {
            let mut world = World::new();
            let ground = world.add_body(&floor()).unwrap();
            let foot = DVec3::ZERO;
            let ladder = LadderDesc { bottom: foot, top: DVec3::Y * 4.0, facing: DVec3::Z, width: 0.6 };
            world.add_ladder(ground, &ladder).unwrap();
            let start = -1.5 - speed;
            let hull = body(BodyKind::Kinematic, Layer::Hull, cuboid(0.5, 4.0, 5.0), at(start, 4.05, 0.0), 1e5);
            let hull = world.add_body(&hull).unwrap();
            let id = person(&mut world, 0.0, 0.0, RADIUS + 0.1);
            let mut held = false;
            for tick in 1..=240 {
                // Up at first, because nobody takes hold just to stay.
                let climb = CharacterInput { climb: Some(if tick < 40 { 1.0 } else { climb }), ..Default::default() };
                world.set_character_input(id, climb).unwrap();
                let x = start + speed * f64::from(tick) * DT;
                world.move_kinematic(hull, at(x, 4.05, 0.0)).unwrap();
                world.step().unwrap();
                let person = world.character(id).unwrap();
                held |= person.ladder.is_some();
                let gap = person.position.x - x - 0.5 - RADIUS;
                assert!(gap > -DEEP, "{speed} m/s, {climb:?}: {gap} m after {tick} steps");
            }
            assert!(held, "{speed} m/s: never held the ladder");
        }
    }
}

/// Loose things that are too heavy to push away stop a runner too.
#[test]
fn a_heavy_crate_stops_a_runner() {
    for speed in [4.0, 6.5, 10.0] {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let heavy = body(BodyKind::Dynamic, Layer::Prop, cuboid(5.0, 1.0, 0.25), at(0.0, 1.0, -3.0), 50_000.0);
        let heavy = world.add_body(&heavy).unwrap();
        let id = person(&mut world, 0.0, 0.0, 0.0);
        input(&mut world, id, DVec3::new(0.0, 0.0, -speed), false);
        for _ in 0..300 {
            world.step().unwrap();
            let near = world.body(heavy).unwrap().pose.position.z + 0.25;
            let z = world.character(id).unwrap().position.z;
            assert!(z > near + RADIUS - 2.0 * DEEP, "{speed} m/s: {} m into it", near + RADIUS - z);
        }
    }
}

/// Falling along or onto a wall that leans.
#[test]
fn a_leaning_wall_stops_people() {
    for lean in [-35.0f64, -20.0, 20.0, 40.0] {
        for speed in [0.0, 4.0, 10.0] {
            let mut world = World::new();
            world.add_body(&floor()).unwrap();
            let rotation = DQuat::from_rotation_x(lean.to_radians());
            let pose = Pose { position: DVec3::new(0.0, 3.0, -4.0), rotation };
            world.add_body(&body(BodyKind::Static, Layer::World, cuboid(30.0, 5.0, 0.25), pose, 0.0)).unwrap();
            let id = person(&mut world, 0.0, if lean < 0.0 { 6.0 } else { 0.0 }, 0.5);
            input(&mut world, id, DVec3::new(0.0, 0.0, -speed), false);
            for tick in 0..300 {
                world.step().unwrap();
                let feet = world.character(id).unwrap().position;
                // The ends of the capsule, seen from the wall.
                for middle in [RADIUS, 1.8 - RADIUS] {
                    let at = pose.point_to_local(feet + DVec3::Y * middle);
                    let through = at.y.abs() < 5.0 && at.z < 0.25 + RADIUS - 3.0 * DEEP;
                    assert!(!through, "leaning {lean}, {speed} m/s: {at} after {tick} steps");
                }
            }
        }
    }
}

/// Walls keep people out at once, but a heavy crate still shoves them bit by bit, on a slope too.
#[test]
fn a_heavy_crate_throws_nobody_downhill() {
    let mut worst = Vec::new();
    for degrees in [0.0f64, 5.0, 10.0, 20.0] {
        for (mass, away, speed) in [(2_000.0, 0.35, 0.0), (2_000.0, 0.5, 0.0), (1_000.0, 2.0, 10.0)] {
            // The slope falls towards +x.
            let rotation = DQuat::from_rotation_z(-degrees.to_radians());
            let on_slope = |along: f64, up: f64| rotation * DVec3::new(along, up, 0.0);
            let slope = Pose { position: on_slope(0.0, -0.5), rotation };
            let mut world = World::new();
            world.add_body(&body(BodyKind::Static, Layer::World, cuboid(50.0, 0.5, 50.0), slope, 0.0)).unwrap();
            // The round end of the capsule touches the slope, so the feet hang a little above it.
            let lift = RADIUS * (1.0 / degrees.to_radians().cos() - 1.0);
            let id = person(&mut world, 0.0, lift, 0.0);
            (0..30).for_each(|_| world.step().unwrap());
            let pose = Pose { position: on_slope(-away, 0.81), rotation };
            let mut heavy = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.8, 0.8), pose, mass);
            heavy.motion.linear = on_slope(speed, 0.0);
            world.add_body(&heavy).unwrap();
            let (mut before, mut most) = (world.character(id).unwrap().position, 0.0f64);
            for _ in 0..120 {
                world.step().unwrap();
                let now = world.character(id).unwrap().position;
                most = most.max((now - before).length());
                before = now;
            }
            println!("{degrees} degrees, {mass} kg from {away} m at {speed} m/s: {most:.3} m in a step");
            worst.push((most, degrees, mass, away));
        }
    }
    // 0.15 m sideways is the limit. Then they go down to the slope, further the steeper it is.
    let bad: Vec<_> = worst.into_iter().filter(|(most, degrees, ..)| *most > 0.155 + 0.008 * degrees).collect();
    assert!(bad.is_empty(), "{bad:?}");
}
