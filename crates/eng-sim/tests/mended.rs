//! Blows beside a notch, a volley of bits, heavy things with a narrow tip, and the pane as a known limit: see step c in
//! `docs/specs/BREAKING.md`. The answers come from the plan and from sums by hand, not from runs.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::blows::{Blow, End, Material, Outcome, Span, Struck};
use eng_sim::*;
use std::path::{Path, PathBuf};

const MATERIALS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials");

/// Something fixed called `it`, made of these pieces.
fn scene(test: &str, pieces: &str, nails: &str, materials: &Path) -> (Sim, PathBuf) {
    let list = format!("mended-{test}");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron"));
    std::fs::write(path, format!("(pieces: [{pieces}], fastenings: [{nails}])")).unwrap();
    sim_at(&list, |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(materials.into());
        let mut it = Object { name: "it".into(), pieces: Some(list.clone()), ..scene.objects[1].clone() };
        (it.body.kind, it.body.shape, it.body.mass) = (BodyKind::Static, Shape::FromModel, 0.0);
        it.body.pose.position = DVec3::new(0.0, 0.0, 10.0);
        scene.objects.push(it);
    })
}

fn nail(a: &str, b: &str, [x, y]: [f64; 2], way: &str) -> String {
    let face = format!("at: ({x}, {y}, 0), toward: {way}, area: 0.01, pull: 1000, slide: 1000");
    format!("(a: {a:?}, b: {b:?}, by: \"nail\", {face}),")
}

/// An upright oak board, 2 m high and 20 cm wide.
fn board(name: &str, x: f64, thick: f64) -> String {
    let solid = format!("((position: ({x}, 1, 0), rotation: (0, 0, 0, 1)), Box(half: (0.1, 1, {})))", thick / 2.0);
    format!("(name: {name:?}, of: \"oak\", solid: [{solid}], grain: Some((0, 1, 0))),")
}

fn it() -> Name {
    Name::made("it")
}

fn first() -> PieceName {
    PieceName { made_in: it(), piece: 0, stretch: 0 }
}

/// A blade that lies across the grain and comes square at the face.
fn blade(wide: f64, mass: f64, speed: f64) -> Blow {
    Blow { velocity: DVec3::NEG_Z * speed, mass, wide, blunt: 0.0005, edge: DVec3::X, high: 0.0 }
}

fn blow_at(sim: &Sim, place: DVec3, blow: Blow) -> Event {
    Event::Strike { at: sim.time(), object: "it".into(), place, blow, by: None }
}

fn until(sim: &mut Sim, time: f64) {
    while sim.time() < time {
        sim.step().unwrap();
    }
}

/// So thick that no blow here bends it through: by 2 s w t^2 / (3 L) it takes 42 kN, and 73 J over 1 cm are 7.
const THICK: f64 = 0.08;
/// Just under half of the board: it covers four of the eight strips and never touches a fifth.
const HALF: f64 = 0.098;

/// One board, held at both ends.
fn alone(test: &str) -> Sim {
    let nails = nail("b", "ground", [0.0, 0.0], "(0, -1, 0)") + &nail("b", "ground", [0.0, 2.0], "(0, 1, 0)");
    scene(test, &board("b", 0.0, THICK), &nails, Path::new(MATERIALS)).0
}

/// Strikes it halfway up, so far beside its middle.
fn chop(sim: &mut Sim, x: f64, blow: Blow) -> Outcome {
    let event = blow_at(sim, DVec3::new(x, 1.0, THICK / 2.0), blow);
    let answer = order(sim, vec![event]).remove(0);
    if let Answer::Struck(outcome) = answer { outcome } else { panic!("{answer:?}") }
}

/// How deep each strip is.
fn deep(sim: &Sim) -> [f64; 8] {
    let scars = sim.scars(first());
    std::array::from_fn(|i| scars.iter().map(|scar| scar.deep[i]).fold(0.0, f64::max))
}

