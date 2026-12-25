//! Hostile stress, Gate 5 recovery, soak, and boundary tests for `eng-governor`.
//!
//! Targets Milestone 2 Gate 5 ("When the load doubles, the governor recovers the frame rate
//! within one second, without visible jumps"), variable frame cadence, 10k-frame anti-pumping
//! soaks, extreme inputs (including single 500 ms freeze frames), and 10k-op VRAM budget churn.

use eng_governor::{
    BYTES_PER_MIB, FrameGovernor, FrameSample, GovernorAction, GovernorConfig, GovernorError, QualityPreset,
    RENDER_SCALE_MIN, TextureBudget, TexturePressureLevel,
};
use std::collections::BTreeMap;

/// Closed-loop additive GPU simulator matching `src/lib.rs` and `examples/demo.rs`.
fn simulated_gpu_additive(base_load_ms: f64, gov: &FrameGovernor) -> f64 {
    let ladder = gov.ladder();
    let rung_idx = gov.rung_index();
    let rung_savings = ladder.cumulative_savings_ms(rung_idx);
    let nominal_scale = ladder.rungs[rung_idx].settings.render_scale;
    let effective_scale = gov.effective_settings().render_scale;
    let after_rung = (base_load_ms - rung_savings).max(2.0);
    if libm::fabs(effective_scale - nominal_scale) > 1e-9 {
        ladder.dynamic_resolution.predict_gpu_ms(nominal_scale, after_rung, effective_scale).max(2.0)
    } else {
        after_rung
    }
}

/// Closed-loop proportional GPU simulator: when scene complexity multiplies by `load_mult`,
/// all active passes scale proportionally by `load_mult` (mirror, shadows, pixels, clouds, post).
fn simulated_gpu_proportional(baseline_ms: f64, load_mult: f64, gov: &FrameGovernor) -> f64 {
    let ladder = gov.ladder();
    let rung_idx = gov.rung_index();
    let rung_savings = ladder.cumulative_savings_ms(rung_idx);
    let nominal_scale = ladder.rungs[rung_idx].settings.render_scale;
    let effective_scale = gov.effective_settings().render_scale;
    // Clamp per-preset baseline reduction ratio to realistic [0.25, 1.0] physical floor.
    let kept_fraction = ((baseline_ms - rung_savings) / baseline_ms).clamp(0.25, 1.0);
    let after_rung = (baseline_ms * load_mult * kept_fraction).max(2.0);
    if libm::fabs(effective_scale - nominal_scale) > 1e-9 {
        ladder.dynamic_resolution.predict_gpu_ms(nominal_scale, after_rung, effective_scale).max(2.0)
    } else {
        after_rung
    }
}

