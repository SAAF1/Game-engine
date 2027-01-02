//! One plank or stick that is struck until it breaks: part c of `docs/specs/BREAKING.md`. Written before the code. The
//! numbers come from `docs/research/breaking/expected-blows.md` or from the sums beside them.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::blows::{Blow, Outcome};
use eng_sim::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MATERIALS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials");
/// Where the thing stands, away from the crates of the field.
const PLACE: Pose = Pose { position: DVec3::new(0.0, 0.0, 10.0), rotation: DQuat::IDENTITY };
/// Half of the stick of section 3: 1 m long, 8 by 8 cm.
const STICK: DVec3 = DVec3::new(0.5, 0.04, 0.04);
/// Two bolts, each 2 cm from an end.
const BOTH: &[f64] = &[-0.48, 0.48];
/// kg/m3, from the file of oak.
const OAK: f64 = 720.0;
/// Struck this far from the middle, and so this far from the low end.
const X: f64 = 0.1;
const ALONG: f64 = 0.6;
/// A blade that leans by 25 degrees ends up to 8 cm x tan 25 = 3.7 cm beside where it went in.
const ASIDE: f64 = 0.04;

/// `it` is one piece of oak, 1 m above its own zero. Its grain runs along x, its face looks along z, and bolts hold it
/// to the ground from behind.
fn plank(test: &str, half: DVec3, bolts: &[f64], pose: Pose) -> (Sim, PathBuf) {
    let list = format!("snap-{test}");
    let shape = format!("Box(half: ({}, {}, {}))", half.x, half.y, half.z);
    let solid = format!("((position: (0, 1, 0), rotation: (0, 0, 0, 1)), {shape})");
    let bolt = |x: &f64| {
        let face = format!("at: ({x}, 1, {}), toward: (0, 0, -1), area: 0.002", -half.z);
        format!("(a: \"plank\", b: \"ground\", by: \"bolt\", {face}, pull: 50000, slide: 50000),")
    };
    let bolts: String = bolts.iter().map(bolt).collect();
    let piece = format!("(name: \"plank\", of: \"oak\", solid: [{solid}], grain: Some((1, 0, 0)))");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron"));
    std::fs::write(path, format!("(pieces: [{piece}], fastenings: [{bolts}])")).unwrap();
    sim_at(&list, |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(MATERIALS.into());
        let mut it = Object { name: "it".into(), pieces: Some(list.clone()), ..scene.objects[1].clone() };
        (it.body.kind, it.body.shape, it.body.mass) = (BodyKind::Static, Shape::FromModel, 0.0);
        it.body.pose = pose;
        scene.objects.push(it);
    })
}

fn it() -> Name {
    Name::made("it")
}

fn named(stretch: u32) -> PieceName {
    PieceName { made_in: it(), piece: 0, stretch }
}

/// The hand axe of section 3. Each blow leans to the other side.
fn axe(n: usize) -> Blow {
    let lean = if n.is_multiple_of(2) { -25.0_f64 } else { 25.0 };
    let velocity = DQuat::from_rotation_y(lean.to_radians()) * DVec3::NEG_Z * 11.2;
    Blow { velocity, mass: 0.8, wide: 0.08, blunt: 0.0005, edge: DVec3::Y, high: 0.0 }
}

fn ball(speed: f64) -> Blow {
    Blow { velocity: DVec3::NEG_Z * speed, mass: 5.0, wide: 0.112, blunt: 0.056, edge: DVec3::Y, high: 0.0 }
}

fn ask(sim: &mut Sim, whom: &str, place: DVec3, blow: Blow) -> Answer {
    let event = Event::Strike { at: sim.time(), object: whom.into(), place, blow, by: Some(Name::made("ann")) };
    order(sim, vec![event]).remove(0)
}

/// `x` and `y` are from the middle of the face.
fn strike(sim: &mut Sim, x: f64, y: f64, blow: Blow) -> Outcome {
    let answer = ask(sim, "it", DVec3::new(x, 1.0 + y, 0.04), blow);
    if let Answer::Struck(outcome) = answer { outcome } else { panic!("{answer:?}") }
}

