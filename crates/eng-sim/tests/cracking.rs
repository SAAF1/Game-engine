//! Something brittle cracks through where a blow lands: rule 4 of `docs/specs/BREAKING.md`. Every number comes from
//! `docs/research/breaking/expected-wall.ron` and the text beside it, written before the code.

mod common;
#[path = "common/walls.rs"]
mod walls;

use eng_core::*;
use eng_sim::blows::{Blow, Outcome};
use eng_sim::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use walls::*;

#[derive(Deserialize)]
struct Expected {
    cracks: Vec<Cracks>,
}

/// The one blow that cracks it, J.
#[derive(Deserialize)]
struct Cracks {
    what: String,
    on: String,
    least: f64,
    most: f64,
}

/// Where a wall is struck: the middle of a stone. And what stands there.
fn stands(test: &str, what: &str, on: &str, mortar: f64) -> (Sim, DVec3, DVec3) {
    let ((sim, _), place, way) = stands_at(test, what, on, mortar);
    (sim, place, way)
}

/// With its scenario file.
fn stands_at(test: &str, what: &str, on: &str, mortar: f64) -> ((Sim, PathBuf), DVec3, DVec3) {
    // Tests run side by side, and each has a file of its own.
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let test = &format!("{test}-{}", MADE.fetch_add(1, Ordering::Relaxed));
    let (of, stone) = match what {
        "brick" => ("brick", DVec3::new(0.215, 0.065, 0.1025)),
        "stone 0.2" => ("stone", DVec3::splat(0.2)),
        "stone 0.5" => ("stone", DVec3::splat(0.5)),
        _ => panic!("{what}"),
    };
    if on == "wall" {
        let cell = stone + DVec3::splat(JOINT);
        let wall = Wall { of, stone, leaves: 1, long: 9.0 * cell.x, high: 9.0 * cell.y };
        // Of nine in the fifth row, the one in the middle.
        return (stand_at(test, &wall.list(mortar), PLACE, |_| ()), DVec3::new(0.0, 4.5 * cell.y, 0.0), DVec3::NEG_Z);
    }
    let half = stone / 2.0;
    let text = format!(
        "(pieces: [(name: \"s\", of: {of:?}, solid: [((position: (0, {}, 0), rotation: (0, 0, 0, 1)), Box(half: ({}, {}, \
         {})))])], fastenings: [(a: \"s\", b: \"ground\", by: \"lies\", at: (0, 0, 0), toward: (0, -1, 0), area: {}, pull: \
         0, slide: 1e9)])",
        half.y,
        half.x,
        half.y,
        half.z,
        stone.x * stone.z
    );
    (stand_at(test, &text, PLACE, |_| ()), DVec3::new(0.0, stone.y, 0.0), DVec3::NEG_Y)
}

/// A hammer with a face of 5 cm at 10 m/s, as heavy as it takes. Gives whether anything broke.
fn hammer(sim: &mut Sim, place: DVec3, way: DVec3, energy: f64) -> (Outcome, bool) {
    let blow = Blow { velocity: way * 10.0, mass: energy / 50.0, wide: 0.05, blunt: 0.0, edge: DVec3::X, high: 0.05 };

    let outcome = strike(sim, place, blow);

    (outcome, !sim.frame().snapped.is_empty())
}

fn expected() -> Vec<Cracks> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/research/breaking/expected-wall.ron");
    ron::from_str::<Expected>(&std::fs::read_to_string(path).unwrap()).unwrap().cracks
}

/// The least single blow that cracks it, J.
fn need(what: &str, on: &str) -> f64 {
    let (mut low, mut high) = (1.0, 1e5);
    while high / low > 1.02 {
        let energy = f64::sqrt(low * high);
        let (mut sim, place, way) = stands(&format!("need-{what}-{on}"), what, on, 1.0);
        if hammer(&mut sim, place, way, energy).1 { high = energy } else { low = energy }
    }
    high
}

#[test]
fn one_blow_cracks_it_as_expected() {
    let mut wrong = Vec::new();
    for Cracks { what, on, least, most } in expected() {
        let need = need(&what, &on);
        println!("{what}, {on}: {need:.0} J of {least} to {most}");
        if !(least..=most).contains(&need) {
            wrong.push(format!("{what}, {on}: {need:.0} J, not {least} to {most}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_bigger_stone_needs_more() {
    let ratio = need("stone 0.5", "wall") / need("stone 0.2", "wall");
    assert!((8.0..=60.0).contains(&ratio), "{ratio}");
}

/// How many blows crack it, if that is less than `most`. Its mortar holds so well that they don't knock it out first.
fn blows(what: &str, on: &str, energy: f64, most: usize) -> Option<usize> {
    let (mut sim, place, way) = stands(&format!("blows-{what}-{on}-{energy:.0}"), what, on, 50.0);
    (1..=most).find(|_| hammer(&mut sim, place, way, energy).1)
}

#[test]
fn many_weaker_blows_crack_it_too_but_not_the_weakest() {
    for on in ["wall", "floor"] {
        let need = need("brick", on);
        let many = blows("brick", on, need / 2.0, 20).unwrap();
        assert!((2..=8).contains(&many), "{on}: {many} blows at half the need");
        assert_eq!(blows("brick", on, need * 0.09, 300), None, "{on}");
    }
}

#[test]
fn a_sledge_breaks_a_brick_and_leaves_a_big_stone() {
    assert_eq!(blows("brick", "floor", 250.0, 10), Some(1));
    assert!(blows("brick", "wall", 250.0, 10).is_some_and(|many| many <= 2));
    assert!(blows("stone 0.2", "wall", 250.0, 10).is_some_and(|many| many > 1));
    assert_eq!(blows("stone 0.5", "wall", 250.0, 10), None);
    let (mut sim, place, way) = stands("dent", "brick", "floor", 1.0);
    let depth = hammer(&mut sim, place, way, 250.0).0.depth;
    assert!((0.002..=0.008).contains(&depth), "{depth}");
}

/// A save holds how near to cracking it is.
#[test]
fn a_crack_is_remembered_in_a_save() {
    let ((mut sim, path), place, way) = stands_at("crack-save", "brick", "floor", 1.0);
    let energy = need("brick", "floor") * 0.8;
    assert!(!hammer(&mut sim, place, way, energy).1);
    let mut again = Sim::resume(&path, &sim.save().unwrap()).unwrap().sim;
    assert!(hammer(&mut sim, place, way, energy).1 && hammer(&mut again, place, way, energy).1);
    assert_eq!(sim.frame().snapped, again.frame().snapped);
}