/// Runs a Gate 5 load-step recovery check and asserts recovery within `<= 1,000 ms` wall-clock
/// time, zero rung skips, bounded DRS steps, zero upward bounces during overload, and wave lock.
fn assert_gate5_recovery(label: &str, preset: QualityPreset, baseline_ms: f64, overload_mult: f64, proportional: bool) {
    let mut gov = FrameGovernor::for_preset(preset);
    let target_ms = preset.target_frame_ms();
    let max_drs_down = gov.ladder().dynamic_resolution.max_step_down;
    let cpu_ms = target_ms * 0.25;

    // Warmup at 1.0x baseline (comfortably in budget).
    for _ in 0..20 {
        let gpu = if proportional {
            simulated_gpu_proportional(baseline_ms, 1.0, &gov)
        } else {
            simulated_gpu_additive(baseline_ms, &gov)
        };
        let total = gpu.max(cpu_ms);
        let _ = gov.record_frame(FrameSample::new(cpu_ms, gpu, total).unwrap()).unwrap();
    }
    assert_eq!(gov.rung_index(), 0, "{label}: should stay at rung 0 during 1.0x warmup");

    // Step load to `overload_mult * baseline_ms` and measure real elapsed wall-clock ms.
    let mut elapsed_ms = 0.0;
    let mut recovered_at_ms: Option<f64> = None;
    let mut frames_after_recovery = 0u32;
    let mut post_recovery_oscillations = 0u32;

    for frame in 1..=300u32 {
        let gpu = if proportional {
            simulated_gpu_proportional(baseline_ms, overload_mult, &gov)
        } else {
            simulated_gpu_additive(baseline_ms * overload_mult, &gov)
        };
        let total = gpu.max(cpu_ms);
        elapsed_ms += total;

        let prev_rung = gov.rung_index();
        let action = gov.record_frame(FrameSample::new(cpu_ms, gpu, total).unwrap()).unwrap();
        let settings = gov.effective_settings();

        assert!(settings.waves_physics_locked, "{label}: waves unlocked at frame {frame}");

        match action {
            GovernorAction::StepDown { from_rung, to_rung, .. } => {
                assert_eq!(to_rung, from_rung + 1, "{label}: visible jump! skipped rungs {from_rung} -> {to_rung}");
                assert_eq!(from_rung, prev_rung);
            }
            GovernorAction::AdjustRenderScale { from_scale, to_scale, predicted_delta_ms } => {
                if predicted_delta_ms < 0.0 {
                    assert!(
                        from_scale - to_scale <= max_drs_down + 1e-9,
                        "{label}: DRS step down {from_scale} -> {to_scale} exceeded {max_drs_down}"
                    );
                }
            }
            GovernorAction::StepUp { .. } => {
                post_recovery_oscillations += 1;
            }
            _ => {}
        }

        if recovered_at_ms.is_none() {
            if gpu <= target_ms {
                recovered_at_ms = Some(elapsed_ms);
            }
        } else {
            frames_after_recovery += 1;
            assert!(
                gpu <= target_ms + 1e-9,
                "{label}: bounced back over target ({gpu:.2} ms > {target_ms:.2} ms) after recovery"
            );
            if frames_after_recovery >= 60 {
                break;
            }
        }
    }

    let recovery_ms = recovered_at_ms.unwrap_or_else(|| {
        let final_gpu = if proportional {
            simulated_gpu_proportional(baseline_ms, overload_mult, &gov)
        } else {
            simulated_gpu_additive(baseline_ms * overload_mult, &gov)
        };
        panic!(
            "{label}: NEVER recovered into {target_ms:.2} ms budget under {overload_mult}x load! \
             Stuck at rung {} / {}, render_scale={:.3}, gpu={final_gpu:.2} ms after {elapsed_ms:.1} ms",
            gov.rung_index(),
            gov.ladder().len() - 1,
            gov.effective_settings().render_scale,
        )
    });

    assert!(
        recovery_ms <= 1_000.0,
        "{label}: Gate 5 violated! Recovery took {recovery_ms:.1} ms (limit <= 1000.0 ms) \
         at rung {} / {}",
        gov.rung_index(),
        gov.ladder().len() - 1,
    );
    assert_eq!(
        post_recovery_oscillations, 0,
        "{label}: oscillated ({post_recovery_oscillations} step-ups) under constant {overload_mult}x overload"
    );
}

#[test]
fn gate5_doubled_load_2x_recovers_within_1s_all_three_presets() {
    // LOOK-PLAN.md §"Starting budgets" baseline totals:
    // M1 Beautiful = 27.5 ms (target 33.33 ms), M1 Smooth = 13.5 ms (target 16.67 ms),
    // RTX 4090 4K  = 15.0 ms (target 16.67 ms).
    let cases = [
        ("m1_beautiful_30fps (additive 2x)", QualityPreset::Beautiful, 27.5, false),
        ("m1_smooth_60fps (additive 2x)", QualityPreset::Smooth, 13.5, false),
        ("rtx_4090_4k_60fps (additive 2x)", QualityPreset::DesktopUltra, 15.0, false),
        // Also verify under proportional/multiplicative GPU load scaling (with clouds in baseline):
        ("m1_beautiful_30fps (proportional 2x)", QualityPreset::Beautiful, 29.5, true),
        ("m1_smooth_60fps (proportional 2x)", QualityPreset::Smooth, 14.5, true),
        ("rtx_4090_4k_60fps (proportional 2x)", QualityPreset::DesktopUltra, 16.0, true),
    ];

    for (label, preset, baseline_ms, proportional) in cases {
        assert_gate5_recovery(label, preset, baseline_ms, 2.0, proportional);
    }
}

#[test]
fn gate5_1_5x_load_m1_beautiful_recovers_within_1s() {
    assert_gate5_recovery("m1_beautiful_30fps (1.5x of 27.5 ms)", QualityPreset::Beautiful, 27.5, 1.5, false);
    assert_gate5_recovery("m1_beautiful_30fps (1.5x of 29.5 ms)", QualityPreset::Beautiful, 29.5, 1.5, false);
}

