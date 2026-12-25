//! Every physics gate on the floating hulls. `cargo xtask sim --soak` runs the same scenes for 10 minutes each.

use eng_sim::*;
use std::path::Path;

fn pass(name: &str) {
    let gate = gates::find(name).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../scenarios/gates/{name}.scenario.ron"));
    let mut sim = Sim::load(&path).unwrap();
    let seconds = sim.scenario().duration;
    let failures = (gate.check)(&play(&mut sim, seconds).unwrap().0);
    assert!(failures.is_empty(), "\n  {}", failures.join("\n  "));
}

#[test]
fn calm_sea() {
    pass("calm");
}

#[test]
fn back_from_a_20_degree_heel() {
    pass("heel");
}

#[test]
fn test_sea_1() {
    pass("waves_1");
}

#[test]
fn test_sea_2() {
    pass("waves_2");
}

#[test]
fn test_sea_3() {
    pass("waves_3");
}

#[test]
fn test_sea_4() {
    pass("waves_4");
}

#[test]
fn a_hundred_shots_between_moving_ships() {
    pass("volley");
}

#[test]
fn the_whole_scene_plays_and_repeats_exactly() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/m1.scenario.ron");
    let once = || {
        let mut sim = Sim::load(&path).unwrap();
        play(&mut sim, 30.0).unwrap().0
    };
    let report = once();
    assert_eq!(report, once());
    assert_eq!((report.shots.fired, report.shots.on_target), (6, 6), "{:?}", report.shots);
    assert_eq!((report.floats.len(), report.props.len(), report.characters.len()), (2, 10, 1));
}
