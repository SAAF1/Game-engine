//! Regression tests for all PR #74 review items, including the verbatim GitHub Mac
//! multi-scene + physics fixture (`macos_ci_multi_scene_physics.txt`).
//!
//! Every test pairs its check predicate against both the real output (must pass) and a
//! deliberately damaged result (must fail), proving the test catches regressions.

use speed_report::{
    CostMetric, CostSource, DiagnosticKind, DiffReport, DiffVerdict, RenderOptions, Severity, SingleReport,
    analyze_text, diff_texts, parse_document, render_diff, render_single, render_single_with_options,
};
use std::path::PathBuf;
use std::process::Command;

const GITHUB_MAC_MULTI_SCENE: &str = include_str!("../fixtures/macos_ci_multi_scene_physics.txt");
const BENCH3_EXTRA: &str = include_str!("../fixtures/benchmark3_extra_8cd302a.txt");

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures").join(name)
}

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_speed-report")
}

#[test]
fn github_mac_fixture_keeps_two_scenes_strictly_separated_everywhere() {
    let verify = |report: &SingleReport| -> Result<(), String> {
        if report.scenes.len() != 2 {
            return Err(format!("expected 2 distinct scenes, got {:?}", report.scenes));
        }

        // Plain ship `1920x1080 Medium`: deck has 2 runs (49.8 and 43.7 -> median 46.75, spread 6.1).
        let plain_med = report
            .resolutions
            .iter()
            .find(|r| {
                r.config.short_scene() == "benchmark.scenario.ron"
                    && r.config.size_quality_label() == "1920x1080 Medium"
            })
            .ok_or("missing plain ship 1920x1080 Medium")?;
        let plain_deck = plain_med.cameras.iter().find(|c| c.camera == "deck").ok_or("missing plain deck")?;
        if plain_deck.repeats != 2 {
            return Err(format!("plain deck repeats must be 2 (not merged to 5), got {}", plain_deck.repeats));
        }
        if (plain_deck.p50_ms.unwrap_or(0.0) - 46.75).abs() > 1e-6 {
            return Err(format!("plain deck median must be 46.75, got {:?}", plain_deck.p50_ms));
        }
        if (plain_deck.p50_spread_ms.unwrap_or(0.0) - 6.1).abs() > 1e-6 {
            return Err(format!("plain deck spread must be 6.1, got {:?}", plain_deck.p50_spread_ms));
        }

        // Detailed ship `1920x1080 Medium`: deck has 3 runs (68.4, 66.0, 68.1 -> median 68.1, spread 2.4).
        let det_med = report
            .resolutions
            .iter()
            .find(|r| {
                r.config.short_scene() == "benchmark-detailed.scenario.ron"
                    && r.config.size_quality_label() == "1920x1080 Medium"
            })
            .ok_or("missing detailed ship 1920x1080 Medium")?;
        let det_deck = det_med.cameras.iter().find(|c| c.camera == "deck").ok_or("missing detailed deck")?;
        if det_deck.repeats != 3 {
            return Err(format!("detailed deck repeats must be 3, got {}", det_deck.repeats));
        }
        if (det_deck.p50_ms.unwrap_or(0.0) - 68.1).abs() > 1e-6 {
            return Err(format!("detailed deck median must be 68.1, got {:?}", det_deck.p50_ms));
        }
        if (det_deck.p50_spread_ms.unwrap_or(0.0) - 2.4).abs() > 1e-6 {
            return Err(format!("detailed deck spread must be 2.4, got {:?}", det_deck.p50_spread_ms));
        }

        // Shadows must stay separate: 16.60 ms (plain) vs 23.30 ms (detailed), NEVER merged 19.95 ms.
        let plain_shadows = report
            .isolated_subsystems
            .iter()
            .find(|s| s.name == "shadows" && s.config.short_scene() == "benchmark.scenario.ron")
            .ok_or("missing plain ship shadows")?;
        let det_shadows = report
            .isolated_subsystems
            .iter()
            .find(|s| s.name == "shadows" && s.config.short_scene() == "benchmark-detailed.scenario.ron")
            .ok_or("missing detailed ship shadows")?;
        if (plain_shadows.cost_ms - 16.6).abs() > 1e-6 {
            return Err(format!("plain shadows must be 16.6, got {}", plain_shadows.cost_ms));
        }
        if (det_shadows.cost_ms - 23.3).abs() > 1e-6 {
            return Err(format!("detailed shadows must be 23.3, got {}", det_shadows.cost_ms));
        }

        // TOP 3 must come strictly from one consistent `(scene, size, quality)`.
        let top_cfg = report.top_config.as_ref().ok_or("missing top_config")?;
        if report.top_expensive.len() != 3 || report.top_expensive.iter().any(|item| item.config != *top_cfg) {
            return Err("TOP 3 mixed configs or had wrong length".to_owned());
        }
        Ok(())
    };

    let good = analyze_text(GITHUB_MAC_MULTI_SCENE);
    assert!(verify(&good).is_ok(), "real GitHub Mac fixture failed: {:?}", verify(&good));

    // Damaged result 1: simulate old bug where two scenes merged into shadows = 19.95 ms.
    let mut damaged_merged = good.clone();
    for s in &mut damaged_merged.isolated_subsystems {
        if s.name == "shadows" {
            s.cost_ms = 19.95;
        }
    }
    assert!(verify(&damaged_merged).is_err(), "check must reject merged shadows=19.95");

    // Damaged result 2: strip scene line so both runs collapse together.
    let stripped_scenes = GITHUB_MAC_MULTI_SCENE.replace(
        "scene: benchmark-detailed.scenario.ron, real simulation",
        "scene: benchmark.scenario.ron, real simulation",
    );
    let damaged_collapsed = analyze_text(&stripped_scenes);
    assert!(verify(&damaged_collapsed).is_err(), "check must reject collapsed scenes");
}