/// Strikes one place until something snaps, and says at which blow.
fn chop(sim: &mut Sim, x: f64) -> usize {
    let snapped = (1..=20).find(|n| strike(sim, x, 0.0, axe(*n)).snaps);
    snapped.expect("20 blows of an axe cut a stick of 8 by 8 cm")
}

/// Share of the section that is left at the worst scar.
fn thinnest(sim: &Sim, piece: PieceName) -> f64 {
    sim.scars(piece).iter().map(|scar| sim.left(piece, scar.along).unwrap()).fold(1.0, f64::min)
}

/// What is left of the plank: number, from and to, from the low end up.
fn stretches(sim: &Sim) -> Vec<(u32, f64, f64)> {
    let all = (0..20).filter_map(|n| sim.stretch(named(n)).map(|(from, to)| (n, from, to)));
    let mut all: Vec<_> = all.collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    all
}

/// What came in the last step.
fn came(sim: &Sim) -> Vec<Arc<Born>> {
    let Since::Changes(changes) = sim.frame().since(Some(sim.frame().step - 1)) else { panic!("no news") };
    let born = changes.into_iter().filter_map(|change| if let Change::Came(born) = change { Some(born) } else { None });
    born.cloned().collect()
}

fn mass(born: &Born) -> f64 {
    if let Thing::Object(object) = &born.what { object.body.mass } else { panic!("{born:?}") }
}

/// What `it` weighs now.
fn mass_left(sim: &Sim) -> f64 {
    let born = sim.frame().there().iter().find(|born| born.text() == "it");
    let made = || sim.scenario().objects.iter().find(|object| object.name == "it").unwrap().body.mass;
    born.map_or_else(made, |born| mass(born))
}

fn near(a: f64, b: f64, share: f64) -> bool {
    (a / b - 1.0).abs() <= share
}

/// Section 3: blow 1 goes 1 to 2.5 cm deep, blow 3 is at 3 to 6 of 8 cm, and it is through at blow 7 to 20. The last
/// bit snaps, so one blow sooner is right too.
#[test]
fn an_axe_thins_a_stick_until_it_snaps_where_it_was_struck() {
    let (mut sim, _) = plank("axe", STICK, BOTH, PLACE);
    let whole = mass_left(&sim);
    assert!(near(whole, OAK * 0.0064, 1e-4) && sim.left(named(0), ALONG) == Some(1.0), "{whole} kg");
    let mut left = 1.0;
    let blows = (1..=20).find(|n| {
        let snaps = strike(&mut sim, X, 0.0, axe(*n)).snaps;
        assert_eq!(snaps, !sim.breaks(it()).is_empty(), "blow {n}");
        if !snaps {
            let now = thinnest(&sim, named(0));
            println!("blow {n}: {now:.3} left");
            // Each blow adds at least 2 mm of 80, which is 0.025.
            assert!(now <= left - 0.02, "blow {n}: {now} left after {left}");
            assert!(*n != 1 || (0.68..=0.88).contains(&now), "{now} left after one blow");
            assert!(*n != 3 || (0.25..=0.63).contains(&now), "{now} left after three blows");
            let scars = sim.scars(named(0));
            assert!(scars.len() == 1 && (scars[0].along - ALONG).abs() < ASIDE && scars[0].face.z > 0.99, "{scars:?}");
            left = now;
        }
        snaps
    });
    assert!(blows.is_some_and(|blows| blows >= 6), "snapped at blow {blows:?}");

    let breaks = sim.breaks(it());
    let [snapped] = &breaks[..] else { panic!("{breaks:?}") };
    assert_eq!((snapped.kind, snapped.piece, snapped.into), (BreakKind::Snap, named(0), [named(1), named(2)]));
    assert!((snapped.along - ALONG).abs() < ASIDE, "{snapped:?}");
    // Held at both ends and pushed in between, the far side is pulled.
    assert!(snapped.pulled.z < -0.9 && near(snapped.pulled.length(), 1.0, 1e-6), "{snapped:?}");
    assert!((0.0..1.0).contains(&snapped.splinters) && snapped.slant.abs() < 1.6, "{snapped:?}");

    // Both stubs hang on a bolt, so nothing comes loose.
    assert_eq!(stretches(&sim), [(1, 0.0, snapped.along), (2, snapped.along, 1.0)]);
    assert_eq!([0, 1, 2, 3].map(|n| sim.holder_of(named(n))), [None, Some(it()), Some(it()), None]);
    assert!(came(&sim).is_empty() && near(mass_left(&sim), whole, 0.01), "{} of {whole} kg", mass_left(&sim));
    assert!(sim.openings(it()).is_empty() && sim.left(named(0), ALONG).is_none());

    // The news of it, in the world and for one step.
    let [told] = &sim.frame().snapped[..] else { panic!("{:?}", sim.frame().snapped) };
    assert_eq!((format!("{:?}", told.snapped), told.by), (format!("{snapped:?}"), Some(Name::made("ann"))));
    assert!(told.place.distance(DVec3::new(X, 1.0, 10.0)) < 0.07, "{:?}", told.place);
    assert!(told.direction.dot(DVec3::NEG_Z) > 0.9, "{:?}", told.direction);
    sim.step().unwrap();
    assert!(sim.frame().snapped.is_empty() && sim.breaks(it()).len() == 1);
}

