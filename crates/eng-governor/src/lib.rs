//! Standalone, Bevy-free, bit-exact deterministic adaptive quality ladder and frame-time governor.
//!
//! # Architecture
//! - [`error`]: [`GovernorError`] and strict finite/range validators.
//! - [`ladder`]: RON-serializable, validated [`EffectLadder`], [`LadderRung`], [`RenderSettings`],
//!   [`DynamicResolutionConfig`], [`DegradationTier`], [`UpscalerMode`], and [`QualityPreset`].
//! - [`budget`]: Zero-allocation-per-frame [`FrameStats`] ring buffer (`p50`, `p95`, `p99`, `ema_ms`)
//!   and hard VRAM [`TextureBudget`] tracker with mipmap LOD bias guidance.
//! - [`governor`]: Asymmetric-hysteresis [`FrameGovernor`] with CPU-vs-GPU bottleneck detection,
//!   ordered degradation, continuous dynamic resolution, and anti-pumping recovery headroom guards.
//!
//! # Invariants
//! - **Units:** SI throughout (`m` for distances, `ms` for frame timings, bytes / MiB for memory).
//! - **Determinism:** Uses `libm` and `BTreeMap`/`BTreeSet` for cross-platform bit-exactness.
//! - **Wave Lock:** `RenderSettings::waves_physics_locked` is validated and forced `true` on every
//!   rung and frame — simulated waves are never altered by graphics quality degradation.

pub mod budget;
pub mod error;
pub mod governor;
pub mod ladder;

