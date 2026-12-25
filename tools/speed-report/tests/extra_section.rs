use speed_report::{
    CostSource, DiagnosticKind, ExtraEntryKind, Severity, analyze_text, diff_texts, parse_document, render_single,
};
use std::path::PathBuf;
use std::process::Command;

const BENCH3_EXTRA: &str = include_str!("../fixtures/benchmark3_extra_8cd302a.txt");

#[test]
fn parses_and_analyzes_full_benchmark3_extra_8cd302a() {
    let doc = parse_document(BENCH3_EXTRA);
    assert_eq!(doc.runs.len(), 1);
    let extra = doc.runs[0].extra.as_ref().expect("extra section should be parsed");
    assert_eq!(extra.camera, "deck");
    assert_eq!(extra.quality, "Medium");
    assert_eq!(extra.entries.len(), 8);

    // Check baseline, resolution (`Really 2560 x 1500`), ablations, and `like the first again`.
    assert_eq!(extra.entries[0].kind, ExtraEntryKind::Baseline);
    assert_eq!(extra.entries[0].frame_ms, Some(15.8));
    assert_eq!(extra.entries[0].gpu_ms, Some(14.50));
    assert_eq!(extra.entries[0].gpu_parts_ms.len(), 5);
    assert_eq!(extra.entries[0].gpu_parts_ms.get("ships, things, sea and sky"), Some(&6.20));

    assert_eq!(extra.entries[1].kind, ExtraEntryKind::Resolution);
    assert_eq!(extra.entries[1].requested_size, Some((2560, 1600)));
    assert_eq!(extra.entries[1].actual_size, Some((2560, 1500)));
    assert_eq!(extra.entries[1].frame_delta_ms, Some(9.6));
    assert_eq!(extra.entries[1].gpu_delta_ms, Some(9.30));

    assert_eq!(extra.entries[2].subsystem.as_deref(), Some("corner shading (SSAO) + depth pass"));
    assert_eq!(extra.entries[3].subsystem.as_deref(), Some("smooth edges (SMAA)"));
    assert_eq!(extra.entries[4].subsystem.as_deref(), Some("sky light"));
    assert_eq!(extra.entries[5].subsystem.as_deref(), Some("shadows"));
    assert_eq!(extra.entries[6].subsystem.as_deref(), Some("sea discard"));
    assert_eq!(extra.entries[7].kind, ExtraEntryKind::RepeatBaseline);

    let report = analyze_text(BENCH3_EXTRA);
    // Whole frame table must contain 1920x1080 Low, 1920x1080 Medium (2 repeats: first + like the first again),
    // and 2560x1500 Medium (actual window size because 2560x1600 didn't fit!).
    assert_eq!(report.resolutions.len(), 3);
    assert_eq!(report.resolutions[0].label, "1920x1080 Low Noon");
    assert_eq!(report.resolutions[1].label, "1920x1080 Medium Noon");
    assert_eq!(report.resolutions[2].label, "2560x1500 Medium Noon");

    let med_1080_deck = &report.resolutions[1].cameras[0];
    assert_eq!(med_1080_deck.camera, "deck");
    assert_eq!(med_1080_deck.repeats, 2);
    assert!((med_1080_deck.p50_ms.unwrap() - 15.9).abs() < 1e-9);
    assert!((med_1080_deck.p50_spread_ms.unwrap() - 0.2).abs() < 1e-9);

    // Every extra ablation must appear in isolated_subsystems with exact positive cost = first - off.
    let sub = |name: &str| {
        report
            .isolated_subsystems
            .iter()
            .find(|s| s.name == name && s.source == CostSource::Ablation)
            .unwrap_or_else(|| panic!("missing isolated subsystem `{name}`: {:?}", report.isolated_subsystems))
    };
    assert!((sub("shadows").cost_ms - 2.9).abs() < 1e-9);
    assert!((sub("corner shading (SSAO) + depth pass").cost_ms - 2.2).abs() < 1e-9);
    assert!((sub("sky light").cost_ms - 1.1).abs() < 1e-9);
    assert!((sub("smooth edges (SMAA)").cost_ms - 0.9).abs() < 1e-9);
    assert!((sub("sea discard").cost_ms - 0.8).abs() < 1e-9);

    // Window didn't fit must be flagged in diagnostics.
    assert!(
        report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::WindowDisturbed && d.detail.contains("2560x1500")),
        "expected window-didn't-fit note, got: {:?}",
        report.diagnostics
    );
    // Small +0.2 ms (+1.3%) drift in `like the first again` must NOT trigger thermal throttling.
    assert!(!report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::ThermalThrottling));
}