#[test]
fn github_mac_multi_scene_diff_keeps_scenes_apart() {
    // Modify ONLY detailed ship's shadows from -23.3 to -15.0 (faster by 8.3 ms, well above 2.1 ms drift).
    let modified = GITHUB_MAC_MULTI_SCENE
        .replace("without shadows: frame 42.7 ms (-23.3)", "without shadows: frame 51.0 ms (-15.0)");
    assert_ne!(modified, GITHUB_MAC_MULTI_SCENE);

    let verify = |diff: &DiffReport| -> Result<(), String> {
        let shadow_rows: Vec<_> = diff.subsystems.iter().filter(|r| r.name == "shadows").collect();
        if shadow_rows.len() != 2 {
            return Err(format!("expected 2 separate scene shadow diff rows, got {}", shadow_rows.len()));
        }
        let plain = shadow_rows
            .iter()
            .find(|r| r.group.contains("benchmark.scenario.ron"))
            .ok_or("missing plain scene shadows diff row")?;
        let detailed = shadow_rows
            .iter()
            .find(|r| r.group.contains("benchmark-detailed.scenario.ron"))
            .ok_or("missing detailed scene shadows diff row")?;
        if plain.verdict != DiffVerdict::NoDifference {
            return Err(format!("plain shadows changed unexpectedly: {:?}", plain.verdict));
        }
        if detailed.verdict != DiffVerdict::Faster {
            return Err(format!("detailed shadows should be Faster, got {:?}", detailed.verdict));
        }
        Ok(())
    };

    let good = diff_texts("old.txt", GITHUB_MAC_MULTI_SCENE, "new.txt", &modified);
    assert!(verify(&good).is_ok(), "multi-scene diff failed: {:?}", verify(&good));

    // Damaged result: drop one scene's shadows row (simulating scene collision in diff).
    let mut damaged = good.clone();
    damaged.subsystems.retain(|r| !(r.name == "shadows" && r.group.contains("benchmark-detailed.scenario.ron")));
    assert!(verify(&damaged).is_err(), "check must fail when scenes collide in diff");
}