#[test]
fn variable_cadence_30hz_60hz_120hz_and_dt_halving_doubling() {
    // 1. 30 Hz, 60 Hz, and 120 Hz targets must all recover within <= 1.0 s wall-clock under 1.8x load.
    let ladder_120 = eng_governor::EffectLadder::rtx_4090_4k_60fps();
    let mut cfg_120 = GovernorConfig::for_preset(QualityPreset::DesktopUltra);
    cfg_120.target_frame_ms = 1_000.0 / 120.0; // 8.333 ms
    let mut gov_120 = FrameGovernor::new(cfg_120, ladder_120).unwrap();

    let target_120 = cfg_120.target_frame_ms;
    let base_120 = 7.5; // 90% of 8.33 ms
    for _ in 0..20 {
        let _ = gov_120.record_frame(FrameSample::new(2.0, base_120, base_120).unwrap()).unwrap();
    }
    let mut elapsed_120 = 0.0;
    let mut recovered_120 = None;
    for _ in 1..=200 {
        let gpu = simulated_gpu_proportional(base_120, 1.8, &gov_120);
        elapsed_120 += gpu;
        let _ = gov_120.record_frame(FrameSample::new(2.0, gpu, gpu).unwrap()).unwrap();
        if recovered_120.is_none() && gpu <= target_120 {
            recovered_120 = Some(elapsed_120);
            break;
        }
    }
    let t_120 = recovered_120.expect("120 Hz governor must recover under 1.8x load");
    assert!(t_120 <= 1_000.0, "120 Hz recovery took {t_120:.1} ms (limit <= 1000 ms)");

    // 2. Halved effective cadence (VSync drops 60 Hz -> 30 Hz, so wall-clock total_ms = 33.33 ms
    //    while GPU takes 22 ms on a 16.67 ms target): must still recover within <= 1.0 s wall time!
    let mut gov_half = FrameGovernor::for_preset(QualityPreset::Smooth);
    for _ in 0..20 {
        let _ = gov_half.record_frame(FrameSample::new(4.0, 12.0, 16.67).unwrap()).unwrap();
    }
    let mut elapsed_half = 0.0;
    let mut recovered_half = None;
    for _ in 1..=100 {
        let gpu = simulated_gpu_additive(24.0, &gov_half);
        // Simulate 30 Hz VSync stall whenever gpu > 16.67 ms.
        let wall_dt = if gpu > 16.67 { 33.333 } else { 16.667 };
        elapsed_half += wall_dt;
        let _ = gov_half.record_frame(FrameSample::new(4.0, gpu, wall_dt).unwrap()).unwrap();
        if recovered_half.is_none() && gpu <= 16.67 {
            recovered_half = Some(elapsed_half);
            break;
        }
    }
    let t_half = recovered_half.expect("halved-cadence 60 Hz governor must recover");
    assert!(t_half <= 1_000.0, "halved-cadence recovery took {t_half:.1} ms (limit <= 1000 ms)");

    // 3. Variable dt jitter (alternating 8.33 ms / 25.0 ms wall-clock total_ms while GPU is a
    //    healthy 13.0 ms and CPU is 5.0 ms): must NOT falsely degrade GPU quality!
    let mut gov_var = FrameGovernor::for_preset(QualityPreset::Smooth);
    for frame in 0..200u32 {
        let wall_dt = if frame % 2 == 0 { 8.33 } else { 25.0 };
        let _ = gov_var.record_frame(FrameSample::new(5.0, 13.0, wall_dt).unwrap()).unwrap();
    }
    assert_eq!(gov_var.rung_index(), 0, "variable wall dt with healthy GPU must not degrade GPU rungs");
}