#[test]
fn timerless_extra_section_populates_top3_from_ablations_directly() {
    let text = "\
Benchmark 3
scene: benchmark-detailed.scenario.ron, real simulation
graphics: Apple Paravirtual device (metal, IntegratedGpu)
screen: 1024 x 768 at 60 Hz, scale 1
picture: 1920 x 1080, Low, Noon
graphics card time: this card or driver has no timer

camera deck: 30.0 FPS on average, 360 frames
  whole frame: median 33.0 ms, 95% 40.0, 99% 45.0, worst 50.0
  within budget

camera deck again, in Medium. Each line changes one thing against the first:
  1920 x 1080: frame 38.0 ms
  2560 x 1600: frame 58.0 ms (+20.0). Really 1024 x 768, the window didn't fit. Never got steady
  surfaces without their noise: frame 32.5 ms (-5.5)
  without shadows: frame 34.0 ms (-4.0)
  without corner shading (SSAO): frame 36.2 ms (-1.8)
  without sky light: SKIPPED, to keep this short
  without smooth edges (SMAA): NOT MEASURED, its shaders weren't ready
  like the first again: frame 42.0 ms (+4.0)

physics, on 1 of 8 processor cores. A step has 16.7 ms at 60 steps per second
  each step right after the last. In a game the processor rests in between, and may be slower
  ship at sea, 10 crates: median 0.42 ms, 95% 0.55, worst 0.80, 1000 steps, 10 crates still
";
    let report = analyze_text(text);
    // Because `extra.rs` provided ablations, TOP 3 must NOT fall back to cameras!
    assert!(!report.top_is_camera_fallback);
    assert_eq!(report.top_expensive.len(), 3);
    assert_eq!(report.top_expensive[0].name, "surfaces noise");
    assert!((report.top_expensive[0].cost_ms - 5.5).abs() < 1e-9);
    assert_eq!(report.top_expensive[1].name, "shadows");
    assert!((report.top_expensive[1].cost_ms - 4.0).abs() < 1e-9);
    assert_eq!(report.top_expensive[2].name, "corner shading (SSAO) + depth pass");
    assert!((report.top_expensive[2].cost_ms - 1.8).abs() < 1e-9);

    // `like the first again` jumped +4.0 ms (+10.5%) -> thermal throttling warning!
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::ThermalThrottling && d.detail.contains("like the first again")),
        "expected thermal drift from `like the first again`, got: {:?}",
        report.diagnostics
    );

    // `Never got steady`, `window didn't fit`, and `shaders weren't ready` all captured.
    let win_diag = report
        .diagnostics
        .iter()
        .find(|d| d.kind == DiagnosticKind::WindowDisturbed)
        .expect("expected window/settle diagnostic");
    assert!(win_diag.detail.contains("never got steady"), "{}", win_diag.detail);
    assert!(win_diag.detail.contains("1024x768"), "{}", win_diag.detail);

    // `SKIPPED` and `NOT MEASURED` explicitly listed in `missing`!
    assert!(report.missing.iter().any(|m| m.detail.contains("SKIPPED, to keep this short")));
    assert!(report.missing.iter().any(|m| m.detail.contains("shaders weren't ready")));
}

#[test]
fn extra_section_detects_vsync_via_ablation_invariance_and_held_back_suffix() {
    let capped = "\
Benchmark 3
graphics: Apple M1 (metal, IntegratedGpu)
screen: 2560 x 1600 at 60 Hz, scale 2
picture: 1920 x 1080, Low, Noon

camera deck: 60.0 FPS on average, 720 frames
  whole frame: median 16.7 ms, 95% 16.8, 99% 16.9, worst 17.1

camera deck again, in Medium. Each line changes one thing against the first:
  1920 x 1080: frame 16.7 ms, graphics card 11.20 ms, its parts 2.00 1.20 1.50 4.50 2.00. Maybe held back by the screen's 60 Hz
  without corner shading (SSAO): frame 16.7 ms (+0.0), graphics card 9.50 ms (-1.70), its parts 2.00 1.20 0.30 4.00 2.00. Maybe held back by the screen's 60 Hz
  without shadows: frame 16.7 ms (+0.0), graphics card 8.80 ms (-2.40), its parts 0.30 1.20 1.50 3.80 2.00. Maybe held back by the screen's 60 Hz
  like the first again: frame 16.7 ms (+0.0), graphics card 11.20 ms (+0.00), its parts 2.00 1.20 1.50 4.50 2.00
";
    let report = analyze_text(capped);
    let vsync = report
        .diagnostics
        .iter()
        .find(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity == Severity::Warning)
        .expect("expected VSync warning");
    assert!(vsync.detail.contains("did not lower frame time"), "detail: {}", vsync.detail);
    assert!(vsync.detail.contains("GPU time dropped"), "detail: {}", vsync.detail);
}

