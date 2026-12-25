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

/// Not a gate: the scene that is shown to people, and the same in the full test sea.
#[test]
fn the_final_scene_plays_and_repeats_exactly() {
    let run = |name: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../scenarios/{name}.scenario.ron"));
        play(&mut Sim::load(&path).unwrap(), 40.0).unwrap().0
    };
    let (first, second, stress) = std::thread::scope(|scope| {
        let runs = ["m1", "m1", "m1_stress"].map(|name| scope.spawn(move || run(name)));
        runs.map(|run| run.join().unwrap()).into()
    });
    assert_eq!(first, second);
    // In the full sea the upper crates fall off the lower ones. They must still stay aboard.
    for (report, roll, slide) in [(first, 20.0, 0.10), (stress, 40.0, f64::INFINITY)] {
        assert_eq!((report.floats.len(), report.props.len(), report.characters.len()), (2, 10, 3));
        for ship in &report.floats {
            assert!((3.0..roll).contains(&ship.max_heel_deg.unwrap()), "{ship:?}");
        }
        assert_eq!((report.shots.fired, report.shots.on_target), (6, 6), "{:?}", report.shots);
        for item in &report.props {
            assert!(item.overboard.is_none() && item.lowest > 1.5 && item.max_slide_m.unwrap() < slide, "{item:?}");
        }
        for person in &report.characters {
            assert!(person.lowest > -0.6 && person.standing_drift_m.unwrap() < 0.05, "{person:?}");
        }
    }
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

fn failures(name: &str, report: &Report) -> String {
    (gates::find(name).unwrap().check)(report).join("\n")
}

#[test]
fn nothing_measured_is_not_a_pass() {
    let mut calm = report("calm", 6.0);
    calm.prop_contacts =
        ContactReport { moving: Depths::default(), settled: Depths::default(), longest_over_20mm_s: None };
    assert_eq!(failures("calm", &calm).matches("wasn't measured").count(), 2);
    assert_eq!(failures("waves_1", &calm).matches("wasn't measured").count(), 3);
}

#[test]
fn a_scene_without_its_ship_fails() {
    // As when her float data is missing: she sinks, and there is nothing to report about floating.
    let (mut calm, mut volley) = (report("calm", 6.0), report("volley", 6.0));
    calm.floats.clear();
    volley.floats.pop();
    for name in gates::GATES.iter().map(|gate| gate.name).filter(|name| *name != "volley") {
        assert!(failures(name, &calm).contains("floating hulls are [], not [\"hull\"]"), "{name}");
    }
    assert!(failures("volley", &volley).contains("floating hulls are [\"hull\"], not"));
}

#[test]
fn a_still_ship_proves_nothing_about_a_moving_one() {
    let mut calm = report("calm", 6.0);
    for name in ["waves_1", "volley", "people", "people_leaned_on_1", "people_knocked_1"] {
        assert!(failures(name, &calm).contains("she hardly moved"), "{name}");
    }
    assert!(failures("heel", &calm).contains("only ever heeled 0.0 degrees"));
    calm.floats[0].max_heel_from_start_deg = 20.0;
    assert_eq!(failures("heel", &calm), "");
}

#[test]
fn nobody_walking_proves_nothing_about_walking() {
    let mut report = report("people", 32.0);
    // One walk of 6 s at 1.4 m/s so far.
    let walked = report.characters[0].walked_m;
    assert!((8.0..8.6).contains(&walked), "walked {walked} m");
    assert!(failures("people", &report).contains("nobody walked further than 8."));
    report.characters[0].walked_m = 40.0;
    assert!(!failures("people", &report).contains("nobody walked"));
}

#[test]
fn crates_may_go_over_the_side_but_not_through_it() {
    let mut report = report("waves_1", 60.0);
    assert_eq!(failures("waves_1", &report), "");
    let gone = |through_the_side| Some(Overboard { at_s: 9.7, height: 2.0, through_the_side });
    report.props[9].overboard = gone(false);
    assert_eq!(failures("waves_1", &report), "crate_09 went overboard");
    assert!(!failures("people", &report).contains("crate_09"));
    report.props[9].overboard = gone(true);
    assert!(failures("people", &report).contains("crate_09 went through the side at 9.7 s"));
    report.props[9].lowest = -3.0;
    assert!(failures("people", &report).contains("crate_09 went through the deck"));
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

/// Not a gate: Milestone 2's scene for judging the look. The ship must be where the cameras expect her.
#[test]
fn the_ship_sails_along_the_shore() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/m2.scenario.ron");
    let mut sim = Sim::load(&path).unwrap();
    let ahead = sim.scenario().objects[0].body.motion.linear.normalize();
    let report = play(&mut sim, 30.0).unwrap().0;
    let ship = sim.frame().objects[0].value;
    let (along, aside) = (ship.position.dot(ahead), ship.position.cross(ahead).y.abs());
    // The push alone makes 3.5 m/s, or 105 m. The waves add about a tenth. The shore begins 54 m to port.
    assert!((100.0..130.0).contains(&along) && aside < 10.0, "{along} m along, {aside} m aside");
    let turned = (ship.rotation * eng_core::DVec3::NEG_Z).angle_between(ahead).to_degrees();
    assert!(turned < 10.0 && report.floats[0].max_heel_deg.unwrap() < 15.0, "turned {turned}, {:?}", report.floats);
    assert!(report.characters[0].standing_drift_m.unwrap() < 0.05 && report.characters[0].lowest > 1.4);
}