#[test]
fn vsync_capped_report_with_gpu_timer_ranks_by_gpu_card_time_not_zero_frame_delta() {
    // Exact scenario from Claude's review #2:
    // all frames 16.7 ms (+0.0), card 10.00 ms, and 6.00 ms without shadows (-4.00 ms).
    let vsync_gpu = "\
Benchmark 3
scene: benchmark.scenario.ron, real simulation
graphics: Apple M1 (metal, IntegratedGpu)
screen: 2560 x 1600 at 60 Hz, scale 2
picture: 1920 x 1080, Low, Noon

camera deck: 60.0 FPS on average, 720 frames
  whole frame: median 16.7 ms, 95% 16.8, 99% 16.9, worst 17.1

camera deck again, in Medium. Each line changes one thing against the first:
  1920 x 1080: frame 16.7 ms, graphics card 10.00 ms, its parts 2.50 1.20 1.50 3.00 1.80. Maybe held back by the screen's 60 Hz
  without shadows: frame 16.7 ms (+0.0), graphics card 6.00 ms (-4.00), its parts 0.30 1.20 1.50 2.20 0.80. Maybe held back by the screen's 60 Hz
  without corner shading (SSAO): frame 16.7 ms (+0.0), graphics card 8.20 ms (-1.80), its parts 2.50 1.20 0.30 2.40 1.80. Maybe held back by the screen's 60 Hz
  like the first again: frame 16.7 ms (+0.0), graphics card 10.00 ms (+0.00), its parts 2.50 1.20 1.50 3.00 1.80
";

    let verify = |report: &SingleReport| -> Result<(), String> {
        let shadows =
            report.isolated_subsystems.iter().find(|s| s.name == "shadows").ok_or("missing shadows subsystem")?;
        if shadows.metric != CostMetric::GpuCard {
            return Err(format!("shadows must use GpuCard metric, got {:?}", shadows.metric));
        }
        if (shadows.cost_ms - 4.00).abs() > 1e-6 {
            return Err(format!("shadows cost must be 4.00 ms (GPU), got {:.2}", shadows.cost_ms));
        }
        if report.top_expensive.first().map(|s| s.name.as_str()) != Some("shadows") {
            return Err(format!("shadows (4.00 ms GPU) must be #1 in TOP 3, got {:?}", report.top_expensive));
        }
        if !report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::VsyncCapped && d.severity == Severity::Warning)
        {
            return Err("expected VSync warning".to_owned());
        }
        Ok(())
    };

    let good = analyze_text(vsync_gpu);
    assert!(verify(&good).is_ok(), "VSync GPU ranking failed: {:?}", verify(&good));

    // Damaged result: simulate old bug where whole-frame 0.00 ms was used instead of GPU 4.00 ms.
    let mut damaged = good.clone();
    for s in &mut damaged.isolated_subsystems {
        if s.name == "shadows" {
            s.cost_ms = 0.0;
            s.metric = CostMetric::WholeFrame;
        }
    }
    damaged.top_expensive.retain(|s| s.name != "shadows");
    assert!(verify(&damaged).is_err(), "check must reject 0.00 ms whole-frame ranking when GPU timer exists");

    // Also verify multi-run `--- without shadows ---` with GPU timer ranks by GPU time under VSync!
    let multi_run_vsync = "\
Benchmark 3
scene: benchmark.scenario.ron, real simulation
graphics: Apple M1 (metal, IntegratedGpu)
screen: 2560 x 1600 at 60 Hz, scale 2
picture: 1920 x 1080, Low, Noon
camera water: 60.0 FPS on average, 720 frames
  whole frame: median 16.7 ms, 95% 16.8, 99% 16.9, worst 17.1
  graphics card: 10.00 ms, median of 20 pictures
      3.00 ships, things, sea and sky
--- without shadows ---
Benchmark 3
scene: benchmark.scenario.ron, real simulation
graphics: Apple M1 (metal, IntegratedGpu)
screen: 2560 x 1600 at 60 Hz, scale 2
picture: 1920 x 1080, Low, Noon
camera water: 60.0 FPS on average, 720 frames
  whole frame: median 16.7 ms, 95% 16.8, 99% 16.9, worst 17.1
  graphics card: 6.00 ms, median of 20 pictures
      3.00 ships, things, sea and sky
