use speed_report::{
    BUDGET_30_MS, BUDGET_60_MS, CostSource, DiagnosticKind, Severity, analyze_text, median, ols_slope_and_r,
    repeat_spread, share_30_pct, share_60_pct,
};

const MACOS_CI: &str = include_str!("../fixtures/macos_ci_benchmark3.txt");
const WINDOWS_CI: &str = include_str!("../fixtures/windows_ci_benchmark2.txt");
const MULTI_ABLATION: &str = include_str!("../fixtures/synthetic_multi_ablation.txt");

#[test]
fn textbook_statistics_and_budget_shares_are_exact() {
    assert!((share_60_pct(BUDGET_60_MS) - 100.0).abs() < 1e-12);
    assert!((share_30_pct(BUDGET_60_MS) - 50.0).abs() < 1e-12);
    assert!((share_60_pct(BUDGET_30_MS) - 200.0).abs() < 1e-12);
    assert!((share_30_pct(BUDGET_30_MS) - 100.0).abs() < 1e-12);
    assert!((share_60_pct(1000.0 / 120.0) - 50.0).abs() < 1e-12);

    assert_eq!(median(&[]), None);
    assert_eq!(median(&[9.0]), Some(9.0));
    assert_eq!(median(&[14.0, 10.0, 12.0]), Some(12.0));
    assert_eq!(median(&[20.0, 10.0, 14.0, 12.0]), Some(13.0));

    assert_eq!(repeat_spread(&[]), None);
    assert_eq!(repeat_spread(&[12.0]), None);
    assert!((repeat_spread(&[12.2, 12.6, 12.4]).unwrap() - 0.4).abs() < 1e-12);

    // Perfect linear thermal drift: y = 10 + 1.5 * i -> slope = 1.5, r = 1.0.
    let (slope, r) = ols_slope_and_r(&[10.0, 11.5, 13.0, 14.5]).unwrap();
    assert!((slope - 1.5).abs() < 1e-12);
    assert!((r - 1.0).abs() < 1e-12);

    // Flat series -> slope = 0, r = 0.
    let (slope_flat, r_flat) = ols_slope_and_r(&[12.0, 12.0, 12.0, 12.0]).unwrap();
    assert!(slope_flat.abs() < 1e-12);
    assert!(r_flat.abs() < 1e-12);
}

#[test]
fn windows_ci_top3_ranks_real_gpu_passes_and_flags_software_renderer() {
    let report = analyze_text(WINDOWS_CI);
    assert!(!report.top_is_camera_fallback);
    assert_eq!(report.top_expensive.len(), 3);
    assert_eq!(report.top_expensive[0].name, "ships, things, sea and sky");
    assert_eq!(report.top_expensive[0].cost_ms, 540.23);
    assert_eq!(report.top_expensive[1].name, "glow, tones, smooth edges");
    assert_eq!(report.top_expensive[1].cost_ms, 316.46);
    assert_eq!(report.top_expensive[2].name, "sky light, reflections, corner shading");
    assert_eq!(report.top_expensive[2].cost_ms, 13.26);

    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::NotASpeedMeasurement && d.severity == Severity::Critical)
    );
}

#[test]
fn macos_ci_falls_back_to_slowest_cameras_and_does_not_false_positive_hard_vsync() {
    let report = analyze_text(MACOS_CI);
    assert!(report.top_is_camera_fallback);
    assert_eq!(report.top_expensive.len(), 3);
    assert_eq!(report.top_expensive[0].name, "camera sea");
    assert_eq!(report.top_expensive[0].cost_ms, 40.2);
    assert_eq!(report.top_expensive[1].name, "camera water");
    assert_eq!(report.top_expensive[1].cost_ms, 34.5);
    assert_eq!(report.top_expensive[2].name, "camera deck");
    assert_eq!(report.top_expensive[2].cost_ms, 32.4);

    // Virtual GPU caveat must be Critical.
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::NotASpeedMeasurement && d.severity == Severity::Critical)
    );
    // `deck` printed MAYBE HELD BACK at 32.4 ms, but p95=111.4 and p99=149.6 -> should only be Info, not Warning!
    assert!(!report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity != Severity::Info));
    assert!(report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity == Severity::Info));
}

