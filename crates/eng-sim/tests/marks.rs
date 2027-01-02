//! More about sticks that snap, by the builder: many bits, what moves, and what a blow costs.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::blows::{Blow, End, Outcome};
use eng_sim::*;
use std::path::Path;
use std::time::Instant;

const MATERIALS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials");

/// A fence of oak boards that stand side by side, each 2 m high, 20 cm wide and 3 cm thick. Nails hold every board to the
/// ground at its lower end and to the next one halfway up.
fn fence(test: &str, boards: usize, kind: BodyKind, height: f64) -> Sim {
    let (mut pieces, mut nails) = (String::new(), String::new());
    for i in 0..boards {
        let x = i as f64 * 0.2;
        let solid = format!("((position: ({x}, 1, 0), rotation: (0, 0, 0, 1)), Box(half: (0.1, 1, 0.015)))");
        pieces += &format!("(name: \"b/{i}\", of: \"oak\", solid: [{solid}], grain: Some((0, 1, 0))),");
        let mut nail = |b: &str, at: DVec3, way: &str| {
            let face = format!("at: ({}, {}, 0), toward: {way}, area: 0.01, pull: 1000, slide: 1000", at.x, at.y);
            nails.push_str(&format!("(a: \"b/{i}\", b: {b:?}, by: \"nail\", {face}),"));
        };
        nail("ground", DVec3::new(x, 0.0, 0.0), "(0, -1, 0)");
        if i > 0 {
            nail(&format!("b/{}", i - 1), DVec3::new(x - 0.1, 1.0, 0.0), "(-1, 0, 0)");
        }
    }
    let list = format!("marks-{test}");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron"));
    std::fs::write(path, format!("(pieces: [{pieces}], fastenings: [{nails}])")).unwrap();
    sim(&list, |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(MATERIALS.into());
        let mut it = Object { name: "it".into(), pieces: Some(list.clone()), ..scene.objects[1].clone() };
        (it.body.kind, it.body.shape, it.body.mass) = (kind, Shape::FromModel, 0.0);
        it.body.pose.position = DVec3::new(0.0, height, 10.0);
        scene.objects.push(it);
    })
}

fn ball(speed: f64) -> Blow {
    Blow { velocity: DVec3::NEG_Z * speed, mass: 5.0, wide: 0.112, blunt: 0.056, edge: DVec3::ZERO, high: 0.0 }
}

fn strike(sim: &mut Sim, place: DVec3, blow: Blow) -> Outcome {
    let event = Event::Strike { at: sim.time(), object: "it".into(), place, blow, by: None };
    let answer = order(sim, vec![event]).remove(0);
    if let Answer::Struck(outcome) = answer { outcome } else { panic!("{answer:?}") }
}

fn it() -> Name {
    Name::made("it")
}

/// Rule 7: about 200 bits may lie about. Above that, the smallest that lie still go.
#[test]
fn of_very_many_bits_the_smallest_go() {
    let mut sim = fence("bits", 120, BodyKind::Static, 0.0);
    // Two holes in each board, and the last of it stands.
    for i in 0..120 {
        let x = i as f64 * 0.2;
        for y in [1.7, 1.4] {
            assert!(strike(&mut sim, DVec3::new(x, y, 0.015), ball(300.0)).snaps, "board {i} at {y}");
        }
        steps(&mut sim, 2);
    }
    steps(&mut sim, 300);
    let bits = |sim: &Sim| sim.frame().there().iter().filter(|born| born.source == Some(it())).count();
    println!("{} bits from {} breaks", bits(&sim), sim.breaks(it()).len());
    // What still moves may stay a little longer.
    assert!((200..=204).contains(&bits(&sim)), "{} bits", bits(&sim));
    strike(&mut sim, DVec3::new(0.0, 0.5, 0.015), ball(300.0));
    steps(&mut sim, 60);
    assert!((200..=204).contains(&bits(&sim)), "{} bits", bits(&sim));
    // It is known that they are gone.
    let gone = sim.openings(it()).iter().filter(|hole| sim.holder_of(hole.piece).is_none()).count();
    assert!(gone > 0 && gone + bits(&sim) >= sim.openings(it()).len());
}

/// What flies off it and what is left share the push that the ball lost, to the last bit that physics keeps.
#[test]
fn what_is_struck_is_pushed() {
    // The boards hold only on to each other, so without the middle one there are three things.
    for (speed, things) in [(3.0, 1), (20.0, 3), (30.0, 3)] {
        let mut sim = fence(&format!("pushed-{speed}"), 5, BodyKind::Dynamic, 30.0);
        let outcome = strike(&mut sim, DVec3::new(0.4, 1.0, 0.015), ball(speed));
        assert!(!outcome.snaps && outcome.end != End::Through, "{outcome:?}");
        let bodies = sim.bodies()[3..].iter().map(|body| sim.physics().body(*body).unwrap()).collect::<Vec<_>>();
        assert_eq!(bodies.len(), things, "at {speed} m/s");
        let got: f64 = bodies.iter().map(|body| body.mass.unwrap() * body.motion.linear.z).sum();
        let lost = -5.0 * (outcome.velocity.z + speed);
        assert!((got - lost).abs() < 1e-5 * lost.abs(), "{got} N s, not {lost}, at {speed} m/s");
        // Nothing that was struck gets away from under the ball faster than that goes on.
        assert!(bodies.iter().all(|body| body.motion.linear.length() < speed), "{bodies:?}");
    }
}

