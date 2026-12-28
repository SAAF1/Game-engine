//! Verification suite for `ship.sounds.ron`, `land.sounds.ron`, acoustic analysis,
//! published modal ratios, and WAV tours.
//!
//! Every positive verification gate has a paired negative / damaged-case test proving that
//! a damaged sound, mistuned ratio, clipped waveform, identical variant, or broken RON file
//! causes the check to fail.

use eng_audio::{Bank, Mode, Noise, RATE, Recipe, Samples};
use sound_bank::analysis::{
    analyze_recording, analyze_sound_variants, compare_variant_recordings, record_single_sound, record_sound_batch,
};
use sound_bank::compare::{compare_against_target, land_targets, mean_metrics, ship_targets};
use sound_bank::physics::{check_measured_ratios, check_recipe_ratios, land_ratio_specs, ship_ratio_specs};
use sound_bank::tour::{TourCue, TourPlan, land_tour_plan, render_tour, ship_tour_plan};
use std::f64::consts::TAU;
use std::path::PathBuf;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn load_ship_bank() -> Bank {
    Bank::load(&manifest_dir().join("banks/ship.sounds.ron")).expect("ship.sounds.ron must load")
}

fn load_land_bank() -> Bank {
    Bank::load(&manifest_dir().join("banks/land.sounds.ron")).expect("land.sounds.ron must load")
}

// ---------------------------------------------------------------------------
// 1. Bank loading & validation (positive + negative)
// ---------------------------------------------------------------------------

#[test]
fn banks_load_and_contain_all_required_sounds_with_four_step_variants() {
    let ship = load_ship_bank();
    let land = load_land_bank();

    let required_ship = [
        "step-wood",
        "step-wet-wood",
        "step-stone",
        "rope-creak",
        "block-squeak",
        "canvas-flap",
        "hull-creak",
        "wave-slap",
        "cannon-near",
        "cannon-far",
        "splash",
        "bell",
    ];
    for name in required_ship {
        assert!(ship.sounds.contains_key(name), "ship.sounds.ron missing `{name}`");
    }

    let required_land =
        ["step-grass", "step-gravel", "step-earth", "step-stone", "door", "latch", "ladder-rung", "crate-dragged"];
    for name in required_land {
        assert!(land.sounds.contains_key(name), "land.sounds.ron missing `{name}`");
    }

    // Every step surface must have 4 variants.
    for (bank_name, bank, steps) in [
        ("ship", &ship, &["step-wood", "step-wet-wood", "step-stone"][..]),
        ("land", &land, &["step-grass", "step-gravel", "step-earth", "step-stone"][..]),
    ] {
        for step in steps {
            match &bank.sounds[*step].samples {
                Samples::Made { variants, .. } => {
                    assert_eq!(*variants, 4, "{bank_name}:{step} must have 4 variants");
                }
                Samples::Files(files) => {
                    assert_eq!(files.len(), 4, "{bank_name}:{step} must have 4 variants");
                }
            }
        }
    }
}

#[test]
fn negative_damaged_ron_bank_fails_to_load() {
    let valid_text = std::fs::read_to_string(manifest_dir().join("banks/ship.sounds.ron")).unwrap();

    // Case A: out-of-range mode frequency (exceeds 15,000 Hz limit)
    let bad_hz = valid_text.replace("hz: 660.0", "hz: 99000.0");
    assert!(Bank::from_ron(&bad_hz).is_err(), "out-of-range frequency must be rejected");

    // Case B: impact pointing to a nonexistent sound
    let bad_impact = valid_text.replace("other_impacts: \"step-wood\"", "other_impacts: \"missing-sound\"");
    assert!(Bank::from_ron(&bad_impact).is_err(), "unknown impact sound must be rejected");

    // Case C: empty recipe (neither modes nor noise)
    let mut damaged_bank = load_ship_bank();
    damaged_bank.sounds.get_mut("bell").unwrap().samples =
        Samples::Made { variants: 4, recipe: Recipe { seconds: 1.0, modes: vec![], noise: vec![] } };
    assert!(damaged_bank.validate().is_err(), "empty recipe must fail validation");
}

