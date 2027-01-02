//! What holds for every wall that something strikes: sections 3, 4 and 6 of
//! `docs/research/breaking/expected-wall.md`, written before the code.

mod common;
#[path = "common/walls.rs"]
mod walls;

use common::*;
use eng_core::*;
use eng_physics::Shape;
use eng_sim::blows::{Blow, Outcome};
use eng_sim::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;
use walls::*;

/// Where balls strike, in the space of the wall, and how they come.
const PLACE_OF_BLOW: DVec3 = DVec3::new(0.0, 1.5, 0.0);
const FAST: DVec3 = DVec3::new(0.0, 0.0, -320.0);

fn car(speed: f64) -> Blow {
    Blow { velocity: DVec3::NEG_Z * speed, mass: 1300.0, wide: 1.8, blunt: 0.0, edge: DVec3::X, high: 0.5 }
}

/// Where the missing pieces were, in whole mm.
fn holes(sim: &Sim) -> BTreeSet<[i64; 3]> {
    sim.openings(it()).iter().map(|hole| hole.place.to_array().map(|at| (at * 1000.0).round() as i64)).collect()
}

/// How fast a ball of this mass is behind the wall. 0 if it stays.
fn left(test: &str, wall: &str, speed: f64, mass: f64) -> (f64, usize) {
    let mut sim = stand(test, wall, PLACE);
    let at = sim.time();
    order(&mut sim, vec![launch_of(at, PLACE_OF_BLOW + DVec3::Z, DVec3::NEG_Z * speed, mass)]);
    // Long enough to get there and through.
    steps(&mut sim, (1.3 / speed / DT).ceil() as usize + 2);
    let before = ball_at(&sim);
    steps(&mut sim, 1);
    // One that is stuck may still creep a little.
    let speed = (before.z - ball_at(&sim).z) / DT;
    (if speed > 0.01 { speed } else { 0.0 }, out(&sim).len())
}

#[test]
fn nothing_moves_without_a_blow() {
    let mut sim = stand("still", &Wall::brick(2).list(1.0), PLACE);
    let before = (names(&sim).len(), state(&sim, "it").pose);
    steps(&mut sim, 600);
    assert_eq!((names(&sim).len(), state(&sim, "it").pose), before);
    assert!(out(&sim).is_empty() && sim.waiting().is_empty());
}

#[test]
fn a_miss_by_a_millimetre_changes_nothing() {
    let wall = Wall::brick(1);
    let stands = stand("missed", &wall.list(1.0), PLACE);
    let end = (wall.long / 0.225).round() * 0.225 / 2.0 - JOINT / 2.0;
    let from = DVec3::new(end + RADIUS + 0.001, 1.5, 1.0);
    let ends = [stands, stand("missed-alone", &Wall { long: 0.45, ..wall }.list(1.0), PLACE)].map(|mut sim| {
        shoot(&mut sim, from, FAST);
        steps(&mut sim, 3);
        assert!(out(&sim).is_empty());
        let scars = (0..1000).map(|piece| sim.scars(PieceName { made_in: it(), piece, stretch: 0 }).len());
        assert_eq!(scars.sum::<usize>(), 0);
        ball_at(&sim)
    });
    assert_eq!(ends[0], ends[1]);
    assert!(ends[0].z < PLACE.position.z - 5.0);
}

