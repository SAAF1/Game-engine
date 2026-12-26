//! Parser resilience tests across v1, v2, v3, hostile chat pastes, truncations, and garbage inputs.
//!
//! Every test pairs its check predicate against a deliberately damaged result that must fail.

use speed_report::{BudgetVerdict, DiagnosticKind, ParsedDocument, SingleReport, analyze_text, parse_document};

const MACOS_CI: &str = include_str!("../fixtures/macos_ci_benchmark3.txt");
const WINDOWS_CI: &str = include_str!("../fixtures/windows_ci_benchmark2.txt");
const LINUX_CLOUD: &str = include_str!("../fixtures/linux_cloud_benchmark1.txt");

#[test]
fn parses_real_macos_ci_benchmark3() {
    let verify = |doc: &ParsedDocument| -> Result<(), String> {
        if doc.runs.len() != 1 {
            return Err(format!("expected 1 run, got {}", doc.runs.len()));
        }
        let run = &doc.runs[0];
        if run.format_version != Some(3)
            || run.meta.scene.as_deref() != Some("benchmark.scenario.ron, real simulation")
            || run.meta.commit.as_deref() != Some("6ad22d12affe818d89eacf291c93654c712fddf3")
            || run.meta.graphics.as_deref() != Some("Apple Paravirtual device")
            || run.meta.graphics_backend.as_deref() != Some("metal")
            || run.meta.graphics_device_type.as_deref() != Some("IntegratedGpu")
            || run.meta.power.as_deref() != Some("charger")
            || run.meta.primary_refresh_hz() != Some(60.0)
            || run.meta.gpu_timer_supported != Some(false)
            || !run.meta.not_a_speed_measurement.as_deref().unwrap_or("").contains("virtual machine")
            || run.cameras.len() != 4
        {
            return Err(format!("unexpected run metadata/cameras: {run:?}"));
        }
        let water = &run.cameras[0];
        if water.name != "water"
            || water.frame.as_ref().and_then(|f| f.median_ms) != Some(34.5)
            || water.frame.as_ref().and_then(|f| f.p99_ms) != Some(123.1)
            || water.notes != vec!["measured again, because the window was hidden"]
            || water.budget != Some(BudgetVerdict::Within)
        {
            return Err(format!("unexpected water camera: {water:?}"));
        }
        let deck = &run.cameras[1];
        if deck.name != "deck" || !deck.bench_held_back || deck.bench_held_back_hz != Some(60.0) {
            return Err(format!("unexpected deck camera: {deck:?}"));
        }
        if !doc.missing.iter().any(|m| m.detail.contains("no timer")) {
            return Err("missing GPU timer must be listed in missing".to_owned());
        }
        if !doc.missing.iter().any(|m| m.scope == "physics") {
            return Err("absent physics section must be listed in missing".to_owned());
        }
        Ok(())
    };

    let doc = parse_document(MACOS_CI);
    assert!(verify(&doc).is_ok(), "{:?}", verify(&doc));

    // Damaged result: dropping a camera or corrupting median must fail!
    let mut damaged = doc.clone();
    damaged.runs[0].cameras.pop();
    assert!(verify(&damaged).is_err());
}

#[test]
fn parses_real_windows_ci_benchmark2_with_gpu_parts() {
    let verify = |doc: &ParsedDocument| -> Result<(), String> {
        if doc.runs.len() != 1 {
            return Err("expected 1 run".to_owned());
        }
        let run = &doc.runs[0];
        if run.format_version != Some(2)
            || run.meta.graphics.as_deref() != Some("Microsoft Basic Render Driver")
            || run.meta.graphics_device_type.as_deref() != Some("Cpu")
            || run.cameras.len() != 4
        {
            return Err("unexpected windows header/cameras".to_owned());
        }
        let gpu = run.cameras[0].gpu.as_ref().ok_or("water should have GPU breakdown")?;
        if gpu.total_ms != Some(875.14)
            || gpu.pictures != Some(1)
            || gpu.parts_ms.len() != 5
            || gpu.parts_ms.get("ships, things, sea and sky") != Some(&540.23)
            || gpu.parts_ms.get("glow, tones, smooth edges") != Some(&316.46)
        {
            return Err(format!("unexpected GPU breakdown: {gpu:?}"));
        }
        if !doc.missing.iter().any(|m| m.detail.contains("only 1 of 4 cameras")) {
            return Err("missing partial GPU timer warning".to_owned());
        }
        Ok(())
    };

    let doc = parse_document(WINDOWS_CI);
    assert!(verify(&doc).is_ok(), "{:?}", verify(&doc));

    // Damaged result: dropping one GPU pass part must fail!
    let mut damaged = doc.clone();
    damaged.runs[0].cameras[0].gpu.as_mut().unwrap().parts_ms.remove("glow, tones, smooth edges");
    assert!(verify(&damaged).is_err());
}

