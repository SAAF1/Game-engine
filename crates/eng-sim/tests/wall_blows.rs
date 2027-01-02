//! One blow into brick and stone, against answers that someone else wrote before the code:
//! `docs/research/breaking/expected-wall.md`.

use eng_core::DVec3;
use eng_sim::blows::{Blow, End, Material, Struck};
use serde::Deserialize;

#[derive(Deserialize)]
struct Depth {
    wall: String,
    ball: f64,
    across: f64,
    speed: f64,
    least: f64,
    most: f64,
}

#[derive(Deserialize)]
struct After {
    wall: String,
    thick: f64,
    ball: f64,
    across: f64,
    speed: f64,
    least: f64,
    most: f64,
}

#[derive(Deserialize)]
struct Pick {
    into: String,
    least: f64,
    most: f64,
}

/// What else is in the file is for the walls in a scene.
#[derive(Deserialize)]
struct Expected {
    depths: Vec<Depth>,
    speeds_after: Vec<After>,
    pickaxe: Vec<Pick>,
}

fn root(path: &str) -> String {
    std::fs::read_to_string(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn expected() -> Expected {
    ron::from_str(&root("docs/research/breaking/expected-wall.ron")).unwrap()
}

fn material(name: &str) -> Material {
    Material::read(&root(&format!("assets/materials/{name}.material.ron"))).unwrap()
}

fn strikes(into: &Material, thick: f64, blow: Blow) -> eng_sim::blows::Outcome {
    Struck { material: into, face: DVec3::Z, thick, grain: DVec3::X, long: 10.0 }.strike(&blow).unwrap()
}

fn ball(mass: f64, across: f64, speed: f64) -> Blow {
    Blow { velocity: DVec3::Z * speed, mass, wide: across, blunt: across / 2.0, edge: DVec3::ZERO, high: 0.0 }
}

#[test]
fn balls_go_as_deep_as_expected() {
    let mut wrong = Vec::new();
    for Depth { wall, ball: mass, across, speed, least, most } in expected().depths {
        let depth = strikes(&material(&wall), 20.0, ball(mass, across, speed)).depth;
        println!("{wall} {mass} kg {speed} m/s: {depth:.3} ({least} to {most})");
        if !(least..=most).contains(&depth) {
            wrong.push((wall, mass, speed, depth, least, most));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn balls_come_out_as_fast_as_expected() {
    let mut wrong = Vec::new();
    for After { wall, thick, ball: mass, across, speed, least, most } in expected().speeds_after {
        let outcome = strikes(&material(&wall), thick, ball(mass, across, speed));
        let after = if outcome.end == End::Through { outcome.velocity.length() } else { 0.0 };
        println!("{wall} {thick} m, {mass} kg {speed} m/s: {after:.0} ({least} to {most})");
        if !(least..=most).contains(&after) {
            wrong.push((wall, thick, mass, speed, after, least, most));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_pickaxe_goes_as_deep_as_expected() {
    for Pick { into, least, most } in expected().pickaxe {
        // A point that is 4 mm across and widens by 40 degrees is a centimetre thick once it is 8 mm in.
        let pick =
            Blow { velocity: DVec3::Z * 10.0, mass: 2.5, wide: 0.01, blunt: 0.005, edge: DVec3::ZERO, high: 0.0 };
        let depth = strikes(&material(&into), 0.5, pick).depth;
        println!("{into}: {depth:.4} ({least} to {most})");
        assert!((least..=most).contains(&depth), "{into}: {depth}");
    }
}