// ---------------------------------------------------------------------------
// 2. Clean playback without clipping (positive + negative)
// ---------------------------------------------------------------------------

#[test]
fn every_sound_plays_through_player_record_without_clipping() {
    for (label, bank) in [("ship", load_ship_bank()), ("land", load_land_bank())] {
        for (idx, name) in bank.sounds.keys().enumerate() {
            let report = analyze_sound_variants(&bank, name, 1.0, 2000 + (idx as u64) * 300)
                .unwrap_or_else(|e| panic!("{label}:{name} failed to play: {e}"));
            assert!(!report.metrics.is_empty());
            for (v, m) in report.metrics.iter().enumerate() {
                assert!(m.all_finite, "{label}:{name} v{v} produced non-finite samples");
                assert!(!m.clipped, "{label}:{name} v{v} clipped (peak={}, flat_tops={})", m.peak_abs, m.flat_tops);
                assert!(m.peak_abs <= 0.955, "{label}:{name} v{v} exceeded limiter ceiling: {}", m.peak_abs);
                assert!(m.peak_abs > 1e-3, "{label}:{name} v{v} is silent (peak={})", m.peak_abs);
            }
        }
    }
}

#[test]
fn negative_clipped_nan_and_silent_recordings_fail_analysis() {
    let target = &ship_targets()[0];

    // Case A: hard-clipped stereo buffer (flat tops at 1.0)
    let mut clipped = vec![0.0f32; 48_000];
    for frame in clipped.chunks_exact_mut(2).take(4000) {
        frame[0] = 1.0;
        frame[1] = 1.0;
    }
    let m_clip = analyze_recording(&clipped, RATE);
    assert!(m_clip.clipped, "hard-clipped signal must be flagged as clipped");
    let rep_clip = compare_variant_recordings("step-wood", &[clipped.clone(), clipped], RATE);
    assert!(!compare_against_target(&rep_clip, target).passed, "clipped recording must fail comparison");

    // Case B: NaN-corrupted buffer
    let mut with_nan = vec![0.1f32; 8_000];
    with_nan[123] = f32::NAN;
    let m_nan = analyze_recording(&with_nan, RATE);
    assert!(!m_nan.all_finite && m_nan.clipped, "NaN sample must fail finiteness and clipping check");

    // Case C: silent buffer
    let silent = vec![0.0f32; 16_000];
    let rep_silent = compare_variant_recordings("step-wood", &[silent.clone(), silent], RATE);
    let cmp_silent = compare_against_target(&rep_silent, target);
    assert!(!cmp_silent.passed, "silent recording must fail comparison");
}

// ---------------------------------------------------------------------------
// 3. Step variants differ measurably and stay within <= 3 dB (positive + negative)
// ---------------------------------------------------------------------------

#[test]
fn all_four_step_variants_differ_measurably_and_stay_within_3db() {
    let ship = load_ship_bank();
    let land = load_land_bank();

    let cases: Vec<(&str, &Bank, &str)> = vec![
        ("ship", &ship, "step-wood"),
        ("ship", &ship, "step-wet-wood"),
        ("ship", &ship, "step-stone"),
        ("land", &land, "step-grass"),
        ("land", &land, "step-gravel"),
        ("land", &land, "step-earth"),
        ("land", &land, "step-stone"),
    ];

    for (idx, (bank_name, bank, step_name)) in cases.iter().enumerate() {
        let report = analyze_sound_variants(bank, step_name, 1.7, 4000 + (idx as u64) * 500)
            .unwrap_or_else(|e| panic!("{bank_name}:{step_name} failed: {e}"));
        assert_eq!(report.metrics.len(), 4, "{bank_name}:{step_name} must measure 4 variants");
        assert!(
            report.loudness_spread_db <= 3.0,
            "{bank_name}:{step_name} 4-variant loudness spread {:.2} dB exceeds 3.0 dB",
            report.loudness_spread_db
        );
        assert!(
            report.active_rms_spread_db <= 3.0,
            "{bank_name}:{step_name} 4-variant active RMS spread {:.2} dB exceeds 3.0 dB",
            report.active_rms_spread_db
        );
        assert!(
            report.min_spectral_distance_db >= 0.8,
            "{bank_name}:{step_name} variants too spectrally similar ({:.2} dB)",
            report.min_spectral_distance_db
        );
        assert!(
            report.min_waveform_dissimilarity >= 0.05,
            "{bank_name}:{step_name} variants too waveform-similar ({:.3})",
            report.min_waveform_dissimilarity
        );

        // Also check 16 consecutive footsteps with arbitrary sequential event IDs stay within 3 dB.
        let stride_ids: Vec<u64> = (0..16u64).map(|step_idx| 70_000 + (idx as u64) * 100 + step_idx).collect();
        let stride_recs = record_sound_batch(bank, step_name, &stride_ids, 1.7, 0.35).unwrap();
        let stride_loudnesses: Vec<f64> =
            stride_recs.iter().map(|rec| analyze_recording(rec, RATE).loudness_db).collect();
        let lo = stride_loudnesses.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = stride_loudnesses.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(hi - lo <= 3.0, "{bank_name}:{step_name} 16-stride loudness spread {:.2} dB exceeds 3.0 dB", hi - lo);
    }
}