#[test]
fn multi_resolution_repeats_and_ablation_subsystem_isolation() {
    let report = analyze_text(MULTI_ABLATION);
    assert_eq!(report.total_runs, 6);
    assert_eq!(report.baseline_runs, 4);
    assert_eq!(report.ablation_runs, 2);
    assert_eq!(report.resolutions.len(), 2);

    // Sorted by pixel count: 1920x1080 first, then 2560x1600.
    let hd = &report.resolutions[0];
    let qhd = &report.resolutions[1];
    assert_eq!(hd.config.size_label(), "1920x1080");
    assert_eq!(hd.baseline_runs, 3);
    assert_eq!(hd.ablation_runs, 2);
    assert_eq!(qhd.config.size_label(), "2560x1600");
    assert_eq!(qhd.baseline_runs, 1);

    // Check repeat medians and spread on 1080p water: [12.4, 12.6, 12.2] -> median 12.4, spread 0.4.
    let water = hd.cameras.iter().find(|c| c.camera == "water").unwrap();
    assert_eq!(water.repeats, 3);
    assert!((water.p50_ms.unwrap() - 12.4).abs() < 1e-9);
    assert!((water.p50_spread_ms.unwrap() - 0.4).abs() < 1e-9);

    // Check isolated ablation costs:
    // shadows deltas across [water, deck, both, sea]: [12.4-10.4=2.0, 11.8-9.4=2.4, 13.1-10.9=2.2, 9.2-8.8=0.4]
    // sorted: [0.4, 2.0, 2.2, 2.4] -> median = 2.10 ms.
    let shadows = report
        .isolated_subsystems
        .iter()
        .find(|s| s.name == "shadows" && s.source == CostSource::Ablation)
        .expect("shadows ablation cost should exist");
    assert!((shadows.cost_ms - 2.10).abs() < 1e-9, "got {}", shadows.cost_ms);
    assert_eq!(shadows.peak_camera.as_deref(), Some("deck"));

    // post deltas: [12.4-10.2=2.2, 11.8-9.8=2.0, 13.1-10.9=2.2, 9.2-7.2=2.0] -> median = 2.10 ms.
    let post = report
        .isolated_subsystems
        .iter()
        .find(|s| s.name == "post" && s.source == CostSource::Ablation)
        .expect("post ablation cost should exist");
    assert!((post.cost_ms - 2.10).abs() < 1e-9, "got {}", post.cost_ms);

    // Built-in `bench.rs` sea-off isolated cost at 1920x1080:
    // water=3.90, deck=2.60, both=3.70, sea=4.30 -> sorted [2.60, 3.70, 3.90, 4.30] -> median = 3.80 ms!
    let sea_1080 = report
        .isolated_subsystems
        .iter()
        .find(|s| s.name == "sea" && s.source == CostSource::SeaOff && s.config_label == "1920x1080 Low")
        .expect("1080p sea-off cost should exist");
    assert!((sea_1080.cost_ms - 3.80).abs() < 1e-9, "got {}", sea_1080.cost_ms);

    // Top-3 must rank 3 distinct parts (not repeat the same pass across 1080p and 1600p).
    assert_eq!(report.top_expensive.len(), 3);
    assert_eq!(report.top_expensive[0].name, "ships, things, sea and sky");
    assert_eq!(report.top_expensive[1].name, "glow, tones, smooth edges");
    assert_eq!(report.top_expensive[2].name, "choosing what to draw, shadows");

    // Steady uncapped run -> no VSync and no thermal drift!
    assert!(!report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped));
    assert!(!report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::ThermalThrottling));
}

#[test]
fn detects_vsync_at_60hz_120hz_30hz_and_via_ablation_invariance() {
    // 1. Tightly clustered at 16.67 ms (60 Hz)
    let vsync_60 = "\
Benchmark 3
graphics: Test GPU (metal, IntegratedGpu)
screen: 2560 x 1600 at 60 Hz, scale 2
picture: 1920 x 1080, Low, Noon
camera water: 60.0 FPS on average, 720 frames
  whole frame: median 16.7 ms, 95% 16.8, 99% 16.9, worst 17.2
camera deck: 60.0 FPS on average, 720 frames
  whole frame: median 16.7 ms, 95% 16.8, 99% 17.0, worst 17.4
";
    let r60 = analyze_text(vsync_60);
    assert!(
        r60.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity == Severity::Warning),
        "expected 60 Hz VSync warning, got: {:?}",
        r60.diagnostics
    );

    // 2. Tightly clustered at 8.33 ms (120 Hz, even when screen rate is missing!)
    let vsync_120 = "\
Benchmark 3
graphics: Test GPU (metal, IntegratedGpu)
picture: 1920 x 1080, Low, Noon
camera water: 120.0 FPS on average, 1440 frames
  whole frame: median 8.3 ms, 95% 8.4, 99% 8.5, worst 8.8
camera sea: 120.0 FPS on average, 1440 frames
  whole frame: median 8.3 ms, 95% 8.4, 99% 8.5, worst 8.7
";
    let r120 = analyze_text(vsync_120);
    assert!(
        r120.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity == Severity::Warning),
        "expected 120 Hz VSync warning, got: {:?}",
        r120.diagnostics
    );

    // 3. Tightly clustered at 33.33 ms (30 Hz / half-rate 60 Hz)
    let vsync_30 = "\
Benchmark 3
graphics: Test GPU (metal, IntegratedGpu)
screen: 2560 x 1600 at 60 Hz, scale 2
picture: 2560 x 1600, Medium, Noon
camera water: 30.0 FPS on average, 360 frames
  whole frame: median 33.3 ms, 95% 33.5, 99% 33.8, worst 34.5