pub use budget::{
    BYTES_PER_MIB, FrameStats, FrameStatsSnapshot, STATS_WINDOW_MAX, STATS_WINDOW_MIN, TEXTURE_PRESSURE_CRITICAL,
    TEXTURE_PRESSURE_HIGH, TextureBudget, TextureBudgetReport, TexturePressureLevel,
};
pub use error::GovernorError;
pub use governor::{Bottleneck, FrameGovernor, FrameSample, GovernorAction, GovernorConfig, GovernorState};
pub use ladder::{
    DESKTOP_ULTRA_TEXTURE_BUDGET_MB, DegradationTier, DynamicResolutionConfig, EffectLadder, LadderRung,
    M1_TEXTURE_BUDGET_MB, MIRROR_SCALE_MAX, MIRROR_SCALE_MIN_ACTIVE, QualityPreset, RENDER_SCALE_MAX, RENDER_SCALE_MIN,
    RenderSettings, SHADOW_CASCADES_MAX, SHADOW_CASCADES_MIN, SHADOW_DISTANCE_MAX_M, SHADOW_DISTANCE_MIN_M,
    TEXTURE_BUDGET_MAX_MB, TEXTURE_BUDGET_MIN_MB, UpscalerMode, VOLUMETRIC_STEPS_MAX,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Closed-loop GPU load simulator: subtracts actual quality savings relative to rung 0,
    /// including continuous dynamic resolution pixel scaling.
    fn simulated_gpu_ms(base_load_ms: f64, gov: &FrameGovernor) -> f64 {
        let ladder = gov.ladder();
        let rung_idx = gov.rung_index();
        let rung_savings = ladder.cumulative_savings_ms(rung_idx);
        let nominal_scale = ladder.rungs[rung_idx].settings.render_scale;
        let effective_scale = gov.effective_settings().render_scale;
        let base_after_rung = (base_load_ms - rung_savings).max(4.0);
        if libm::fabs(effective_scale - nominal_scale) > 1e-9 {
            ladder.dynamic_resolution.predict_gpu_ms(nominal_scale, base_after_rung, effective_scale).max(4.0)
        } else {
            base_after_rung
        }
    }

    #[test]
    fn look_plan_degradation_order_m1_beautiful() {
        let mut gov = FrameGovernor::for_preset(QualityPreset::Beautiful);
        let mut mirror_first_dropped_at: Option<u64> = None;
        let mut shadow_first_dropped_at: Option<u64> = None;
        let mut render_scale_first_dropped_at: Option<u64> = None;
        let mut clouds_first_dropped_at: Option<u64> = None;
        let mut post_first_dropped_at: Option<u64> = None;

        let baseline = gov.effective_settings();
        assert!(baseline.waves_physics_locked);
        assert_eq!(baseline.mirror_scale, 0.50);
        assert_eq!(baseline.shadow_distance_m, 250.0);
        assert_eq!(baseline.render_scale, 0.50);
        assert_eq!(baseline.cloud_raymarch_steps, 32);

        // Sustained heavy GPU overload drives the governor down every rung to the floor.
        for frame in 1..=120 {
            let sample = FrameSample::new(8.0, 50.0, 50.0).unwrap();
            let _action = gov.record_frame(sample).unwrap();
            let s = gov.effective_settings();

            // Wave physics MUST stay locked on every single frame.
            assert!(s.waves_physics_locked, "waves unlocked at frame {frame}");

            if mirror_first_dropped_at.is_none() && s.mirror_scale < baseline.mirror_scale {
                mirror_first_dropped_at = Some(frame);
            }
            if shadow_first_dropped_at.is_none() && s.shadow_distance_m < baseline.shadow_distance_m {
                shadow_first_dropped_at = Some(frame);
            }
            if render_scale_first_dropped_at.is_none() && s.render_scale < baseline.render_scale {
                render_scale_first_dropped_at = Some(frame);
            }
            if clouds_first_dropped_at.is_none() && s.cloud_raymarch_steps < baseline.cloud_raymarch_steps {
                clouds_first_dropped_at = Some(frame);
            }
            if post_first_dropped_at.is_none() && (!s.dof_enabled || !s.ssao_enabled) {
                post_first_dropped_at = Some(frame);
            }
        }

        let t_mirror = mirror_first_dropped_at.expect("mirror should degrade");
        let t_shadow = shadow_first_dropped_at.expect("shadow distance should degrade");
        let t_render = render_scale_first_dropped_at.expect("render scale should degrade");
        let t_clouds = clouds_first_dropped_at.expect("cloud raymarch steps should degrade");
        let t_post = post_first_dropped_at.expect("post-processing should degrade");

        assert!(
            t_mirror < t_shadow && t_shadow < t_render && t_render < t_clouds && t_clouds < t_post,
            "LOOK-PLAN degradation order violated: mirror={t_mirror}, shadow={t_shadow}, \
             render={t_render}, clouds={t_clouds}, post={t_post}"
        );

        let final_settings = gov.effective_settings();
        assert_eq!(final_settings.mirror_scale, 0.0);
        assert_eq!(final_settings.render_scale, RENDER_SCALE_MIN);
        assert_eq!(final_settings.cloud_raymarch_steps, 0);
        assert!(final_settings.waves_physics_locked);
    }

    #[test]
    fn anti_pumping_hysteresis_soak_1000_frames() {
        // Test 1: Closed-loop noisy sinusoidal load hovering around 33.3 ms +/- 2.0 ms.
        let mut gov = FrameGovernor::for_preset(QualityPreset::Beautiful);
        let mut up_after_down_flips = 0u32;
        let mut last_dir: Option<i8> = None;

        for frame in 0..1_000u64 {
            let phase = (frame as f64) * 0.13;
            let noise = 0.35 * libm::sin(frame as f64 * 0.71);
            let base_gpu = 33.33 + 1.65 * libm::sin(phase) + noise; // spans ~31.33..35.33 ms
            let gpu_ms = simulated_gpu_ms(base_gpu, &gov);
            let cpu_ms = 7.5;
            let total_ms = gpu_ms.max(cpu_ms);

            let action = gov.record_frame(FrameSample::new(cpu_ms, gpu_ms, total_ms).unwrap()).unwrap();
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
                    up_after_down_flips += 1;
                }
                last_dir = Some(d);
            }
        }

        let state = gov.state();
        assert!(
            state.total_transitions <= 4,
            "expected <= 4 total transitions over 1000 noisy frames, got {}",
            state.total_transitions
        );
        assert_eq!(up_after_down_flips, 0, "expected zero back-and-forth thrashing, got {up_after_down_flips}");

        // Test 2: Open-loop fast sinusoidal oscillation 33.33 +/- 2.0 ms (never drops below 28.3 ms)
        // produces zero back-and-forth pumping (step_ups == 0) and bounded transitions <= 4.
        let mut gov_open = FrameGovernor::for_preset(QualityPreset::Beautiful);
        for frame in 0..1_000u64 {
            let gpu_ms = 33.33 + 2.0 * libm::sin(frame as f64 * 0.45);
            let _ = gov_open.record_frame(FrameSample::new(7.0, gpu_ms, gpu_ms).unwrap()).unwrap();
        }
        let open_state = gov_open.state();
        assert_eq!(open_state.step_ups, 0, "open-loop +/-2ms oscillation must never falsely step up");
        assert!(
            open_state.total_transitions <= 4,
            "open-loop +/-2ms oscillation had {} transitions (expected <= 4)",
            open_state.total_transitions
        );
    }

    #[test]
    fn fast_spike_recovery_and_full_climb_back() {
        let mut gov = FrameGovernor::for_preset(QualityPreset::Beautiful);
        let target_ms = QualityPreset::Beautiful.target_frame_ms();

        // Warmup with normal 26 ms frames.
        for _ in 0..10 {
            let gpu = simulated_gpu_ms(26.0, &gov);
            let _ = gov.record_frame(FrameSample::new(7.0, gpu, gpu).unwrap()).unwrap();
        }
        assert_eq!(gov.rung_index(), 0);

        // Phase 1: Sudden sustained 42 ms GPU load on 33.33 ms target.
        // Must converge back into budget within < 2 seconds (< 60 frames at 30 fps).
        let mut converged_frame: Option<u32> = None;
        for f in 1..=60u32 {
            let gpu = simulated_gpu_ms(42.0, &gov);
            let _ = gov.record_frame(FrameSample::new(8.0, gpu, gpu).unwrap()).unwrap();
            if converged_frame.is_none() && gpu <= target_ms {
                converged_frame = Some(f);
            }
        }
        let converged = converged_frame.expect("42 ms load must converge back into 33.33 ms budget within 2 s");
        assert!(converged < 60, "expected convergence in < 60 frames (< 2 s at 30 fps), took {converged} frames");
        assert!(gov.rung_index() > 0);

        // Phase 2: Load drops cleanly to 18 ms -> governor must climb smoothly back to rung 0.
        let mut step_downs_during_recovery = 0u32;
        for _ in 0..450 {
            let gpu = simulated_gpu_ms(18.0, &gov);
            let action = gov.record_frame(FrameSample::new(6.0, gpu, gpu).unwrap()).unwrap();
            if matches!(action, GovernorAction::StepDown { .. }) {
                step_downs_during_recovery += 1;
            }
        }
        assert_eq!(gov.rung_index(), 0, "governor must climb all the way back to top rung 0");
        assert_eq!(gov.effective_settings(), gov.ladder().rungs[0].settings);
        assert_eq!(step_downs_during_recovery, 0, "recovery must not overshoot or bounce down");
    }

    #[test]
    fn cpu_bound_detection_protects_gpu_quality() {
        let mut gov = FrameGovernor::for_preset(QualityPreset::Smooth);
        let initial_settings = gov.effective_settings();

        let mut warnings = 0u32;
        for _ in 0..120 {
            // CPU = 28 ms (way over 16.67 ms), GPU = 10 ms (plenty of headroom).
            let sample = FrameSample::new(28.0, 10.0, 28.0).unwrap();
            let action = gov.record_frame(sample).unwrap();
            if matches!(action, GovernorAction::CpuBoundWarning { .. }) {
                warnings += 1;
            }
            assert!(!matches!(action, GovernorAction::StepDown { .. } | GovernorAction::AdjustRenderScale { .. }));
        }

        assert_eq!(gov.bottleneck(), Bottleneck::CpuBound);
        assert!(warnings >= 110, "expected sustained CpuBoundWarning emissions, got {warnings}");
        assert_eq!(gov.rung_index(), 0, "CPU stall must not degrade GPU rungs");
        assert_eq!(gov.effective_settings(), initial_settings);
        assert_eq!(gov.total_transitions(), 0);
    }

    #[test]
    fn both_bound_still_relieves_gpu() {
        let mut gov = FrameGovernor::for_preset(QualityPreset::Smooth);
        for _ in 0..40 {
            // Both CPU and GPU exceed 16.67 ms target.
            let sample = FrameSample::new(22.0, 24.0, 24.0).unwrap();
            let _ = gov.record_frame(sample).unwrap();
        }
        assert_eq!(gov.bottleneck(), Bottleneck::BothBound);
        assert!(gov.rung_index() > 0, "when both CPU and GPU are over budget, GPU should still step down");
    }

    #[test]
    fn exact_ring_buffer_percentiles_and_wraparound() {
        // 1. Exact 101-sample set [0.0, 1.0, ..., 100.0] in scrambled order.
        let mut stats = FrameStats::new(101, 0.25).unwrap();
        for i in 0..101usize {
            // Bijection mod 101: (i * 37) % 101 visits every integer 0..=100 exactly once.
            let val = ((i * 37) % 101) as f64;
            stats.push(val).unwrap();
        }
        let snap = stats.snapshot();
        assert_eq!(snap.sample_count, 101);
        assert!((snap.min_ms - 0.0).abs() < 1e-12);
        assert!((snap.max_ms - 100.0).abs() < 1e-12);
        assert!((snap.p50_ms - 50.0).abs() < 1e-12, "p50 mismatch: {}", snap.p50_ms);
        assert!((snap.p95_ms - 95.0).abs() < 1e-12, "p95 mismatch: {}", snap.p95_ms);
        assert!((snap.p99_ms - 99.0).abs() < 1e-12, "p99 mismatch: {}", snap.p99_ms);

        // 2. Non-integer R-7 linear interpolation check on 4 samples [10, 20, 30, 40].
        // h(0.50) = 1.5 -> 25.0; h(0.95) = 2.85 -> 30 + 0.85 * 10 = 38.5; h(0.99) = 2.97 -> 39.7.
        let mut small = FrameStats::new(16, 0.5).unwrap();
        for &v in &[40.0, 10.0, 30.0, 20.0] {
            small.push(v).unwrap();
        }
        let s = small.snapshot();
        assert_eq!(s.sample_count, 4);
        assert!((s.p50_ms - 25.0).abs() < 1e-12);
        assert!((s.p95_ms - 38.5).abs() < 1e-12);
        assert!((s.p99_ms - 39.7).abs() < 1e-12);

        // 3. Wrap-around test: push 250 samples into a 64-slot ring; window must hold exact last 64.
        let mut wrap = FrameStats::new(64, 0.2).unwrap();
        for i in 0..250usize {
            wrap.push(i as f64).unwrap();
        }
        let w = wrap.snapshot();
        assert_eq!(w.sample_count, 64);
        // Last 64 samples are [186.0 ..= 249.0], span = 63.0.
        let expected_min = 186.0;
        let expected_max = 249.0;
        let expected_p50 = 186.0 + 0.50 * 63.0;
        let expected_p95 = 186.0 + 0.95 * 63.0;
        let expected_p99 = 186.0 + 0.99 * 63.0;
        assert!((w.min_ms - expected_min).abs() < 1e-12);
        assert!((w.max_ms - expected_max).abs() < 1e-12);
        assert!((w.p50_ms - expected_p50).abs() < 1e-12);
        assert!((w.p95_ms - expected_p95).abs() < 1e-12);
        assert!((w.p99_ms - expected_p99).abs() < 1e-12);
    }

    #[test]
    fn ema_analytical_step_response() {
        let alpha = 0.25;
        let x0 = 20.0;
        let x1 = 40.0;
        let mut stats = FrameStats::new(32, alpha).unwrap();
        stats.push(x0).unwrap();
        assert!((stats.ema_ms() - x0).abs() < 1e-12);

        for n in 1..=25u32 {
            stats.push(x1).unwrap();
            let analytical = x1 + (x0 - x1) * libm::pow(1.0 - alpha, f64::from(n));
            assert!(
                (stats.ema_ms() - analytical).abs() < 1e-12,
                "step {n}: got {}, expected {analytical}",
                stats.ema_ms()
            );
        }
    }

    #[test]
    fn texture_budget_m1_384mb_guard_and_mip_bias() {
        let mut budget = TextureBudget::m1_8gb();
        assert_eq!(budget.limit_mb(), 384);
        assert_eq!(budget.limit_bytes(), 384 * BYTES_PER_MIB);

        // 320 MiB = 83.33% <= 85% -> Normal, mip_bias = 0.
        let r0 = budget.allocate_mb("albedo_atlas", 200.0).unwrap();
        assert_eq!(r0.pressure_level, TexturePressureLevel::Normal);
        assert_eq!(r0.recommended_mip_bias, 0);

        let r1 = budget.allocate_mb("normal_atlas", 120.0).unwrap();
        assert_eq!(r1.pressure_level, TexturePressureLevel::Normal);
        assert_eq!(r1.recommended_mip_bias, 0);

        // +20 MiB -> 340 MiB = 88.54% (> 85%, <= 95%) -> High, mip_bias = +1.
        let r2 = budget.allocate_mb("roughness_atlas", 20.0).unwrap();
        assert_eq!(r2.pressure_level, TexturePressureLevel::High);
        assert_eq!(r2.recommended_mip_bias, 1);

        // +30 MiB -> 370 MiB = 96.35% (> 95%, <= 100%) -> Critical, mip_bias = +2.
        let r3 = budget.allocate_mb("env_cubemap", 30.0).unwrap();
        assert_eq!(r3.pressure_level, TexturePressureLevel::Critical);
        assert_eq!(r3.recommended_mip_bias, 2);
        assert_eq!(r3.over_budget_bytes, 0);

        // +30 MiB -> 400 MiB = 104.17% (> 100%) -> Exceeded, mip_bias = +2, over_budget = 16 MiB.
        let r4 = budget.allocate_mb("foliage_atlas", 30.0).unwrap();
        assert_eq!(r4.pressure_level, TexturePressureLevel::Exceeded);
        assert_eq!(r4.recommended_mip_bias, 2);
        assert_eq!(r4.over_budget_bytes, 16 * BYTES_PER_MIB);

        // Releasing foliage + env drops back to 340 MiB -> High, mip_bias = +1.
        assert!(budget.release("foliage_atlas").is_some());
        assert!(budget.release("env_cubemap").is_some());
        let r5 = budget.report();
        assert_eq!(r5.pressure_level, TexturePressureLevel::High);
        assert_eq!(r5.recommended_mip_bias, 1);

        // Reject invalid / negative / NaN / infinite / empty allocations.
        assert!(matches!(budget.allocate("", 1024), Err(GovernorError::InvalidTextureAllocation { .. })));
        assert!(matches!(budget.allocate("zero", 0), Err(GovernorError::InvalidTextureAllocation { .. })));
        assert!(matches!(budget.allocate_mb("neg", -12.0), Err(GovernorError::InvalidTextureAllocation { .. })));
        assert!(matches!(budget.allocate_mb("zero_mb", 0.0), Err(GovernorError::InvalidTextureAllocation { .. })));
        assert!(matches!(budget.allocate_mb("nan_mb", f64::NAN), Err(GovernorError::NonFinite { .. })));
        assert!(matches!(budget.allocate_mb("inf_mb", f64::INFINITY), Err(GovernorError::NonFinite { .. })));
    }

    #[test]
    fn ron_round_trip_all_three_presets_and_configs() {
        for preset in [QualityPreset::Beautiful, QualityPreset::Smooth, QualityPreset::DesktopUltra] {
            let ladder = EffectLadder::for_preset(preset);
            ladder.validate().unwrap();
            let ladder_ron = ladder.to_ron().unwrap();
            let parsed_ladder = EffectLadder::from_ron(&ladder_ron).unwrap();
            assert_eq!(parsed_ladder, ladder, "ladder RON round-trip failed for {preset:?}");

            let cfg = GovernorConfig::for_preset(preset);
            cfg.validate().unwrap();
            let cfg_ron = cfg.to_ron().unwrap();
            let parsed_cfg = GovernorConfig::from_ron(&cfg_ron).unwrap();
            assert_eq!(parsed_cfg, cfg, "config RON round-trip failed for {preset:?}");
        }
    }

    #[test]
    fn invalid_configs_and_wave_unlock_rejected() {
        // 1. Unlocking waves must fail validation and RON deserialization.
        let mut settings = EffectLadder::m1_beautiful_30fps().rungs[0].settings;
        settings.waves_physics_locked = false;
        assert!(matches!(settings.validate(), Err(GovernorError::WavePhysicsUnlocked)));

        let bad_ron = EffectLadder::m1_beautiful_30fps()
            .to_ron()
            .unwrap()
            .replace("waves_physics_locked: true", "waves_physics_locked: false");
        assert!(matches!(EffectLadder::from_ron(&bad_ron), Err(GovernorError::WavePhysicsUnlocked)));

        // 2. Out-of-range render_scale and invalid mirror_scale gap.
        let mut s2 = EffectLadder::m1_beautiful_30fps().rungs[0].settings;
        s2.render_scale = 0.40;
        assert!(matches!(s2.validate(), Err(GovernorError::OutOfRange { field: "render_scale", .. })));

        s2.render_scale = f64::NAN;
        assert!(matches!(s2.validate(), Err(GovernorError::NonFinite { field: "render_scale", .. })));

        let mut s3 = EffectLadder::m1_beautiful_30fps().rungs[0].settings;
        s3.mirror_scale = 0.15;
        assert!(matches!(s3.validate(), Err(GovernorError::InvalidMirrorScale { .. })));

        // 3. Out-of-order ladder (cutting clouds during MirrorResolution tier) rejected.
        let mut bad_ladder = EffectLadder::m1_beautiful_30fps();
        bad_ladder.rungs[1].settings.cloud_raymarch_steps = 8;
        assert!(matches!(bad_ladder.validate(), Err(GovernorError::InvalidLadderOrder { rung_index: 1, .. })));

        // 4. Inverted tier order (ShadowDistance after RenderScale) rejected.
        let mut swapped = EffectLadder::m1_beautiful_30fps();
        swapped.rungs[5].tier = DegradationTier::ShadowDistance;
        assert!(matches!(swapped.validate(), Err(GovernorError::InvalidLadderOrder { rung_index: 5, .. })));

        // 5. Inverted hysteresis thresholds rejected.
        let mut bad_cfg = GovernorConfig::for_preset(QualityPreset::Beautiful);
        bad_cfg.up_ema_ratio = 0.95;
        bad_cfg.down_ema_ratio = 1.05;
        bad_cfg.up_p95_ratio = 0.90; // < up_ema_ratio!
        assert!(matches!(bad_cfg.validate(), Err(GovernorError::InvalidThresholdOrder { .. })));

        // 6. Invalid FrameSample rejected.
        assert!(matches!(FrameSample::new(-1.0, 10.0, 10.0), Err(GovernorError::OutOfRange { .. })));
        assert!(matches!(FrameSample::new(5.0, f64::NAN, 10.0), Err(GovernorError::NonFinite { .. })));
        assert!(matches!(FrameSample::new(5.0, 5.0, 0.0), Err(GovernorError::NonPositive { .. })));
    }

    #[test]
    fn bit_exact_determinism_across_runs() {
        let run_scenario = || -> (Vec<u64>, GovernorState, TextureBudgetReport) {
            let mut gov = FrameGovernor::for_preset(QualityPreset::Beautiful);
            let mut budget = TextureBudget::m1_8gb();
            budget.allocate_mb("terrain_bc7", 180.5).unwrap();
            budget.allocate_mb("water_foam", 95.25).unwrap();
            budget.allocate_mb("sky_hdr", 64.0).unwrap();

            let mut trace_bits = Vec::with_capacity(600 * 3);
            for frame in 0..600u64 {
                let base_gpu = if frame < 100 {
                    27.0 + 1.1 * libm::sin(frame as f64 * 0.17)
                } else if frame < 240 {
                    44.0 + 1.8 * libm::cos(frame as f64 * 0.23)
                } else if frame < 320 {
                    14.0 // CPU stall window
                } else {
                    18.5 + 0.9 * libm::sin(frame as f64 * 0.11)
                };
                let cpu_ms = if (240..320).contains(&frame) { 39.0 } else { 8.2 };
                let gpu_ms = simulated_gpu_ms(base_gpu, &gov);
                let total_ms = gpu_ms.max(cpu_ms);

                let _ = gov.record_frame(FrameSample::new(cpu_ms, gpu_ms, total_ms).unwrap()).unwrap();
                let s = gov.effective_settings();
                trace_bits.push(gov.rung_index() as u64);
                trace_bits.push(s.render_scale.to_bits());
                trace_bits.push(s.mirror_scale.to_bits());
            }
            (trace_bits, gov.state(), budget.report())
        };

        let (bits_a, state_a, tex_a) = run_scenario();
        let (bits_b, state_b, tex_b) = run_scenario();

        assert_eq!(bits_a, bits_b, "per-frame settings bit-trace must be bit-exact");
        assert_eq!(state_a.gpu_stats.ema_ms.to_bits(), state_b.gpu_stats.ema_ms.to_bits());
        assert_eq!(state_a.gpu_stats.p95_ms.to_bits(), state_b.gpu_stats.p95_ms.to_bits());
        assert_eq!(state_a.gpu_stats.p99_ms.to_bits(), state_b.gpu_stats.p99_ms.to_bits());
        assert_eq!(state_a, state_b);
        assert_eq!(tex_a.pressure_ratio.to_bits(), tex_b.pressure_ratio.to_bits());
    }

    #[test]
    fn drs_analytical_pixel_scaling_exact() {
        let drs = DynamicResolutionConfig {
            enabled: true,
            min_scale: 0.45,
            max_scale: 1.0,
            max_step_down: 0.50, // wide enough to inspect pure analytical root
            max_step_up: 0.05,
            pixel_bound_fraction: 0.65,
            engage_at_tier: DegradationTier::Baseline,
        };
        drs.validate().unwrap();

        let s0 = 1.0;
        let t0 = 20.0;
        let target = 16.0;
        let s1 = drs.solve_step_down_scale(s0, t0, target, 0.45);
        // Analytical root: sqrt((16/20 - 0.35) / 0.65) = sqrt(0.45 / 0.65).
        let expected = libm::sqrt(0.45 / 0.65);
        assert!((s1 - expected).abs() < 1e-12, "got {s1}, expected {expected}");

        let predicted = drs.predict_gpu_ms(s0, t0, s1);
        assert!((predicted - target).abs() < 1e-12, "predicted GPU ms {predicted} != target {target}");
    }

    #[test]
    fn rtx_4090_continuous_drs_smooth_walk_and_recovery() {
        let mut gov = FrameGovernor::for_preset(QualityPreset::DesktopUltra);
        let mut drs_down_steps = Vec::new();

        // Sustained overload pushes RTX 4090 past mirror + shadow rungs into continuous DRS walk.
        for _ in 0..180 {
            let sample = FrameSample::new(5.0, 24.0, 24.0).unwrap();
            let action = gov.record_frame(sample).unwrap();
            if let GovernorAction::AdjustRenderScale { from_scale, to_scale, predicted_delta_ms } = action
                && predicted_delta_ms < 0.0
            {
                assert!(from_scale - to_scale <= 0.05 + 1e-9, "DRS step down exceeded max_step_down");
                drs_down_steps.push((from_scale, to_scale));
            }
        }
        assert!(
            drs_down_steps.len() >= 3,
            "expected smooth multi-step DRS walk from 0.67 -> 0.50 -> 0.45, got {drs_down_steps:?}"
        );
        assert_eq!(gov.effective_settings().render_scale, RENDER_SCALE_MIN);

        // Now drop GPU load to 7.0 ms and verify smooth recovery back to rung 0 (0.67).
        let mut drs_up_steps = Vec::new();
        for _ in 0..1_200 {
            let sample = FrameSample::new(4.0, 7.0, 7.0).unwrap();
            let action = gov.record_frame(sample).unwrap();
            if let GovernorAction::AdjustRenderScale { from_scale, to_scale, predicted_delta_ms } = action
                && predicted_delta_ms > 0.0
            {
                assert!(to_scale - from_scale <= 0.025 + 1e-9, "DRS step up exceeded max_step_up");
                drs_up_steps.push((from_scale, to_scale));
            }
        }
        assert!(!drs_up_steps.is_empty(), "expected smooth DRS step-ups during recovery");
        assert_eq!(gov.rung_index(), 0);
        assert!((gov.effective_settings().render_scale - 0.67).abs() < 1e-12);
    }

    #[test]
    fn drs_first_mode_when_engage_at_baseline() {
        let mut ladder = EffectLadder::rtx_4090_4k_60fps();
        ladder.dynamic_resolution.engage_at_tier = DegradationTier::Baseline;
        let cfg = GovernorConfig::for_preset(QualityPreset::DesktopUltra);
        let mut gov = FrameGovernor::new(cfg, ladder).unwrap();

        let mut first_non_hold: Option<GovernorAction> = None;
        for _ in 0..30 {
            let action = gov.record_frame(FrameSample::new(4.0, 21.0, 21.0).unwrap()).unwrap();
            if !matches!(action, GovernorAction::Hold) && first_non_hold.is_none() {
                first_non_hold = Some(action);
                break;
            }
        }
        assert!(
            matches!(first_non_hold, Some(GovernorAction::AdjustRenderScale { .. })),
            "with engage_at_tier = Baseline, DRS should react before discrete rungs, got {first_non_hold:?}"
        );
        assert_eq!(gov.rung_index(), 0);
    }

    #[test]
    fn upward_recovery_headroom_guard_prevents_pumping() {
        // Configure a ladder where rung 1 saves 4.0 ms on a 33.33 ms target.
        // At gpu_ms = 27.8 ms (< 0.85 * 33.33 = 28.33 ms), EMA qualifies for recovery,
        // YET 27.8 + 4.0 = 31.8 > 0.93 * 33.33 = 31.0 ms -> governor MUST hold!
        let mut ladder = EffectLadder::m1_beautiful_30fps();
        ladder.rungs[1].predicted_savings_ms = 4.0;
        let cfg = GovernorConfig::for_preset(QualityPreset::Beautiful);
        let mut gov = FrameGovernor::new(cfg, ladder).unwrap();

        // Force one step down to rung 1.
        for _ in 0..10 {
            let _ = gov.record_frame(FrameSample::new(6.0, 38.0, 38.0).unwrap()).unwrap();
            if gov.rung_index() == 1 {
                break;
            }
        }
        assert_eq!(gov.rung_index(), 1);

        // Feed 27.8 ms (< 28.33 ms up threshold, but 27.8 + 4.0 = 31.8 > 31.0 headroom cap).
        for _ in 0..120 {
            let action = gov.record_frame(FrameSample::new(6.0, 27.8, 27.8).unwrap()).unwrap();
            assert!(!matches!(action, GovernorAction::StepUp { .. }), "headroom guard failed to block unsafe step-up");
        }
        assert_eq!(gov.rung_index(), 1);

        // Now drop load to 25.0 ms (25.0 + 4.0 = 29.0 <= 31.0) -> recovers cleanly to rung 0!
        for _ in 0..80 {
            let _ = gov.record_frame(FrameSample::new(6.0, 25.0, 25.0).unwrap()).unwrap();
        }
        assert_eq!(gov.rung_index(), 0);
    }

    #[test]
    fn wall_and_cpu_fallback_and_at_floor_behavior() {
        // Fallback constructor for platforms without GPU timestamp queries.
        let s = FrameSample::from_wall_and_cpu(8.0, 38.0).unwrap();
        assert_eq!(s.gpu_ms, 38.0);
        let s_cpu = FrameSample::from_wall_and_cpu(30.0, 30.0).unwrap();
        assert_eq!(s_cpu.gpu_ms, 0.0);

        // Verify AtFloor is reported once bottom rung is reached, while waves remain locked.
        let mut gov = FrameGovernor::for_preset(QualityPreset::Smooth);
        let mut saw_at_floor = false;
        for _ in 0..120 {
            let action = gov.record_frame(FrameSample::new(5.0, 35.0, 35.0).unwrap()).unwrap();
            if matches!(action, GovernorAction::AtFloor { .. }) {
                saw_at_floor = true;
            }
            assert!(gov.effective_settings().waves_physics_locked);
        }
        assert!(saw_at_floor, "expected GovernorAction::AtFloor under unrecoverable GPU load");
        assert_eq!(gov.rung_index(), gov.ladder().len() - 1);
    }
}