/// Row 4 of the contradictions: 20 cm wide and 8 cm thick is about 600 cm3 of chips, 20 to 75 blows, a few less if the
/// last bit snaps. At one place a blade of 8 cm leaves 60% of the width, or 50 to 70% in strips of 2.5 cm.
#[test]
fn a_blade_cuts_a_wider_plank_only_by_walking() {
    let half = DVec3::new(0.5, 0.1, 0.04);
    let (mut sim, _) = plank("one-place", half, BOTH, PLACE);
    assert!((1..=40).all(|n| !strike(&mut sim, X, 0.0, axe(n)).snaps));
    let left = thinnest(&sim, named(0));
    assert!((0.5..=0.72).contains(&left) && sim.breaks(it()).is_empty(), "{left} left");

    let (mut sim, _) = plank("walking", half, BOTH, PLACE);
    // Three places side by side cover all 20 cm. Each gets a blow from the left and one from the right, over and over.
    let last = (0..75).find(|n| strike(&mut sim, X, [-0.06, 0.0, 0.06][n / 2 % 3], axe(*n)).snaps);
    assert!(last.is_some_and(|last| last + 1 >= 15), "snapped at blow {last:?}, counted from 0");
    let breaks = sim.breaks(it());
    assert!(breaks.len() == 1 && (breaks[0].along - ALONG).abs() < ASIDE, "{breaks:?}");
}

/// Rule 9. A break is about 32 bytes, in text with names a few hundred. A solid with a torn end would be thousands.
#[test]
fn saved_after_blow_five_or_after_the_snap_it_ends_the_same() {
    let (mut live, path) = plank("saved", STICK, BOTH, PLACE);
    steps(&mut live, 5);
    let whole = live.save().unwrap().len();
    (1..=5).for_each(|n| assert!(!strike(&mut live, X, 0.0, axe(n)).snaps, "blow {n}"));
    let resumed = Sim::resume(&path, &live.save().unwrap()).unwrap();
    assert!(resumed.exact);
    let mut copy = resumed.sim;
    assert_eq!(thinnest(&copy, named(0)), thinnest(&live, named(0)));
    let ends = [&mut live, &mut copy].map(|sim| {
        let last = (6..=20).find(|n| strike(sim, X, 0.0, axe(*n)).snaps);
        (last.expect("it snaps"), format!("{:?}", sim.breaks(it())), sim.save().unwrap())
    });
    assert!(ends[0] == ends[1], "blow {}, {} and blow {}, {}", ends[0].0, ends[0].1, ends[1].0, ends[1].1);

    let broken = ends[0].2.len();
    assert!(broken > whole && broken < whole + 3000, "{whole} bytes whole, {broken} broken");
    let resumed = Sim::resume(&path, &ends[0].2).unwrap();
    assert!(resumed.exact);
    let mut copy = resumed.sim;
    assert_eq!((format!("{:?}", copy.breaks(it())), stretches(&copy)), (ends[0].1.clone(), stretches(&live)));
    let ends = [&mut live, &mut copy].map(|sim| {
        strike(sim, -0.2, 0.0, axe(1));
        steps(sim, 30);
        (sim.physics().save().unwrap(), sim.save().unwrap())
    });
    assert!(ends[0] == ends[1]);
}