";
    let multi_good = analyze_text(multi_run_vsync);
    assert!(verify(&multi_good).is_ok(), "multi-run VSync GPU ranking failed: {:?}", verify(&multi_good));
}

#[test]
fn repeat_drift_is_shown_and_tags_parts_at_or_below_drift_as_too_close_to_tell() {
    // `like the first again` drifts by -6.0 ms (|drift| = 6.0 ms):
    //   - `sky light`: 10.5 ms (> 6.0) => measurable (too_close_to_tell == false)
    //   - `shadows`: 6.0 ms (== 6.0) => too close to tell (boundary!)
    //   - `sea discard`: 3.2 ms (< 6.0) => too close to tell
    let noisy = "\
Benchmark 3
scene: benchmark.scenario.ron, real simulation
graphics: Apple Paravirtual device (metal, IntegratedGpu)
screen: 1024 x 768 at 60 Hz, scale 1
picture: 1920 x 1080, Low, Noon
graphics card time: this card or driver has no timer

camera deck: 30.0 FPS on average, 200 frames
  whole frame: median 33.0 ms, 95% 40.0, 99% 45.0, worst 50.0

camera deck again, in Medium. Each line changes one thing against the first:
  1920 x 1080: frame 50.0 ms
  without sky light: frame 39.5 ms (-10.5)
  without shadows: frame 44.0 ms (-6.0)
  sea without discard: frame 46.8 ms (-3.2)
  like the first again: frame 44.0 ms (-6.0)
";

    let verify = |report: &SingleReport, rendered: &str| -> Result<(), String> {
        let sky = report.isolated_subsystems.iter().find(|s| s.name == "sky light").ok_or("missing sky light")?;
        let shadows = report.isolated_subsystems.iter().find(|s| s.name == "shadows").ok_or("missing shadows")?;
        let sea = report.isolated_subsystems.iter().find(|s| s.name == "sea discard").ok_or("missing sea discard")?;

        if (sky.uncertainty_ms.unwrap_or(0.0) - 6.0).abs() > 1e-6 {
            return Err(format!("expected 6.0 ms uncertainty, got {:?}", sky.uncertainty_ms));
        }
        if sky.too_close_to_tell {
            return Err("10.5 ms > 6.0 ms drift must NOT be too_close_to_tell".to_owned());
        }
        if !shadows.too_close_to_tell {
            return Err("6.0 ms == 6.0 ms drift MUST be too_close_to_tell".to_owned());
        }
        if !sea.too_close_to_tell {
            return Err("3.2 ms <= 6.0 ms drift MUST be too_close_to_tell".to_owned());
        }
        if !rendered.contains("repeat drift (like the first again): -6.0 ms frame") {
            return Err(format!("missing repeat drift banner in output:\n{rendered}"));
        }
        if !rendered.contains("too close to tell") {
            return Err(format!("missing 'too close to tell' tag in output:\n{rendered}"));
        }
        Ok(())
    };

    let good = analyze_text(noisy);
    let rendered = render_single("noisy.txt", &good);
    assert!(verify(&good, &rendered).is_ok(), "drift uncertainty failed: {:?}", verify(&good, &rendered));

    // Damaged result: clear `too_close_to_tell` and strip the drift text (old buggy behavior).
    let mut damaged = good.clone();
    for s in &mut damaged.isolated_subsystems {
        s.too_close_to_tell = false;
    }
    let damaged_rendered = rendered.replace("too close to tell", "exact");
    assert!(verify(&damaged, &damaged_rendered).is_err(), "check must fail when too_close_to_tell is omitted");
}

