//! 60-second M1 Beautiful (30 fps) storm-entry & camera-zoom governor simulation + step benchmark.
//!
//! Run with:
//! `CARGO_TARGET_DIR=/tmp/cargo-target-eng-governor cargo run --release -p eng-governor --example demo`

use eng_governor::{FrameGovernor, FrameSample, GovernorAction, QualityPreset, TextureBudget};
use std::hint::black_box;
use std::time::Instant;

/// Closed-loop GPU load model reflecting current rung savings + continuous DRS pixel scaling.
fn simulate_gpu_ms(base_load_ms: f64, gov: &FrameGovernor) -> f64 {
    let ladder = gov.ladder();
    let rung_idx = gov.rung_index();
    let rung_savings = ladder.cumulative_savings_ms(rung_idx);
    let nominal_scale = ladder.rungs[rung_idx].settings.render_scale;
    let effective_scale = gov.effective_settings().render_scale;
    let after_rung = (base_load_ms - rung_savings).max(5.0);
    if libm::fabs(effective_scale - nominal_scale) > 1e-9 {
        ladder.dynamic_resolution.predict_gpu_ms(nominal_scale, after_rung, effective_scale).max(5.0)
    } else {
        after_rung
    }
}

/// 60-second base GPU load profile (at 30 fps = 1,800 frames) for M1 Beautiful:
/// -  0..10 s: Calm open water (~27.5 ms baseline, inside 33.33 ms budget)
/// - 10..22 s: Storm entry (dense spray + clouds + heavy water reflections: ramps to 38.5 ms)
/// - 22..32 s: Camera close-zoom in heavy storm (heavy overdraw + shadows: 42.5 ms peak)
/// - 32..36 s: Brief CPU physics burst (CPU = 36 ms, GPU = 24 ms -> CpuBoundWarning, no GPU slash!)
/// - 36..44 s: Storm clearing (load tapers smoothly down to 24.0 ms)
/// - 44..60 s: Calm sunlit water (22.0 ms -> full recovery to Rung 0 without oscillation)
fn scenario_loads(frame: u32) -> (f64, f64, &'static str) {
    let t_s = f64::from(frame) / 30.0;
    let ripple = 0.65 * libm::sin(t_s * 2.3) + 0.35 * libm::cos(t_s * 5.7);

    if t_s < 10.0 {
        (7.5, 27.5 + ripple, "calm_baseline")
    } else if t_s < 22.0 {
        let u = (t_s - 10.0) / 12.0;
        (8.5, 27.5 + 11.0 * u + ripple, "storm_entry")
    } else if t_s < 32.0 {
        (9.0, 42.5 + ripple, "storm_camera_zoom")
    } else if t_s < 36.0 {
        (36.0, 24.0 + 0.5 * ripple, "cpu_burst")
    } else if t_s < 44.0 {
        let u = (t_s - 36.0) / 8.0;
        (8.0, 32.0 - 8.0 * u + ripple, "storm_clearing")
    } else {
        (7.2, 22.0 + ripple, "calm_recovery")
    }
}