fn most(strips: impl IntoIterator<Item = f64>) -> f64 {
    strips.into_iter().fold(0.0, f64::max)
}

/// An axe with 40 J. Wholly beside the notch nothing is different from a fresh board. With half of its edge over the
/// notch the other half does all the work: at least as deep as the whole edge in fresh wood, and no deeper than half an
/// edge with all the energy. 2% and 10% are for what the board bends.
#[test]
fn beside_a_notch_a_blow_meets_all_of_the_wood() {
    let fresh = |test: &str, x: f64, wide: f64| {
        let mut sim = alone(test);
        (chop(&mut sim, x, blade(wide, 0.8, 10.0)), most(deep(&sim)))
    };
    let (whole, full) = fresh("whole", 0.05, HALF);
    let (_, half) = fresh("half", HALF / 4.0, HALF / 2.0);
    for (i, share) in [0.5, 0.85].into_iter().enumerate() {
        for (x, least, highest) in [(0.05, 0.98 * full, 1.02 * full), (0.0, 0.9 * full, 1.1 * half)] {
            // Blows of 73 J cut the left half so deep. The right half stays untouched.
            let mut sim = alone(&format!("notch-{i}-{x}"));
            let mut blows = 0;
            while most(deep(&sim)) < share * THICK && blows < 150 {
                chop(&mut sim, -0.05, blade(HALF, 1.2, 11.0));
                blows += 1;
            }
            let before = deep(&sim);
            assert!(most(before) >= share * THICK && sim.breaks(it()).is_empty(), "{before:?}");
            let fresh: Vec<usize> = (0..8).filter(|i| before[*i] == 0.0).collect();
            assert_eq!(fresh.len(), 4, "{before:?}");

            let outcome = chop(&mut sim, x, blade(HALF, 0.8, 10.0));
            let after = deep(&sim);
            let says = format!("at {x}: {before:?}, then {after:?}, not {least} to {highest}, {outcome:?}");
            assert!(outcome.end != End::Through && !outcome.snaps, "{says}");
            assert!(outcome.taken >= 0.9 * whole.taken, "it met almost nothing: {says}");
            assert!((least..=highest).contains(&most(fresh.iter().map(|i| after[*i]))), "{says}");
            assert!((0..8).all(|i| after[i] >= before[i]), "{says}");
        }
    }
}

/// Rule 2: the next blow starts at the bottom of the last one and meets the same wood there, or a bit more rubbing.
/// Then blows wander over the width by steps of the golden ratio, and wood never grows back.
#[test]
fn a_notch_goes_on_from_its_bottom_and_never_gets_shallower() {
    let mut sim = alone("wander");
    let [one, two] = [0, 1].map(|_| {
        chop(&mut sim, -0.05, blade(HALF, 0.8, 10.0));
        most(deep(&sim))
    });
    assert!(two > one && two <= 2.1 * one, "{one}, then {two}");
    for blow in 0..30 {
        let before = deep(&sim);
        chop(&mut sim, -0.07 + 0.14 * (f64::from(blow) * 0.618).fract(), blade(0.08, 0.8, 10.0));
        if !sim.breaks(it()).is_empty() {
            break;
        }
        let after = deep(&sim);
        assert!((0..8).all(|i| after[i] >= before[i]), "blow {blow}: {before:?}, then {after:?}");
    }
}

