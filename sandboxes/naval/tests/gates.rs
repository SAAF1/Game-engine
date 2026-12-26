//! Every physics gate on the floating hulls. `cargo xtask sim --soak` runs the same scenes for 10 minutes each.

use eng_sim::*;
use naval::{GATES, find, scene};
use std::path::Path;

fn pass(name: &str) {
    let gate = find(name).unwrap();
    let mut sim = Sim::load(&scene(name)).unwrap();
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
    let failures = (find("people_leaned_on_2").unwrap().check)(&report("people_leaned_on_2", 60.0));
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
        assert_eq!((report.shots.launched, report.shots.on_target), (6, 6), "{:?}", report.shots);
        for item in &report.props {
            assert!(item.fell_off.is_none() && item.lowest > 1.5 && item.max_slide_m.unwrap() < slide, "{item:?}");
        }
        for person in &report.characters {
            assert!(person.lowest > -0.6 && person.standing_drift_m.unwrap() < 0.05, "{person:?}");
        }
    }
}

#[test]
fn a_muzzle_inside_the_ship_names_the_event() {
    let path = scene("volley");
    let folder = path.parent().unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    // Third shot, from the middle of the starboard side.
    let mut shots = text.split("offset: (7.5, 1.0, 0.0)");
    let text = format!(
        "{0}offset: (7.5, 1.0, 0.0){1}offset: (7.5, 1.0, 0.0){2}offset: (6.85, 1.0, 0.0){3}",
        shots.next().unwrap(),
        shots.next().unwrap(),
        shots.next().unwrap(),
        shots.collect::<Vec<_>>().join("offset: (7.5, 1.0, 0.0)")
    );
    let here = folder.to_str().unwrap().replace('\\', "/");
    let text = text.replace("\"../", &format!("\"{here}/../"));
    let text = text.replace("model: \"", &format!("model: \"{here}/"));
    let text = text.replace("sea: \"", &format!("sea: \"{here}/"));
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("muzzle.scenario.ron");
    std::fs::write(&path, text).unwrap();
    let mut sim = Sim::load(&path).unwrap();
    let error = play(&mut sim, 10.0).unwrap_err().to_string();
    assert!(error.contains("muzzle.scenario.ron: event 2 ") && error.contains("inside `hull`"), "{error}");
}

/// The report of a passing run, for the tests below to spoil.
fn report(name: &str, seconds: f64) -> Report {
    play(&mut Sim::load(&scene(name)).unwrap(), seconds).unwrap().0
}

fn failures(name: &str, report: &Report) -> String {
    (find(name).unwrap().check)(report).join("\n")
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
    for name in GATES.iter().map(|gate| gate.name).filter(|name| !name.ends_with("volley")) {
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
    let gone = |through_the_side| Some(FellOff { at_s: 9.7, height: 2.0, through_the_side });
    report.props[9].fell_off = gone(false);
    assert_eq!(failures("waves_1", &report), "crate_09 went overboard");
    assert!(!failures("people", &report).contains("crate_09"));
    report.props[9].fell_off = gone(true);
    assert!(failures("people", &report).contains("crate_09 went through the side at 9.7 s"));
    report.props[9].lowest = -3.0;
    assert!(failures("people", &report).contains("crate_09 went through the deck"));
}

#[test]
fn a_hit_beside_the_plank_fails_even_where_it_was_expected() {
    let mut report = report("volley", 110.0);
    let check = find("volley").unwrap().check;
    assert!(check(&report).is_empty());
    // On the ship's side, just below the plank and further out.
    let side = Some(("target".to_owned(), [-7.0, 1.0, 0.0]));
    report.shots.shots[7].expected = side.clone();
    report.shots.shots[7].hit = side;
    report.shots.shots[7].error_m = Some(0.0);
    let failures = check(&report);
    assert!(failures.len() == 1 && failures[0].contains("shot 7"), "{failures:?}");
}

/// Which way a tumbling crate goes is luck: moving one by a micrometre changes it, and so does another kind of
/// processor. No scene may pass only by luck, so each has to pass however one of its ten crates is nudged.
#[test]
#[ignore = "long: run with --ignored"]
fn a_nudge_of_a_micrometre_fails_no_scene_with_crates() {
    let scenes = (GATES.iter()).filter(|gate| !gate.only_lifted && gate.name != "calm");
    let runs: Vec<_> = scenes.flat_map(|gate| (0..20).map(move |nudge| (gate, nudge))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, usize::from) {
            scope.spawn(|| {
                while let Some((gate, nudge)) = runs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let Some(path) = nudged(gate.name, nudge % 10, if *nudge < 10 { 1e-6 } else { -1e-6 }) else {
                        continue;
                    };
                    let mut sim = Sim::load(&path).unwrap();
                    let seconds = sim.scenario().duration;
                    for failure in (gate.check)(&play(&mut sim, seconds).unwrap().0) {
                        failed.lock().unwrap().push(format!("{}, nudge {nudge}: {failure}", gate.name));
                    }
                }
            });
        }
    });
    let mut failed = failed.into_inner().unwrap();
    failed.sort();
    assert!(failed.is_empty(), "\n  {}", failed.join("\n  "));
}

/// A copy of a scene with one crate moved across the deck by `by` metres. `None` if it has no crates.
fn nudged(name: &str, crate_number: usize, by: f64) -> Option<std::path::PathBuf> {
    let from = scene(name);
    let mut copy = Scenario::load(&from).unwrap();
    let beside = |file: std::path::PathBuf| from.parent().unwrap().join(file);
    copy.sea = copy.sea.map(beside);
    for object in &mut copy.objects {
        object.model = object.model.take().map(|model| beside(model.into()).to_str().unwrap().to_owned());
    }
    let crate_name = format!("crate_{crate_number:02}");
    copy.objects.iter_mut().find(|object| object.name == crate_name)?.body.pose.position.x += by;
    let way = if by > 0.0 { "right" } else { "left" };
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}_{crate_name}_{way}.scenario.ron"));
    std::fs::write(&to, ron::to_string(&copy).unwrap()).unwrap();
    Some(to)
}
