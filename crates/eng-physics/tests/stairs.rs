//! Walking down stairs of up to 50 degrees, with every foot on the ground.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

/// Twelve steps down towards +z from a floor, on a deck. They walk down once from a place and at a time
/// that depend on `case`, crouched in every third. Returns the steps off the ground, the jumps that didn't happen, and how far
/// they went sideways, metres.
fn down(rise: f64, tread: f64, roll: f64, jumps: bool, case: u64) -> (u32, u32, f64, f64) {
    let mut dice = Dice::new(case);
    let v = DVec3::new;
    let mut solid =
        vec![(v(-3.0, -0.2, -4.0), v(3.0, 0.0, 0.0)), (v(-3.0, -12.0 * rise - 0.2, 0.0), v(3.0, -12.0 * rise, 8.0))];
    for i in 0..11 {
        let i = f64::from(i);
        solid.push((v(-3.0, -12.0 * rise, i * tread), v(3.0, -(i + 1.0) * rise, (i + 1.0) * tread)));
    }
    let mut world = World::new();
    let mut time = dice.between(0.0, 70.0);
    let mut deck = boxes(BodyKind::Kinematic, Layer::Hull, &solid);
    let place = |time| if roll > 0.0 { rocking(time, roll) } else { Pose::IDENTITY };
    deck.pose = place(time);
    let start = v(dice.between(-0.5, 0.5), 0.0, dice.between(-1.5, -0.5));
    let position = deck.pose.point_to_world(start);
    let deck = world.add_body(&deck).unwrap();
    let who = world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap();
    let (mut off, mut lost, mut last) = (0, 0, start);
    let height = case.is_multiple_of(3).then_some(1.1);
    let mut wait = 60;
    let mut deepest = f64::MIN;
    while last.z < 12.0 * tread + 1.0 {
        time += DT;
        wait -= 1;
        let grounded = world.character(who).unwrap().grounded;
        let jump = jumps && wait < 0 && last.z > 0.0 && last.z < 10.0 * tread;
        world.set_character_input(who, CharacterInput { walk: DVec3::Z * 1.4, jump, height, climb: None }).unwrap();
        world.move_kinematic(deck, place(time)).unwrap();
        world.step().unwrap();
        let state = world.character(who).unwrap();
        let feet = world.body(deck).unwrap().pose.point_to_local(state.position);
        if jump {
            // Down steep stairs a jump lasts for more than a second.
            wait = 90 + dice.between(0.0, 30.0) as i32;
            lost += u32::from(!grounded || feet.y < last.y + 0.03);
        } else if !jumps {
            off += u32::from(!state.grounded);
        }
        assert!(feet.distance(last) < 0.32, "case {case}: from {last} to {feet}");
        last = feet;
        deepest = deepest.max(depth(&solid, feet, state.height, 0.3));
        assert!(wait > -2000, "case {case}: stuck at {feet}");
    }
    (off, lost, (last.x - start.x).abs(), deepest)
}

#[test]
fn walking_down_stairs() {
    let ordinary = [(0.15, 0.30), (0.18, 0.28), (0.20, 0.30)];
    let steep = [(0.22, 0.22), (0.25, 0.25), (0.28, 0.30), (0.30, 0.30), (0.30, 0.25)];
    for (rise, tread) in ordinary.into_iter().chain(steep) {
        for roll in [0.0, 15.0] {
            let runs = many(60, |case| {
                let (off, _, aside, deep) = down(rise, tread, roll, false, case);
                let (_, lost, ..) = down(rise, tread, roll, true, case);
                (off, lost, aside, deep)
            });
            let off: u32 = runs.iter().map(|r| r.0).sum();
            let lost: u32 = runs.iter().map(|r| r.1).sum();
            let aside = runs.iter().map(|r| r.2).fold(0.0, f64::max);
            let deep = runs.iter().map(|r| r.3).fold(f64::MIN, f64::max);
            println!(
                "{rise}/{tread} m, roll {roll}: {off} steps off the ground, {lost} jumps lost, {aside:.2} m aside, {deep:.3} m deep"
            );
            assert!(off == 0 && deep < 0.07 && aside < 0.2);
            assert_eq!(lost, 0);
        }
    }
}

/// Ledges higher than a step are fallen from, not stepped off with a jerk.
#[test]
fn high_ledges() {
    let v = DVec3::new;
    for speed in [0.5, 1.4] {
        for high in [0.3, 0.35, 0.4, 0.45, 0.6] {
            let mut world = World::new();
            let solid = [(v(-3.0, -2.0, -4.0), v(3.0, 0.0, 0.0)), (v(-3.0, -2.0, 0.0), v(3.0, -high, 9.0))];
            world.add_body(&boxes(BodyKind::Static, Layer::World, &solid)).unwrap();
            let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: v(0.0, 0.0, -0.5) };
            let who = world.add_character(&desc).unwrap();
            let input = CharacterInput { walk: DVec3::Z * speed, ..Default::default() };
            world.set_character_input(who, input).unwrap();
            let (mut last, mut most, mut off) = (0.0, 0.0f64, 0);
            for _ in 0..200 {
                world.step().unwrap();
                let state = world.character(who).unwrap();
                most = most.max(last - state.position.y);
                off += u32::from(!state.grounded);
                last = state.position.y;
            }
            println!("{high} m at {speed} m/s: {most:.3} m at most in a step, {off} steps off the ground");
            assert!((last + high).abs() < 0.01, "still at {last}");
            assert!(most < 0.13 && (high > 0.3 || off == 0) && (high < 0.4 || (off > 5 && most < 0.06)));
        }
    }
}
