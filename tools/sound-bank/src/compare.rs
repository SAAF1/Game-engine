//! Numeric acoustic descriptions (`AcousticTarget`) and comparison against measured `eng-audio` recordings.

use crate::analysis::{AcousticMetrics, VariantReport};
use serde::{Deserialize, Serialize};

/// A numeric description of what a sound should measure like when played at 1 m in open, calm space.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AcousticTarget {
    pub sound: String,
    pub description: String,
    pub source: String,
    /// Acceptable Schroeder T60 fade time range (seconds).
    pub fade_t60_range_s: (f64, f64),
    /// Acceptable spectral centroid (brightness) range (Hz).
    pub centroid_range_hz: (f64, f64),
    /// Acceptable IEC Fast-style 125 ms loudness range at 1 m (dBFS).
    pub loudness_range_db: (f64, f64),
    /// Optional expected range for the strongest spectral peak (Hz).
    pub strongest_tone_range_hz: Option<(f64, f64)>,
    /// Maximum allowed loudness spread across variants (dB).
    pub max_variant_loudness_spread_db: f64,
    /// Minimum required pairwise spectral distance between any two variants (dB).
    pub min_variant_spectral_diff_db: f64,
    /// Minimum required pairwise waveform dissimilarity between any two variants (0..=1).
    pub min_variant_waveform_diff: f64,
}

/// Outcome of comparing a sound's measured metrics and variant report against an `AcousticTarget`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComparisonResult {
    pub sound: String,
    pub passed: bool,
    pub failures: Vec<String>,
}

/// Compares measured acoustic metrics (averaged across variants) and variant statistics against `target`.
pub fn compare_against_target(report: &VariantReport, target: &AcousticTarget) -> ComparisonResult {
    let mut failures = Vec::new();
    if report.metrics.is_empty() {
        failures.push("no variant recordings measured".into());
        return ComparisonResult { sound: target.sound.clone(), passed: false, failures };
    }

    for (i, m) in report.metrics.iter().enumerate() {
        if !m.all_finite {
            failures.push(format!("variant {i}: non-finite sample"));
        }
        if m.clipped {
            failures.push(format!("variant {i}: clipped (peak={:.4}, flat_tops={})", m.peak_abs, m.flat_tops));
        }
        if m.peak_abs < 1e-4 {
            failures.push(format!("variant {i}: effectively silent (peak={:.6})", m.peak_abs));
        }
    }

    let n = report.metrics.len() as f64;
    let mean_fade = report.metrics.iter().map(|m| m.fade_t60_s).sum::<f64>() / n;
    let mean_centroid = report.metrics.iter().map(|m| m.centroid_hz).sum::<f64>() / n;
    let mean_loudness = report.metrics.iter().map(|m| m.loudness_db).sum::<f64>() / n;

    if mean_fade < target.fade_t60_range_s.0 || mean_fade > target.fade_t60_range_s.1 {
        failures.push(format!(
            "fade T60 {:.3} s outside [{:.3}, {:.3}] s",
            mean_fade, target.fade_t60_range_s.0, target.fade_t60_range_s.1
        ));
    }
    if mean_centroid < target.centroid_range_hz.0 || mean_centroid > target.centroid_range_hz.1 {
        failures.push(format!(
            "centroid {:.1} Hz outside [{:.1}, {:.1}] Hz",
            mean_centroid, target.centroid_range_hz.0, target.centroid_range_hz.1
        ));
    }
    if mean_loudness < target.loudness_range_db.0 || mean_loudness > target.loudness_range_db.1 {
        failures.push(format!(
            "loudness {:.1} dBFS outside [{:.1}, {:.1}] dBFS",
            mean_loudness, target.loudness_range_db.0, target.loudness_range_db.1
        ));
    }
    if let Some((lo_hz, hi_hz)) = target.strongest_tone_range_hz {
        let top_hz = report.metrics[0].strongest_tones.first().map(|p| p.hz);
        match top_hz {
            Some(hz) if hz >= lo_hz && hz <= hi_hz => {}
            Some(hz) => failures.push(format!("strongest tone {hz:.1} Hz outside [{lo_hz:.1}, {hi_hz:.1}] Hz")),
            None => failures.push(format!("no prominent tone found (expected [{lo_hz:.1}, {hi_hz:.1}] Hz)")),
        }
    }
    if report.loudness_spread_db > target.max_variant_loudness_spread_db {
        failures.push(format!(
            "variant loudness spread {:.2} dB exceeds limit {:.2} dB",
            report.loudness_spread_db, target.max_variant_loudness_spread_db
        ));
    }
    if report.min_spectral_distance_db < target.min_variant_spectral_diff_db {
        failures.push(format!(
            "min pairwise spectral difference {:.2} dB below {:.2} dB",
            report.min_spectral_distance_db, target.min_variant_spectral_diff_db
        ));
    }
    if report.min_waveform_dissimilarity < target.min_variant_waveform_diff {
        failures.push(format!(
            "min pairwise waveform dissimilarity {:.3} below {:.3}",
            report.min_waveform_dissimilarity, target.min_variant_waveform_diff
        ));
    }

    ComparisonResult { sound: target.sound.clone(), passed: failures.is_empty(), failures }
}