camera deck: 30.0 FPS on average, 360 frames
  whole frame: median 33.3 ms, 95% 33.6, 99% 33.9, worst 34.4
";
    let r30 = analyze_text(vsync_30);
    assert!(
        r30.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity == Severity::Warning),
        "expected 30 Hz VSync warning, got: {:?}",
        r30.diagnostics
    );

    // 4. Toggling effects off doesn't lower frame time (even while GPU time drops!)
    let ablation_capped = "\
Benchmark 3
graphics: Test GPU (metal, IntegratedGpu)
picture: 1920 x 1080, Low, Noon
camera water: 60.0 FPS on average, 720 frames
  whole frame: median 16.7 ms, 95% 18.5, 99% 21.0, worst 23.0
  graphics card: 12.00 ms, median of 20 pictures
      5.00 ships, things, sea and sky
--- without shadows ---
Benchmark 3
graphics: Test GPU (metal, IntegratedGpu)
picture: 1920 x 1080, Low, Noon
camera water: 60.0 FPS on average, 720 frames
  whole frame: median 16.7 ms, 95% 18.2, 99% 20.5, worst 22.0
  graphics card: 8.50 ms, median of 20 pictures
      5.00 ships, things, sea and sky
";
    let r_inv = analyze_text(ablation_capped);
    let vsync_diag = r_inv
        .diagnostics
        .iter()
        .find(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity == Severity::Warning)
        .expect("expected ablation-invariance VSync warning");
    assert!(vsync_diag.detail.contains("did not lower frame time"), "detail: {}", vsync_diag.detail);
}

#[test]
fn detects_thermal_throttling_and_rejects_steady_or_cooling_runs() {
    fn make_repeats(vals: &[(f64, f64)]) -> String {
        let mut s = String::new();
        for (i, (w, d)) in vals.iter().enumerate() {
            s.push_str(&format!(
                "--- repeat {} ---\nBenchmark 3\ngraphics: Fanless M1 (metal, IntegratedGpu)\nscreen: 2560 x 1600 at 60 Hz, scale 2\npicture: 1920 x 1080, Low, Noon\ncamera water: 70.0 FPS on average, 800 frames\n  whole frame: median {w:.1} ms, 95% {:.1}, 99% {:.1}, worst {:.1}\ncamera deck: 75.0 FPS on average, 850 frames\n  whole frame: median {d:.1} ms, 95% {:.1}, 99% {:.1}, worst {:.1}\n",
                i + 1,
                w + 1.5,
                w + 2.5,
                w + 4.0,
                d + 1.5,
                d + 2.5,
                d + 4.0,
            ));
        }
        s
    }

    // Systematic heat drift over 4 repeats (+27% slowdown).
    let throttling = make_repeats(&[(12.0, 11.0), (13.0, 11.9), (14.1, 12.9), (15.2, 13.9)]);
    let r_hot = analyze_text(&throttling);
    assert!(
        r_hot.diagnostics.iter().any(|d| d.kind == DiagnosticKind::ThermalThrottling),
        "expected thermal throttling warning, got: {:?}",
        r_hot.diagnostics
    );

    // 2 repeats with uniform +10% slowdown across both cameras.
    let two_rep_hot = make_repeats(&[(12.0, 10.0), (13.2, 11.0)]);
    let r_two = analyze_text(&two_rep_hot);
    assert!(r_two.diagnostics.iter().any(|d| d.kind == DiagnosticKind::ThermalThrottling));

    // Random jitter with a spike in the middle (not systematic warming).
    let jitter = make_repeats(&[(12.0, 11.0), (15.5, 14.0), (11.8, 10.9), (12.4, 11.2)]);
    let r_jit = analyze_text(&jitter);
    assert!(
        !r_jit.diagnostics.iter().any(|d| d.kind == DiagnosticKind::ThermalThrottling),
        "noisy jitter must not trigger thermal throttling: {:?}",
        r_jit.diagnostics
    );

    // Cooling down / speeding up over repeats must NOT trigger thermal throttling.
    let cooling = make_repeats(&[(15.0, 14.0), (14.0, 13.0), (13.0, 12.0), (12.0, 11.0)]);
    let r_cool = analyze_text(&cooling);
    assert!(!r_cool.diagnostics.iter().any(|d| d.kind == DiagnosticKind::ThermalThrottling));
}

#[test]
fn analysis_is_bit_exact_deterministic() {
    let a = analyze_text(MULTI_ABLATION);
    let b = analyze_text(MULTI_ABLATION);
    let json_a = serde_json::to_string(&a).unwrap();
    let json_b = serde_json::to_string(&b).unwrap();
    assert_eq!(json_a, json_b);
    for (ra, rb) in a.resolutions.iter().zip(&b.resolutions) {
        assert_eq!(ra.overall_p50_ms.map(f64::to_bits), rb.overall_p50_ms.map(f64::to_bits));
    }
}
