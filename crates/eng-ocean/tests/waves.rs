//! Checks `GerstnerOcean` against the shared formula, written out again here on purpose.

use eng_core::*;
use eng_ocean::*;
use std::f64::consts::TAU;

fn m1() -> SeaState {
    SeaState::from_ron(include_str!("../../../scenarios/m1.sea.ron")).unwrap()
}

/// Close to folding (0.95), with sharp crests.
fn steep() -> SeaState {
    let wave = |wavelength: f64, heading_deg, fold: f64| Wave {
        amplitude: fold * wavelength / TAU,
        wavelength,
        heading_deg,
        steepness: 1.0,
        phase: 0.4,
    };
    SeaState {
        waves: vec![wave(60.0, 30.0, 0.5), wave(25.0, 75.0, 0.3), wave(11.0, 300.0, 0.15)],
        ..Default::default()
    }
}

/// The formula from the interfaces: where the water resting at (x, z) is now.
fn displaced(sea: &SeaState, x: f64, z: f64, t: f64) -> DVec3 {
    let mut p = DVec3::new(x, 0.0, z);
    for w in &sea.waves {
        let heading = w.heading_deg.to_radians();
        let (dx, dz) = (heading.sin(), -heading.cos());
        let k = TAU / w.wavelength;
        let theta = k * (dx * x + dz * z) - (9.81 * k).sqrt() * t + w.phase;
        p += DVec3::new(
            w.steepness * w.amplitude * dx * theta.cos(),
            w.amplitude * theta.sin(),
            w.steepness * w.amplitude * dz * theta.cos(),
        );
    }
    p
}

const PLACES: [(f64, f64, f64); 4] = [(0.0, 0.0, 0.0), (-40.0, 25.0, 7.3), (1e5, -1e5, 61.0), (300.0, 9e4, 3600.0)];

#[test]
fn height_matches_a_dense_displaced_mesh() {
    const SPACING: f64 = 0.1;
    const CELLS: usize = 300;
    for (sea, name) in [(m1(), "m1"), (steep(), "steep")] {
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        let mut worst: f64 = 0.0;
        for (x0, z0, t) in PLACES {
            let vertex = |i: usize, j: usize| displaced(&sea, x0 + i as f64 * SPACING, z0 + j as f64 * SPACING, t);
            for i in 0..CELLS {
                for j in 0..CELLS {
                    let middle = (vertex(i, j) + vertex(i + 1, j) + vertex(i, j + 1)) / 3.0;
                    worst = worst.max((ocean.sample(middle.x, middle.z, t).height - middle.y).abs());
                }
            }
        }
        println!("{name}: worst height error {:.3} mm", worst * 1000.0);
        assert!(worst < 0.01, "{name}: {worst} m");
    }
}

#[test]
fn normals_match_numerical_slopes() {
    const STEP: f64 = 1e-3;
    for sea in [m1(), steep()] {
        let ocean = GerstnerOcean::new(sea).unwrap();
        for (x0, z0, t) in PLACES {
            for i in 0..400 {
                let (x, z) = (x0 + i as f64 * 0.37, z0 - i as f64 * 0.23);
                let height = |dx, dz| ocean.sample(x + dx, z + dz, t).height;
                let slope_x = (height(STEP, 0.0) - height(-STEP, 0.0)) / (2.0 * STEP);
                let slope_z = (height(0.0, STEP) - height(0.0, -STEP)) / (2.0 * STEP);
                let expected = DVec3::new(-slope_x, 1.0, -slope_z).normalize();
                let error = (ocean.sample(x, z, t).normal - expected).length();
                assert!(error < 1e-3, "at ({x}, {z}): off by {error}");
            }
        }
    }
}

#[test]
fn velocity_is_that_of_the_water_itself() {
    const STEP: f64 = 1e-4;
    for sea in [m1(), steep()] {
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        for (x0, z0, t) in PLACES {
            for i in 0..200 {
                let (x, z) = (x0 + i as f64 * 0.7, z0 + i as f64 * 0.4);
                let now = displaced(&sea, x, z, t);
                let expected = (displaced(&sea, x, z, t + STEP) - displaced(&sea, x, z, t - STEP)) / (2.0 * STEP);
                let error = (ocean.sample(now.x, now.z, t).velocity - expected).length();
                assert!(error < 1e-3, "at ({x}, {z}): off by {error} m/s");
            }
        }
    }
}