/// Helper to summarize mean metrics across a sound's variants for tabular output.
pub fn mean_metrics(metrics: &[AcousticMetrics]) -> (f64, f64, f64, f64, f64) {
    let n = metrics.len().max(1) as f64;
    let fade = metrics.iter().map(|m| m.fade_t60_s).sum::<f64>() / n;
    let centroid = metrics.iter().map(|m| m.centroid_hz).sum::<f64>() / n;
    let loudness = metrics.iter().map(|m| m.loudness_db).sum::<f64>() / n;
    let peak = metrics.iter().map(|m| m.peak_abs).fold(0.0f64, f64::max);
    let hf = metrics.iter().map(|m| m.hf_ratio).sum::<f64>() / n;
    (fade, centroid, loudness, peak, hf)
}

/// Numeric acoustic targets for all 12 sounds in `ship.sounds.ron`.
pub fn ship_targets() -> Vec<AcousticTarget> {
    vec![
        AcousticTarget {
            sound: "step-wood".into(),
            description: "Boot step on dry oak deck plank: warm hollow low-mid wood thump + brief leather tap".into(),
            source: "Bucur (2006) Ch. 5; Fletcher & Rossing (1998) Ch. 3; Visell et al. (2013) Ch. 7".into(),
            fade_t60_range_s: (0.04, 0.18),
            centroid_range_hz: (160.0, 900.0),
            loudness_range_db: (-38.0, -18.0),
            strongest_tone_range_hz: Some((130.0, 320.0)),
            max_variant_loudness_spread_db: 3.0,
            min_variant_spectral_diff_db: 0.8,
            min_variant_waveform_diff: 0.05,
        },
        AcousticTarget {
            sound: "step-wet-wood".into(),
            description: "Boot step on wet oak deck: moisture-damped plank + bright water squeeze-film splash".into(),
            source: "Bucur (2006) Ch. 7; Visell et al. (2013) Ch. 7".into(),
            fade_t60_range_s: (0.04, 0.20),
            centroid_range_hz: (700.0, 3500.0),
            loudness_range_db: (-38.0, -16.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 3.0,
            min_variant_spectral_diff_db: 0.8,
            min_variant_waveform_diff: 0.15,
        },
        AcousticTarget {
            sound: "step-stone".into(),
            description: "Boot step on stone quay: crisp short heel tap, high centroid, no booming wood resonance"
                .into(),
            source: "Visell, Fontana & Giordano in Sonic Interaction Design (MIT Press, 2013), Ch. 7".into(),
            fade_t60_range_s: (0.015, 0.08),
            centroid_range_hz: (900.0, 4500.0),
            loudness_range_db: (-40.0, -16.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 3.0,
            min_variant_spectral_diff_db: 0.8,
            min_variant_waveform_diff: 0.12,
        },
        AcousticTarget {
            sound: "rope-creak".into(),
            description: "Tensioned hemp rigging creaking on cleat: low-mid taut modes + coarse fiber rasp".into(),
            source: "Akay, JASA 111(4) (2002); Fletcher & Rossing (1998) Ch. 2".into(),
            fade_t60_range_s: (0.35, 1.10),
            centroid_range_hz: (250.0, 2200.0),
            loudness_range_db: (-32.0, -14.0),
            strongest_tone_range_hz: Some((95.0, 420.0)),
            max_variant_loudness_spread_db: 4.5,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.20,
        },
        AcousticTarget {
            sound: "block-squeak".into(),
            description: "Wooden pulley sheave squeak: sharp harmonic stick-slip series (920/1840/2760/3680 Hz)".into(),
            source: "Akay, Acoustics of Friction, JASA 111(4) (2002); Fletcher & Rossing (1998) Ch. 5".into(),
            fade_t60_range_s: (0.20, 0.75),
            centroid_range_hz: (1100.0, 4500.0),
            loudness_range_db: (-32.0, -14.0),
            strongest_tone_range_hz: Some((800.0, 2100.0)),
            max_variant_loudness_spread_db: 4.5,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.20,
        },
        AcousticTarget {
            sound: "canvas-flap".into(),
            description: "Heavy flax sail luffing and snapping: deep cloth billow + brisk fabric crack".into(),
            source: "Argentina & Mahadevan, PNAS 102(6) (2005); Fletcher & Rossing (1998) Ch. 3".into(),
            fade_t60_range_s: (0.15, 0.65),
            centroid_range_hz: (120.0, 1200.0),
            loudness_range_db: (-30.0, -10.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 4.5,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.25,
        },
        AcousticTarget {
            sound: "hull-creak".into(),
            description: "Massive oak ship timbers groaning in swell: very low orthotropic wood modes + woody rasp"
                .into(),
            source: "Bucur (2006) Ch. 5; Akay (2002)".into(),
            fade_t60_range_s: (0.55, 1.50),
            centroid_range_hz: (80.0, 900.0),
            loudness_range_db: (-30.0, -10.0),
            strongest_tone_range_hz: Some((45.0, 220.0)),
            max_variant_loudness_spread_db: 4.5,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.15,
        },
        AcousticTarget {
            sound: "wave-slap".into(),
            description: "Chop slapping hull planking: hollow timber smack + mid-high bubbly spray wash".into(),
            source: "Leighton, The Acoustic Bubble (Academic Press, 1994), Ch. 3".into(),
            fade_t60_range_s: (0.25, 0.95),
            centroid_range_hz: (700.0, 4200.0),
            loudness_range_db: (-30.0, -10.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 4.5,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.25,
        },
        AcousticTarget {
            sound: "splash".into(),
            description: "Heavy water entry splash: cavity plop + broadband Minnaert bubble cloud and spray hiss"
                .into(),
            source: "Leighton, The Acoustic Bubble (Academic Press, 1994), Ch. 3".into(),
            fade_t60_range_s: (0.45, 1.35),
            centroid_range_hz: (1200.0, 5500.0),
            loudness_range_db: (-28.0, -8.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 4.5,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.30,
        },
        AcousticTarget {
            sound: "cannon-near".into(),
            description: "Nearby naval cannon: sharp supersonic crack + closed-open bore punch + rolling blast".into(),
            source: "Kinsler et al. (2000) Ch. 9 & Ch. 14; ISO 17201-1".into(),
            fade_t60_range_s: (0.45, 1.95),
            centroid_range_hz: (180.0, 2500.0),
            loudness_range_db: (-24.0, -1.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 4.0,
            min_variant_spectral_diff_db: 0.3,
            min_variant_waveform_diff: 0.20,
        },
        AcousticTarget {
            sound: "cannon-far".into(),
            description: "Distant naval cannon: ISO 9613-1 HF-absorbed low rolling boom (<500 Hz)".into(),
            source: "ISO 9613-1 (atmospheric sound absorption); Kinsler et al. (2000) Ch. 8".into(),
            fade_t60_range_s: (0.90, 2.55),
            centroid_range_hz: (40.0, 450.0),
            loudness_range_db: (-38.0, -14.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 4.0,
            min_variant_spectral_diff_db: 0.3,
            min_variant_waveform_diff: 0.20,
        },
        AcousticTarget {
            sound: "bell".into(),
            description: "Cast bronze ship's watch bell: multi-second ringdown with exact Fletcher & Rossing partials"
                .into(),
            source: "Fletcher & Rossing, The Physics of Musical Instruments (1998), Ch. 21 Table 21.1".into(),
            fade_t60_range_s: (1.80, 4.50),
            centroid_range_hz: (650.0, 2200.0),
            loudness_range_db: (-24.0, -6.0),
            strongest_tone_range_hz: Some((580.0, 1450.0)),
            max_variant_loudness_spread_db: 4.0,
            min_variant_spectral_diff_db: 0.3,
            min_variant_waveform_diff: 0.15,
        },
    ]
}

/// Numeric acoustic targets for all 8 sounds in `land.sounds.ron`.
pub fn land_targets() -> Vec<AcousticTarget> {
    vec![
        AcousticTarget {
            sound: "step-grass".into(),
            description: "Boot step on meadow grass: quiet soft turf thud + smooth foliage brush swish".into(),
            source: "Visell, Fontana & Giordano in Sonic Interaction Design (MIT Press, 2013), Ch. 7".into(),
            fade_t60_range_s: (0.06, 0.22),
            centroid_range_hz: (1400.0, 5800.0),
            loudness_range_db: (-42.0, -22.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 3.0,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.30,
        },
        AcousticTarget {
            sound: "step-gravel".into(),
            description: "Boot step on loose gravel: bright high-frequency granular pebble crunch".into(),
            source: "Cook, Real Sound Synthesis (2002) Ch. 12 PhISEM; Visell et al. (2013) Ch. 7".into(),
            fade_t60_range_s: (0.06, 0.22),
            centroid_range_hz: (2400.0, 8200.0),
            loudness_range_db: (-38.0, -16.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 3.0,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.30,
        },
        AcousticTarget {
            sound: "step-earth".into(),
            description: "Boot step on packed earth path: dark damped soil thud + modest dry scuff".into(),
            source: "Visell, Fontana & Giordano in Sonic Interaction Design (MIT Press, 2013), Ch. 7".into(),
            fade_t60_range_s: (0.04, 0.16),
            centroid_range_hz: (120.0, 900.0),
            loudness_range_db: (-40.0, -18.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 3.0,
            min_variant_spectral_diff_db: 0.8,
            min_variant_waveform_diff: 0.08,
        },
        AcousticTarget {
            sound: "step-stone".into(),
            description: "Boot step on cobblestone: crisp fast heel click, high centroid, no low boom".into(),
            source: "Visell, Fontana & Giordano in Sonic Interaction Design (MIT Press, 2013), Ch. 7".into(),
            fade_t60_range_s: (0.015, 0.08),
            centroid_range_hz: (900.0, 4500.0),
            loudness_range_db: (-40.0, -16.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 3.0,
            min_variant_spectral_diff_db: 0.8,
            min_variant_waveform_diff: 0.12,
        },
        AcousticTarget {
            sound: "door".into(),
            description: "Heavy oak door closing into frame: 2:1 rectangular plate modes + frame thump".into(),
            source: "Fletcher & Rossing (1998) Ch. 3 Eq. 3.7; Leissa NASA SP-160 (1969) Ch. 4".into(),
            fade_t60_range_s: (0.12, 0.42),
            centroid_range_hz: (150.0, 1400.0),
            loudness_range_db: (-26.0, -8.0),
            strongest_tone_range_hz: Some((95.0, 220.0)),
            max_variant_loudness_spread_db: 4.0,
            min_variant_spectral_diff_db: 0.8,
            min_variant_waveform_diff: 0.08,
        },
        AcousticTarget {
            sound: "latch".into(),
            description: "Wrought-iron thumb latch snapping shut: bright free-free Euler-Bernoulli iron bar ring"
                .into(),
            source: "Fletcher & Rossing (1998) Ch. 2 Eq. 2.63; Kinsler et al. (2000) Ch. 3".into(),
            fade_t60_range_s: (0.05, 0.22),
            centroid_range_hz: (2000.0, 7500.0),
            loudness_range_db: (-34.0, -12.0),
            strongest_tone_range_hz: Some((1350.0, 4800.0)),
            max_variant_loudness_spread_db: 4.0,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.20,
        },
        AcousticTarget {
            sound: "ladder-rung".into(),
            description: "Boot on oak ladder rung: resonant clamped-clamped Euler-Bernoulli bar + rail thump".into(),
            source: "Fletcher & Rossing (1998) Ch. 2 Eq. 2.67; Kinsler et al. (2000) Ch. 3".into(),
            fade_t60_range_s: (0.06, 0.24),
            centroid_range_hz: (450.0, 2200.0),
            loudness_range_db: (-34.0, -12.0),
            strongest_tone_range_hz: Some((300.0, 1150.0)),
            max_variant_loudness_spread_db: 4.0,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.15,
        },
        AcousticTarget {
            sound: "crate-dragged".into(),
            description: "Heavy wooden crate dragged on rough floor: sustained rumble + box panel modes + grit".into(),
            source: "Akay, Acoustics of Friction, JASA 111(4) (2002); Bucur (2006) Ch. 5".into(),
            fade_t60_range_s: (0.75, 1.75),
            centroid_range_hz: (160.0, 1200.0),
            loudness_range_db: (-28.0, -10.0),
            strongest_tone_range_hz: None,
            max_variant_loudness_spread_db: 4.5,
            min_variant_spectral_diff_db: 0.4,
            min_variant_waveform_diff: 0.25,
        },
    ]
}
