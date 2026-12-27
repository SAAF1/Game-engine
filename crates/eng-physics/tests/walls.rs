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
    for speed in [1.0, 2.0, 4.0, 10.0, 16.0] {
        for (walk, jumps) in [(0.0, false), (0.0, true), (-1.4, false), (1.4, false)] {
            let mut world = World::new();
            world.add_body(&floor()).unwrap();
            let hull = body(BodyKind::Kinematic, Layer::Hull, cuboid(5.0, 2.0, 0.5), at(0.0, 2.05, -2.0), 1e5);
            let hull = world.add_body(&hull).unwrap();
            let id = person(&mut world, 0.0, 0.0, 0.0);
            for tick in 1..=150 {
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
    for speed in [1.0, 2.0, 4.0, 10.0, 16.0] {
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

/// A heavy crate falls on someone who walks against a wall. Neither throws them.
#[test]
fn a_crate_throws_nobody_along_a_wall() {
    let mut worst = (0.0f64, String::new());
    for case in 0..1200u64 {
        let mut dice = Dice::new(case);
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        world.add_body(&wall()).unwrap();
        let id = person(&mut world, 0.0, 0.0, -2.4);
        // The first is one that failed.
        let first = case == 0;
        let pick = |dice: &mut Dice, fixed: f64, low: f64, high: f64| {
            let value = dice.between(low, high);
            if first { fixed } else { value }
        };
        let (x, z) = (pick(&mut dice, 0.3, -0.8, 0.8), pick(&mut dice, 0.25, -0.1, 0.9));
        let (mass, speed) = (pick(&mut dice, 1000.0, 200.0, 3000.0), pick(&mut dice, 8.0, 0.0, 12.0));
        let walk = DVec3::new(pick(&mut dice, 0.0, -1.0, 1.0), 0.0, -1.4);
        let place = at(x, 3.72, -2.45 + z);
        let mut heavy = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.5, 0.4, 0.5), place, mass);
        heavy.motion.linear = DVec3::NEG_Y * speed;
        input(&mut world, id, walk, false);
        (0..10).for_each(|_| world.step().unwrap());
        world.add_body(&heavy).unwrap();
        let mut before = world.character(id).unwrap().position;
        for tick in 0..90 {
            world.step().unwrap();
            let state = world.character(id).unwrap();
            let moved = (state.position - before) * DVec3::new(1.0, 0.0, 1.0);
            before = state.position;
            assert!(before.z > -2.75 + RADIUS - DEEP, "case {case}: {before} is in the wall after {tick} steps");
            if moved.length() > worst.0 {
                worst = (moved.length(), format!("case {case}, step {tick}, to {before}"));
            }
        }
    }
    println!("furthest sideways in a step: {} m, {}", worst.0, worst.1);
    assert!(worst.0 < 0.2, "{worst:?}");
}

/// A wall that is suddenly there lets them out bit by bit, and that is no speed of theirs.
#[test]
fn a_wall_that_appears_in_someone_does_not_throw_them() {
    for layer in [Layer::World, Layer::Hull] {
        for deep in [0.1, 0.3, 0.5, 0.8] {
            for walk in [0.0, -1.4, 1.4] {
                let mut world = World::new();
                world.add_body(&floor()).unwrap();
                let id = person(&mut world, 0.0, 0.0, 0.0);
                input(&mut world, id, DVec3::new(0.0, 0.0, walk), false);
                (0..5).for_each(|_| world.step().unwrap());
                let mut before = world.character(id).unwrap().position;
                let front = before.z - RADIUS + deep;
                let wall = body(BodyKind::Static, layer, cuboid(10.0, 3.0, 2.0), at(0.0, 3.0, front - 2.0), 0.0);
                world.add_body(&wall).unwrap();
                for tick in 0..60 {
                    world.step().unwrap();
                    let state = world.character(id).unwrap();
                    let (moved, speed) = ((state.position - before).length(), state.velocity.length());
                    before = state.position;
                    let what = format!("{layer:?}, {deep} m deep, walking {walk}, step {tick}");
                    assert!(moved < 0.2 && speed < 1.5, "{what}: moved {moved} m, at {speed} m/s");
                }
                assert!(before.z > front + RADIUS - DEEP, "{layer:?}, {deep} m deep, walking {walk}: still in it");
            }
        }
    }
}

/// Carried along under a wall, or pushed by a hull, people keep touching it. They don't shake.
#[test]
fn people_do_not_shake_against_what_pushes_them() {
    for speed in [1.4, 2.0, 4.0, 6.5, 8.0] {
        for hull in [false, true] {
            let mut world = World::new();
            let moves = if hull {
                world.add_body(&floor()).unwrap();
                body(BodyKind::Kinematic, Layer::Hull, cuboid(5.0, 2.0, 0.5), at(0.0, 2.05, -1.5), 1e5)
            } else {
                wall_over_deck(&mut world);
                body(BodyKind::Kinematic, Layer::Hull, cuboid(4.0, 0.2, 60.0), at(0.0, -0.2, 0.0), 1e5)
            };
            let from = moves.pose;
            let moves = world.add_body(&moves).unwrap();
            let id = person(&mut world, 0.0, 0.0, if hull { 0.0 } else { 1.0 });
            let (mut least, mut most, mut fastest) = (f64::MAX, f64::MIN, 0.0f64);
            for tick in 1..=240 {
                let way = speed * f64::from(tick) * DT * if hull { 1.0 } else { -1.0 };
                let pose = Pose { position: from.position + DVec3::Z * way, ..from };
                world.move_kinematic(moves, pose).unwrap();
                world.step().unwrap();
                if tick > 120 {
                    let state = world.character(id).unwrap();
                    let near = if hull { pose.position.z + 0.5 } else { 0.0 };
                    let gap = state.position.z - near - RADIUS;
                    (least, most) = (least.min(gap), most.max(gap));
                    fastest = fastest.max(state.velocity.length());
                }
            }
            println!("{speed} m/s, hull {hull}: gap {least:.4} to {most:.4} m, up to {fastest:.2} m/s");
            assert!(least > -DEEP && most < 0.03 && most - least < 0.01, "{speed} m/s, hull {hull}: {least} to {most}");
            assert!(fastest < speed * 1.05, "{speed} m/s, hull {hull}: shows {fastest} m/s");
        }
    }
}

/// The same on a deck that pitches and rolls, with something as big as a hull that slides over it.
#[test]
fn people_do_not_shake_on_a_rocking_deck() {
    for roll in [0.0, 5.0, 10.0] {
        for speed in [1.5, 2.0, 5.0] {
            let mut world = World::new();
            let deck = body(BodyKind::Kinematic, Layer::Hull, cuboid(10.0, 0.5, 40.0), Pose::IDENTITY, 1e5);
            let on_deck = |time: f64, place: DVec3| {
                let deck = rocking(time, roll);
                Pose { position: deck.point_to_world(place), ..deck }
            };
            let under = DVec3::new(0.0, -0.5, 0.0);
            let deck = world.add_body(&BodyDesc { pose: on_deck(0.0, under), ..deck }).unwrap();
            let start = DVec3::new(0.0, 1.05, -21.0);
            let hull = body(BodyKind::Kinematic, Layer::Hull, cuboid(3.0, 1.0, 0.25), on_deck(0.0, start), 1e5);
            let hull = world.add_body(&hull).unwrap();
            let feet = on_deck(0.0, DVec3::new(0.0, 0.0, -20.0)).position;
            let id = person(&mut world, feet.x, feet.y, feet.z);
            for tick in 1..=420 {
                let time = f64::from(tick) * DT;
                let place = start + DVec3::Z * speed * time;
                world.move_kinematic(deck, on_deck(time, under)).unwrap();
                world.move_kinematic(hull, on_deck(time, place)).unwrap();
                world.step().unwrap();
                let state = world.character(id).unwrap();
                let what = format!("roll {roll}, {speed} m/s, step {tick}");
                assert!(state.grounded, "{what}: in the air");
                if f64::from(tick) * DT * speed > 1.0 {
                    let gap = rocking(time, roll).point_to_local(state.position).z - place.z - 0.25 - RADIUS;
                    assert!(gap.abs() < 0.005, "{what}: {gap} m off");
                }
            }
        }
    }
}

/// Things in `Layer::Prop` that the game moves: a door 10 cm thick, and carts that hit someone.
#[test]
fn doors_and_carts_push_people() {
    for (name, half) in [("door", [1.0, 1.0, 0.05]), ("cart", [0.6, 0.5, 1.0]), ("low cart", [0.6, 0.25, 1.0])] {
        for speed in [0.5, 1.0, 1.3, 1.5, 3.0, 5.0, 8.0] {
            for walk in [0.0, -1.4, 1.4] {
                let mut world = World::new();
                world.add_body(&floor()).unwrap();
                let [x, y, z] = half.map(|h: f32| f64::from(h));
                let start = at(0.1, y + 0.05, -1.0 - z);
                let shape = cuboid(half[0], half[1], half[2]);
                let pushes = world.add_body(&body(BodyKind::Kinematic, Layer::Prop, shape, start, 50.0)).unwrap();
                let id = person(&mut world, 0.0, 0.0, 0.0);
                input(&mut world, id, DVec3::new(0.0, 0.0, walk), false);
                for tick in 1..=180 {
                    let front = -1.0 + speed * f64::from(tick) * DT;
                    world.move_kinematic(pushes, at(start.position.x, start.position.y, front - z)).unwrap();
                    world.step().unwrap();
                    let feet = world.character(id).unwrap().position;
                    let gap = feet.z - front - RADIUS;
                    // Someone who goes round its side is fine.
                    let beside = (feet.x - start.position.x).abs() > x + RADIUS - DEEP;
                    let what = format!("{name} at {speed} m/s, walking {walk}, step {tick}");
                    assert!(gap > -DEEP || beside, "{what}: {gap} m, at {feet}");
                }
            }
        }
    }
}
