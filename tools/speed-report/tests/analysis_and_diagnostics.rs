//! Statistical, subsystem isolation, top-3 consistency, VSync, and thermal drift tests.
//!
//! Every test pairs its verification predicate against a deliberately damaged result that must fail.

use speed_report::{
    BUDGET_30_MS, BUDGET_60_MS, CostSource, DiagnosticKind, Severity, SingleReport, analyze_text, median,
    ols_slope_and_r, repeat_spread, share_30_pct, share_60_pct,
};

const MACOS_CI: &str = include_str!("../fixtures/macos_ci_benchmark3.txt");
const WINDOWS_CI: &str = include_str!("../fixtures/windows_ci_benchmark2.txt");
const MULTI_ABLATION: &str = include_str!("../fixtures/synthetic_multi_ablation.txt");

#[test]
fn textbook_statistics_and_budget_shares_are_exact() {
    let check_math = |s60: f64, med_even: Option<f64>, slope: f64, r: f64| -> Result<(), String> {
        if (s60 - 100.0).abs() >= 1e-12 {
            return Err(format!("expected 100%, got {s60}"));
        }
        if med_even != Some(13.0) {
            return Err(format!("expected median 13.0, got {med_even:?}"));
        }
        if (slope - 1.5).abs() >= 1e-12 || (r - 1.0).abs() >= 1e-12 {
            return Err(format!("expected slope=1.5 r=1.0, got {slope} {r}"));
        }
        Ok(())
    };

    assert!((share_60_pct(BUDGET_60_MS) - 100.0).abs() < 1e-12);
    assert!((share_30_pct(BUDGET_60_MS) - 50.0).abs() < 1e-12);
    assert!((share_60_pct(BUDGET_30_MS) - 200.0).abs() < 1e-12);
    assert!((share_30_pct(BUDGET_30_MS) - 100.0).abs() < 1e-12);
    assert!((share_60_pct(1000.0 / 120.0) - 50.0).abs() < 1e-12);

    assert_eq!(median(&[]), None);
    assert_eq!(median(&[9.0]), Some(9.0));
    assert_eq!(median(&[14.0, 10.0, 12.0]), Some(12.0));
    let med_even = median(&[20.0, 10.0, 14.0, 12.0]);
    assert_eq!(med_even, Some(13.0));

    assert_eq!(repeat_spread(&[]), None);
    assert_eq!(repeat_spread(&[12.0]), None);
    assert!((repeat_spread(&[12.2, 12.6, 12.4]).unwrap() - 0.4).abs() < 1e-12);

    // Perfect linear thermal drift: y = 10 + 1.5 * i -> slope = 1.5, r = 1.0.
    let (slope, r) = ols_slope_and_r(&[10.0, 11.5, 13.0, 14.5]).unwrap();
    assert!(check_math(share_60_pct(BUDGET_60_MS), med_even, slope, r).is_ok());
    // Damaged result: wrong rounding budget or corrupted slope must fail the check.
    assert!(check_math(share_60_pct(16.0), med_even, slope, r).is_err());
    assert!(check_math(share_60_pct(BUDGET_60_MS), Some(12.0), slope, r).is_err());

    // Flat series -> slope = 0, r = 0.
    let (slope_flat, r_flat) = ols_slope_and_r(&[12.0, 12.0, 12.0, 12.0]).unwrap();
    assert!(slope_flat.abs() < 1e-12);
    assert!(r_flat.abs() < 1e-12);
}

#[test]
fn windows_ci_top3_ranks_real_gpu_passes_and_flags_software_renderer() {
    let verify = |report: &SingleReport| -> Result<(), String> {
        if report.top_is_camera_fallback {
            return Err("should not fall back to cameras when GPU passes exist".to_owned());
        }
        if report.top_expensive.len() != 3 {
            return Err(format!("expected 3 top parts, got {}", report.top_expensive.len()));
        }
        if report.top_expensive[0].name != "ships, things, sea and sky"
            || (report.top_expensive[0].cost_ms - 540.23).abs() > 1e-9
            || report.top_expensive[1].name != "glow, tones, smooth edges"
            || (report.top_expensive[1].cost_ms - 316.46).abs() > 1e-9
            || report.top_expensive[2].name != "sky light, reflections, corner shading"
            || (report.top_expensive[2].cost_ms - 13.26).abs() > 1e-9
        {
            return Err(format!("unexpected top3: {:?}", report.top_expensive));
        }
        if !report
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::NotASpeedMeasurement && d.severity == Severity::Critical)
        {
            return Err("missing Critical NOT A SPEED MEASUREMENT diagnostic".to_owned());
        }
        Ok(())
    };

    let report = analyze_text(WINDOWS_CI);
    assert!(verify(&report).is_ok(), "{:?}", verify(&report));

    // Damaged result: reversed ranking order must fail.
    let mut damaged = report.clone();
    damaged.top_expensive.reverse();
    assert!(verify(&damaged).is_err());
}

