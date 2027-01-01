//! A cart on four wheels that something strikes while it rolls: section 5 of
//! `docs/research/breaking/expected-wall.md`, written before the code.

mod common;
#[path = "common/walls.rs"]
mod walls;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::blows::{Blow, Outcome};
use eng_sim::*;
use std::fmt::Write;
use walls::*;

const SPEED: f64 = 3.0;
const WHEEL: f64 = 0.3;
const WEIGHS: f64 = 200.0;
/// How high the middle of its bed is, and half its sizes, m.
const UP: f64 = 0.45;
const BED: DVec3 = DVec3::new(0.9, 0.067, 0.44);
const BOARD: DVec3 = DVec3::new(0.5, 0.1, 0.015);

/// It rolls towards +x, with a board on its front or on its side towards +z. Each wheel turns on a block of its own.
fn list(is_front: bool) -> String {
    let (mut pieces, mut holds) = (String::new(), String::new());
    let mut piece = |name: &str, at: DVec3, half: DVec3, grain: &str| {
        writeln!(
            pieces,
            "(name: {name:?}, of: \"oak\", solid: [((position: ({}, {}, {}), rotation: (0, 0, 0, 1)), \
             Box(half: ({}, {}, {})))], grain: Some({grain})),",
            at.x, at.y, at.z, half.x, half.y, half.z
        )
        .unwrap();
    };
    let mut hold = |a: &str, at: DVec3, way: &str, holds_with: f64| {
        writeln!(
            holds,
            "(a: {a:?}, b: \"bed\", by: \"nails\", at: ({}, {}, {}), toward: {way}, area: 0.005, pull: {holds_with}, \
             slide: {holds_with}),",
            at.x, at.y, at.z
        )
        .unwrap();
    };
    piece("bed", DVec3::ZERO, BED, "(1, 0, 0)");
    for (i, (x, z)) in [(0.65, 1.0), (0.65, -1.0), (-0.65, 1.0), (-0.65, -1.0)].into_iter().enumerate() {
        let name = format!("block/{i}");
        piece(&name, DVec3::new(x, -BED.y - 0.05, z * 0.42), DVec3::new(0.05, 0.05, 0.05), "(0, 1, 0)");
        hold(&name, DVec3::new(x, -BED.y, z * 0.42), "(0, 1, 0)", 20_000.0);
    }
    if is_front {
        let (at, half) = (DVec3::new(BED.x + BOARD.z, 0.0, 0.0), DVec3::new(BOARD.z, BOARD.y, BOARD.x));
        piece("board", at, half, "(0, 0, 1)");
        for z in [-0.35, 0.35] {
            hold("board", DVec3::new(BED.x, 0.0, z), "(-1, 0, 0)", 1000.0);
        }
    } else {
        piece("board", DVec3::new(0.0, 0.0, BED.z + BOARD.z), BOARD, "(1, 0, 0)");
        for x in [-0.4, 0.4] {
            hold("board", DVec3::new(x, 0.0, BED.z), "(0, 0, -1)", 1000.0);
        }
    }
    format!("(pieces: [{pieces}], fastenings: [{holds}])")
}

fn wheel_name(i: usize) -> String {
    format!("wheel {i}")
}

