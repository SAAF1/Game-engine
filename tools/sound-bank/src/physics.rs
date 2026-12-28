//! Published physical modal frequency ratios for bars, plates, bells, pipes, and stick-slip oscillators,
//! plus verification against both `.sounds.ron` recipes and measured FFT peaks from `eng-audio` recordings.

use crate::analysis::AcousticMetrics;
use eng_audio::{Samples, Sound};
use serde::{Deserialize, Serialize};

/// A published textbook modal ratio reference for a physical resonant structure.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RatioSpec {
    pub sound: String,
    pub structure: String,
    pub source: String,
    /// Reference (anchor) mode frequency in Hz (typically f1 or prime/strike pitch).
    pub reference_hz: f64,
    /// Expected ratios `f_k / reference_hz` with human-readable modal labels.
    pub expected_ratios: Vec<(String, f64)>,
    /// Maximum allowed relative error for the nominal RON recipe (e.g. 0.005 = 0.5%).
    pub recipe_max_rel_err: f64,
    /// Maximum allowed relative error for a single rendered variant's FFT peaks
    /// (accounts for `eng-audio`'s ±3% per-mode frequency randomization -> up to ~6.2% ratio shift).
    pub measured_max_rel_err: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModeRatioMatch {
    pub label: String,
    pub expected_ratio: f64,
    pub actual_ratio: Option<f64>,
    pub actual_hz: Option<f64>,
    pub rel_err: Option<f64>,
    pub passed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RatioCheckResult {
    pub sound: String,
    pub structure: String,
    pub source: String,
    pub matches: Vec<ModeRatioMatch>,
    pub max_rel_err: f64,
    pub passed: bool,
}

/// Published modal ratio specifications for tonal/resonant sounds in `ship.sounds.ron`.
pub fn ship_ratio_specs() -> Vec<RatioSpec> {
    vec![
        RatioSpec {
            sound: "bell".into(),
            structure: "Cast bronze watch bell (Hum, Prime, Tierce, Quint, Nominal, Superquint, Double Octave)".into(),
            source: "Fletcher & Rossing, The Physics of Musical Instruments, 2nd ed. (Springer, 1998), Ch. 21, Table 21.1".into(),
            reference_hz: 660.0,
            expected_ratios: vec![
                ("Hum (2,0)".into(), 0.500),
                ("Prime (2,1)".into(), 1.000),
                ("Tierce (3,1)".into(), 1.1892),
                ("Quint (3,1#)".into(), 1.4983),
                ("Nominal (4,1)".into(), 2.000),
                ("Superquint (5,1)".into(), 2.9966),
                ("Double Octave (6,1)".into(), 4.000),
            ],
            recipe_max_rel_err: 0.005,
            measured_max_rel_err: 0.075,
        },
        RatioSpec {
            sound: "step-wood".into(),
            structure: "Orthotropic oak deck plank (E_L/E_T = 12, a/b = 3, modes (1,1), (2,1), (3,1))".into(),
            source: "Bucur, Acoustics of Wood, 2nd ed. (Springer, 2006), Ch. 5 Eq. 5.14; Fletcher & Rossing (1998), Ch. 3 Sec. 3.5".into(),
            reference_hz: 155.0,
            expected_ratios: vec![
                ("(1,1)".into(), 1.000),
                ("(2,1)".into(), 1.771),
                ("(3,1)".into(), 3.299),
            ],
            recipe_max_rel_err: 0.005,
            measured_max_rel_err: 0.075,
        },
        RatioSpec {
            sound: "step-wet-wood".into(),
            structure: "Moisture-loaded orthotropic oak deck plank (modes (1,1), (2,1), (3,1))".into(),
            source: "Bucur, Acoustics of Wood, 2nd ed. (Springer, 2006), Ch. 5 & Ch. 7; Fletcher & Rossing (1998), Ch. 3".into(),
            reference_hz: 142.0,
            expected_ratios: vec![
                ("(1,1)".into(), 1.000),
                ("(2,1)".into(), 1.771),
                ("(3,1)".into(), 3.299),
            ],
            recipe_max_rel_err: 0.005,
            measured_max_rel_err: 0.08,
        },
        RatioSpec {
            sound: "hull-creak".into(),
            structure: "Heavy orthotropic oak hull frame (modes (1,1), (2,1), (3,1))".into(),
            source: "Bucur, Acoustics of Wood, 2nd ed. (Springer, 2006), Ch. 5 Eq. 5.14; Fletcher & Rossing (1998), Ch. 3".into(),
            reference_hz: 58.0,
            expected_ratios: vec![
                ("(1,1)".into(), 1.000),
                ("(2,1)".into(), 1.771),
                ("(3,1)".into(), 3.299),
            ],
            recipe_max_rel_err: 0.005,
            measured_max_rel_err: 0.08,
        },
        RatioSpec {
            sound: "block-squeak".into(),
            structure: "Stick-slip wooden pulley sheave harmonic oscillator (1 : 2 : 3 : 4)".into(),
            source: "Akay, Acoustics of Friction, J. Acoust. Soc. Am. 111(4), 1525-1548 (2002); Fletcher & Rossing (1998), Ch. 5".into(),
            reference_hz: 920.0,
            expected_ratios: vec![
                ("f1".into(), 1.000),
                ("2*f1".into(), 2.000),
                ("3*f1".into(), 3.000),
                ("4*f1".into(), 4.000),
            ],
            recipe_max_rel_err: 0.005,
            measured_max_rel_err: 0.075,
        },
        RatioSpec {
            sound: "cannon-near".into(),
            structure: "Closed-open cylindrical gun bore odd harmonics (1 : 3)".into(),
            source: "Kinsler, Frey, Coppens & Sanders, Fundamentals of Acoustics, 4th ed. (Wiley, 2000), Ch. 9".into(),
            reference_hz: 46.0,
            expected_ratios: vec![
                ("f1 (bore)".into(), 1.000),
                ("3*f1 (bore)".into(), 3.000),
            ],
            recipe_max_rel_err: 0.005,
            measured_max_rel_err: 0.09,
        },
    ]
}

/// Published modal ratio specifications for tonal/resonant sounds in `land.sounds.ron`.
pub fn land_ratio_specs() -> Vec<RatioSpec> {
    vec![
        RatioSpec {
            sound: "door".into(),
            structure: "Simply-supported 2:1 rectangular plate (modes (1,1), (2,1), (3,1), (1,2), (2,2))".into(),
            source: "Fletcher & Rossing (1998), Ch. 3 Eq. 3.7; Leissa, Vibration of Plates, NASA SP-160 (1969), Ch. 4"
                .into(),
            reference_hz: 115.0,
            expected_ratios: vec![
                ("(1,1)".into(), 1.000),
                ("(2,1)".into(), 1.600),
                ("(3,1)".into(), 2.600),
                ("(1,2)".into(), 3.400),
                ("(2,2)".into(), 4.000),
            ],
            recipe_max_rel_err: 0.005,
            measured_max_rel_err: 0.075,
        },
        RatioSpec {
            sound: "latch".into(),
            structure: "Free-free Euler-Bernoulli iron latch bar (beta_n/beta_1)^2 = 1 : 2.7565 : 5.4039".into(),
            source: "Fletcher & Rossing (1998), Ch. 2 Eq. 2.63; Kinsler et al. (2000), Ch. 3 Sec. 3.12".into(),
            reference_hz: 1580.0,
            expected_ratios: vec![("mode 1".into(), 1.000), ("mode 2".into(), 2.7565), ("mode 3".into(), 5.4039)],
            recipe_max_rel_err: 0.005,
            measured_max_rel_err: 0.075,
        },
        RatioSpec {
            sound: "ladder-rung".into(),
            structure: "Clamped-clamped Euler-Bernoulli oak rung (beta_n/beta_1)^2 = 1 : 2.7565 : 5.4039".into(),
            source: "Fletcher & Rossing (1998), Ch. 2 Eq. 2.67; Kinsler et al. (2000), Ch. 3 Sec. 3.12".into(),
            reference_hz: 360.0,
            expected_ratios: vec![("mode 1".into(), 1.000), ("mode 2".into(), 2.7565), ("mode 3".into(), 5.4039)],
            recipe_max_rel_err: 0.005,
            measured_max_rel_err: 0.075,
        },
        RatioSpec {
            sound: "crate-dragged".into(),
            structure: "Orthotropic oak crate box panel (modes (1,1), (2,1), (3,1))".into(),
            source: "Bucur, Acoustics of Wood, 2nd ed. (Springer, 2006), Ch. 5 Eq. 5.14; Akay (2002)".into(),
            reference_hz: 110.0,
            expected_ratios: vec![("(1,1)".into(), 1.000), ("(2,1)".into(), 1.771), ("(3,1)".into(), 3.299)],
            recipe_max_rel_err: 0.005,
            measured_max_rel_err: 0.08,
        },
    ]
}

/// Checks a sound's nominal RON recipe modes against a published `RatioSpec`.
pub fn check_recipe_ratios(sound: &Sound, spec: &RatioSpec) -> RatioCheckResult {
    let freqs: Vec<f64> = match &sound.samples {
        Samples::Made { recipe, .. } => recipe.modes.iter().map(|m| m.hz).collect(),
        Samples::Files(_) => Vec::new(),
    };
    check_frequencies_against_spec(&freqs, spec, spec.recipe_max_rel_err)
}

/// Checks measured FFT spectral peaks from a recorded sound against a published `RatioSpec`.
/// Normalizes to the measured peak closest to `spec.reference_hz` (so playback pitch spread cancels out).
pub fn check_measured_ratios(metrics: &AcousticMetrics, spec: &RatioSpec) -> RatioCheckResult {
    let freqs: Vec<f64> = metrics.strongest_tones.iter().map(|p| p.hz).collect();
    check_frequencies_against_spec(&freqs, spec, spec.measured_max_rel_err)
}

fn check_frequencies_against_spec(freqs: &[f64], spec: &RatioSpec, tol: f64) -> RatioCheckResult {
    // Anchor to the frequency closest to spec.reference_hz (within ±15% to allow pitch_spread + mode jitter).
    let anchor = freqs
        .iter()
        .copied()
        .min_by(|a, b| (a - spec.reference_hz).abs().total_cmp(&(b - spec.reference_hz).abs()))
        .filter(|&f| (f - spec.reference_hz).abs() / spec.reference_hz <= 0.15);

    let Some(anchor_hz) = anchor else {
        let matches = spec
            .expected_ratios
            .iter()
            .map(|(label, expected)| ModeRatioMatch {
                label: label.clone(),
                expected_ratio: *expected,
                actual_ratio: None,
                actual_hz: None,
                rel_err: None,
                passed: false,
            })
            .collect();
        return RatioCheckResult {
            sound: spec.sound.clone(),
            structure: spec.structure.clone(),
            source: spec.source.clone(),
            matches,
            max_rel_err: f64::INFINITY,
            passed: false,
        };
    };

    let mut matches = Vec::with_capacity(spec.expected_ratios.len());
    let mut max_rel_err = 0.0f64;
    let mut all_passed = true;

    for (label, expected_ratio) in &spec.expected_ratios {
        let best = freqs
            .iter()
            .copied()
            .map(|hz| {
                let r = hz / anchor_hz;
                let err = (r - expected_ratio).abs() / expected_ratio;
                (hz, r, err)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));

        match best {
            Some((hz, ratio, err)) => {
                let ok = err <= tol;
                max_rel_err = max_rel_err.max(err);
                if !ok {
                    all_passed = false;
                }
                matches.push(ModeRatioMatch {
                    label: label.clone(),
                    expected_ratio: *expected_ratio,
                    actual_ratio: Some(ratio),
                    actual_hz: Some(hz),
                    rel_err: Some(err),
                    passed: ok,
                });
            }
            None => {
                all_passed = false;
                max_rel_err = f64::INFINITY;
                matches.push(ModeRatioMatch {
                    label: label.clone(),
                    expected_ratio: *expected_ratio,
                    actual_ratio: None,
                    actual_hz: None,
                    rel_err: None,
                    passed: false,
                });
            }
        }
    }

    RatioCheckResult {
        sound: spec.sound.clone(),
        structure: spec.structure.clone(),
        source: spec.source.clone(),
        matches,
        max_rel_err,
        passed: all_passed,
    }
}