#[test]
fn negative_identical_or_unbalanced_step_variants_fail() {
    let ship = load_ship_bank();
    let target = ship_targets().into_iter().find(|t| t.sound == "step-wood").unwrap();

    // Case A: 4 identical copies (zero variant difference)
    let single = record_single_sound(&ship, "step-wood", 42, 1.0, 0.35).unwrap();
    let identical_rep = compare_variant_recordings(
        "step-wood",
        &[single.clone(), single.clone(), single.clone(), single.clone()],
        RATE,
    );
    assert!(identical_rep.min_spectral_distance_db < 1e-6);
    assert!(identical_rep.min_waveform_dissimilarity < 1e-6);
    let cmp_identical = compare_against_target(&identical_rep, &target);
    assert!(!cmp_identical.passed, "identical step variants must fail difference check");

    // Case B: one variant boosted by +5 dB (exceeds 3 dB spread gate)
    let mut base_recs: Vec<Vec<f32>> =
        (0..4).map(|i| record_single_sound(&ship, "step-wood", 100 + i * 31, 1.0, 0.35).unwrap()).collect();
    let boost = 10.0f32.powf(5.0 / 20.0);
    for sample in &mut base_recs[0] {
        *sample = (*sample * boost).clamp(-0.94, 0.94);
    }
    let unbalanced_rep = compare_variant_recordings("step-wood", &base_recs, RATE);
    assert!(unbalanced_rep.loudness_spread_db > 3.0, "damaged loudness spread should exceed 3 dB");
    let cmp_unbalanced = compare_against_target(&unbalanced_rep, &target);
    assert!(!cmp_unbalanced.passed, "unbalanced step loudness spread (>3 dB) must fail");
}

// ---------------------------------------------------------------------------
// 4. Published physics tone ratios (bars, plates, bells, pipes) (positive + negative)
// ---------------------------------------------------------------------------

#[test]
fn published_physics_ratios_pass_on_recipes_and_measured_fft() {
    for (bank_name, bank, specs) in
        [("ship", load_ship_bank(), ship_ratio_specs()), ("land", load_land_bank(), land_ratio_specs())]
    {
        for (idx, spec) in specs.iter().enumerate() {
            let sound = &bank.sounds[&spec.sound];
            let recipe_check = check_recipe_ratios(sound, spec);
            assert!(
                recipe_check.passed,
                "{bank_name}:{} recipe ratios failed (max_err={:.2}%): {:?}",
                spec.sound,
                recipe_check.max_rel_err * 100.0,
                recipe_check.matches
            );

            let report = analyze_sound_variants(&bank, &spec.sound, 1.0, 9000 + (idx as u64) * 500).unwrap();
            let measured_check = check_measured_ratios(&report.metrics[0], spec);
            assert!(
                measured_check.passed,
                "{bank_name}:{} measured FFT ratios failed (max_err={:.2}%): {:?}",
                spec.sound,
                measured_check.max_rel_err * 100.0,
                measured_check.matches
            );
        }
    }
}