/// It is called `it`, and stands where its wheels just touch the field.
fn cart(test: &str, is_front: bool) -> Sim {
    let pose = Pose { position: DVec3::new(-20.0, UP, 10.0), ..PLACE };
    let mut sim = stand_with(&format!("cart-{test}"), &list(is_front), pose, |scene| {
        let motion = Motion { linear: DVec3::X * SPEED, ..Motion::default() };
        let layer = scene.objects[1].body.layer;
        let it = scene.objects.last_mut().unwrap();
        (it.body.kind, it.body.layer, it.body.motion) = (BodyKind::Dynamic, layer, motion);
        for i in 0..4 {
            let place = DVec3::new(if i < 2 { 0.65 } else { -0.65 }, WHEEL - UP, if i % 2 == 0 { 0.55 } else { -0.55 });
            let mut wheel = Object { name: wheel_name(i), ..scene.objects[1].clone() };
            let round = (0..48).map(|k| {
                let (y, x) = (f64::from(k % 24) * std::f64::consts::TAU / 24.0).sin_cos();
                DVec3::new(x * WHEEL, y * WHEEL, if k < 24 { -0.05 } else { 0.05 }).as_vec3()
            });
            wheel.body.shape = Shape::Hull { points: round.collect() };
            wheel.body.mass = 10.0;
            wheel.body.pose = Pose { position: pose.position + place, ..pose };
            wheel.body.motion = Motion { angular: DVec3::NEG_Z * SPEED / WHEEL, ..motion };
            scene.objects.push(wheel);
            scene.joints.push(Joint {
                name: format!("axle {i}"),
                a: "it".into(),
                b: wheel_name(i).as_str().into(),
                at: place,
                kind: Tie::Hinge { axis: DVec3::Z, limits: None },
                grip: 0.0,
                drive: Turns::Off,
                effort: 0.0,
                strength: None,
                touch: None,
                made: None,
            });
        }
    });
    let weighs = state(&sim, "it").mass.unwrap() + 40.0;
    assert!((weighs - WEIGHS).abs() < 3.0, "{weighs} kg");
    steps(&mut sim, 30);
    sim
}

/// Of the cart, its board and its wheels, in kg m/s.
fn momentum(sim: &Sim) -> DVec3 {
    let all = loose(sim).into_iter().chain((0..4).map(wheel_name)).chain(["it".to_string()]);
    all.map(|name| state(sim, &name)).map(|one| one.motion.linear * one.mass.unwrap()).sum()
}

/// After 10 s the wheels are on, turn as fast as it rolls, and it goes as straight as before.
fn rolls_on(sim: &mut Sim, name: &str) {
    steps(sim, 600);
    let frame = sim.frame();
    assert_eq!(frame.joints.len(), 4, "{name}: {:?}", frame.broken);
    let pose = |whose: Name| frame.object(whose).unwrap().value;
    for tie in frame.joints.iter() {
        let [a, b] = tie.ends.map(|(whose, place)| pose(whose).point_to_world(place.position));
        assert!(a.distance(b) < 0.01, "{name}: {} is {} m apart", tie.text, a.distance(b));
    }
    let it = state(sim, "it");
    let speed = it.motion.linear;
    println!("{name}: after 10 s at {} with {speed}", it.pose.position);
    assert!(speed.x > 0.0 && (speed.z / speed.x).abs() < 5f64.to_radians().tan(), "{name}: it turned: {speed}");
    for i in 0..4 {
        let turns = state(sim, &wheel_name(i)).motion.angular.dot(it.pose.rotation * DVec3::NEG_Z) * WHEEL;
        assert!((turns / speed.length() - 1.0).abs() < 0.05, "{name}: wheel {i} goes {turns} m/s of {speed}");
    }
}

#[test]
fn a_board_that_is_taken_off_keeps_the_speed() {
    for is_front in [false, true] {
        let mut sim = cart(&format!("off-{is_front}"), is_front);
        let mut other = cart(&format!("on-{is_front}"), is_front);
        let pieces = vec!["board".to_string()];
        let event = Event::LetGo { at: sim.time(), object: "it".into(), pieces, between: vec![] };
        assert_eq!(order(&mut sim, vec![event]), [Answer::Done]);
        steps(&mut other, 1);
        let board = loose(&sim).remove(0);
        let [now, before] = [&sim, &other].map(|sim| state(sim, "it").motion.linear);
        println!("{now} with the board on {before}");
        assert!(now.distance(before) < 1e-3, "{now} and {before}");
        let speed = state(&sim, &board).motion.linear;
        assert!((speed.x - before.x).abs() < 1e-3, "{speed} and {before}");
        rolls_on(&mut sim, "taken off");
    }
}