/// A ball that isn't strong enough to crack a stone knocks it off its mortar. A harder one cracks it, and bends it never.
#[test]
fn what_is_not_long_gets_marks_and_comes_loose_whole_or_cracks() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/bench.pieces.ron");
    std::fs::copy(from, Path::new(env!("CARGO_TARGET_TMPDIR")).join("marks-bench.pieces.ron")).unwrap();
    let bench = || {
        sim("marks-bench", |scene| {
            scene.characters.clear();
            scene.duration = 1e4;
            scene.materials = Some(MATERIALS.into());
            let mut it = Object { name: "it".into(), pieces: Some("marks-bench".into()), ..scene.objects[1].clone() };
            (it.body.kind, it.body.shape, it.body.mass) = (BodyKind::Static, Shape::FromModel, 0.0);
            it.body.pose.position = DVec3::new(0.0, 0.0, 10.0);
            scene.objects.push(it);
        })
    };
    let mut sim = bench();
    let foot = PieceName { made_in: it(), piece: 1, stretch: 0 };
    // Half a metre a second is a push, no blow.
    for (speed, holds) in [(0.5, true), (0.5, true), (20.0, false)] {
        let outcome = strike(&mut sim, DVec3::new(0.6, 0.15, 0.2), ball(speed));
        assert!(!outcome.snaps && outcome.end != End::Through, "{speed}: {outcome:?}");
        assert_eq!(sim.holder_of(foot) == Some(it()), holds, "{speed} m/s");
        assert!(sim.breaks(it()).is_empty());
    }
    assert!(sim.scars(foot).len() == 1 && sim.holder_of(foot).is_some());
    let mut sim = bench();
    let outcome = strike(&mut sim, DVec3::new(0.6, 0.15, 0.2), ball(60.0));
    assert!(outcome.snaps && outcome.end != End::Through, "{outcome:?}");
    let breaks = sim.breaks(it());
    assert!(!breaks.is_empty() && breaks.iter().all(|snapped| snapped.kind == BreakKind::Crack), "{breaks:?}");
}

/// Close to an end it breaks a little further in, and whatever breaks a board gets through.
#[test]
fn near_its_end_a_board_breaks_too() {
    for y in [0.01, 0.1, 1.9, 1.99] {
        let mut sim = fence(&format!("end-{y}"), 1, BodyKind::Static, 0.0);
        let outcome = strike(&mut sim, DVec3::new(0.0, y, 0.015), ball(300.0));
        assert!(outcome.snaps && outcome.end == End::Through, "{y}: {outcome:?}");
        let breaks = sim.breaks(it());
        assert!(!breaks.is_empty() && breaks.iter().all(|snapped| (snapped.along - y).abs() < 0.2), "{breaks:?}");
    }
}

/// A scenario may hold it as text, and a blow on the end of a board leaves no mark.
#[test]
fn a_blow_is_plain_text() {
    let mut sim = fence("text", 2, BodyKind::Static, 0.0);
    let text = "Strike(at: 0, object: \"it\", place: (0, 2, 0), blow: (velocity: (0, -5, 0), mass: 2, wide: 0.05, blunt: 0.025))";
    let event: Event = ron::from_str(text).unwrap();
    let answers = order(&mut sim, vec![event]);
    assert!(matches!(answers[..], [Answer::Struck(Outcome { snaps: false, .. })]), "{answers:?}");
    assert!((0..2).all(|piece| sim.scars(PieceName { made_in: it(), piece, stretch: 0 }).is_empty()));
}

/// Several blows in one step, also to what has just broken, are one rebuild.
#[test]
fn blows_of_one_step_are_one_change() {
    let mut sim = fence("once", 3, BodyKind::Static, 0.0);
    let blows = [1.7, 1.3, 0.6].map(|y| Event::Strike {
        at: sim.time(),
        object: "it".into(),
        place: DVec3::new(0.2, y, 0.015),
        blow: ball(300.0),
        by: None,
    });
    order(&mut sim, blows.to_vec());
    let Since::Changes(news) = sim.frame().since(Some(0)) else { panic!("no news") };
    assert_eq!(news.iter().filter(|change| matches!(change, Change::Changed(_))).count(), 1);
    assert_eq!((sim.breaks(it()).len(), sim.frame().snapped.len()), (6, 6));
    // The top end, three bits, and what was between the upper two. The nail halfway up holds the next, and the lowest stands.
    assert_eq!(sim.frame().there().iter().filter(|born| born.source == Some(it())).count(), 5);
}