/// All that lies about after 10 s, and the wall itself.
#[test]
fn what_came_loose_lies_still() {
    let mut wrong = Vec::new();
    for (name, wall, is_car) in [
        ("stones", Wall::stone(), false),
        ("leaf", Wall::brick(1), false),
        ("bricks", Wall::brick(2), false),
        ("leaf-car", Wall::brick(1), true),
        ("bricks-car", Wall::brick(2), true),
    ] {
        let list = wall.list(1.0);
        // Some fly far.
        let wide =
            |scene: &mut Scenario| scene.objects[0].body.shape = Shape::Box { half: Vec3::new(300.0, 1.0, 300.0) };
        let mut sim = stand_with(&format!("lies-{name}"), &list, PLACE, wide);
        if is_car {
            strike(&mut sim, DVec3::new(0.0, 0.9, 0.0), car(20.0));
        } else {
            shoot(&mut sim, PLACE_OF_BLOW + DVec3::Z * 3.0, FAST);
        }
        steps(&mut sim, 10);
        let density = if wall.of == "brick" { 1800.0 } else { 2500.0 };
        let missing = sim.openings(it());
        let weighs = missing.iter().map(|hole| volume(&list, &sim, hole.piece) * density).sum::<f64>();
        let all = loose(&sim);
        let there = all.iter().map(|name| state(&sim, name).mass.unwrap()).sum::<f64>();
        if (there / weighs - 1.0).abs() > 1e-6 {
            wrong.push(format!("{name}: {there} kg of {weighs} are there"));
        }
        let pushed = all.iter().map(|name| state(&sim, name)).map(|one| one.motion.linear.z * one.mass.unwrap());
        println!("{name}: {} out, {} things, {:.0} Ns", missing.len(), all.len(), pushed.sum::<f64>());

        steps(&mut sim, 590);
        let states = |sim: &Sim| loose(sim).into_iter().map(|name| (state(sim, &name), name)).collect::<Vec<_>>();
        let after = states(&sim);
        for (state, which) in &after {
            let Motion { linear, angular } = state.motion;
            if linear.length() > 0.01 || angular.length() > 0.05 {
                wrong.push(format!("{name}: `{which}` still moves with {linear} and {angular}"));
            }
            // A bit may be thinner than a whole one.
            let thin = state.mass.unwrap() / density / (wall.stone.y * wall.stone.z);
            if state.center_of_mass.y < 0.3 * thin.min(wall.stone.y) {
                wrong.push(format!("{name}: `{which}` is under the ground, at {}", state.center_of_mass));
            }
            if state.center_of_mass.z > PLACE.position.z + 3.0 {
                wrong.push(format!("{name}: `{which}` is in front, at {}", state.center_of_mass));
            }
        }
        let mass = |is_behind: bool| {
            let counts = after.iter().filter(|(state, _)| !is_behind || state.center_of_mass.z < PLACE.position.z);
            counts.map(|(state, _)| state.mass.unwrap()).sum::<f64>()
        };
        println!("{name}: {:.0}% behind", 100.0 * mass(true) / mass(false));
        if mass(true) < 0.7 * mass(false) {
            wrong.push(format!("{name}: {:.0} kg of {:.0} are behind", mass(true), mass(false)));
        }
        wrong.extend(hangs_on_nothing(&list, name, &out(&sim)).map(|piece| format!("{name}: {piece} floats")));

        steps(&mut sim, 600);
        for ((before, which), (now, _)) in after.iter().zip(states(&sim)) {
            let moved = before.center_of_mass.distance(now.center_of_mass);
            if moved > 0.001 {
                wrong.push(format!("{name}: `{which}` moved {moved} m from second 10 to 20"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What was there, m3. All pieces in the list are boxes, and a broken one is cut across its longest way.
fn volume(list: &str, sim: &Sim, name: PieceName) -> f64 {
    let sizes = list.split("Box(half: (").nth(name.piece as usize + 1).unwrap().split_once(')').unwrap().0;
    let sizes: Vec<f64> = sizes.split(',').map(|half| 2.0 * half.trim().parse::<f64>().unwrap()).collect();
    let long = sizes.iter().copied().fold(0.0, f64::max);
    let mut reach = BTreeMap::from([(PieceName { stretch: 0, ..name }, (0.0, long))]);
    for broke in sim.breaks(it()).iter().filter(|broke| broke.piece.piece == name.piece) {
        let (from, to) = reach[&broke.piece];
        reach.extend([(broke.into[0], (from, broke.along)), (broke.into[1], (broke.along, to))]);
    }
    let (from, to) = reach[&name];
    sizes.iter().product::<f64>() * (to - from) / long
}

/// Pieces that are still in the wall, though no row of fastenings leads from them to the ground.
fn hangs_on_nothing(list: &str, test: &str, out: &BTreeSet<u32>) -> impl Iterator<Item = u32> {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("holds-{test}.pieces.ron"));
    std::fs::write(&path, list).unwrap();
    let list = eng_assets::PieceList::load(&path).unwrap();
    let mut held = vec![false; list.pieces.len()];
    loop {
        let before = held.clone();
        for holds in list.fastenings.iter().filter(|holds| !out.contains(&holds.a)) {
            match holds.b {
                eng_assets::HeldBy::Ground => held[holds.a as usize] = true,
                eng_assets::HeldBy::Piece(b) if !out.contains(&b) => {
                    let either = held[holds.a as usize] || held[b as usize];
                    (held[holds.a as usize], held[b as usize]) = (either, either);
                }
                _ => {}
            }
        }
        if held == before {
            break;
        }
    }
    let out = out.clone();
    (0..held.len() as u32).filter(move |piece| !held[*piece as usize] && !out.contains(piece))
}

/// A small stone in front of the wall, that only the one struck beside it holds.
#[test]
fn what_hung_only_on_a_stone_falls() {
    let list = Wall::stone().list(1.0);
    // The one in the middle of the eighth course.
    let on = DVec3::new(0.0, 7.5 * 0.21, 0.0);
    let (pieces, holds) = list.split_once("], fastenings: [").unwrap();
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("hung-on.pieces.ron");
    std::fs::write(&path, &list).unwrap();
    let read = eng_assets::PieceList::load(&path).unwrap();
    let holder = read.pieces.iter().find(|piece| piece.solid[0].0.position.distance(on - DVec3::Z * 0.1) < 1e-6);
    let at = on + DVec3::new(0.14, 0.0, 0.04);
    let small = format!(
        "(name: \"small\", of: \"stone\", solid: [((position: ({}, {}, {}), rotation: (0, 0, 0, 1)), Box(half: (0.04, 0.04, 0.04)))])",
        at.x, at.y, at.z
    );
    let hangs = format!(
        "(a: \"small\", b: {:?}, by: \"mortar\", at: ({}, {}, 0), toward: (0, 0, -1), area: 0.0064, pull: 512, slide: 704)",
        holder.unwrap().name,
        at.x,
        at.y
    );
    let mut sim = stand("hung", &format!("{pieces}{small}], fastenings: [{holds}"), PLACE);
    assert!(out(&sim).is_empty());
    drop(sim);
    let with = holds.replacen("])", &format!("{hangs}])"), 1);
    sim = stand("hung", &format!("{pieces}{small}], fastenings: [{with}"), PLACE);
    shoot(&mut sim, on + DVec3::new(-0.1, 0.0, 1.0), FAST);
    let small = |sim: &Sim| {
        let mut all = loose(sim).into_iter().map(|name| state(sim, &name));
        all.find(|state| (state.mass.unwrap() - 0.08f64.powi(3) * 2500.0).abs() < 1e-3)
    };
    let mut waited = 0;
    while out(&sim).is_empty() {
        steps(&mut sim, 1);
        waited += 1;
        assert!(waited < 10, "the ball has struck nothing");
    }
    // In the same step as the first stone, or in the next.
    if small(&sim).is_none() {
        steps(&mut sim, 1);
    }
    let first = small(&sim).expect("it came loose").center_of_mass.y;
    let fast = small(&sim).unwrap().motion.linear;
    assert!(fast.length() < 2.0 * GRAVITY * DT, "it got a push: {fast}");
    // After that it brushes the stones below.
    steps(&mut sim, 6);
    let (fell, time) = (first - small(&sim).unwrap().center_of_mass.y, 6.0 * DT);
    // Physics adds speed first and moves then, four times a step.
    let free = -fast.y * time + GRAVITY * time * (time + DT / 4.0) / 2.0;
    assert!((fell / free - 1.0).abs() < 0.02, "{fell} m instead of {free}");
}

#[test]
fn a_second_ball_through_the_hole_loses_nothing() {
    let mut sim = stand("twice", &Wall::stone().list(1.0), PLACE);
    let mut speeds = [0.0; 2].map(|_| {
        shoot(&mut sim, PLACE_OF_BLOW + DVec3::Z * 3.0, FAST);
        steps(&mut sim, 3);
        let before = ball_at(&sim);
        steps(&mut sim, 1);
        let speed = (before - ball_at(&sim)).length() / DT;
        steps(&mut sim, 300);
        (speed, out(&sim).len())
    });
    println!("{speeds:?}");
    speeds[1].0 -= 320.0;
    assert!(speeds[0].0 < 260.0 && speeds[1].0.abs() < 0.01 && speeds[0].1 == speeds[1].1, "{speeds:?}");
}

/// Also if it is saved between the blow and the fall, and on the way.
#[test]
fn it_ends_the_same_twice_and_after_a_save() {
    for (name, event) in [
        ("ball", launch_of(0.1, PLACE_OF_BLOW + DVec3::Z * 3.0, FAST, 5.0)),
        (
            "car",
            Event::Strike { at: 0.1, object: "it".into(), place: DVec3::new(0.0, 0.9, 0.0), blow: car(10.0), by: None },
        ),
    ] {
        let list = Wall::brick(2).list(1.0);
        let run = || stand_at(&format!("same-{name}"), &list, PLACE, |scene| scene.events = vec![event.clone()]);
        let ((mut one, path), (mut two, _)) = (run(), run());
        let mut saves = Vec::new();
        for step in 0..200 {
            if [5, 6, 7, 8, 9, 12, 40].contains(&step) {
                saves.push((step, one.save().unwrap()));
            }
            steps(&mut one, 1);
            steps(&mut two, 1);
        }
        assert!(!out(&one).is_empty());
        let end = one.save().unwrap();
        assert!(two.save().unwrap() == end, "{name}: twice isn't the same");
        for (step, text) in saves {
            let mut resumed = Sim::resume(&path, &text).unwrap();
            assert!(resumed.exact, "{name}: saved at step {step}");
            steps(&mut resumed.sim, 200 - step);
            assert!(resumed.sim.save().unwrap() == end, "{name}: saved at step {step}");
        }
    }
}

/// The walls are as they were if left and right change places, so only the blow has to.
#[test]
fn a_mirror_changes_nothing() {
    for (name, wall) in [("one", Wall::brick(1)), ("two", Wall::brick(2)), ("stones", Wall::stone())] {
        let blows = [car(10.0), Blow { mass: 5.0, wide: 0.112, high: 0.0, blunt: 0.056, ..car(320.0) }];
        for (i, blow) in blows.into_iter().enumerate() {
            let sides = [1.0, -1.0].map(|side| {
                let mut sim = stand(&format!("mirror-{name}"), &wall.list(1.0), PLACE);
                let came = DVec3::new(side * 1.0, 0.0, blow.velocity.z);
                let blow = Blow { velocity: came, ..blow };
                let outcome = strike(&mut sim, DVec3::new(side * 0.33, 1.13, 0.0), blow);
                steps(&mut sim, 1);
                let velocity = outcome.velocity * DVec3::new(side, 1.0, 1.0);
                let holes = holes(&sim).into_iter().map(|[x, y, z]| [x * side as i64, y, z]);
                (velocity, outcome.taken, holes.collect::<BTreeSet<_>>())
            });
            let [(a, taken, holes), (b, other, others)] = &sides;
            println!("{name} {i}: {a}, {} out", holes.len());
            assert!(!holes.is_empty() && holes == others, "{name} {i}: {holes:?} and {others:?}");
            assert!(a.distance(*b) < 1e-6 * blow.velocity.length(), "{name} {i}: {a} and {b}");
            assert!((taken / other - 1.0).abs() < 1e-6, "{name} {i}: {taken} and {other}");
        }
    }
}

#[test]
fn the_same_everywhere_and_turned() {
    let turned = DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2);
    let places = [
        PLACE,
        Pose { rotation: turned, ..PLACE },
        Pose { position: PLACE.position + DVec3::new(600.0, 0.0, 800.0), ..PLACE },
    ];
    for (i, (wall, is_car)) in
        [(Wall::brick(1), true), (Wall::brick(2), false), (Wall::stone(), false)].into_iter().enumerate()
    {
        let ends = places.map(|pose| {
            let mut sim = stand(&format!("turned-{i}"), &wall.list(1.0), pose);
            // In the step of the blow. What the bits do to each other after that is another matter.
            if is_car {
                let speed = strike(&mut sim, DVec3::new(0.1, 0.9, 0.0), car(10.0)).velocity;
                steps(&mut sim, 1);
                (speed, holes(&sim))
            } else {
                shoot(&mut sim, PLACE_OF_BLOW + DVec3::new(0.04, 0.0, 3.0), FAST);
                steps(&mut sim, 1);
                let holes = holes(&sim);
                steps(&mut sim, 2);
                let before = ball_at(&sim);
                steps(&mut sim, 1);
                (pose.rotation.inverse() * (ball_at(&sim) - before) / DT, holes)
            }
        });
        for (speed, holes) in &ends {
            println!("{i}: {speed}, {} out", holes.len());
            // A ball may go through a stone and leave it where it is.
            let it_struck = if is_car { !holes.is_empty() } else { speed.length() < FAST.length() * 0.9 };
            assert!(it_struck && *holes == ends[0].1, "{i}: {speed}, {holes:?} and {:?}", ends[0].1);
            assert!(speed.distance(ends[0].0) < 1e-3 * ends[0].0.length().max(1.0), "{i}: {speed} and {}", ends[0].0);
        }
    }
}

#[test]
fn the_order_in_the_file_doesnt_matter() {
    let list = Wall::brick(2).list(1.0);
    let backwards = {
        let (pieces, holds) = list.trim_start_matches("(pieces: [").split_once("], fastenings: [").unwrap();
        let turn = |text: &str| text.trim_end_matches("])").lines().rev().collect::<Vec<_>>().join("\n");
        format!("(pieces: [{}], fastenings: [{}])", turn(pieces), turn(holds))
    };
    for is_car in [true, false] {
        let ends = [&list, &backwards].map(|list| {
            let mut sim = stand("order", list, PLACE);
            if is_car {
                strike(&mut sim, DVec3::new(0.1, 0.9, 0.0), car(20.0));
            } else {
                shoot(&mut sim, PLACE_OF_BLOW + DVec3::new(0.04, 0.0, 3.0), FAST);
            }
            steps(&mut sim, 5);
            holes(&sim)
        });
        assert!(!ends[0].is_empty() && ends[0] == ends[1], "{ends:?}");
    }
}

/// Faster or heavier is never less, and just fast enough there is hardly anything left.
#[test]
fn harder_is_never_less() {
    let wall = Wall::brick(2).list(1.0);
    let ball = |speed: f64| left("harder", &wall, speed, 5.0).0;
    let speeds: Vec<_> = (1..=13).map(|i| f64::from(i) * 30.0).map(|speed| (speed, ball(speed))).collect();
    println!("{speeds:.1?}");
    for pair in speeds.windows(2) {
        let [(slow, before), (fast, after)] = [pair[0], pair[1]];
        assert!(after >= before - 1e-3, "{after} m/s left of {fast}, and {before} of {slow}");
        let taken = |came: f64, left: f64| came * came - left * left;
        assert!(taken(fast, after) >= taken(slow, before) * (1.0 - 1e-6), "{pair:?}");
    }
    // Where it grows most, in steps of 1 m/s.
    let steepest = speeds.windows(2).max_by(|a, b| (a[1].1 - a[0].1).total_cmp(&(b[1].1 - b[0].1))).unwrap();
    let (mut low, mut high) = (steepest[0], steepest[1]);
    while high.0 - low.0 > 1.0 {
        let middle = ((low.0 + high.0) / 2.0).round();
        let middle = (middle, ball(middle));
        if middle.1 - low.1 > high.1 - middle.1 { high = middle } else { low = middle }
    }
    println!("{low:.1?} and {high:.1?}");
    assert!(high.1 - low.1 <= 80.0, "{low:?} and {high:?}");

    let masses = [3.0, 4.0, 5.0, 7.0, 10.0].map(|mass| left("harder", &wall, 320.0, mass).0);
    println!("{masses:.1?}");
    assert!(masses.windows(2).all(|pair| pair[1] >= pair[0]), "{masses:?}");

    let thick = [1, 2, 3].map(|leaves| left("thicker", &Wall::brick(leaves).list(1.0), 320.0, 5.0).0);
    println!("{thick:.1?}");
    assert!(thick.windows(2).all(|pair| pair[1] <= pair[0]), "{thick:?}");
}

/// What all that leaves behind the wall has together: momentum along the shot, N s, and energy of motion, J. Also the
/// momentum of what flew back. Without what it gains by falling.
fn behind(wall: &str, speed: f64) -> ([f64; 2], f64) {
    const MASS: f64 = 5.0;
    let mut sim = stand("behind", wall, PLACE);
    let at = sim.time();
    order(&mut sim, vec![launch_of(at, PLACE_OF_BLOW + DVec3::Z, DVec3::NEG_Z * speed, MASS)]);
    steps(&mut sim, (1.3 / speed / DT).ceil() as usize + 2);
    let before = ball_at(&sim);
    steps(&mut sim, 1);
    let ball = (before.z - ball_at(&sim).z) / DT;
    let bricks = loose(&sim).into_iter().map(|name| state(&sim, &name));
    let bricks: Vec<_> = bricks.map(|brick| (brick.mass.unwrap(), -brick.motion.linear.z)).collect();
    let all = || bricks.iter().copied().chain([(MASS, ball)]);
    let ahead = || all().filter(|(_, speed)| *speed > 0.01);
    let back: f64 = all().filter(|(_, speed)| *speed < 0.0).map(|(mass, speed)| -mass * speed).sum();
    let energy = ahead().map(|(mass, speed)| mass * speed * speed / 2.0).sum();
    ([ahead().map(|(mass, speed)| mass * speed).sum(), energy], back)
}

/// The ball alone may come out slower after a harder shot, if it hands more to the bricks. All of them together may not.
/// Another agent wrote what physics allows before this was run: how far momentum and energy may lie below the best of any
/// slower shot, and how much they must grow over a wider span.
#[test]
fn a_harder_shot_sends_more_out_behind() {
    let wall = Wall::brick(2).list(1.0);
    let speeds: Vec<f64> = (3..=40).map(|i| f64::from(i) * 10.0).collect();
    let all: Vec<_> = speeds.iter().map(|speed| behind(&wall, *speed)).collect();
    let mut wrong = String::new();
    let mut best = [0.0_f64; 2];
    for (speed, (now, back)) in speeds.iter().zip(&all) {
        let (push, energy) = (5.0 * speed, 2.5 * speed * speed);
        println!("{speed:3}: {:6.0} of {push:4.0} N s, {:7.0} of {energy:6.0} J, {back:5.0} N s back", now[0], now[1]);
        let dips = match speed {
            ..90.0 => [0.15, 0.3],
            90.0..=180.0 => [0.08, 0.2],
            _ => [0.05, 0.1],
        };
        for (k, what) in ["momentum", "energy"].into_iter().enumerate() {
            if now[k] < best[k] * (1.0 - dips[k]) {
                writeln!(wrong, "{speed}: {what} {:.0}, but {:.0} at a slower shot", now[k], best[k]).unwrap();
            }
            best[k] = best[k].max(now[k]);
            for (times, least) in [(1.5, [1.25, 1.3]), (2.0, [1.7, 2.0])] {
                let Some(other) = speeds.iter().position(|other| *other == speed * times) else { continue };
                if *speed >= 60.0 && all[other].0[k] < now[k] * least[k] {
                    writeln!(
                        wrong,
                        "{what} from {speed} to {}: {:.0} and {:.0}",
                        speeds[other], now[k], all[other].0[k]
                    )
                    .unwrap();
                }
            }
        }
        if now[0] > (push + back) * 1.001 || now[1] > energy {
            writeln!(wrong, "{speed}: {now:?} is more than there was").unwrap();
        }
    }
    assert!(wrong.is_empty(), "\n{wrong}");
}

#[test]
fn stronger_mortar_never_lets_more_go() {
    for (name, wall) in [("one", Wall::brick(1)), ("two", Wall::brick(2)), ("stones", Wall::stone())] {
        let mortars = [0.25, 0.5, 1.0, 2.0, 4.0, 16.0];
        let balls = mortars.map(|mortar| left(&format!("mortar-{name}"), &wall.list(mortar), 320.0, 5.0).1);
        let cars = mortars.map(|mortar| {
            let mut sim = stand(&format!("mortar-{name}"), &wall.list(mortar), PLACE);
            strike(&mut sim, DVec3::new(0.0, 0.9, 0.0), car(10.0));
            steps(&mut sim, 2);
            out(&sim).len()
        });
        println!("{name}: balls {balls:?}, cars {cars:?}");
        for counts in [balls, cars] {
            assert!(counts.windows(2).all(|pair| pair[1] <= pair[0]), "{name}: {counts:?}");
        }
    }
}

#[test]
fn two_blows_of_one_step_are_both_done() {
    let places = [DVec3::new(-1.0, 0.9, 0.0), DVec3::new(0.9, 1.6, 0.0)];
    let run = |which: &[usize]| {
        let mut sim = stand("both", &Wall::brick(1).list(1.0), PLACE);
        let blow = Blow { velocity: DVec3::NEG_Z * 5.0, mass: 60.0, wide: 0.3, high: 0.3, ..car(5.0) };
        let (at, object) = (sim.time(), Whom::from("it"));
        let events =
            which.iter().map(|i| Event::Strike { at, object: object.clone(), place: places[*i], blow, by: None });
        order(&mut sim, events.collect());
        steps(&mut sim, 2);
        holes(&sim)
    };
    let (both, turned) = (run(&[0, 1]), run(&[1, 0]));
    assert_eq!(both, turned);
    let alone = [run(&[0]), run(&[1])];
    assert!(alone.iter().all(|alone| !alone.is_empty() && alone.is_subset(&both)), "{alone:?} and {both:?}");
}

/// What the blow does is the same to the bit. What the bits do to each other after that is too, but only with as many walls:
/// physics works through what touches by the numbers of the bodies, and one more wall moves those.
#[test]
fn a_second_wall_far_away_changes_no_bit() {
    let ends = [None, Some(50.0), Some(500.0)].map(|far| {
        let mut sim = stand_with("far", &Wall::brick(2).list(1.0), PLACE, |scene| {
            if let Some(far) = far {
                let mut other = Object { name: "other".into(), ..scene.objects.last().unwrap().clone() };
                other.body.pose.position.x += far;
                scene.objects.push(other);
            }
        });
        // One blow by order as well, as its answer says more.
        let outcome =
            strike(&mut sim, DVec3::new(1.2, 0.6, 0.0), Blow { mass: 100.0, wide: 0.3, high: 0.3, ..car(8.0) });
        shoot(&mut sim, PLACE_OF_BLOW + DVec3::Z * 3.0, FAST);
        steps(&mut sim, 1);
        let blow = (outcome, loose(&sim), ball_at(&sim));
        steps(&mut sim, 200);
        let bits = loose(&sim).into_iter().map(|name| state(&sim, &name)).map(|one| (one.pose, one.motion));
        (bits.collect::<Vec<_>>(), blow, sim.breaks(it()))
    });
    assert!(ends[0].0.len() > 1 && ends[0].1.0.taken > 0.0);
    assert_eq!(ends[0].1, ends[1].1);
    assert!(ends[1] == ends[2]);
}

/// Nothing asks what a material is called, only what its file says.
#[test]
fn a_made_up_material_lands_between() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("made-up-materials");
    std::fs::create_dir_all(&folder).unwrap();
    for file in std::fs::read_dir(MATERIALS).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), folder.join(file.file_name())).unwrap();
    }
    let middling = "(density: 2120, strength: (crushing: 40, bending: 5.5), toughness: (along: 67, across: 67), \
         stiffness: 26, fails: Shatters, inside: (color: (0.6, 0.5, 0.4), roughness: 0.95))";
    std::fs::write(folder.join("middling.material.ron"), middling).unwrap();
    let speeds = ["brick", "middling", "stone"].map(|of| {
        let wall = Wall { of, ..Wall::stone() };
        let materials = folder.clone();
        let mut sim =
            stand_with(&format!("of-{of}"), &wall.list(1.0), PLACE, |scene| scene.materials = Some(materials.clone()));
        shoot(&mut sim, PLACE_OF_BLOW + DVec3::Z, FAST);
        steps(&mut sim, 3);
        let before = ball_at(&sim);
        steps(&mut sim, 1);
        before.z - ball_at(&sim).z
    });
    println!("{:.1?}", speeds.map(|moved| moved / DT));
    assert!(speeds[0] > speeds[1] && speeds[1] > speeds[2], "{speeds:?}");
}