#[test]
fn soak_10000_frames_sawtooth_and_alternating_spikes_no_pumping() {
    // Part A: 10,000-frame alternating spike soak (2 frames 39 ms, 2 frames 28 ms on 33.33 ms target).
    let mut gov_alt = FrameGovernor::for_preset(QualityPreset::Beautiful);
    let mut alt_flips = 0u32;
    let mut last_dir: Option<i8> = None;
    for frame in 0..10_000u64 {
        let base_gpu = if (frame / 2) % 2 == 0 { 39.0 } else { 28.0 };
        let gpu = simulated_gpu_additive(base_gpu, &gov_alt);
        let action = gov_alt.record_frame(FrameSample::new(7.0, gpu, gpu).unwrap()).unwrap();
        let dir = match action {
            GovernorAction::StepDown { .. } => Some(-1),
            GovernorAction::StepUp { .. } => Some(1),
            GovernorAction::AdjustRenderScale { predicted_delta_ms, .. } => {
                Some(if predicted_delta_ms < 0.0 { -1 } else { 1 })
            }
            _ => None,
        };
        if let Some(d) = dir {
            if let Some(prev) = last_dir
                && prev != d
            {
                alt_flips += 1;
            }
            last_dir = Some(d);
        }
    }
    assert!(
        gov_alt.total_transitions() <= 12,
        "10k alternating spike soak had {} transitions (expected <= 12)",
        gov_alt.total_transitions()
    );
    assert!(alt_flips <= 1, "10k alternating spike soak pumped ({alt_flips} direction flips)");

    // Part B: 10,000-frame fast sawtooth load (ramps 27.0 -> 39.0 ms every 20 frames).
    let mut gov_saw = FrameGovernor::for_preset(QualityPreset::Beautiful);
    let mut saw_flips = 0u32;
    let mut saw_last_dir: Option<i8> = None;
    for frame in 0..10_000u64 {
        let u = (frame % 20) as f64 / 19.0;
        let base_gpu = 27.0 + 12.0 * u;
        let gpu = simulated_gpu_additive(base_gpu, &gov_saw);
        let action = gov_saw.record_frame(FrameSample::new(7.0, gpu, gpu).unwrap()).unwrap();
        let dir = match action {
            GovernorAction::StepDown { .. } => Some(-1),
            GovernorAction::StepUp { .. } => Some(1),
            GovernorAction::AdjustRenderScale { predicted_delta_ms, .. } => {
                Some(if predicted_delta_ms < 0.0 { -1 } else { 1 })
            }
            _ => None,
        };
        if let Some(d) = dir {
            if let Some(prev) = saw_last_dir
                && prev != d
            {
                saw_flips += 1;
            }
            saw_last_dir = Some(d);
        }
    }
    assert!(
        gov_saw.total_transitions() <= 16,
        "10k sawtooth soak had {} transitions (expected <= 16)",
        gov_saw.total_transitions()
    );
    assert!(saw_flips <= 2, "10k sawtooth soak pumped ({saw_flips} direction flips)");

    // Part C: 10,000-frame savings-mismatch anti-pumping soak!
    // Actual R1 saves 8.0 ms while ladder predicts only 1.8 ms; constant load = 35.8 ms
    // -> R0 is 35.8 ms (> 35.0), R1 is 27.8 ms (< 28.33, and 27.8 + 1.8 = 29.6 <= 31.0!).
    // Without bounce-back / observed-cost damping, this oscillates forever!
    let mut gov_mis = FrameGovernor::for_preset(QualityPreset::Beautiful);
    let mut mis_flips = 0u32;
    let mut mis_last_dir: Option<i8> = None;
    for _ in 0..10_000u64 {
        let gpu = if gov_mis.rung_index() == 0 { 35.8 } else { 27.8 };
        let action = gov_mis.record_frame(FrameSample::new(7.0, gpu, gpu).unwrap()).unwrap();
        let dir = match action {
            GovernorAction::StepDown { .. } => Some(-1),
            GovernorAction::StepUp { .. } => Some(1),
            _ => None,
        };
        if let Some(d) = dir {
            if let Some(prev) = mis_last_dir
                && prev != d
            {
                mis_flips += 1;
            }
            mis_last_dir = Some(d);
        }
    }
    assert!(
        gov_mis.total_transitions() <= 10,
        "10k savings-mismatch soak entered limit cycle: {} transitions",
        gov_mis.total_transitions()
    );
    assert!(mis_flips <= 2, "10k savings-mismatch soak pumped ({mis_flips} direction flips)");
}

