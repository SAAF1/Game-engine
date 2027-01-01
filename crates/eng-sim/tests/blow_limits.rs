//! What one blow got wrong as long as it only crushed: the known limits in row c of `docs/specs/BREAKING.md`. Written
//! before the code, each limit in tests of its own.
//!
//! By hand, for a bar that is held at both ends and pushed in the middle (s = bending strength, L = between the holds):
//! it breaks at a force of 2 s w t^2 / (3 L) and has then stored s^2 x volume / (18 E).

use eng_core::{DQuat, DVec3};
use eng_sim::blows::*;
use std::ops::RangeInclusive;

fn material(name: &str) -> Material {
    let path = format!("{}/../../assets/materials/{name}.material.ron", env!("CARGO_MANIFEST_DIR"));
    Material::read(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Window glass, from memory: bends up to 45 MPa, is crushed at 1,000, tears for (0.75 MPa m^0.5)^2 / 70 GPa = 8 J/m2.
fn glass() -> Material {
    let strength = "strength: (crushing: 1000, bending: 45), toughness: (along: 8, across: 8), stiffness: 70";
    let inside = "inside: (color: (0.7, 0.85, 0.8), roughness: 0.05)";
    Material::read(&format!("(density: 2500, {strength}, fails: Shatters, {inside})")).unwrap()
}

/// The face looks along x, the grain runs along z.
fn piece(material: &Material, thick: f64, long: f64) -> Struck<'_> {
    Struck { material, face: DVec3::X, thick, grain: DVec3::Z, long }
}

/// Something round that comes straight at the face.
fn round(mass: f64, wide: f64, speed: f64) -> Blow {
    Blow { velocity: DVec3::NEG_X * speed, mass, wide, blunt: wide / 2.0, edge: DVec3::Y, high: 0.0 }
}

/// An effective 2.5 kg at 6 m/s, 45 J. Knuckles are about 8 cm wide.
fn fist() -> Blow {
    round(2.5, 0.08, 6.0)
}

/// 7.62 mm: 9.5 g at 840 m/s, 3,350 J, with a pointed tip.
fn bullet() -> Blow {
    Blow { blunt: 0.001, ..round(0.0095, 0.0078, 840.0) }
}

/// Struck in the middle between its two holds.
fn held(material: &Material, thick: f64, wide: f64, long: f64, blow: Blow) -> Outcome {
    let span = Span { wide, arms: [long / 2.0; 2] };
    let outcome = piece(material, thick, long).strike_held(&blow, &span).unwrap();
    println!("{:.1} J on {thick} m: {outcome:?}", blow.energy());
    let left = 0.5 * blow.mass * outcome.velocity.length_squared();
    assert!(outcome.taken >= 0.0 && (outcome.taken + left - blow.energy()).abs() <= 1e-6 * blow.energy());
    outcome
}

/// A pane of 50 by 50 cm breaks at 480 N and 1.6 J by the sums above. A thrown pebble of 50 g has 5.6 J, a tap 2.5 mJ.
#[test]
fn a_pebble_and_a_fist_break_a_pane() {
    let glass = glass();
    let pane = |blow| held(&glass, 0.004, 0.5, 0.5, blow);
    assert!(pane(round(0.05, 0.033, 15.0)).snaps, "a pebble");
    assert!(pane(fist()).snaps, "a fist");
    let tap = pane(round(0.02, 0.015, 0.5));
    assert!(!tap.snaps && tap.end != End::Through, "a fingertip: {tap:?}");
}

/// By the sums above a board of 60 x 20 x 3 cm takes 20 kN and 177 J, a stick of 1 m x 8 x 8 cm 34 kN and 315 J. The
/// fist has 45 J, the axe 50.
#[test]
fn a_fist_or_one_blow_of_an_axe_does_not_snap_oak() {
    let oak = material("oak");
    let board = held(&oak, 0.03, 0.2, 0.6, fist());
    assert!(!board.snaps && board.end != End::Through, "{board:?}");
    let velocity = DQuat::from_rotation_y(25.0_f64.to_radians()) * DVec3::NEG_X * 11.2;
    let axe = Blow { velocity, mass: 0.8, wide: 0.08, blunt: 0.0005, edge: DVec3::Y, high: 0.0 };
    let stick = held(&oak, 0.08, 0.08, 1.0, axe);
    assert!(!stick.snaps && (0.01..=0.025).contains(&stick.depth), "{stick:?}");
    // Without holds there is nothing to bend.
    assert!(!piece(&oak, 0.08, 1.0).strike(&axe).unwrap().snaps);
}

/// Cloth of 1 x 1 m and 0.5 mm takes up to (30 MPa)^2 / (2 x 1 GPa) x volume = 225 J before it tears. A kicked ball of
/// 0.43 kg at 25 m/s has 134 J. The iron ball loses under 2 m/s (section 2 of `expected-blows.md`).
#[test]
fn a_football_comes_back_from_canvas_and_a_cannon_ball_does_not() {
    let cloth = material("sackcloth");
    let football = held(&cloth, 0.0005, 1.0, 1.0, round(0.43, 0.22, 25.0));
    let back = football.velocity.x;
    assert!(football.end == End::Bounced && !football.snaps && back > 0.5 && back < 25.0, "{football:?}");
    let iron = held(&cloth, 0.0005, 1.0, 1.0, round(5.0, 0.112, 320.0));
    assert!(iron.end == End::Through && iron.velocity.x < -317.0, "{iron:?}");
}

/// From experience, not measured: an arrow of 25 g at 50 m/s, 31 J, sticks in an inch of wood, its head in it or just
/// out of the back. A rifle bullet with 3,350 J goes through the same board.
#[test]
fn an_arrow_stays_in_a_thin_board() {
    let arrow = Blow { blunt: 0.0005, ..round(0.025, 0.008, 50.0) };
    for name in ["oak", "pine"] {
        let wood = material(name);
        let board = piece(&wood, 0.025, 1.0);
        let stays = board.strike(&arrow).unwrap();
        assert!(stays.end == End::Stuck && stays.velocity.length() < 0.5, "{name}: {stays:?}");
        assert!((0.005..=0.025).contains(&stays.depth), "{name}: {stays:?}");
        assert_eq!(board.strike(&bullet()).unwrap().end, End::Through, "{name}");
    }
}

/// Turns the blow degree by degree from square to along the face. No degree may change the speed it leaves with by more
/// than `most`, a share of the speed it came with. Gives those speeds as shares.
fn turned(name: &str, blow: Blow, most: f64) -> Vec<f64> {
    let (material, fast) = (material(name), blow.velocity.length());
    let leaves = |degrees: u32| {
        let velocity = DQuat::from_rotation_y(f64::from(degrees).to_radians()) * blow.velocity;
        let outcome = piece(&material, 2.0, 4.0).strike(&Blow { velocity, ..blow }).unwrap();
        outcome.velocity.length() / fast
    };
    let speeds: Vec<f64> = (0..90).map(leaves).collect();
    for (degrees, two) in speeds.windows(2).enumerate() {
        let jump = (two[1] - two[0]).abs();
        assert!(jump <= most, "{name}, from {degrees} degrees on: {:.2} to {:.2} of {fast} m/s", two[0], two[1]);
    }
    assert!(speeds.iter().all(|speed| (0.0..=1.0 + 1e-9).contains(speed)));
    speeds
}

/// Spread over some 60 degrees the change is 1/60 each; an eighth is 7 times that. The ends are those of sections 1 and
/// 4: square at 50 m/s it leaves with under 10, and a ball that grazes keeps over 60%.
#[test]
fn a_ball_on_oak_does_not_jump_with_the_angle() {
    let speeds = turned("oak", round(5.0, 0.112, 60.0), 0.125);
    assert!(speeds[0] <= 0.2 && speeds[85] > 0.6, "{} square, {} at 85 degrees", speeds[0], speeds[85]);
}

/// The same eighth as on oak. Square, section 2 has it bounce or drop.
#[test]
fn a_ball_on_stone_does_not_jump_with_the_angle() {
    let speeds = turned("stone", round(5.0, 0.112, 60.0), 0.125);
    assert!(speeds[0] < 0.5 && speeds[85] > speeds[0], "{} square, {} at 85 degrees", speeds[0], speeds[85]);
}

/// Estimated: bullets begin to skip off within the last 10 degrees or so, 1/10 each; a quarter is 2.5 times that.
#[test]
fn a_bullet_does_not_jump_at_88_degrees() {
    let speeds = turned("oak", bullet(), 0.25);
    assert!(speeds[0] < 0.01 && speeds[89] > speeds[80], "{} square, {} at 89 degrees", speeds[0], speeds[89]);
}

/// Army handbooks, from memory: 15 to 45 cm of dry sand stop a rifle bullet, as it tumbles. For a round musket ball of
/// 30 g and 18 mm Didion's sum gives 20 cm at 300 m/s and 24 at 400. Soft lead flattens, so less is right too.
#[test]
fn bullets_go_as_deep_into_sand_as_real_ones() {
    let sand = material("sand");
    let goes = |blow: Blow, deep: RangeInclusive<f64>| {
        let outcome = piece(&sand, 3.0, 3.0).strike(&blow).unwrap();
        assert!(outcome.end == End::Stuck && deep.contains(&outcome.depth), "{outcome:?}, not {deep:?}");
    };
    goes(bullet(), 0.10..=0.46);
    goes(round(0.03, 0.018, 300.0), 0.08..=0.26);
    goes(round(0.03, 0.018, 400.0), 0.10..=0.30);
}
