//! How far people walk, as pictures and footsteps see it, in a real world.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

fn person(world: &mut World, position: DVec3, walk: f64) -> CharacterId {
    let who = world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap();
    tell(world, who, walk, false);
    who
}

fn tell(world: &mut World, who: CharacterId, walk: f64, jump: bool) {
    world.set_character_input(who, CharacterInput { walk: DVec3::X * walk, jump, ..Default::default() }).unwrap();
}

fn fixed(world: &mut World, shape: Shape, pose: Pose) {
    world.add_body(&body(BodyKind::Static, Layer::World, shape, pose, 0.0)).unwrap();
}

#[test]
fn planks_and_stairs_are_walked_like_one_floor() {
    for plank in [0.1, 0.3, 40.0] {
        for rise in [0.0, 0.2] {
            if rise > 0.0 && plank != 0.3 {
                continue;
            }
            let mut world = World::new();
            for i in 0..(40.0 / plank) as i32 {
                // Up for ten steps, down again, and flat after that.
                let top = rise * f64::from((10 - (i - 20).abs()).max(0));
                let x = (f64::from(i) + 0.5) * plank - 2.0;
                fixed(&mut world, cuboid(plank as f32 / 2.0, 2.5, 1.0), at(x, top - 2.5, 0.0));
            }
            let who = person(&mut world, DVec3::ZERO, 1.5);
            let start = world.character(who).unwrap().stride.distance;
            let mut stops = 0;
            let mut before = false;
            for _ in 0..ticks(8.0) {
                world.step().unwrap();
                let walking = world.character(who).unwrap().stride.walking;
                stops += u32::from(before && !walking);
                before = walking;
            }
            let end = world.character(who).unwrap();
            let (level, up) = (end.position.x, 20.0 * rise);
            println!(
                "planks {plank}, rise {rise}: {:.2} m over {level:.2} m, {stops} stops",
                end.stride.distance - start
            );
            let least = if rise > 0.0 { 0.9 * level } else { level - 0.05 };
            let walked = end.stride.distance - start;
            assert!(walked > least && walked < level + up + 0.05, "{end:?}");
            assert!(stops <= u32::from(rise > 0.0) * 2, "{stops}");
        }
    }
}

#[test]
fn a_moving_deck_carries_people_without_a_step() {
    for walk in [0.0, 1.5] {
        let mut world = World::new();
        let deck = body(BodyKind::Kinematic, Layer::Hull, cuboid(30.0, 0.5, 5.0), at(0.0, -0.5, 0.0), 1e5);
        let deck = world.add_body(&deck).unwrap();
        let who = person(&mut world, DVec3::X * -10.0, 0.0);
        let mut start = Stride::default();
        for i in 0..600u32 {
            let t = f64::from(i + 1) * DT;
            let position = DVec3::new(6.0 * t, -0.5 + 0.5 * (t * 0.8).sin(), 0.0);
            let rotation = DQuat::from_rotation_y(0.05 * t) * DQuat::from_rotation_z(0.1 * (t * 0.9).sin());
            world.move_kinematic(deck, Pose { position, rotation }).unwrap();
            // The deck gets going at once, so feet slip at first.
            if i == 120 {
                start = world.character(who).unwrap().stride;
                tell(&mut world, who, walk, false);
            }
            world.step().unwrap();
        }
        let walked = world.character(who).unwrap().stride.distance - start.distance;
        println!("told to walk at {walk}: {walked:.2} m in 8 s");
        assert!((walked - 8.0 * walk).abs() < 0.3, "{walked}");
    }
}

#[test]
fn slides_falls_and_jumps_are_not_walked() {
    let mut world = World::new();
    let rotation = DQuat::from_rotation_z(-60f64.to_radians());
    fixed(&mut world, cuboid(20.0, 0.1, 5.0), Pose { position: DVec3::new(-10.0, 17.32, 0.0), rotation });
    let slides = person(&mut world, DVec3::new(-18.0, 32.5, 0.0), 1.4);
    let start = world.character(slides).unwrap().stride.distance;
    (0..ticks(2.0)).for_each(|_| world.step().unwrap());
    let slid = world.character(slides).unwrap();
    assert!(slid.position.y < 30.0 && slid.stride.distance - start < 0.1, "{slid:?}");

    let mut world = World::new();
    fixed(&mut world, cuboid(40.0, 0.5, 5.0), at(0.0, -0.5, 0.0));
    let who = person(&mut world, DVec3::ZERO, 1.5);
    let start = world.character(who).unwrap().stride;
    let mut air = 0.0;
    for i in 0..ticks(4.0) {
        tell(&mut world, who, 1.5, i == ticks(2.0));
        let before = world.character(who).unwrap();
        world.step().unwrap();
        let now = world.character(who).unwrap();
        if !(before.grounded && now.grounded) {
            air += now.position.x - before.position.x;
            assert_eq!(before.stride.distance, now.stride.distance);
        }
        assert!(i < 30 || now.stride.walking, "still walking in the air");
    }
    let end = world.character(who).unwrap();
    let walked = end.stride.distance - start.distance;
    println!("{:.2} m, {air:.2} m of them in the air, {walked:.2} m walked", end.position.x);
    assert!(air > 0.3 && (end.position.x - air - walked).abs() < 0.05, "{end:?}");
    let steps = end.stride.footfalls() - start.footfalls();
    assert!((7..=8).contains(&steps), "{steps} for 5 m in steps of 63 cm");
}

/// They get stopped, and slide along a wall they walk into at an angle. Only the way they really go counts.
#[test]
fn a_wall_stops_the_steps_and_a_slanting_way_goes_on_along_it() {
    for (degrees, still) in [(0.0, true), (40.0, false)] {
        let mut world = World::new();
        fixed(&mut world, cuboid(20.0, 0.5, 20.0), at(0.0, -0.5, 0.0));
        let rotation = DQuat::from_rotation_y(f64::to_radians(degrees));
        fixed(&mut world, cuboid(0.2, 1.5, 15.0), Pose { position: DVec3::new(2.0, 1.5, 0.0), rotation });
        let who = person(&mut world, DVec3::ZERO, 1.5);
        (0..ticks(3.0)).for_each(|_| world.step().unwrap());
        let start = world.character(who).unwrap();
        let (mut went, mut last, mut changes) = (0.0, start.clone(), 0);
        for _ in 0..ticks(3.0) {
            world.step().unwrap();
            let now = world.character(who).unwrap();
            went += now.position.distance(last.position);
            changes += u32::from(now.stride.walking != last.stride.walking);
            last = now;
        }
        let walked = last.stride.distance - start.stride.distance;
        println!("wall at {degrees} degrees: went {went:.3} m, {walked:.3} m walked, {changes} changes");
        assert!(changes == 0 && last.stride.walking != still, "{last:?}");
        assert!(if still { walked == 0.0 } else { walked > 1.0 && (walked - went).abs() < 0.02 }, "{walked}");
    }
}
