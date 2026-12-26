//! Tests for `bench/extra.rs` Medium one-change-at-a-time sections, GPU-first ranking,
//! repeat drift uncertainty, SSAO+depth-pass canonicalization, and CLI rendering.
//!
//! Every test pairs its check predicate against a deliberately damaged result that must fail.

use speed_report::{
    CostMetric, CostSource, DiagnosticKind, ExtraEntryKind, RenderOptions, Severity, SingleReport, analyze_text,
    diff_texts, parse_document, render_single, render_single_with_options,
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

    let verify = |report: &SingleReport| -> Result<(), String> {
        if report.resolutions.len() != 3
            || report.resolutions[0].label != "1920x1080 Low Noon"
            || report.resolutions[1].label != "1920x1080 Medium Noon"
            || report.resolutions[2].label != "2560x1500 Medium Noon"
        {
            return Err(format!("unexpected resolutions: {:?}", report.resolutions));
        }

        let med_1080_deck = &report.resolutions[1].cameras[0];
        if med_1080_deck.camera != "deck"
            || med_1080_deck.repeats != 2
            || (med_1080_deck.p50_ms.unwrap_or(0.0) - 15.9).abs() > 1e-9
            || (med_1080_deck.p50_spread_ms.unwrap_or(0.0) - 0.2).abs() > 1e-9
        {
            return Err("unexpected Medium 1080p deck summary".to_owned());
        }

        let sub = |name: &str| {
            report
                .isolated_subsystems
                .iter()
                .find(|s| s.name == name && s.source == CostSource::Ablation)
                .ok_or_else(|| format!("missing `{name}`"))
        };
        for (name, expected) in [
            ("shadows", 2.9),
            ("corner shading (SSAO) + depth pass", 2.2),
            ("sky light", 1.1),
            ("smooth edges (SMAA)", 0.9),
            ("sea discard", 0.8),
        ] {
            let s = sub(name)?;
            if s.metric != CostMetric::GpuCard || (s.cost_ms - expected).abs() > 1e-9 {
                return Err(format!("expected {name}={expected} (GpuCard), got {:?}", s));
            }
            if s.too_close_to_tell {
                return Err(format!("{name} ({expected} ms) > 0.15 ms GPU drift must not be too_close_to_tell"));
            }
        }

        if !report
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::WindowDisturbed && d.detail.contains("2560x1500"))
        {
            return Err("missing window-didn't-fit note".to_owned());
        }
        if report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::ThermalThrottling) {
            return Err("small +0.2 ms drift must not trigger thermal throttling".to_owned());
        }
        Ok(())
    };

    let report = analyze_text(BENCH3_EXTRA);
    assert!(verify(&report).is_ok(), "{:?}", verify(&report));

    // Damaged result: corrupting GPU metric to WholeFrame or changing shadows cost must fail!
    let mut damaged = report.clone();
    for s in &mut damaged.isolated_subsystems {
        if s.name == "shadows" {
            s.metric = CostMetric::WholeFrame;
        }
    }
    assert!(verify(&damaged).is_err());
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
    let verify = |report: &SingleReport| -> Result<(), String> {
        if report.top_is_camera_fallback || report.top_expensive.len() != 3 {
            return Err("TOP 3 must come from ablations directly".to_owned());
        }
        if report.top_expensive[0].name != "surfaces noise"
            || (report.top_expensive[0].cost_ms - 5.5).abs() > 1e-9
            || report.top_expensive[0].too_close_to_tell
        {
            return Err("surfaces noise (5.5 > 4.0 drift) should be #1 and measurable".to_owned());
        }
        // `shadows` == 4.0 ms == |+4.0 ms drift| and `SSAO` == 1.8 ms <= 4.0 ms -> both MUST be too_close_to_tell!
        if report.top_expensive[1].name != "shadows" || !report.top_expensive[1].too_close_to_tell {
            return Err("shadows (4.0 == 4.0 drift) must be tagged too_close_to_tell".to_owned());
        }
        if report.top_expensive[2].name != "corner shading (SSAO) + depth pass"
            || !report.top_expensive[2].too_close_to_tell
        {
            return Err("SSAO (1.8 <= 4.0 drift) must be tagged too_close_to_tell".to_owned());
        }
        if !report
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::ThermalThrottling && d.detail.contains("like the first again"))
        {
            return Err("expected thermal drift warning".to_owned());
        }
        let win_diag = report
            .diagnostics
            .iter()
            .find(|d| d.kind == DiagnosticKind::WindowDisturbed)
            .ok_or("expected window/settle diagnostic")?;
        if !win_diag.detail.contains("never got steady") || !win_diag.detail.contains("1024x768") {
            return Err(format!("missing settle/window detail: {}", win_diag.detail));
        }
        if !report.missing.iter().any(|m| m.detail.contains("SKIPPED, to keep this short"))
            || !report.missing.iter().any(|m| m.detail.contains("shaders weren't ready"))
        {
            return Err("SKIPPED and NOT MEASURED must be in missing".to_owned());
        }
        if report.physics.as_ref().map(|p| p.rows.len()) != Some(1) {
            return Err("physics row must be parsed".to_owned());
        }
        Ok(())
    };

    let report = analyze_text(text);
    assert!(verify(&report).is_ok(), "{:?}", verify(&report));

    // Damaged result: forgetting to flag shadows (4.0 <= 4.0) as too_close_to_tell must fail!
    let mut damaged = report.clone();
    damaged.top_expensive[1].too_close_to_tell = false;
    assert!(verify(&damaged).is_err());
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
    let verify = |report: &SingleReport| -> Result<(), String> {
        let vsync = report
            .diagnostics
            .iter()
            .find(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity == Severity::Warning)
            .ok_or("expected VSync warning")?;
        if !vsync.detail.contains("did not lower frame time") || !vsync.detail.contains("GPU time dropped") {
            return Err(format!("missing invariance detail: {}", vsync.detail));
        }
        // Under VSync cap, shadows must be ranked by GPU time (2.40 ms), NOT whole frame 0.00 ms!
        let shadows = report.isolated_subsystems.iter().find(|s| s.name == "shadows").ok_or("missing shadows")?;
        if (shadows.cost_ms - 2.40).abs() > 1e-6 || shadows.metric != CostMetric::GpuCard {
            return Err(format!("expected shadows=2.40ms GpuCard, got {shadows:?}"));
        }
        Ok(())
    };

    let report = analyze_text(capped);
    assert!(verify(&report).is_ok(), "{:?}", verify(&report));

    // Damaged result: resetting shadows to 0.00 ms whole-frame must fail.
    let mut damaged = report.clone();
    for s in &mut damaged.isolated_subsystems {
        if s.name == "shadows" {
            s.cost_ms = 0.0;
        }
    }
    assert!(verify(&damaged).is_err());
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
    let verify = |report: &SingleReport| -> Result<(), String> {
        if !report.missing.iter().any(|m| m.detail.contains("graphics card NOT MEASURED")) {
            return Err("missing graphics card NOT MEASURED note".to_owned());
        }
        if !report.missing.iter().any(|m| m.detail.contains("GPU parts truncated")) {
            return Err("missing GPU parts truncated note".to_owned());
        }
        let shadows = report
            .isolated_subsystems
            .iter()
            .find(|s| s.name == "shadows" && s.source == CostSource::Ablation)
            .ok_or("missing shadows")?;
        if (shadows.cost_ms - 2.8).abs() > 1e-9 {
            return Err(format!("expected shadows=2.8, got {}", shadows.cost_ms));
        }
        Ok(())
    };

    let report = analyze_text(hostile);
    assert!(verify(&report).is_ok(), "{:?}", verify(&report));

    // Damaged result: losing the missing-GPU warning must fail.
    let mut damaged = report.clone();
    damaged.missing.clear();
    assert!(verify(&damaged).is_err());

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

    // Verify a real GPU + frame cost change across the label rename is detected cleanly as `faster`.
    let faster_new_text = new_report_text.replace(
        "without corner shading (SSAO) and without the depth pass it needs: frame 13.6 ms (-2.2), graphics card 12.30 ms (-2.20)",
        "without corner shading (SSAO) and without the depth pass it needs: frame 14.4 ms (-1.4), graphics card 13.10 ms (-1.40)",
    );
    let verify_changed = |diff: &speed_report::DiffReport| -> Result<(), String> {
        let row = diff
            .subsystems
            .iter()
            .find(|r| r.name == "corner shading (SSAO) + depth pass")
            .ok_or("old and new SSAO labels did not match in diff")?;
        if (row.old_ms - 2.2).abs() > 1e-9 || (row.new_ms - 1.4).abs() > 1e-9 || row.verdict.as_str() != "faster" {
            return Err(format!("expected 2.2 -> 1.4 faster, got {row:?}"));
        }
        Ok(())
    };
    let changed_diff = diff_texts("old.txt", BENCH3_EXTRA, "faster.txt", &faster_new_text);
    assert!(verify_changed(&changed_diff).is_ok(), "{:?}", verify_changed(&changed_diff));

    // Damaged result: renaming SSAO to an unmapped label breaks matching and MUST fail verify_changed!
    let mismatched_text = faster_new_text.replace(
        "without corner shading (SSAO) and without the depth pass it needs:",
        "without totally unknown occlusion:",
    );
    assert!(verify_changed(&diff_texts("old.txt", BENCH3_EXTRA, "bad.txt", &mismatched_text)).is_err());
}