/// Not a limit, only the number: a cloud machine may be slow.
#[test]
fn what_a_blow_costs() {
    let mut sim = fence("cost", 2000, BodyKind::Static, 0.0);
    steps(&mut sim, 30);
    let mut took = |what: &str, blow: Option<Blow>| {
        let mut all: Vec<f64> = (0..20)
            .map(|i| {
                let place = DVec3::new(f64::from(i) * 2.0 + 1.0, 1.5, 0.015);
                let blow =
                    blow.map(|blow| Event::Strike { at: sim.time(), object: "it".into(), place, blow, by: None });
                blow.into_iter().for_each(|blow| sim.order(blow).unwrap());
                let begins = Instant::now();
                sim.step().unwrap();
                begins.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        all.sort_by(f64::total_cmp);
        println!("2,000 boards, {what}: {:.3} ms a step", all[10]);
    };
    took("nothing", None);
    took("a mark", Some(ball(5.0)));
    took("a hole", Some(ball(300.0)));
}

/// The next blow starts at the bottom of the last one, strip by strip: beside a deep notch the wood is still whole.
#[test]
fn beside_a_deep_notch_a_blow_goes_no_deeper_than_into_fresh_wood() {
    let blade = |speed: f64| Blow { mass: 0.8, wide: 0.08, blunt: 0.0005, edge: DVec3::X, ..ball(speed) };
    let board = PieceName { made_in: it(), piece: 0, stretch: 0 };
    let at = |x: f64| DVec3::new(x, 1.0, 0.015);
    let mut fresh = fence("fresh", 1, BodyKind::Static, 0.0);
    strike(&mut fresh, at(0.05), blade(6.0));
    let most = fresh.scars(board)[0].deep.into_iter().fold(0.0, f64::max);
    let mut sim = fence("beside", 1, BodyKind::Static, 0.0);
    (0..12).for_each(|_| assert!(!strike(&mut sim, at(0.0), blade(6.0)).snaps));
    let before = sim.scars(board)[0].deep;
    assert!(before.iter().filter(|deep| **deep > 2.0 * most).count() >= 3, "{before:?}, fresh {most}");
    strike(&mut sim, at(0.05), blade(6.0));
    let after = sim.scars(board)[0].deep;
    println!("fresh {most}, before {before:?}, after {after:?}");
    // With half of its edge in the air, the other half goes up to twice as deep.
    assert!(before.iter().zip(after).all(|(before, after)| after >= *before));
    let new: Vec<_> = before.iter().zip(after).filter(|(before, after)| **before == 0.0 && *after > 0.0).collect();
    assert!(!new.is_empty() && new.iter().all(|(_, after)| *after <= 2.1 * most), "{before:?} {after:?}, fresh {most}");
}

/// All at once, and nothing breaks afterwards: those that come to rest go all the same.
#[test]
fn bits_of_one_volley_go_once_they_lie_still() {
    let mut sim = fence("volley", 130, BodyKind::Static, 0.0);
    let (at, blow) = (sim.time(), ball(150.0));
    let places = (0..130).flat_map(|i| [1.7, 1.4].map(|y| DVec3::new(f64::from(i) * 0.2, y, 0.015)));
    let volley = places.map(|place| Event::Strike { at, object: "it".into(), place, blow, by: None });
    order(&mut sim, volley.collect());
    let bits = |sim: &Sim| sim.frame().there().iter().filter(|born| born.source == Some(it())).count();
    steps(&mut sim, 5);
    assert!(bits(&sim) > 250, "{} bits", bits(&sim));
    steps(&mut sim, 900);
    assert!((195..=204).contains(&bits(&sim)), "{} bits", bits(&sim));
}

/// 3 kg behind a tip of 1 cm: by hand it takes some 40 J to get through an inch of oak, and this has 216.
#[test]
fn a_heavy_pick_is_no_long_shaft() {
    let read = |name: &str| {
        let text = std::fs::read_to_string(format!("{MATERIALS}/{name}.material.ron")).unwrap();
        eng_sim::blows::Material::read(&text).unwrap()
    };
    let pick = Blow { mass: 3.0, wide: 0.01, blunt: 0.005, ..ball(12.0) };
    let strike = |name: &str, thick: f64| {
        let (face, grain) = (DVec3::Z, DVec3::Y);
        eng_sim::blows::Struck { material: &read(name), face, thick, grain, long: 2.0 }.strike(&pick).unwrap()
    };
    let (oak, sand) = (strike("oak", 0.025), strike("sand", 3.0));
    assert!(oak.end == End::Through && oak.taken < 80.0, "{oak:?}");
    assert!(sand.depth > 0.3, "{sand:?}");
}