#[test]
fn seas_on_the_edge_of_folding_still_solve() {
    for fold in [0.99, 0.9999, 0.999_999_9] {
        let wave =
            Wave { amplitude: fold * 200.0 / TAU, wavelength: 200.0, heading_deg: 0.0, steepness: 1.0, phase: 0.0 };
        let sea = SeaState { waves: vec![wave], ..Default::default() };
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        for i in 0..2000 {
            let expected = displaced(&sea, 0.0, i as f64 * 0.1, 0.0);
            let got = ocean.sample(expected.x, expected.z, 0.0);
            assert!((got.height - expected.y).abs() < 0.01, "fold {fold}, z {}: {got:?}", expected.z);
            assert!(got.normal.is_finite() && got.velocity.is_finite());
        }
    }
}

/// Where several sharp crests meet, plain Newton steps jump back and forth without ever arriving.
#[test]
fn meeting_crests_on_the_edge_of_folding_still_solve() {
    // A sine peaks a quarter turn in, so this phase puts a crest of every wave at the origin.
    let wave = |wavelength: f64, heading_deg, fold: f64| Wave {
        amplitude: fold * wavelength / TAU,
        wavelength,
        heading_deg,
        steepness: 1.0,
        phase: TAU / 4.0,
    };
    for turn in [0.0, 40.0] {
        let waves = vec![wave(90.0, 0.0, 0.4), wave(31.0, turn, 0.35), wave(7.0, -turn, 0.2499)];
        let sea = SeaState { waves, ..Default::default() };
        let ocean = GerstnerOcean::new(sea.clone()).unwrap();
        for i in -150..150 {
            for j in -150..150 {
                let expected = displaced(&sea, i as f64 * 0.1, j as f64 * 0.1, 0.0);
                let got = ocean.sample(expected.x, expected.z, 0.0).height;
                assert!((got - expected.y).abs() < 1e-3, "turn {turn}, at {expected}: got height {got}");
            }
        }
    }
}

#[test]
fn a_sea_without_waves_is_flat() {
    let calm = GerstnerOcean::new(SeaState::default()).unwrap();
    assert_eq!(calm.sample(3.0, -4.0, 5.0), FlatWater::default().sample(3.0, -4.0, 5.0));
}

#[test]
fn bad_seas_are_rejected_with_a_reason() {
    let good = Wave { amplitude: 1.0, wavelength: 50.0, heading_deg: 0.0, steepness: 0.5, phase: 0.0 };
    let cases = [
        (Wave { wavelength: 0.0, ..good }, "wavelength"),
        (Wave { wavelength: -5.0, ..good }, "wavelength"),
        (Wave { amplitude: f64::NAN, ..good }, "finite"),
        (Wave { phase: f64::INFINITY, ..good }, "finite"),
        (Wave { amplitude: -1.0, ..good }, "negative"),
        (Wave { steepness: -0.1, ..good }, "negative"),
        (Wave { amplitude: 9.0, steepness: 1.0, ..good }, "fold"),
    ];
    for (wave, reason) in cases {
        let error =
            GerstnerOcean::new(SeaState { waves: vec![good, wave], ..Default::default() }).unwrap_err().to_string();
        assert!(error.contains(reason), "{wave:?} gave: {error}");
    }
    assert!(SeaState::from_ron("(waves: [(amplitude: 1.0)])").is_err());
}

/// The strangest waves that are let in still give numbers and a normal of length 1.
#[test]
fn whatever_is_let_in_gives_numbers() {
    let sea = |amplitude: f64, wavelength: f64| SeaState {
        waves: vec![Wave { amplitude, wavelength, heading_deg: 45.0, steepness: 0.0, phase: 0.0 }],
        ..Default::default()
    };
    for wavelength in [1e-200, 1e-4, 1e10, 0.0, -1.0] {
        let error = sea(1.0, wavelength).validate().unwrap_err().to_string();
        assert!(error.contains("wave 0: wavelength"), "{error}");
    }
    assert!(sea(1e200, 10.0).validate().unwrap_err().to_string().contains("amplitude"));
    for (amplitude, wavelength) in [(1000.0, 0.001), (1000.0, 1e9), (0.0, 0.001)] {
        let ocean = GerstnerOcean::new(sea(amplitude, wavelength)).unwrap();
        for i in 0..50 {
            let water = ocean.sample(f64::from(i) * 0.37, f64::from(i) * 1.13, f64::from(i) * 0.1);
            let fine = water.height.is_finite() && water.velocity.is_finite();
            assert!(fine && (water.normal.length() - 1.0).abs() < 1e-9, "{amplitude}, {wavelength}: {water:?}");
        }
    }
}