#[test]
fn cli_renders_benchmark3_extra_cleanly() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/benchmark3_extra_8cd302a.txt");
    let out = Command::new(env!("CARGO_BIN_EXE_speed-report")).arg(&fixture).output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    let report = analyze_text(BENCH3_EXTRA);
    let rendered = render_single("benchmark3_extra_8cd302a.txt", &report);

    let verify = |def: &str, all: &str| -> Result<(), String> {
        if def != rendered {
            return Err("CLI default output differs from render_single".to_owned());
        }
        if def.lines().count() > 45 {
            return Err(format!("default output exceeded one page ({} lines)", def.lines().count()));
        }
        if !def.contains("TOP 3 MOST EXPENSIVE PARTS (benchmark.scenario.ron, 1920x1080 Medium)")
            || !def.contains("1920x1080 Medium Noon")
            || !def.contains("corner shading (SSAO) + depth pass")
            || !def.contains("sea discard")
            || !def.contains("Pass --all to show all.")
        {
            return Err(format!("default output missing expected content:\n{def}"));
        }
        if !all.contains("1920x1080 Low Noon") || !all.contains("2560x1500 Medium Noon") {
            return Err(format!("--all output missing extra configs:\n{all}"));
        }
        Ok(())
    };

    let all_out = Command::new(env!("CARGO_BIN_EXE_speed-report")).args(["--all"]).arg(&fixture).output().unwrap();
    assert!(all_out.status.success());
    let all_stdout = String::from_utf8(all_out.stdout).unwrap();
    assert_eq!(
        all_stdout,
        render_single_with_options("benchmark3_extra_8cd302a.txt", &report, RenderOptions { show_all: true })
    );
    assert!(verify(&stdout, &all_stdout).is_ok(), "{:?}", verify(&stdout, &all_stdout));

    // Damaged result: passing truncated output without TOP 3 must fail!
    assert!(verify("empty", &all_stdout).is_err());
}