fn main() {
    let preset = QualityPreset::Beautiful;
    let target_ms = preset.target_frame_ms();
    let (disp_w, disp_h) = preset.target_display_resolution();
    let mut gov = FrameGovernor::for_preset(preset);
    let mut tex_budget = TextureBudget::m1_8gb();

    tex_budget.allocate_mb("terrain_bc7", 170.0).unwrap();
    tex_budget.allocate_mb("surface_materials", 115.0).unwrap();
    tex_budget.allocate_mb("sky_env_hdr", 32.0).unwrap();

    println!("=== eng-governor: 60 s M1 Beautiful (30 fps / {target_ms:.2} ms) Simulation ===");
    println!("Display: {disp_w}x{disp_h} | Texture budget: {} MiB", tex_budget.limit_mb());
    println!(
        "{:>6} {:>18} {:>7} {:>7} {:>5} {:>6} {:>6} {:>7} {:>6} {:>5}  Action",
        "Time", "Phase", "CPUms", "GPUms", "Rung", "Mirr", "ShadM", "Scale", "Cloud", "Waves"
    );

    let total_frames: u32 = 60 * 30;
    let mut frames_in_budget: u32 = 0;
    let mut cpu_warnings: u32 = 0;
    let mut storm_tex_loaded = false;

    for frame in 0..total_frames {
        let t_s = f64::from(frame) / 30.0;

        // Stream extra storm spray/rain textures at t = 12 s, release at t = 40 s.
        if frame == 360 && !storm_tex_loaded {
            let rep = tex_budget.allocate_mb("storm_spray_rain_atlas", 42.0).unwrap();
            storm_tex_loaded = true;
            println!(
                "  [VRAM] t={t_s:5.1}s loaded storm atlas -> {:.1} MiB ({:.1}%, {:?}, mip_bias=+{})",
                rep.used_bytes as f64 / eng_governor::BYTES_PER_MIB as f64,
                rep.pressure_ratio * 100.0,
                rep.pressure_level,
                rep.recommended_mip_bias
            );
        } else if frame == 1_200 && storm_tex_loaded {
            tex_budget.release("storm_spray_rain_atlas");
            let rep = tex_budget.report();
            storm_tex_loaded = false;
            println!(
                "  [VRAM] t={t_s:5.1}s released storm atlas -> {:.1} MiB ({:.1}%, {:?}, mip_bias=+{})",
                rep.used_bytes as f64 / eng_governor::BYTES_PER_MIB as f64,
                rep.pressure_ratio * 100.0,
                rep.pressure_level,
                rep.recommended_mip_bias
            );
        }

        let (cpu_ms, base_gpu_ms, phase) = scenario_loads(frame);
        let gpu_ms = simulate_gpu_ms(base_gpu_ms, &gov);
        let total_ms = gpu_ms.max(cpu_ms);

        let sample = FrameSample::new(cpu_ms, gpu_ms, total_ms).unwrap();
        let action = gov.record_frame(sample).unwrap();

        if gpu_ms <= target_ms {
            frames_in_budget += 1;
        }
        if matches!(action, GovernorAction::CpuBoundWarning { .. }) {
            cpu_warnings += 1;
        }

        let is_transition = matches!(
            action,
            GovernorAction::StepDown { .. }
                | GovernorAction::StepUp { .. }
                | GovernorAction::AdjustRenderScale { .. }
                | GovernorAction::AtFloor { .. }
        );
        let is_milestone = frame % 150 == 0 || frame == total_frames - 1 || (frame == 970);

        if is_transition || is_milestone {
            let s = gov.effective_settings();
            let (rw, rh) = s.internal_resolution(disp_w, disp_h);
            println!(
                "{t_s:5.1}s {phase:>18} {cpu_ms:7.2} {gpu_ms:7.2} R{:<4} {mirr:6.2} {shad:6.0}m {scale:6.3} {cloud:6} {waves:>5}  {action:?} [{rw}x{rh}]",
                gov.rung_index(),
                mirr = s.mirror_scale,
                shad = s.shadow_distance_m,
                scale = s.render_scale,
                cloud = s.cloud_raymarch_steps,
                waves = if s.waves_physics_locked { "LOCK" } else { "ERR" },
            );
        }
    }

    let final_state = gov.state();
    println!("\n=== 60 s Summary ===");
    println!(
        "Final rung: R{} ({}) | render_scale={:.3} | waves_physics_locked={}",
        final_state.rung_index,
        final_state.rung_id,
        final_state.settings.render_scale,
        final_state.settings.waves_physics_locked
    );
    println!(
        "Transitions: {} total ({} down, {} up, {} DRS) | CPU warnings: {}",
        final_state.total_transitions,
        final_state.step_downs,
        final_state.step_ups,
        final_state.drs_adjustments,
        cpu_warnings
    );
    println!(
        "GPU frames within 33.33 ms budget: {}/{} ({:.1}%)",
        frames_in_budget,
        total_frames,
        100.0 * f64::from(frames_in_budget) / f64::from(total_frames)
    );
    println!(
        "Rolling tail GPU stats: p50={:.2} ms | p95={:.2} ms | p99={:.2} ms | ema={:.2} ms",
        final_state.gpu_stats.p50_ms,
        final_state.gpu_stats.p95_ms,
        final_state.gpu_stats.p99_ms,
        final_state.gpu_stats.ema_ms
    );

    // Measure real release step cost over 100,000 frames (steady-state + transitions).
    // Precompute samples outside the timer so we measure pure `record_frame` + `effective_settings`.
    const BENCH_ITERS: usize = 100_000;
    const TABLE_LEN: usize = 1_024;
    let samples: Vec<FrameSample> = (0..TABLE_LEN)
        .map(|i| {
            let gpu = 28.0 + 10.0 * libm::sin((i as f64) * 0.01);
            FrameSample::new(7.5, gpu, gpu).unwrap()
        })
        .collect();

    let mut bench_gov = FrameGovernor::for_preset(QualityPreset::Beautiful);
    let started = Instant::now();
    let mut sink: u64 = 0;
    for i in 0..BENCH_ITERS {
        let sample = samples[i & (TABLE_LEN - 1)];
        let action = bench_gov.record_frame(black_box(sample)).unwrap();
        let scale_bits = bench_gov.effective_settings().render_scale.to_bits();
        if !matches!(action, GovernorAction::Hold) {
            sink = sink.wrapping_add(scale_bits);
        }
    }
    let elapsed = started.elapsed();
    let ns_per_step = elapsed.as_nanos() as f64 / BENCH_ITERS as f64;
    black_box(sink);

    println!("\n=== Benchmark ({BENCH_ITERS} `record_frame` + `effective_settings` calls) ===");
    println!(
        "Total: {:.3} ms | Per-frame cost: {:.1} ns/frame ({:.4} us/frame)",
        elapsed.as_secs_f64() * 1_000.0,
        ns_per_step,
        ns_per_step / 1_000.0
    );
}