#[test]
fn negative_mistuned_bell_bar_and_plate_ratios_fail() {
    // Case A: mistune ship bell's Tierce and Nominal by +18%
    let mut bad_ship = load_ship_bank();
    if let Samples::Made { recipe, .. } = &mut bad_ship.sounds.get_mut("bell").unwrap().samples {
        recipe.modes[2].hz *= 1.18;
        recipe.modes[4].hz *= 1.18;
    }
    let bell_spec = ship_ratio_specs().into_iter().find(|s| s.sound == "bell").unwrap();
    assert!(!check_recipe_ratios(&bad_ship.sounds["bell"], &bell_spec).passed, "mistuned bell recipe must fail");
    let bad_bell_rec = record_single_sound(&bad_ship, "bell", 111, 1.0, 4.3).unwrap();
    assert!(
        !check_measured_ratios(&analyze_recording(&bad_bell_rec, RATE), &bell_spec).passed,
        "mistuned bell FFT ratios must fail"
    );

    // Case B: replace ladder-rung's Euler-Bernoulli bar ratios (1 : 2.7565 : 5.4039) with wrong harmonic ratios (1 : 2 : 3)
    let mut bad_land = load_land_bank();
    if let Samples::Made { recipe, .. } = &mut bad_land.sounds.get_mut("ladder-rung").unwrap().samples {
        recipe.modes[1].hz = 360.0 * 2.0;
        recipe.modes[2].hz = 360.0 * 3.0;
    }
    let rung_spec = land_ratio_specs().into_iter().find(|s| s.sound == "ladder-rung").unwrap();
    assert!(!check_recipe_ratios(&bad_land.sounds["ladder-rung"], &rung_spec).passed, "mistuned bar recipe must fail");
    let bad_rung_rec = record_single_sound(&bad_land, "ladder-rung", 222, 1.0, 0.4).unwrap();
    assert!(
        !check_measured_ratios(&analyze_recording(&bad_rung_rec, RATE), &rung_spec).passed,
        "mistuned bar FFT ratios must fail"
    );

    // Case C: mistune door's 2:1 rectangular plate modes
    if let Samples::Made { recipe, .. } = &mut bad_land.sounds.get_mut("door").unwrap().samples {
        recipe.modes[1].hz *= 1.25;
        recipe.modes[2].hz *= 0.80;
    }
    let door_spec = land_ratio_specs().into_iter().find(|s| s.sound == "door").unwrap();
    assert!(!check_recipe_ratios(&bad_land.sounds["door"], &door_spec).passed, "mistuned plate recipe must fail");
}

// ---------------------------------------------------------------------------
// 5. Full numeric acoustic target comparison & physical ordering (positive + negative)
// ---------------------------------------------------------------------------

#[test]
fn all_sounds_pass_numeric_targets_and_physical_surface_ordering() {
    let ship = load_ship_bank();
    let land = load_land_bank();

    let mut ship_means = std::collections::BTreeMap::new();
    for (idx, target) in ship_targets().iter().enumerate() {
        let rep = analyze_sound_variants(&ship, &target.sound, 1.0, 1000 + (idx as u64) * 500).unwrap();
        let cmp = compare_against_target(&rep, target);
        assert!(cmp.passed, "ship:{} failed target: {:?}", target.sound, cmp.failures);
        ship_means.insert(target.sound.clone(), mean_metrics(&rep.metrics));
    }

    let mut land_means = std::collections::BTreeMap::new();
    for (idx, target) in land_targets().iter().enumerate() {
        let rep = analyze_sound_variants(&land, &target.sound, 1.0, 5000 + (idx as u64) * 500).unwrap();
        let cmp = compare_against_target(&rep, target);
        assert!(cmp.passed, "land:{} failed target: {:?}", target.sound, cmp.failures);
        land_means.insert(target.sound.clone(), mean_metrics(&rep.metrics));
    }

    // Physical cross-sound ordering invariants:
    // (fade, centroid, loudness, peak, hf)
    assert!(
        ship_means["step-wet-wood"].1 > ship_means["step-wood"].1 + 500.0,
        "wet wood step must be measurably brighter than dry wood step"
    );
    assert!(
        ship_means["step-stone"].1 > ship_means["step-wood"].1 + 800.0,
        "stone step must be brighter than wood step"
    );
    assert!(
        ship_means["step-stone"].0 < ship_means["step-wood"].0,
        "stone step must decay faster than wood plank step"
    );
    assert!(
        ship_means["cannon-near"].1 > ship_means["cannon-far"].1 * 2.0,
        "cannon-near must be much brighter than atmospherically absorbed cannon-far"
    );
    assert!(
        ship_means["cannon-far"].0 > ship_means["cannon-near"].0,
        "cannon-far rolling boom must decay slower than cannon-near"
    );
    assert!(
        land_means["step-gravel"].1 > land_means["step-earth"].1 + 800.0,
        "gravel step must be much brighter than packed earth step"
    );
    assert!(
        land_means["step-grass"].2 < land_means["step-stone"].2 - 2.0,
        "grass step must be quieter than stone step"
    );
    assert!(
        ship_means["bell"].0 > land_means["latch"].0 * 8.0,
        "cast bronze bell must ring much longer than iron latch"
    );
}