/// Rule 2: up to four scars a piece, and what is left counts. Depths as in section 3.
#[test]
fn another_place_begins_a_fresh_scar_and_a_fifth_forgets_nothing() {
    let (mut sim, _) = plank("scars", STICK, BOTH, PLACE);
    // The first place gets three blows, the others one each.
    let places = [0.2, 0.35, 0.5, 0.65, 0.8];
    (1..=2).for_each(|n| assert!(!strike(&mut sim, places[0] - 0.5, 0.0, axe(n)).snaps));
    let mut worst = 1.0;
    for (i, along) in places.into_iter().enumerate() {
        assert!(!strike(&mut sim, along - 0.5, 0.0, axe(3)).snaps);
        let scars = sim.scars(named(0));
        assert_eq!(scars.len(), (i + 1).min(4), "{scars:?}");
        let here = scars.iter().filter(|scar| (scar.along - along).abs() < ASIDE);
        let here = here.map(|scar| sim.left(named(0), scar.along).unwrap()).fold(1.0, f64::min);
        // As blow 1 on untouched wood. The fifth may share a scar with a neighbour.
        assert!(i == 0 || i == 4 || (0.68..=0.88).contains(&here), "{here} left at {along}");
        if i == 0 {
            worst = here;
        }
        assert!(thinnest(&sim, named(0)) <= worst + 1e-9, "place {i} healed the worst one: {scars:?}");
    }
    // Each place still has a scar, there or at the place beside it, as deep as one blow.
    let scars = sim.scars(named(0));
    for along in places {
        let close = scars.iter().filter(|scar| (scar.along - along).abs() < 0.15 + ASIDE);
        let left = close.map(|scar| sim.left(named(0), scar.along).unwrap()).fold(1.0, f64::min);
        assert!(left <= 0.88, "{left} left near {along}: {scars:?}");
    }
    // The next blow goes on where the third one stopped, so the first place needs 20 at most, those three counted.
    assert!(chop(&mut sim, places[0] - 0.5) <= 17);
    assert!((sim.breaks(it())[0].along - places[0]).abs() < ASIDE);
}

/// What both sides lost is missing together, so from front and back it takes no more than the same 20 blows.
#[test]
fn blows_from_the_back_count_too() {
    let (mut sim, _) = plank("back", STICK, BOTH, PLACE);
    (1..=2).for_each(|n| assert!(!strike(&mut sim, X, 0.0, axe(n)).snaps));
    let front = thinnest(&sim, named(0));
    let back = |sim: &mut Sim, n: usize| {
        let blow = Blow { velocity: -axe(n).velocity, ..axe(n) };
        let answer = ask(sim, "it", DVec3::new(X, 1.0, -0.04), blow);
        if let Answer::Struck(outcome) = answer { outcome.snaps } else { panic!("{answer:?}") }
    };
    assert!(!back(&mut sim, 3));
    let (scars, both) = (sim.scars(named(0)), thinnest(&sim, named(0)));
    assert!([1.0, -1.0].iter().all(|z| scars.iter().any(|scar| scar.face.z * z > 0.99)), "{scars:?}");
    // A first blow takes at least 1 of 8 cm, which is 0.125.
    assert!(both <= front - 0.1, "{front} left, then {both}");
    assert!((4..=20).any(|n| back(&mut sim, n)), "never snapped");
    let breaks = sim.breaks(it());
    assert!(breaks.len() == 1 && (breaks[0].along - ALONG).abs() < ASIDE, "{breaks:?}");
}