/// Planks that stand side by side without a gap, each held by four nails for every 15 cm. `rows` above each other.
fn planks(wide: f64, rows: usize) -> String {
    let (mut pieces, mut nails) = (String::new(), String::new());
    let high = 1.2 / rows as f64;
    for (i, row) in (0..(1.2 / wide).round() as usize).flat_map(|i| (0..rows).map(move |row| (i, row))) {
        let (name, x) = (format!("plank/{i}/{row}"), (i as f64 + 0.5) * wide - 0.6);
        let (y, half) = ((row as f64 + 0.5) * high + 0.1, DVec3::new(wide, high, 0.025) / 2.0);
        writeln!(
            pieces,
            "(name: {name:?}, of: \"pine\", solid: [((position: ({x}, {y}, -0.0125), rotation: (0, 0, 0, 1)), \
             Box(half: ({}, {}, {})))], grain: Some((0, 1, 0))),",
            half.x, half.y, half.z
        )
        .unwrap();
        for side in [-1.0, 1.0] {
            let (at, holds) = (y + side * (half.y - 0.05), 2000.0 * wide / 0.15);
            writeln!(
                nails,
                "(a: {name:?}, b: \"ground\", by: \"nails\", at: ({x}, {at}, -0.025), toward: (0, 0, -1), area: {}, \
                 pull: {holds}, slide: {holds}),",
                0.03 * wide
            )
            .unwrap();
        }
    }
    format!("(pieces: [{pieces}], fastenings: [{nails}])")
}