#[test]
fn macos_ci_falls_back_to_slowest_cameras_and_does_not_false_positive_hard_vsync() {
    let verify = |report: &SingleReport| -> Result<(), String> {
        if !report.top_is_camera_fallback || report.top_expensive.len() != 3 {
            return Err("expected 3 camera fallback entries".to_owned());
        }
        if report.top_expensive[0].name != "camera sea"
            || (report.top_expensive[0].cost_ms - 40.2).abs() > 1e-9
            || report.top_expensive[1].name != "camera water"
            || (report.top_expensive[1].cost_ms - 34.5).abs() > 1e-9
            || report.top_expensive[2].name != "camera deck"
            || (report.top_expensive[2].cost_ms - 32.4).abs() > 1e-9
        {
            return Err(format!("unexpected camera fallback ranking: {:?}", report.top_expensive));
        }
        if !report
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::NotASpeedMeasurement && d.severity == Severity::Critical)
        {
            return Err("virtual GPU caveat must be Critical".to_owned());
        }
        if report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity != Severity::Info) {
            return Err("wide-spread MAYBE HELD BACK must NOT raise Warning".to_owned());
        }
        if !report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity == Severity::Info) {
            return Err("expected Info diagnostic for wide-spread MAYBE HELD BACK".to_owned());
        }
        Ok(())
    };

    let report = analyze_text(MACOS_CI);
    assert!(verify(&report).is_ok(), "{:?}", verify(&report));

    // Damaged result: escalating wide-spread MAYBE HELD BACK to Warning must fail.
    let mut damaged = report.clone();
    for d in &mut damaged.diagnostics {
        if d.kind == DiagnosticKind::VsyncCapped {
            d.severity = Severity::Warning;
        }
    }
    assert!(verify(&damaged).is_err());
}

#[test]
fn multi_resolution_repeats_and_ablation_subsystem_isolation() {
    let verify = |report: &SingleReport| -> Result<(), String> {
        if report.total_runs != 6 || report.baseline_runs != 4 || report.ablation_runs != 2 {
            return Err("wrong run counts".to_owned());
        }
        if report.resolutions.len() != 2 {
            return Err("expected 2 resolutions".to_owned());
        }
        let hd = &report.resolutions[0];
        let qhd = &report.resolutions[1];
        if hd.config.size_label() != "1920x1080" || hd.baseline_runs != 3 || hd.ablation_runs != 2 {
            return Err("unexpected 1920x1080 summary".to_owned());
        }
        if qhd.config.size_label() != "2560x1600" || qhd.baseline_runs != 1 {
            return Err("unexpected 2560x1600 summary".to_owned());
        }

        // Check repeat medians and spread on 1080p water: [12.4, 12.6, 12.2] -> median 12.4, spread 0.4.
        let water = hd.cameras.iter().find(|c| c.camera == "water").ok_or("missing water")?;
        if water.repeats != 3
            || (water.p50_ms.unwrap_or(0.0) - 12.4).abs() > 1e-9
            || (water.p50_spread_ms.unwrap_or(0.0) - 0.4).abs() > 1e-9
        {
            return Err("wrong 1080p water median/spread".to_owned());
        }

        // Check isolated ablation costs (1920x1080 Low): shadows = 2.10 ms, post = 2.10 ms, sea-off = 3.80 ms.
        let shadows = report
            .isolated_subsystems
            .iter()
            .find(|s| s.name == "shadows" && s.source == CostSource::Ablation)
            .ok_or("missing shadows ablation")?;
        if (shadows.cost_ms - 2.10).abs() > 1e-9 || shadows.peak_camera.as_deref() != Some("deck") {
            return Err(format!("wrong shadows ablation: {shadows:?}"));
        }
        let post = report
            .isolated_subsystems
            .iter()
            .find(|s| s.name == "post" && s.source == CostSource::Ablation)
            .ok_or("missing post ablation")?;
        if (post.cost_ms - 2.10).abs() > 1e-9 {
            return Err(format!("wrong post ablation: {post:?}"));
        }
        let sea_1080 = report
            .isolated_subsystems
            .iter()
            .find(|s| s.name == "sea" && s.source == CostSource::SeaOff && s.config_label == "1920x1080 Low")
            .ok_or("missing 1080p sea-off")?;
        if (sea_1080.cost_ms - 3.80).abs() > 1e-9 {
            return Err(format!("wrong 1080p sea-off: {sea_1080:?}"));
        }

        // Top-3 must use ONE consistent `(scene, size, quality)` (`1920x1080 Low`), never mixing 2560x1600!
        let top_cfg = report.top_config.as_ref().ok_or("missing top_config")?;
        if top_cfg.size_label() != "1920x1080" || report.top_expensive.len() != 3 {
            return Err(format!("expected 3 items at 1920x1080, got {top_cfg:?}"));
        }
        if report.top_expensive.iter().any(|item| item.config != *top_cfg) {
            return Err("top_expensive mixed resolutions!".to_owned());
        }
        if report.top_expensive[0].name != "ships, things, sea and sky"
            || report.top_expensive[1].name != "post"
            || report.top_expensive[2].name != "shadows"
        {
            return Err(format!("unexpected 1920x1080 top3: {:?}", report.top_expensive));
        }

        if report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped)
            || report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::ThermalThrottling)
        {
            return Err("steady uncapped run must not flag VSync or thermal drift".to_owned());
        }
        Ok(())
    };

    let report = analyze_text(MULTI_ABLATION);
    assert!(verify(&report).is_ok(), "{:?}", verify(&report));

    // Damaged result: injecting a 2560x1600 item into top_expensive (old bug) must fail!
    let mut damaged = report.clone();
    damaged.top_expensive[0].config = report.resolutions[1].config.clone();
    assert!(verify(&damaged).is_err(), "check must reject mixed-resolution TOP 3");
}