#[test]
fn parses_real_linux_cloud_benchmark1() {
    let verify = |doc: &ParsedDocument| -> Result<(), String> {
        if doc.runs.len() != 1 {
            return Err("expected 1 run".to_owned());
        }
        let run = &doc.runs[0];
        if run.format_version.is_some() || !run.has_header || run.cameras.len() != 3 {
            return Err("unexpected v1 benchmark structure".to_owned());
        }
        if run.cameras[0].name != "outside"
            || run.cameras[0].frame.as_ref().and_then(|f| f.median_ms) != Some(451.5)
            || run.cameras[0].frame.as_ref().and_then(|f| f.p99_ms) != Some(2007.1)
            || run.cameras[2].name != "below"
            || run.cameras[2].frame.as_ref().and_then(|f| f.median_ms) != Some(524.6)
        {
            return Err("unexpected v1 camera values".to_owned());
        }
        Ok(())
    };

    let doc = parse_document(LINUX_CLOUD);
    assert!(verify(&doc).is_ok(), "{:?}", verify(&doc));

    // Damaged result: corrupting v1 `below` median must fail!
    let mut damaged = doc.clone();
    damaged.runs[0].cameras[2].frame.as_mut().unwrap().median_ms = Some(0.0);
    assert!(verify(&damaged).is_err());
}

#[test]
fn survives_chat_quotes_code_fences_ansi_ci_prefixes_and_collapsed_whitespace() {
    let hostile = "\
> Here is my run!\r\n\
> ```text\r\n\
> > \x1b[2m2026-12-25T14:37:09.0366110Z\x1b[0m Benchmark 3\r\n\
> > scene:   benchmark.scenario.ron,   real simulation\r\n\
> > graphics: Apple M1 (metal, IntegratedGpu)\r\n\
> > screen: 2560x1600 at 60Hz, scale 2\r\n\
> > picture: 1920x1080, Low, Noon\r\n\
> > camera water: 75.0 FPS on average, 900 frames\r\n\
> > whole frame: median   13.2 ms, 95%  14.5, 99%   15.8, worst   18.0\r\n\
> > graphics card: 11.50 ms, median of 20 pictures\r\n\
> > 1.50 choosing what to draw, shadows\r\n\
> > 1.00 depth and normals\r\n\
> > 0.80 sky light, reflections, corner shading\r\n\
> > 6.20 ships, things, sea and sky\r\n\
> > 2.00 glow, tones, smooth edges\r\n\
> > -0.12 of all that is the sea\r\n\
> > triangles 160680 + 50384 in shadows, draws 21 + 38, textures 4.6 MB\r\n\
> > within budget\r\n\
> ```\r\n\
";
    let verify = |doc: &ParsedDocument| -> Result<(), String> {
        if doc.runs.len() != 1 {
            return Err("expected 1 run".to_owned());
        }
        let run = &doc.runs[0];
        let pic = run.meta.picture.as_ref().ok_or("missing picture")?;
        if run.format_version != Some(3)
            || run.meta.primary_refresh_hz() != Some(60.0)
            || (pic.width, pic.height) != (Some(1920), Some(1080))
            || run.cameras.len() != 1
        {
            return Err("hostile metadata parse failed".to_owned());
        }
        let cam = &run.cameras[0];
        let gpu = cam.gpu.as_ref().ok_or("missing GPU breakdown")?;
        if cam.frame.as_ref().and_then(|f| f.median_ms) != Some(13.2)
            || cam.frame.as_ref().and_then(|f| f.p99_ms) != Some(15.8)
            || gpu.parts_ms.len() != 5
            || gpu.parts_ms.get("ships, things, sea and sky") != Some(&6.20)
            || gpu.sea_isolated_ms != Some(-0.12)
        {
            return Err("hostile camera/GPU parse failed".to_owned());
        }
        if !doc.missing.iter().any(|m| m.detail.contains("deck, both, sea")) {
            return Err("missing standard cameras must be listed".to_owned());
        }
        Ok(())
    };

    let doc = parse_document(hostile);
    assert!(verify(&doc).is_ok(), "{:?}", verify(&doc));

    // Damaged result: clamping negative sea noise delta (-0.12) to 0.0 must fail!
    let mut damaged = doc.clone();
    damaged.runs[0].cameras[0].gpu.as_mut().unwrap().sea_isolated_ms = Some(0.0);
    assert!(verify(&damaged).is_err());
}