/// The one case that differs by more than it should, and by how much at most, so that it doesn't get worse: whether the
/// edge of the striker just catches one more plank or not.
const KNOWN: (&str, f64, f64) = ("1 cm along", 8.0, 0.11);

/// However something is cut into pieces, it takes about as much.
#[test]
fn the_sharing_hardly_matters() {
    let taken = |name: &str, list: &str, x: f64, blow: Blow| -> Outcome {
        strike(&mut stand(&format!("shared-{name}"), list, PLACE), DVec3::new(x, 0.7, 0.0), blow)
    };
    let mut wrong = Vec::new();
    for speed in [4.0, 8.0, 16.0] {
        let blow = Blow { mass: 200.0, wide: 1.2, high: 0.3, ..car(speed) };
        let (one, eight) = (planks(1.2, 1), planks(0.15, 1));
        let narrow = Blow { wide: 0.6, ..blow };
        let rows = [
            ("one plank and eight", taken("one", &one, 0.0, blow), taken("eight", &eight, 0.0, blow), 0.15),
            ("1 cm along", taken("eight", &eight, 0.0, narrow), taken("eight", &eight, 0.01, narrow), 0.1),
            ("each in two", taken("eight", &eight, 0.0, blow), taken("sixteen", &planks(0.075, 1), 0.0, blow), 0.15),
        ];
        for (name, a, b, most) in rows {
            let line = format!(
                "{name} at {speed} m/s: {:.1} and {:.1} J, {} and {}",
                a.taken, b.taken, a.velocity.z, b.velocity.z
            );
            println!("{line}");
            let differs = (b.taken / a.taken - 1.0).abs();
            if name == KNOWN.0 && speed == KNOWN.1 {
                assert!(differs > most, "{line}: it fits now, so it isn't a known miss any more");
                assert!(differs < KNOWN.2, "{line}: a known miss got worse");
            } else if differs > most {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