#[test]
fn physics_section_is_parsed_displayed_diffed_and_reported_under_missing_when_absent() {
    let verify_present = |report: &SingleReport, rendered: &str| -> Result<(), String> {
        let phys = report.physics.as_ref().ok_or("physics summary missing")?;
        if phys.cores_used != Some(1) || phys.cores_total != Some(3) {
            return Err(format!("expected 1 of 3 cores, got {:?} of {:?}", phys.cores_used, phys.cores_total));
        }
        if phys.rows.len() != 4 {
            return Err(format!("expected 4 physics rows, got {}", phys.rows.len()));
        }
        let r0 = &phys.rows[0];
        if r0.name != "ship at sea, 10 crates"
            || (r0.median_ms.unwrap_or(0.0) - 0.28).abs() > 1e-6
            || (r0.p95_ms.unwrap_or(0.0) - 0.57).abs() > 1e-6
            || (r0.worst_ms.unwrap_or(0.0) - 72.48).abs() > 1e-6
            || r0.steps != Some(15476)
            || r0.status.as_deref() != Some("10 crates still aboard")
        {
            return Err(format!("unexpected first physics row: {r0:?}"));
        }
        let r3 = &phys.rows[3];
        if (r3.median_ms.unwrap_or(0.0) - 4.71).abs() > 1e-6 || r3.status.as_deref() != Some("50 still upright") {
            return Err(format!("unexpected 50-bodies physics row: {r3:?}"));
        }
        if !rendered.contains("PHYSICS (1 of 3 cores") || !rendered.contains("10 crates still aboard") {
            return Err(format!("PHYSICS section missing from rendered text:\n{rendered}"));
        }
        if report.missing.iter().any(|m| m.scope == "physics") {
            return Err("physics must NOT be in missing when present".to_owned());
        }
        Ok(())
    };

    let good = analyze_text(GITHUB_MAC_MULTI_SCENE);
    let rendered = render_single("mac.txt", &good);
    assert!(verify_present(&good, &rendered).is_ok(), "physics check failed: {:?}", verify_present(&good, &rendered));

    // Damaged result: drop physics section completely (old silent-vanish bug).
    let mut damaged = good.clone();
    damaged.physics = None;
    let damaged_rendered = render_single("mac.txt", &damaged);
    assert!(verify_present(&damaged, &damaged_rendered).is_err(), "check must fail when physics vanishes");

    // Absent physics: must be explicitly listed under MISSING!
    let verify_absent = |report: &SingleReport| -> Result<(), String> {
        if report.physics.is_some() {
            return Err("expected physics == None when absent".to_owned());
        }
        if !report.missing.iter().any(|m| m.scope == "physics" && m.detail.contains("physics section absent")) {
            return Err(format!("absent physics must be named under MISSING, got {:?}", report.missing));
        }
        Ok(())
    };
    let no_phys = analyze_text(BENCH3_EXTRA);
    assert!(verify_absent(&no_phys).is_ok(), "absent physics check failed: {:?}", verify_absent(&no_phys));
    let mut damaged_absent = no_phys.clone();
    damaged_absent.missing.retain(|m| m.scope != "physics");
    assert!(verify_absent(&damaged_absent).is_err(), "check must fail if absent physics is not reported under MISSING");

    // Physics diff works end-to-end too.
    let faster_phys = GITHUB_MAC_MULTI_SCENE.replace(
        "50 driven bodies of 12 parts, walking on the spot, held at the hips: median 4.71 ms, 95% 7.59, worst 21.69, 974 steps, 50 still upright",
        "50 driven bodies of 12 parts, walking on the spot, held at the hips: median 3.10 ms, 95% 5.20, worst 14.00, 1400 steps, 50 still upright",
    );
    let diff = diff_texts("old.txt", GITHUB_MAC_MULTI_SCENE, "new.txt", &faster_phys);
    let row50 = diff.physics.iter().find(|r| r.name.contains("50 driven bodies")).expect("physics diff row");
    assert_eq!(row50.verdict, DiffVerdict::Faster);
    let diff_txt = render_diff(&diff);
    assert!(diff_txt.contains("PHYSICS DIFF"), "{diff_txt}");
}