#[test]
fn a_ball_through_its_board_hardly_slows_a_cart() {
    for is_front in [false, true] {
        let name = if is_front { "from the front" } else { "from the side" };
        let mut sim = cart(&format!("ball-{is_front}"), is_front);
        let at = sim.time();
        let (from, way) = if is_front {
            (DVec3::new(BED.x + 2.0, 0.085, 0.0), DVec3::NEG_X)
        } else {
            (DVec3::new(0.0, 0.085, BED.z + 2.0), DVec3::NEG_Z)
        };
        let event = launch_of(at, from + DVec3::Y * 0.1, way * 320.0, 5.0);
        order(&mut sim, vec![event]);
        steps(&mut sim, 1);
        let before = ball_at(&sim);
        steps(&mut sim, 1);
        let left = (ball_at(&sim) - before).dot(way) / DT;
        let speed = state(&sim, "it").motion.linear;
        println!("{name}: {left:.1} m/s left, the cart has {speed}, {} things are loose", loose(&sim).len());
        assert!((305.0..=312.0).contains(&left), "{name}: {left}");
        if is_front {
            assert!((SPEED - 0.35..=SPEED + 0.01).contains(&speed.x), "{name}: {speed}");
        } else {
            assert!((2.9..=3.05).contains(&speed.x) && speed.z.abs() <= 0.3, "{name}: {speed}");
        }
        assert!(!loose(&sim).is_empty(), "{name}: the board is whole");
        rolls_on(&mut sim, name);
        for bit in loose(&sim) {
            let Motion { linear, angular } = state(&sim, &bit).motion;
            assert!(linear.length() < 0.01 && angular.length() < 0.05, "{name}: {bit} moves with {linear}, {angular}");
        }
    }
}

fn sledge(way: DVec3, edge: DVec3) -> Blow {
    Blow { velocity: way * 10.0, mass: 5.0, wide: 0.06, blunt: 1.0, edge, high: 0.0 }
}

#[test]
fn a_sledge_cant_stop_a_cart() {
    let mut sim = cart("sledge", true);
    let mut other = cart("sledge-none", true);
    let place = DVec3::new(BED.x + 2.0 * BOARD.z, 0.0, 0.0);
    let outcome = strike(&mut sim, place, sledge(DVec3::NEG_X, DVec3::Y));
    steps(&mut other, 1);
    let [now, before] = [&sim, &other].map(momentum);
    let gave = (sledge(DVec3::NEG_X, DVec3::Y).velocity - outcome.velocity) * 5.0;
    println!("the sledge gave {gave}, and cart and board got {}", now - before);
    assert!((now - before - gave).length() < 1e-6 * before.length().max(600.0) + 1e-2, "{now}, {before} and {gave}");
    let slows = state(&other, "it").motion.linear.x - state(&sim, "it").motion.linear.x;
    println!("it slows by {slows}");
    assert!((0.0..=0.27).contains(&slows), "{slows}");
    rolls_on(&mut sim, "sledge");
}

/// Wheels aren't left out: what holds one can be struck off, and then only that one goes.
#[test]
fn only_the_wheel_that_is_struck_comes_off() {
    let mut sim = cart("wheel", false);
    let place = DVec3::new(0.7, -BED.y - 0.05, 0.42);
    let hard = Blow { velocity: DVec3::NEG_X * 20.0, mass: 20.0, ..sledge(DVec3::NEG_X, DVec3::Y) };
    strike(&mut sim, place, hard);
    steps(&mut sim, 1);
    let holders = |sim: &Sim| {
        let frame = sim.frame();
        let held = frame.joints.iter().map(|tie| (tie.text.clone(), tie.ends[0].0 == it()));
        held.collect::<Vec<_>>()
    };
    println!("{:?}, {:?}", holders(&sim), loose(&sim));
    let on: Vec<_> = holders(&sim).into_iter().filter(|(_, is_on)| *is_on).map(|(name, _)| name).collect();
    assert_eq!(on, ["axle 1", "axle 2", "axle 3"]);
    steps(&mut sim, 300);
    let leans = state(&sim, "it").pose.rotation * DVec3::Y;
    println!("its top points to {leans}");
    assert!(leans.x > 0.02 || leans.z > 0.02, "it doesn't lean: {leans}");
}