/// A fence of boards of 3 cm, nailed to the ground and to each other at 1 m. In one step 11 kJ cut each through twice
/// above that. So two bits come off each: one of 25 to 34 cm and the top of 56 to 65. Also how many things there were.
fn volley(test: &str, boards: usize) -> (Sim, PathBuf, usize) {
    let (mut pieces, mut nails) = (String::new(), String::new());
    for i in 0..boards {
        let (x, name) = (i as f64 * 0.2, format!("b/{i}"));
        pieces += &board(&name, x, 0.03);
        nails += &nail(&name, "ground", [x, 0.0], "(0, -1, 0)");
        if i > 0 {
            nails += &nail(&name, &format!("b/{}", i - 1), [x - 0.1, 1.0], "(-1, 0, 0)");
        }
    }
    let (mut sim, path) = scene(test, &pieces, &nails, Path::new(MATERIALS));
    sim.step().unwrap();
    let before = names(&sim).len();
    let cuts = |i: usize| [1.35 + i as f64 * 0.0007, 1.1].map(|y| DVec3::new(i as f64 * 0.2, y, 0.015));
    let blows = (0..boards).flat_map(cuts).map(|place| blow_at(&sim, place, blade(0.2, 1.0, 150.0))).collect();
    let answers = order(&mut sim, blows);
    assert!(answers.iter().all(|answer| matches!(answer, Answer::Struck(_))), "{answers:?}");
    (sim, path, before)
}

/// Rule 7: about 200 may lie about, and the smallest go first. 260 come loose at once and nothing breaks after that. So
/// some 60 go, and there are 130 short ones. By 6 s all lie still. The save is from before the first has gone.
#[test]
fn a_volley_leaves_the_200_biggest_bits_also_after_a_save() {
    let (mut sim, path, before) = volley("volley", 130);
    assert!(names(&sim).len() > before + 250, "{} came loose", names(&sim).len() - before);
    until(&mut sim, 0.25);
    let mut copy = Sim::resume(&path, &sim.save().unwrap()).unwrap().sim;
    until(&mut sim, 6.0);
    until(&mut copy, 6.0);
    assert_eq!(names(&sim), names(&copy));
    let count = names(&sim).len() - before;
    assert!((195..=204).contains(&count), "{count} are left");

    // How long each is, without the stubs that stand and what broke again.
    let (breaks, mut kept, mut gone) = (sim.breaks(it()), Vec::new(), Vec::new());
    let last = |bit: &PieceName| breaks.iter().all(|other| other.piece != *bit);
    for bit in breaks.iter().flat_map(|snapped| snapped.into).filter(last) {
        let (from, to) = sim.stretch(bit).unwrap();
        if from > 0.5 {
            if sim.holder_of(bit).is_some() { kept.push(to - from) } else { gone.push(to - from) }
        }
    }
    assert_eq!(kept.len(), count);
    assert!(!gone.is_empty() && gone.iter().all(|long| *long < 0.45), "a top went: {gone:?}");
    // They don't all lie still at the same moment, so only on the whole the shortest of the short ones went.
    kept.retain(|long| *long < 0.45);
    let middle = |all: &[f64]| all.iter().sum::<f64>() / all.len() as f64;
    assert!(middle(&gone) < middle(&kept), "{gone:?} went, {kept:?} stayed");
}

#[test]
fn a_few_bits_all_stay() {
    let (mut sim, _, before) = volley("few", 10);
    until(&mut sim, 6.0);
    assert_eq!(names(&sim).len() - before, 20);
}

fn material(name: &str) -> Material {
    Material::read(&std::fs::read_to_string(format!("{MATERIALS}/{name}.material.ron")).unwrap()).unwrap()
}

fn piece(material: &Material, thick: f64) -> Struck<'_> {
    Struck { material, face: DVec3::Z, thick, grain: DVec3::Y, long: 3.0 }
}