#[test]
fn not_valid_cameras_are_excluded_from_medians_and_gpu_passes() {
    // 1. Single-run report where `deck` is marked `NOT VALID` with huge bogus 200.0 ms frame & 150.0 ms GPU.
    //    Valid cameras are `water` (12.0 ms) and `sea` (16.0 ms) -> overall median MUST be 14.0 ms, NOT 16.0 ms!
    let invalid_cam_text = "\
Benchmark 3
scene: benchmark.scenario.ron, real simulation
graphics: Apple M1 (metal, IntegratedGpu)
screen: 2560 x 1600 at 60 Hz, scale 2
picture: 1920 x 1080, Low, Noon

camera water: 83.3 FPS on average, 900 frames
  whole frame: median 12.0 ms, 95% 13.0, 99% 14.0, worst 15.0
  graphics card: 10.00 ms, median of 20 pictures
      5.00 ships, things, sea and sky
  within budget

camera deck: 5.0 FPS on average, 60 frames
  whole frame: median 200.0 ms, 95% 210.0, 99% 220.0, worst 250.0
  graphics card: 150.00 ms, median of 10 pictures
      120.00 ships, things, sea and sky
  note: NOT VALID, parts of the picture are missing: their shaders weren't ready
  within budget

camera sea: 62.5 FPS on average, 750 frames
  whole frame: median 16.0 ms, 95% 17.0, 99% 18.0, worst 20.0
  graphics card: 12.00 ms, median of 20 pictures
      7.00 ships, things, sea and sky
  within budget
";

    let verify = |report: &SingleReport| -> Result<(), String> {
        let res = report.resolutions.first().ok_or("missing resolution")?;
        if (res.overall_p50_ms.unwrap_or(0.0) - 14.0).abs() > 1e-6 {
            return Err(format!(
                "overall median must exclude NOT VALID deck (expected 14.0, got {:?})",
                res.overall_p50_ms
            ));
        }
        let deck = res.cameras.iter().find(|c| c.camera == "deck").ok_or("missing deck row")?;
        if deck.p50_ms.is_some() {
            return Err(format!("NOT VALID deck must have p50_ms == None, got {:?}", deck.p50_ms));
        }
        if deck.excluded_invalid != 1 || deck.invalid_reason.is_none() {
            return Err(format!("NOT VALID deck must record excluded_invalid=1, got {deck:?}"));
        }
        // GPU pass median across valid cameras [5.00, 7.00] must be 6.00, NOT 7.00 (with 120.00 included).
        let ships = report
            .gpu_passes
            .iter()
            .find(|g| g.name == "ships, things, sea and sky")
            .ok_or("missing ships GPU pass")?;
        if (ships.cost_ms - 6.0).abs() > 1e-6 {
            return Err(format!("GPU pass median must exclude NOT VALID deck (expected 6.0, got {})", ships.cost_ms));
        }
        Ok(())
    };

    let good = analyze_text(invalid_cam_text);
    assert!(verify(&good).is_ok(), "NOT VALID exclusion failed: {:?}", verify(&good));

    // Damaged result: remove the NOT VALID marker so 200.0 ms pollutes the median -> verify MUST fail!
    let without_marker = invalid_cam_text
        .replace("note: NOT VALID, parts of the picture are missing: their shaders weren't ready", "note: fine");
    let damaged = analyze_text(&without_marker);
    assert!(verify(&damaged).is_err(), "check must reject median polluted by NOT VALID camera");

    // 2. Repeated camera where 1 of 3 repeats is NOT VALID: [12.0, 999.0 (NOT VALID), 14.0] -> median 13.0, repeats 2.
    let repeat_with_invalid = "\
--- repeat 1 ---
Benchmark 3
scene: benchmark.scenario.ron, real simulation
picture: 1920 x 1080, Low, Noon
camera water: 83.3 FPS on average, 900 frames
  whole frame: median 12.0 ms, 95% 13.0, 99% 14.0, worst 15.0
--- repeat 2 ---
Benchmark 3
scene: benchmark.scenario.ron, real simulation
picture: 1920 x 1080, Low, Noon
camera water: 1.0 FPS on average, 10 frames
  whole frame: median 999.0 ms, 95% 999.0, 99% 999.0, worst 999.0
  note: NOT VALID, parts of the picture are missing: their shaders weren't ready
--- repeat 3 ---
Benchmark 3
scene: benchmark.scenario.ron, real simulation
picture: 1920 x 1080, Low, Noon
camera water: 71.4 FPS on average, 800 frames
  whole frame: median 14.0 ms, 95% 15.0, 99% 16.0, worst 17.0
";
    let rep_report = analyze_text(repeat_with_invalid);
    let water = &rep_report.resolutions[0].cameras[0];
    assert_eq!(water.repeats, 2);
    assert_eq!(water.excluded_invalid, 1);
    assert!((water.p50_ms.unwrap() - 13.0).abs() < 1e-9);
    assert!((water.p50_spread_ms.unwrap() - 2.0).abs() < 1e-9);
}

