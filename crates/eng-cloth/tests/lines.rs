//! The ropes, cables and chains of `assets/lines` as they come out, against what is sold.

use eng_cloth::LineKind;
use serde::Deserialize;
use std::{fs, path::Path};

const LINES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/lines");

#[test]
fn lines_weigh_what_real_ones_do() {
    // kg/m from tables of sellers. A chain of 8 mm wire, a cable of 12 mm, a laid hemp rope of 30 mm.
    for (name, density, least, most) in
        [("chain", 7850.0, 1.3, 1.5), ("steel-cable", 7850.0, 0.5, 0.6), ("hemp-rope", 1000.0, 0.55, 0.75)]
    {
        let text = fs::read_to_string(Path::new(LINES).join(format!("{name}.line.ron"))).unwrap();
        let line = LineKind::read(&text).unwrap().line(density, 1.0);
        assert!((least..=most).contains(&line.weight), "{name}: {} kg/m", line.weight);
    }
}

#[derive(Deserialize)]
struct Material {
    density: f64,
    strength: Strength,
    stiffness: f64,
}

#[derive(Deserialize)]
struct Strength {
    bending: f64,
}

/// Stress / sqrt(stiffness x density), the speed of a torn end by rule 10 of docs/specs/BREAKING.md, which names these two.
#[test]
fn torn_ends_spring_back_as_fast_as_the_plan_says() {
    for (name, planned) in [("hemp-rope", 65.3), ("steel-cable", 29.0)] {
        let kind = LineKind::read(&fs::read_to_string(Path::new(LINES).join(format!("{name}.line.ron"))).unwrap());
        let file = Path::new(LINES).join(format!("../materials/{}.material.ron", kind.unwrap().of));
        let of: Material = ron::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        let speed = of.strength.bending * 1e6 / (of.stiffness * 1e9 * of.density).sqrt();
        assert!((speed / planned - 1.0).abs() < 0.03, "{name}: {speed:.1} m/s, not {planned}");
    }
}

#[test]
fn every_file_is_read() {
    for file in fs::read_dir(LINES).unwrap().map(|file| file.unwrap().path()) {
        LineKind::read(&fs::read_to_string(&file).unwrap())
            .unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    }
}