/// A round tip of 1 cm with 216 J, like 3 kg at 12 m/s. By strength x area x way 25 mm of oak take 18 MPa x 0.79 cm2 x
/// 25 mm = 35 J. Sand pushes back with 4.3 MPa x 0.79 cm2 = 340 N, which stops it after 0.64 m; less if it rubs. The
/// weight isn't in these sums, so three times as much is far more than it may matter.
#[test]
fn a_heavy_pick_goes_through_a_board_and_deep_into_sand() {
    let (oak, sand) = (material("oak"), material("sand"));
    let picks = [1.0, 3.0, 10.0].map(|mass: f64| Blow { blunt: 0.005, ..blade(0.01, mass, (432.0 / mass).sqrt()) });
    let (board, span) = (piece(&oak, 0.025), Span { wide: 0.2, arms: [0.5; 2] });
    let free = picks.map(|pick| board.strike(&pick).unwrap());
    let held = picks.map(|pick| board.strike_held(&pick, &span).unwrap());
    for [light, pick, heavy] in [free, held] {
        assert_eq!(pick.end, End::Through, "{pick:?}");
        let taken = [light.taken, pick.taken, heavy.taken];
        assert!(taken[1] <= 3.0 * taken[0] && taken[2] <= 3.0 * taken[0].min(taken[1]), "{taken:?} J");
    }
    let deep = piece(&sand, 3.0).strike(&picks[1]).unwrap();
    assert!(deep.end == End::Stuck && (0.2..=1.0).contains(&deep.depth), "{deep:?}");
}

/// The other side of it, as in `blow_limits.rs`: an arrow with 38 J sticks in an inch of oak, from experience. Sand
/// stops bullets within 15 to 45 cm, from army handbooks, and for the musket ball Didion's sum gives 24.
#[test]
fn arrows_and_bullets_still_stop() {
    let (oak, sand) = (material("oak"), material("sand"));
    let arrow = piece(&oak, 0.0254).strike(&blade(0.008, 0.025, 55.0)).unwrap();
    assert!(arrow.end == End::Stuck && arrow.velocity.length() < 0.5, "{arrow:?}");
    let musket = Blow { blunt: 0.009, ..blade(0.018, 0.03, 400.0) };
    let rifle = Blow { blunt: 0.001, ..blade(0.0078, 0.0095, 840.0) };
    for blow in [musket, rifle] {
        let outcome = piece(&sand, 3.0).strike(&blow).unwrap();
        assert!(outcome.end == End::Stuck && (0.15..=0.45).contains(&outcome.depth), "{outcome:?}");
    }
}

/// KNOWN LIMIT, not how it should be: a pebble of 50 g at 15 m/s breaks a real pane of 50 by 50 cm and 4 mm, see
/// `blow_limits.rs`. In a scene only sticks break. Once glass has a break of its own, turn this around.
#[test]
fn known_limit_a_square_pane_in_a_scene_does_not_break_yet() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("mended-materials");
    std::fs::create_dir_all(&folder).unwrap();
    let strength = "strength: (crushing: 1000, bending: 45), toughness: (along: 8, across: 8), stiffness: 70";
    let inside = "inside: (color: (0.7, 0.85, 0.8), roughness: 0.05)";
    let glass = format!("(density: 2500, {strength}, fails: Shatters, {inside})");
    std::fs::write(folder.join("glass.material.ron"), glass).unwrap();
    let solid = "((position: (0, 1, 0), rotation: (0, 0, 0, 1)), Box(half: (0.25, 0.25, 0.002)))";
    let pane = format!("(name: \"pane\", of: \"glass\", solid: [{solid}], grain: Some((0, 1, 0))),");
    let sides = [(-0.25, "(-1, 0, 0)"), (0.25, "(1, 0, 0)")];
    let nails = sides.map(|(x, way)| nail("pane", "ground", [x, 1.0], way)).concat();
    let (mut sim, _) = scene("pane", &pane, &nails, &folder);

    let pebble = Blow { blunt: 0.0165, ..blade(0.033, 0.05, 15.0) };
    let strike = blow_at(&sim, DVec3::new(0.0, 1.0, 0.002), pebble);
    let answers = order(&mut sim, vec![strike]);
    assert!(matches!(&answers[..], [Answer::Struck(outcome)] if !outcome.snaps), "{answers:?}");
    steps(&mut sim, 60);
    assert_eq!(sim.holder_of(first()), Some(it()));
    assert!(sim.breaks(it()).is_empty());
}