/// Section 1: 10 cm of oak leave a ball of 320 m/s with 270 to 295, so 5 cm leave it with more. By Didion's sum 301.
/// The hole is at least as wide as the ball, and at most 3 times.
#[test]
fn a_ball_knocks_the_middle_out() {
    let (mut sim, path) = plank("ball", DVec3::new(1.0, 0.075, 0.025), &[-0.95, 0.95], PLACE);
    let whole = mass_left(&sim);
    let outcome = strike(&mut sim, 0.0, 0.0, ball(320.0));
    let on = outcome.velocity.length();
    assert!(outcome.snaps && (280.0..=318.0).contains(&on), "{outcome:?}");

    let (breaks, left) = (sim.breaks(it()), stretches(&sim));
    assert_eq!((breaks.len(), left.len(), sim.frame().snapped.len()), (2, 3, 2), "{breaks:?}");
    // The second break is in one of the two that the first one left.
    assert_eq!((breaks[0].piece, breaks[0].into), (named(0), [named(1), named(2)]));
    assert!(breaks[0].into.contains(&breaks[1].piece) && breaks[1].into == [named(3), named(4)], "{breaks:?}");
    let [(low, start, from), (middle, _, _), (high, to, end)] = left[..] else { unreachable!() };
    assert!(start == 0.0 && near(end, 2.0, 1e-9) && from < 1.0 && to > 1.0, "{left:?}");
    assert!((0.112..=0.34).contains(&(to - from)) && ((from + to) / 2.0 - 1.0).abs() < 0.06, "{left:?}");

    let loose = came(&sim);
    assert_eq!((loose.len(), loose[0].source), (1, Some(it())));
    let holders = [low, middle, high].map(|n| sim.holder_of(named(n)));
    assert_eq!(holders, [Some(it()), Some(loose[0].name), Some(it())]);
    let flies = mass(&loose[0]);
    assert!(near(flies, OAK * 0.15 * 0.05 * (to - from), 0.1), "{flies} kg");
    assert!(near(flies + mass_left(&sim), whole, 0.01), "{flies} and {} of {whole} kg", mass_left(&sim));

    // It isn't faster than the ball, and has no more push than the ball lost. A step of falling adds under 0.2 m/s.
    let place = sim.frame().objects.iter().position(|object| object.name == loose[0].text()).unwrap();
    let speed = sim.physics().body(sim.bodies()[place]).unwrap().motion.linear;
    let fast = speed.length();
    assert!(-speed.z > 1.0 && -speed.z > 0.95 * fast && fast <= on + 0.2, "{speed:?} behind a ball of {on} m/s");
    assert!(flies * (fast - 0.2) <= 5.0 * (320.0 - on) * 1.001, "{flies} kg with {fast} m/s");

    let openings = sim.openings(it());
    let [hole] = &openings[..] else { panic!("{} openings", openings.len()) };
    assert_eq!((hole.piece.made_in, hole.piece.piece), (it(), 0));
    assert!(hole.place.distance(DVec3::new((from + to) / 2.0 - 1.0, 1.0, 0.0)) < 0.05, "{:?}", hole.place);
    assert!(hole.through.z.abs() > 0.99 && hole.along.x.abs() > 0.99, "{:?} {:?}", hole.through, hole.along);
    assert!((hole.long - (to - from)).abs() < 0.05 && near(hole.wide, 0.15, 0.05), "{} by {}", hole.long, hole.wide);

    let resumed = Sim::resume(&path, &sim.save().unwrap()).unwrap();
    assert!(resumed.exact && stretches(&resumed.sim) == left && resumed.sim.openings(it()).len() == 1);
    let ends = [sim, resumed.sim].map(|mut sim| {
        steps(&mut sim, 60);
        sim.save().unwrap()
    });
    assert!(ends[0] == ends[1]);
}

/// Rule 3: 812.1 breaks into 812.3 and 812.4. Rule 5.1: what no bolt holds comes loose.
#[test]
fn a_stretch_breaks_again() {
    // Only the low end is held, so the first cut drops the other.
    let (mut sim, _) = plank("again", STICK, &[-0.48], PLACE);
    chop(&mut sim, 0.2);
    let first = came(&sim).remove(0);
    assert_eq!([1, 2].map(|n| sim.holder_of(named(n))), [Some(it()), Some(first.name)]);
    let cut = sim.stretch(named(1)).unwrap().1;
    assert!((cut - 0.7).abs() < ASIDE && sim.stretch(named(2)) == Some((cut, 1.0)), "{cut}");

    chop(&mut sim, -0.2);
    let breaks = sim.breaks(it());
    assert_eq!((breaks.len(), breaks[1].piece, breaks[1].into), (2, named(1), [named(3), named(4)]));
    let again = breaks[1].along;
    assert!((again - 0.3).abs() < ASIDE, "{breaks:?}");
    assert_eq!(stretches(&sim), [(3, 0.0, again), (4, again, cut), (2, cut, 1.0)]);
    let second = came(&sim).remove(0);
    let holders = [0, 1, 2, 3, 4].map(|n| sim.holder_of(named(n)));
    assert_eq!(holders, [None, None, Some(first.name), Some(it()), Some(second.name)]);
    assert!(near(mass(&second), OAK * 0.0064 * (cut - again), 0.05), "{} kg", mass(&second));
    assert!(near(mass(&first) + mass(&second) + mass_left(&sim), OAK * 0.0064, 0.01));
}