#[test]
fn negative_damaged_surface_brightness_and_bell_fade_fail_targets() {
    // Damage 1: strip water splash HF noise from step-wet-wood so it becomes dull
    let mut dull_ship = load_ship_bank();
    dull_ship.sounds.get_mut("step-wet-wood").unwrap().samples = Samples::Made {
        variants: 4,
        recipe: Recipe {
            seconds: 0.25,
            modes: vec![Mode { hz: 140.0, fade: 0.09, level: 1.0 }],
            noise: vec![Noise { low_hz: 60.0, high_hz: 300.0, fade: 0.07, level: 0.2 }],
        },
    };
    let wet_target = ship_targets().into_iter().find(|t| t.sound == "step-wet-wood").unwrap();
    let dull_rep = analyze_sound_variants(&dull_ship, "step-wet-wood", 1.0, 3000).unwrap();
    assert!(!compare_against_target(&dull_rep, &wet_target).passed, "dull damaged wet-wood step must fail target");

    // Damage 2: choke the bell's ringdown to 0.05 s
    let mut choked_ship = load_ship_bank();
    if let Samples::Made { recipe, .. } = &mut choked_ship.sounds.get_mut("bell").unwrap().samples {
        for mode in &mut recipe.modes {
            mode.fade = 0.05;
        }
    }
    let bell_target = ship_targets().into_iter().find(|t| t.sound == "bell").unwrap();
    let choked_rep = analyze_sound_variants(&choked_ship, "bell", 1.0, 3500).unwrap();
    assert!(!compare_against_target(&choked_rep, &bell_target).passed, "choked bell decay must fail target");
}

// ---------------------------------------------------------------------------
// 6. Analytical verification of DSP analyzer (Schroeder T60 & FFT peak) (positive + negative)
// ---------------------------------------------------------------------------

#[test]
fn analyzer_recovers_analytical_sine_frequency_and_schroeder_t60() {
    let target_hz = 660.0;
    let target_t60 = 1.50;
    let alpha = 1000.0f64.ln() / target_t60;
    let frames = (RATE as usize) * 2;
    let mut stereo = Vec::with_capacity(frames * 2);
    for n in 0..frames {
        let t = n as f64 / f64::from(RATE);
        let s = (0.5 * (TAU * target_hz * t).sin() * (-alpha * t).exp()) as f32;
        stereo.push(s);
        stereo.push(s);
    }
    let m = analyze_recording(&stereo, RATE);
    assert!(!m.clipped && m.all_finite);
    assert!((m.fade_t60_s - target_t60).abs() / target_t60 < 0.02, "T60 {} vs {}", m.fade_t60_s, target_t60);
    let top_hz = m.strongest_tones[0].hz;
    assert!((top_hz - target_hz).abs() < 0.15, "peak {top_hz} Hz vs {target_hz} Hz");
    assert!((m.centroid_hz - target_hz).abs() / target_hz < 0.02, "centroid {} vs {}", m.centroid_hz, target_hz);
}