#[test]
fn detects_vsync_at_60hz_120hz_30hz_and_via_ablation_invariance() {
    let has_vsync_warn = |r: &SingleReport| -> Result<(), String> {
        if r.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity == Severity::Warning) {
            Ok(())
        } else {
            Err(format!("missing VSync Warning: {:?}", r.diagnostics))
        }
    };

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
    assert!(has_vsync_warn(&r60).is_ok(), "{:?}", has_vsync_warn(&r60));
    // Damaged/uncapped control: frame times off any refresh interval (12.4 ms & 14.9 ms with spread) must fail VSync check.
    let uncapped = "\
Benchmark 3
graphics: Test GPU (metal, IntegratedGpu)
screen: 2560 x 1600 at 60 Hz, scale 2
picture: 1920 x 1080, Low, Noon
camera water: 80.6 FPS on average, 960 frames
  whole frame: median 12.4 ms, 95% 14.5, 99% 16.0, worst 18.2
camera deck: 67.1 FPS on average, 800 frames
  whole frame: median 14.9 ms, 95% 17.5, 99% 19.2, worst 22.0
";
    assert!(has_vsync_warn(&analyze_text(uncapped)).is_err());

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
    assert!(has_vsync_warn(&analyze_text(vsync_120)).is_ok());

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
    assert!(has_vsync_warn(&analyze_text(vsync_30)).is_ok());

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

    let is_throttling = |r: &SingleReport| r.diagnostics.iter().any(|d| d.kind == DiagnosticKind::ThermalThrottling);

    // Systematic heat drift over 4 repeats (+27% slowdown).
    let throttling = make_repeats(&[(12.0, 11.0), (13.0, 11.9), (14.1, 12.9), (15.2, 13.9)]);
    assert!(is_throttling(&analyze_text(&throttling)));

    // 2 repeats with uniform +10% slowdown across both cameras.
    let two_rep_hot = make_repeats(&[(12.0, 10.0), (13.2, 11.0)]);
    assert!(is_throttling(&analyze_text(&two_rep_hot)));

    // Damaged / negative controls: jitter and cooling must NOT trigger thermal throttling.
    let jitter = make_repeats(&[(12.0, 11.0), (15.5, 14.0), (11.8, 10.9), (12.4, 11.2)]);
    assert!(!is_throttling(&analyze_text(&jitter)));

    let cooling = make_repeats(&[(15.0, 14.0), (14.0, 13.0), (13.0, 12.0), (12.0, 11.0)]);
    assert!(!is_throttling(&analyze_text(&cooling)));
}

#[test]
fn analysis_is_bit_exact_deterministic() {
    let verify_equal = |a: &SingleReport, b: &SingleReport| -> Result<(), String> {
        let json_a = serde_json::to_string(a).unwrap();
        let json_b = serde_json::to_string(b).unwrap();
        if json_a != json_b {
            return Err("JSON outputs differ".to_owned());
        }
        for (ra, rb) in a.resolutions.iter().zip(&b.resolutions) {
            if ra.overall_p50_ms.map(f64::to_bits) != rb.overall_p50_ms.map(f64::to_bits) {
                return Err("bit-level p50 mismatch".to_owned());
            }
        }
        Ok(())
    };

    let a = analyze_text(MULTI_ABLATION);
    let b = analyze_text(MULTI_ABLATION);
    assert!(verify_equal(&a, &b).is_ok());

    // Damaged result: flipping 1 ULP on a float must fail bit-exact check.
    let mut damaged = b.clone();
    if let Some(v) = damaged.resolutions[0].overall_p50_ms.as_mut() {
        *v = f64::from_bits(v.to_bits() + 1);
    }
    assert!(verify_equal(&a, &damaged).is_err());
}