#[test]
fn default_output_fits_one_page_and_all_flag_shows_every_scene_and_size() {
    let verify_layout = |default_out: &str, all_out: &str| -> Result<(), String> {
        let default_lines = default_out.lines().count();
        if default_lines > 45 {
            return Err(format!("default output exceeded one page ({default_lines} lines):\n{default_out}"));
        }
        if !default_out.contains("TOP 3 MOST EXPENSIVE PARTS (benchmark.scenario.ron, 1920x1080 Medium)") {
            return Err(format!("TOP 3 heading must name consistent (scene, size, quality):\n{default_out}"));
        }
        if !default_out.contains("Pass --all to show all.") {
            return Err(format!("default output must explain --all when extra configs are hidden:\n{default_out}"));
        }
        if !all_out.contains("benchmark-detailed.scenario.ron | 1920x1080 Medium Noon")
            || !all_out.contains("surfaces noise")
            || !all_out.contains("repeat drift (like the first again): +2.1 ms frame")
        {
            return Err(format!("--all output missing detailed scene tables:\n{all_out}"));
        }
        if all_out.lines().count() <= default_lines {
            return Err("--all output must contain extra configs beyond default view".to_owned());
        }
        Ok(())
    };

    let def_cmd =
        Command::new(bin_path()).arg(fixture_path("macos_ci_multi_scene_physics.txt")).output().expect("run default");
    assert!(def_cmd.status.success());
    let def_out = String::from_utf8(def_cmd.stdout).unwrap();

    let all_cmd = Command::new(bin_path())
        .args(["--all"])
        .arg(fixture_path("macos_ci_multi_scene_physics.txt"))
        .output()
        .expect("run --all");
    assert!(all_cmd.status.success());
    let all_out = String::from_utf8(all_cmd.stdout).unwrap();

    assert!(verify_layout(&def_out, &all_out).is_ok(), "layout check failed: {:?}", verify_layout(&def_out, &all_out));

    // Also verify `benchmark3_extra_8cd302a.txt` default view shows 5 GPU passes (not 15) and fits on one page!
    let extra_report = analyze_text(BENCH3_EXTRA);
    let extra_def = render_single("extra.txt", &extra_report);
    let extra_all = render_single_with_options("extra.txt", &extra_report, RenderOptions { show_all: true });
    assert!(extra_def.lines().count() <= 45, "extra default exceeded one page:\n{extra_def}");
    assert!(extra_all.lines().count() > extra_def.lines().count());

    // Damaged result: passing `--all` output as default must fail the one-page check!
    assert!(verify_layout(&all_out, &all_out).is_err(), "one-page check must reject full multi-scene dump as default");

    // Verify parser handles NOT MEASURED and truncated physics rows without panicking.
    let damaged_phys = "\
physics, on 1 of 4 processor cores. A step has 16.7 ms at 60 steps per second
  ship at sea, 10 crates: median 0.50 ms, 95%
  ship at sea, 100 crates: NOT MEASURED, the deck has room for only 20 stacks
";
    let pdoc = parse_document(damaged_phys);
    assert_eq!(pdoc.physics.len(), 1);
    assert_eq!(pdoc.physics[0].rows.len(), 2);
    assert!(pdoc.physics[0].rows[0].truncated);
    assert!(pdoc.physics[0].rows[1].unmeasured_reason.is_some());
    assert!(pdoc.missing.iter().any(|m| m.detail.contains("physics row truncated")));
    assert!(pdoc.missing.iter().any(|m| m.detail.contains("room for only 20 stacks")));
    assert_eq!(extra_report.isolated_subsystems.iter().filter(|s| s.source == CostSource::Ablation).count(), 5);
}