#[test]
fn extreme_inputs_freeze_frame_zero_nan_inf_and_10x_to_0_3x() {
    // 1. Invalid inputs (0.0 total, negative, NaN, +/-Inf) are rejected cleanly with zero state mutation.
    let mut gov = FrameGovernor::for_preset(QualityPreset::Beautiful);
    for _ in 0..15 {
        let _ = gov.record_frame(FrameSample::new(7.0, 25.0, 25.0).unwrap()).unwrap();
    }
    let state_before = gov.state();

    for bad in [
        FrameSample::new(0.0, 0.0, 0.0),
        FrameSample::new(-0.1, 10.0, 10.0),
        FrameSample::new(5.0, -1.0, 10.0),
        FrameSample::new(f64::NAN, 10.0, 10.0),
        FrameSample::new(5.0, f64::INFINITY, 10.0),
        FrameSample::new(5.0, 10.0, f64::NEG_INFINITY),
        FrameSample::from_wall_and_cpu(0.0, 0.0),
        FrameSample::from_wall_and_cpu(f64::NAN, 16.0),
    ] {
        assert!(bad.is_err(), "expected invalid FrameSample to be rejected");
    }
    // Also test passing a manually constructed invalid struct directly to record_frame.
    assert!(matches!(
        gov.record_frame(FrameSample { cpu_ms: f64::NAN, gpu_ms: 10.0, total_ms: 10.0 }),
        Err(GovernorError::NonFinite { .. })
    ));
    assert!(matches!(
        gov.record_frame(FrameSample { cpu_ms: 0.0, gpu_ms: 0.0, total_ms: 0.0 }),
        Err(GovernorError::NonPositive { .. })
    ));
    assert_eq!(gov.state(), state_before, "rejected samples must not mutate governor state");

    // Near-zero positive sample must succeed with finite state.
    let _ = gov.record_frame(FrameSample::new(0.0, 0.0, 1e-9).unwrap()).unwrap();
    assert!(gov.state().gpu_stats.ema_ms.is_finite());

    // 2. Single 500 ms freeze frame amidst healthy 25 ms frames (30 fps) and 12 ms frames (60 fps):
    //    MUST NOT trigger any GPU rung degradation!
    for (preset, healthy_ms) in [(QualityPreset::Beautiful, 25.0), (QualityPreset::Smooth, 12.0)] {
        let mut g = FrameGovernor::for_preset(preset);
        for _ in 0..30 {
            let _ = g.record_frame(FrameSample::new(5.0, healthy_ms, healthy_ms).unwrap()).unwrap();
        }
        // Single OS/shader-compile 500 ms freeze frame!
        let _ = g.record_frame(FrameSample::new(500.0, 500.0, 500.0).unwrap()).unwrap();
        // Followed immediately by healthy frames.
        for _ in 0..60 {
            let _ = g.record_frame(FrameSample::new(5.0, healthy_ms, healthy_ms).unwrap()).unwrap();
        }
        assert_eq!(
            g.rung_index(),
            0,
            "{preset:?}: single 500 ms freeze frame falsely dropped quality to rung {}",
            g.rung_index()
        );
        assert_eq!(
            g.total_transitions(),
            0,
            "{preset:?}: single 500 ms freeze frame caused {} false transitions",
            g.total_transitions()
        );
    }

    // 3. Sudden 10x load spike (333.3 ms GPU) for 40 frames -> reaches AtFloor with waves locked,
    //    then instant drop to 0.3x (10.0 ms) -> climbs smoothly all the way back to rung 0!
    let mut g10 = FrameGovernor::for_preset(QualityPreset::Beautiful);
    for _ in 0..15 {
        let _ = g10.record_frame(FrameSample::new(6.0, 25.0, 25.0).unwrap()).unwrap();
    }
    let mut saw_at_floor = false;
    for _ in 0..40 {
        let action = g10.record_frame(FrameSample::new(8.0, 333.3, 333.3).unwrap()).unwrap();
        if matches!(action, GovernorAction::AtFloor { .. }) {
            saw_at_floor = true;
        }
        assert!(g10.effective_settings().waves_physics_locked);
    }
    assert!(saw_at_floor, "sustained 10x load spike must reach AtFloor");
    assert_eq!(g10.rung_index(), g10.ladder().len() - 1);
    assert_eq!(g10.effective_settings().render_scale, RENDER_SCALE_MIN);

    // Instant drop to 0.3x (10.0 ms): must climb cleanly back to rung 0 with zero downward bounces.
    let mut step_downs_during_recovery = 0u32;
    for _ in 0..800 {
        let action = g10.record_frame(FrameSample::new(4.0, 10.0, 10.0).unwrap()).unwrap();
        if matches!(action, GovernorAction::StepDown { .. }) {
            step_downs_during_recovery += 1;
        }
        assert!(g10.effective_settings().waves_physics_locked);
    }
    assert_eq!(g10.rung_index(), 0, "must recover all the way back to rung 0 after 10x -> 0.3x drop");
    assert_eq!(g10.effective_settings(), g10.ladder().rungs[0].settings);
    assert_eq!(step_downs_during_recovery, 0, "must not bounce down during 0.3x recovery");
}