/// Nothing in the sums knows where the thing stands or which way it is turned.
#[test]
fn moved_and_turned_it_breaks_the_same_and_so_it_does_twice() {
    let turn = DQuat::from_axis_angle(DVec3::new(1.0, 2.0, 3.0).normalize(), 1.1);
    let away = Pose { position: DVec3::new(-20.0, 6.0, 31.0), rotation: turn };
    let run = |sim: &mut Sim| (chop(sim, X), sim.breaks(it()).remove(0), sim.frame().snapped[0].direction);
    let (mut here, path) = plank("here", STICK, BOTH, PLACE);
    let (mut there, _) = plank("there", STICK, BOTH, away);
    let (a, b) = (run(&mut here), run(&mut there));
    assert_eq!((a.0, a.1.piece, a.1.into, a.1.seed), (b.0, b.1.piece, b.1.into, b.1.seed));
    let apart = [a.1.along - b.1.along, a.1.slant - b.1.slant, a.1.splinters - b.1.splinters];
    assert!(apart.iter().all(|apart| apart.abs() < 1e-9) && a.1.pulled.distance(b.1.pulled) < 1e-9, "{a:?} {b:?}");
    assert!((turn * a.2).distance(b.2) < 1e-6, "{:?} {:?}", a.2, b.2);

    let mut twice = Sim::load(&path).unwrap();
    assert_eq!(format!("{:?}", run(&mut twice)), format!("{a:?}"));
    assert!(twice.save().unwrap() == here.save().unwrap());
}

/// Section 1: a ball of 0.5 m/s goes under 1 mm deep, which is 0.0125 of the stick.
#[test]
fn a_tap_breaks_nothing_and_nonsense_is_refused() {
    let (mut sim, _) = plank("nothing", STICK, BOTH, PLACE);
    assert!(!strike(&mut sim, X, 0.0, ball(0.5)).snaps);
    assert!(sim.left(named(0), ALONG).unwrap() > 0.98 && sim.stretch(named(0)) == Some((0.0, 1.0)));
    assert_eq!((sim.holder_of(named(0)), sim.holder_of(named(1))), (Some(it()), None));
    let face = DVec3::new(X, 1.0, 0.04);
    assert!(matches!(ask(&mut sim, "crate", DVec3::ZERO, ball(320.0)), Answer::Refused(_)));
    for blow in [ball(f64::NAN), Blow { mass: -1.0, ..ball(320.0) }, Blow { blunt: 0.2, ..ball(320.0) }] {
        assert!(matches!(ask(&mut sim, "it", face, blow), Answer::Refused(_)), "{blow:?}");
    }
    assert_eq!(ask(&mut sim, "nobody", face, ball(320.0)), Answer::Gone);
    assert!(sim.breaks(it()).is_empty() && sim.openings(it()).is_empty() && sim.frame().snapped.is_empty());

    let nobody = Name::made("nobody");
    assert!(sim.breaks(nobody).is_empty() && sim.openings(nobody).is_empty());
    for piece in [PieceName { made_in: nobody, ..named(0) }, PieceName { piece: 1, ..named(0) }, named(1)] {
        assert!(sim.scars(piece).is_empty() && sim.stretch(piece).is_none() && sim.left(piece, 0.5).is_none());
    }
    let away = vanish(&sim, "it");
    assert_eq!(order(&mut sim, vec![away]), [Answer::Done]);
    assert_eq!(ask(&mut sim, "it", face, ball(320.0)), Answer::Gone);
}