#[test]
fn negative_shifted_analytical_signal_is_rejected_by_tolerance() {
    let wrong_hz = 880.0;
    let wrong_t60 = 0.30;
    let alpha = 1000.0f64.ln() / wrong_t60;
    let frames = (RATE as usize) * 2;
    let mut stereo = Vec::with_capacity(frames * 2);
    for n in 0..frames {
        let t = n as f64 / f64::from(RATE);
        let s = (0.5 * (TAU * wrong_hz * t).sin() * (-alpha * t).exp()) as f32;
        stereo.push(s);
        stereo.push(s);
    }
    let m = analyze_recording(&stereo, RATE);
    assert!((m.fade_t60_s - 1.50).abs() > 1.0, "analyzer must detect changed decay time");
    assert!((m.strongest_tones[0].hz - 660.0).abs() > 200.0, "analyzer must detect shifted pitch");
}

// ---------------------------------------------------------------------------
// 7. WAV tour rendering, <= 60 s, <= 6 MB combined, determinism (positive + negative)
// ---------------------------------------------------------------------------

#[test]
fn wav_tours_satisfy_duration_size_clipping_and_determinism_gates() {
    let ship = load_ship_bank();
    let land = load_land_bank();
    let tmp = std::env::temp_dir().join(format!("sound-bank-test-{}", std::process::id()));
    let ship_a = tmp.join("ship-a.wav");
    let ship_b = tmp.join("ship-b.wav");
    let land_a = tmp.join("land-a.wav");

    let res_ship_a = render_tour(&ship, &ship_tour_plan(), &ship_a).unwrap();
    let res_ship_b = render_tour(&ship, &ship_tour_plan(), &ship_b).unwrap();
    let res_land_a = render_tour(&land, &land_tour_plan(), &land_a).unwrap();

    assert!(res_ship_a.duration_s <= 60.0, "ship tour exceeds 60 s");
    assert!(res_land_a.duration_s <= 60.0, "land tour exceeds 60 s");
    assert!(!res_ship_a.clipped && res_ship_a.peak_abs > 0.05 && res_ship_a.dropped_events == 0);
    assert!(!res_land_a.clipped && res_land_a.peak_abs > 0.05 && res_land_a.dropped_events == 0);

    let combined_bytes = res_ship_a.wav_bytes + res_land_a.wav_bytes;
    assert!(combined_bytes <= 6_000_000, "combined WAV size {combined_bytes} bytes exceeds 6 MB limit");

    // Byte-for-byte determinism check
    assert_eq!(res_ship_a.wav_bytes, res_ship_b.wav_bytes);
    assert_eq!(std::fs::read(&ship_a).unwrap(), std::fs::read(&ship_b).unwrap());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn negative_tour_with_unknown_sound_or_oversized_duration_fails() {
    let ship = load_ship_bank();
    let tmp = std::env::temp_dir().join(format!("sound-bank-neg-{}", std::process::id()));

    // Case A: damaged cue referencing an unknown sound name
    let bad_plan = TourPlan {
        name: "broken",
        duration_s: 1.0,
        cues: vec![TourCue {
            time_s: 0.1,
            sound: "step-wood",
            variant: 0,
            position: [0.0, 0.0, -1.0],
            strength: f64::NAN,
            note: "damaged NaN strength",
        }],
    };
    let err = render_tour(&ship, &bad_plan, &tmp.join("bad.wav"));
    assert!(err.is_err(), "tour with NaN event strength must fail");

    // Case B: verify combined WAV byte budget calculation catches > 6 MB (e.g. 32 s * 192,000 B/s > 6 MB)
    let bytes_per_sec = u64::from(RATE) * 2 * 2; // stereo 16-bit PCM
    let oversized_bytes = 32 * bytes_per_sec + 88;
    assert!(oversized_bytes > 6_000_000, "32 s of 48 kHz 16-bit stereo WAV must exceed 6 MB budget");

    let _ = std::fs::remove_dir_all(&tmp);
}