#[test]
fn texture_budget_10000_churn_and_exact_384mib_boundary_zero_drift() {
    let mut budget = TextureBudget::m1_8gb();
    let limit = 384 * BYTES_PER_MIB;
    assert_eq!(budget.limit_bytes(), limit);

    // 1. Exact 384 MiB boundary & pressure thresholds (85%, 95%, 100%, 100% + 1 byte).
    let at_85_floor = ((limit as f64) * 0.85) as u64; // 342_255_206 bytes (<= 85.0%)
    let r = budget.set_external_bytes(at_85_floor).unwrap();
    assert_eq!(r.pressure_level, TexturePressureLevel::Normal);
    assert_eq!(r.recommended_mip_bias, 0);

    let r = budget.set_external_bytes(at_85_floor + 1).unwrap();
    assert_eq!(r.pressure_level, TexturePressureLevel::High);
    assert_eq!(r.recommended_mip_bias, 1);

    let at_95_floor = ((limit as f64) * 0.95) as u64; // 382_520_524 bytes (<= 95.0%)
    let r = budget.set_external_bytes(at_95_floor).unwrap();
    assert_eq!(r.pressure_level, TexturePressureLevel::High);
    assert_eq!(r.recommended_mip_bias, 1);

    let r = budget.set_external_bytes(at_95_floor + 1).unwrap();
    assert_eq!(r.pressure_level, TexturePressureLevel::Critical);
    assert_eq!(r.recommended_mip_bias, 2);

    let r = budget.set_external_bytes(limit).unwrap();
    assert_eq!(r.pressure_level, TexturePressureLevel::Critical);
    assert_eq!(r.recommended_mip_bias, 2);
    assert_eq!(r.headroom_bytes, 0);
    assert_eq!(r.over_budget_bytes, 0);

    let r = budget.set_external_bytes(limit + 1).unwrap();
    assert_eq!(r.pressure_level, TexturePressureLevel::Exceeded);
    assert_eq!(r.recommended_mip_bias, 2);
    assert_eq!(r.headroom_bytes, 0);
    assert_eq!(r.over_budget_bytes, 1);

    budget.set_external_bytes(0).unwrap();

    // 2. Borderline u64::MAX float rounding in allocate_mb must return Err, not saturate!
    let borderline_mb = (u64::MAX as f64) / (BYTES_PER_MIB as f64);
    assert!(
        budget.allocate_mb("overflow_border", borderline_mb).is_err(),
        "borderline 2^64 bytes in allocate_mb must return Err rather than saturate to u64::MAX"
    );

    // 3. 10,000 alloc / free / resize / external ops with exact oracle verification on EVERY op.
    let mut oracle: BTreeMap<String, u64> = BTreeMap::new();
    let mut oracle_ext: u64 = 0;
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;

    for op in 0..10_000u64 {
        // Deterministic splitmix64 step.
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;

        let slot = z % 64;
        let name = format!("tex_{slot:02}");
        match (z >> 8) % 4 {
            0 | 1 => {
                // Allocate or resize in [1 KiB, 12 MiB].
                let bytes = 1024 + ((z >> 16) % (12 * BYTES_PER_MIB));
                let _ = budget.allocate(&name, bytes).unwrap();
                oracle.insert(name, bytes);
            }
            2 => {
                // Free.
                let removed = budget.release(&name);
                let expected = oracle.remove(&name);
                assert_eq!(removed, expected, "op {op}: release mismatch for {name}");
            }
            _ => {
                // Update external bytes in [0, 64 MiB].
                let ext = (z >> 16) % (64 * BYTES_PER_MIB);
                let _ = budget.set_external_bytes(ext).unwrap();
                oracle_ext = ext;
            }
        }

        let expected_named: u64 = oracle.values().sum();
        let expected_total = expected_named + oracle_ext;
        assert_eq!(budget.used_bytes(), expected_total, "op {op}: byte drift detected!");
        let rep = budget.report();
        assert_eq!(rep.used_bytes, expected_total);
        assert_eq!(rep.used_bytes + rep.headroom_bytes, limit + rep.over_budget_bytes);
    }

    // Drain everything and verify exact zero residual.
    for key in oracle.keys() {
        assert!(budget.release(key).is_some());
    }
    budget.set_external_bytes(0).unwrap();
    assert_eq!(budget.used_bytes(), 0);
    assert!(budget.allocations().is_empty());
    let final_rep = budget.report();
    assert_eq!(final_rep.headroom_bytes, limit);
    assert_eq!(final_rep.over_budget_bytes, 0);
    assert_eq!(final_rep.pressure_level, TexturePressureLevel::Normal);
}
