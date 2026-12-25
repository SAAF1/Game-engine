//! Milestone 1's gates again, with their own limits, on a sea made by a wind instead of the three waves they
//! were written for. Calm scenes are left out: they have no waves to exchange.

use eng_sim::*;
use std::path::Path;

/// Plays one gate scene on `m2.sea.ron`, or on another sea with the same wind.
fn pass(name: &str, seed: u64) {
    let scenarios = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").canonicalize().unwrap();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("wind_{name}_{seed}"));
    std::fs::create_dir_all(&folder).unwrap();
    let read = |file: &str| std::fs::read_to_string(scenarios.join(file)).unwrap();

    let sea = read("m2.sea.ron");
    assert!(sea.contains("seed: 1,"));
    std::fs::write(folder.join("wind.sea.ron"), sea.replace("seed: 1,", &format!("seed: {seed},"))).unwrap();

    let text = read(&format!("gates/{name}.scenario.ron"));
    let (before, rest) = text.split_once("sea: \"").unwrap();
    let (old, after) = rest.split_once('"').unwrap();
    assert!(old.contains("m1"), "{name} plays on {old}");
    let models = format!("\"{}/", scenarios.to_str().unwrap().replace('\\', "/"));
    let path = folder.join("scene.scenario.ron");
    std::fs::write(&path, format!("{before}sea: \"wind.sea.ron\"{}", after.replace("\"../", &models))).unwrap();

    let gate = gates::find(name).unwrap();
    let mut sim = Sim::load(&path).unwrap();
    let seconds = sim.scenario().duration;
    let report = play(&mut sim, seconds).unwrap().0;
    let failures = (gate.check)(&report);
    println!("{name}, seed {seed}, {seconds} s: {} failures", failures.len());
    for float in &report.floats {
        println!("  {float:?}");
    }
    assert!(failures.is_empty(), "{name}, seed {seed}:\n  {}", failures.join("\n  "));
}

macro_rules! gates {
    ($($test:ident: $name:literal, $seed:literal;)*) => {
        $(#[test]
        fn $test() {
            pass($name, $seed);
        })*
    };
}

gates! {
    waves_1: "waves_1", 1;
    waves_2: "waves_2", 2;
    waves_3: "waves_3", 3;
    waves_4: "waves_4", 4;
    volley: "volley", 1;
    people: "people", 1;
    leaned_on_1: "people_leaned_on_1", 5;
    leaned_on_2: "people_leaned_on_2", 6;
    leaned_on_3: "people_leaned_on_3", 7;
    leaned_on_4: "people_leaned_on_4", 1;
    knocked_1: "people_knocked_1", 7;
    knocked_2: "people_knocked_2", 1;
}