#[test]
fn survives_truncated_lines_and_missing_header_and_lists_whats_missing() {
    let truncated = "\
camera water: 60.0 FPS on av
  whole frame: median 16.4 ms, 95% 17.2, 99%
  triangles 150000 + 50000 in shad
camera deck: ERROR, NOT MEASURED: the window kept disappearing or changing its size
camera sea: NOT MEASURED, not one frame was finished
";
    let verify = |doc: &ParsedDocument| -> Result<(), String> {
        if doc.runs.len() != 1 || doc.runs[0].has_header || doc.runs[0].cameras.len() != 3 {
            return Err("unexpected truncated run shape".to_owned());
        }
        let water = &doc.runs[0].cameras[0];
        let frame = water.frame.as_ref().ok_or("missing partial frame")?;
        if water.avg_fps != Some(60.0)
            || water.frame_count.is_some()
            || frame.median_ms != Some(16.4)
            || frame.p95_ms != Some(17.2)
            || frame.p99_ms.is_some()
            || frame.worst_ms.is_some()
            || !frame.truncated
        {
            return Err(format!("unexpected partial frame parse: {frame:?}"));
        }
        let all_missing: Vec<&str> = doc.missing.iter().map(|m| m.detail.as_str()).collect();
        for needle in [
            "Benchmark header line missing",
            "frame count missing/truncated",
            "missing: 99%, worst",
            "scene stats line partially truncated",
            "window kept disappearing",
        ] {
            if !all_missing.iter().any(|d| d.contains(needle)) {
                return Err(format!("missing audit item `{needle}` in {all_missing:?}"));
            }
        }
        Ok(())
    };

    let doc = parse_document(truncated);
    assert!(verify(&doc).is_ok(), "{:?}", verify(&doc));

    // Damaged result: hiding truncation audit items must fail!
    let mut damaged = doc.clone();
    damaged.missing.retain(|m| !m.detail.contains("missing: 99%, worst"));
    assert!(verify(&damaged).is_err());
}

#[test]
fn handles_unfinished_marker_and_empty_or_garbage_input_without_panicking() {
    let empty = analyze_text("");
    assert_eq!(empty.total_runs, 0);
    assert!(!empty.missing.is_empty());

    let garbage = analyze_text("hello world\njust chatting about ships\n12345\n");
    assert_eq!(garbage.total_runs, 0);
    assert!(!garbage.missing.is_empty());

    let unfinished = "\
NOT FINISHED. Please run the benchmark again.
Benchmark 3
picture: 1920 x 1080, Low, Noon
camera water: 40.0 FPS on average, 480 frames
  whole frame: median 25.0 ms, 95% 27.0, 99% 29.0, worst 32.0
  graphics card time: NOT MEASURED, the timer gave no usable times
  within budget
";
    let verify_unfinished = |report: &SingleReport| -> Result<(), String> {
        if !report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::Unfinished) {
            return Err("missing Unfinished diagnostic".to_owned());
        }
        if report.resolutions.len() != 1 || report.resolutions[0].cameras[0].p50_ms != Some(25.0) {
            return Err("readable camera median was lost".to_owned());
        }
        if !report.missing.iter().any(|m| m.detail.contains("timer gave no usable times")) {
            return Err("missing GPU timer note".to_owned());
        }
        Ok(())
    };

    let report = analyze_text(unfinished);
    assert!(verify_unfinished(&report).is_ok(), "{:?}", verify_unfinished(&report));

    // Damaged result: dropping the NOT FINISHED warning must fail!
    let mut damaged = report.clone();
    damaged.diagnostics.retain(|d| d.kind != DiagnosticKind::Unfinished);
    assert!(verify_unfinished(&damaged).is_err());
}
