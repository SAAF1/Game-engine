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

/// The first minute of one gate 8 scene. `cargo xtask sim`, which CI runs, plays all of them in full.
#[test]
fn a_minute_with_a_crate_against_someone() {
    let failures = (gates::find("people_leaned_on_2").unwrap().check)(&report("people_leaned_on_2", 60.0));
    assert!(failures.len() == 1 && failures[0].contains("not 5 minutes"), "{failures:?}");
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

#[test]
fn a_muzzle_inside_the_ship_names_the_event() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
    let text = std::fs::read_to_string(folder.join("gates/volley.scenario.ron")).unwrap();
    // Third shot, from the middle of the starboard side.
    let mut shots = text.split("offset: (7.5, 1.0, 0.0)");
    let text = format!(
        "{0}offset: (7.5, 1.0, 0.0){1}offset: (7.5, 1.0, 0.0){2}offset: (6.85, 1.0, 0.0){3}",
        shots.next().unwrap(),
        shots.next().unwrap(),
        shots.next().unwrap(),
        shots.collect::<Vec<_>>().join("offset: (7.5, 1.0, 0.0)")
    );
    let text = text.replace("\"../", &format!("\"{}/", folder.to_str().unwrap().replace('\\', "/")));
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("muzzle.scenario.ron");
    std::fs::write(&path, text).unwrap();
    let mut sim = Sim::load(&path).unwrap();
    let error = play(&mut sim, 10.0).unwrap_err().to_string();
    assert!(error.contains("muzzle.scenario.ron: event 2 ") && error.contains("inside `hull`"), "{error}");
}

/// The report of a passing run, for the tests below to spoil.
fn report(name: &str, seconds: f64) -> Report {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../scenarios/gates/{name}.scenario.ron"));
    play(&mut Sim::load(&path).unwrap(), seconds).unwrap().0
}

#[test]
fn nothing_measured_is_not_a_pass() {
    let mut report = report("calm", 6.0);
    report.prop_contacts =
        ContactReport { moving: Depths::default(), settled: Depths::default(), longest_over_20mm_s: None };
    let calm = (gates::find("calm").unwrap().check)(&report).join("\n");
    assert_eq!(calm.matches("wasn't measured").count(), 2, "{calm}");
    let waves = (gates::find("waves_1").unwrap().check)(&report).join("\n");
    assert_eq!(waves.matches("wasn't measured").count(), 3, "{waves}");
}

#[test]
fn a_hit_beside_the_plank_fails_even_where_it_was_expected() {
    let mut report = report("volley", 110.0);
    let check = gates::find("volley").unwrap().check;
    assert!(check(&report).is_empty());
    // On the ship's side, just below the plank and further out.
    let side = Some(("target".to_owned(), [-7.0, 1.0, 0.0]));
    report.shots.shots[7].expected = side.clone();
    report.shots.shots[7].hit = side;
    report.shots.shots[7].error_m = Some(0.0);
    let failures = check(&report);
    assert!(failures.len() == 1 && failures[0].contains("shot 7"), "{failures:?}");
}