#[test]
fn extra_section_survives_quotes_truncation_and_gpu_not_measured() {
    let hostile = "\
> ```
> camera deck again, in Medium. Each line changes one thing against the first:
> 1920 x 1080: frame 15.8 ms, graphics card NOT MEASURED
> without shadows: frame 13.0 ms (-2.8), graphics card 11.10 ms, its parts 0.30 1.40
> ```
";
    let report = analyze_text(hostile);
    assert!(report.missing.iter().any(|m| m.detail.contains("graphics card NOT MEASURED")));
    assert!(report.missing.iter().any(|m| m.detail.contains("GPU parts truncated")));
    let shadows = report
        .isolated_subsystems
        .iter()
        .find(|s| s.name == "shadows" && s.source == CostSource::Ablation)
        .expect("shadows should still be parsed despite truncated GPU parts");
    assert!((shadows.cost_ms - 2.8).abs() < 1e-9);

    // Diffing the fixture against itself must report "no difference" on all Medium + Low + subsystem rows.
    let diff = diff_texts("a.txt", BENCH3_EXTRA, "b.txt", BENCH3_EXTRA);
    assert!(!diff.subsystems.is_empty());
    assert!(diff.subsystems.iter().all(|r| r.verdict.as_str() == "no difference"));
}

#[test]
fn parses_both_old_and_new_ssao_depth_pass_labels_and_matches_across_diff() {
    // New label from commit 449d37c (`bench/extra.rs`).
    let new_report_text = BENCH3_EXTRA.replace(
        "without corner shading (SSAO):",
        "without corner shading (SSAO) and without the depth pass it needs:",
    );
    assert_ne!(new_report_text, BENCH3_EXTRA);

    let doc = parse_document(&new_report_text);
    let extra = doc.runs[0].extra.as_ref().expect("extra section parsed");
    assert_eq!(extra.entries[2].name, "without corner shading (SSAO) and without the depth pass it needs");
    assert_eq!(extra.entries[2].subsystem.as_deref(), Some("corner shading (SSAO) + depth pass"));

    let new_report = analyze_text(&new_report_text);
    let ssao_cost = new_report
        .isolated_subsystems
        .iter()
        .find(|s| s.name == "corner shading (SSAO) + depth pass" && s.source == CostSource::Ablation)
        .expect("new label must report canonical SSAO + depth pass subsystem");
    assert!((ssao_cost.cost_ms - 2.2).abs() < 1e-9);

    let rendered = render_single("new.txt", &new_report);
    assert!(rendered.contains("corner shading (SSAO) + depth pass"), "{rendered}");

    // Diffing old label (`without corner shading (SSAO)`) vs new label (`... and without the depth pass it needs`)
    // must match into a single subsystem diff row!
    let same_diff = diff_texts("old.txt", BENCH3_EXTRA, "new.txt", &new_report_text);
    let ssao_row = same_diff
        .subsystems
        .iter()
        .find(|r| r.name == "corner shading (SSAO) + depth pass")
        .expect("old and new SSAO labels must match in diff");
    assert_eq!(ssao_row.verdict.as_str(), "no difference");

    // Also verify a real cost change across the label rename is detected cleanly.
    let faster_new_text = new_report_text.replace(
        "without corner shading (SSAO) and without the depth pass it needs: frame 13.6 ms (-2.2)",
        "without corner shading (SSAO) and without the depth pass it needs: frame 14.4 ms (-1.4)",
    );
    let changed_diff = diff_texts("old.txt", BENCH3_EXTRA, "faster.txt", &faster_new_text);
    let changed_row = changed_diff
        .subsystems
        .iter()
        .find(|r| r.name == "corner shading (SSAO) + depth pass")
        .expect("old and new SSAO labels must match when cost changes");
    assert!((changed_row.old_ms - 2.2).abs() < 1e-9);
    assert!((changed_row.new_ms - 1.4).abs() < 1e-9);
    assert_eq!(changed_row.verdict.as_str(), "faster");
}

#[test]
fn cli_renders_benchmark3_extra_cleanly() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/benchmark3_extra_8cd302a.txt");
    let out = Command::new(env!("CARGO_BIN_EXE_speed-report")).arg(&fixture).output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    let rendered = render_single("benchmark3_extra_8cd302a.txt", &analyze_text(BENCH3_EXTRA));
    assert_eq!(stdout, rendered);
    assert!(stdout.contains("TOP 3 MOST EXPENSIVE PARTS"));
    assert!(stdout.contains("1920x1080 Medium Noon"));
    assert!(stdout.contains("2560x1500 Medium Noon"));
    assert!(stdout.contains("corner shading (SSAO) + depth pass"));
    assert!(stdout.contains("sea discard"));
}
