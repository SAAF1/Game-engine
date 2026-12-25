use speed_report::{BudgetVerdict, DiagnosticKind, analyze_text, parse_document};

const MACOS_CI: &str = include_str!("../fixtures/macos_ci_benchmark3.txt");
const WINDOWS_CI: &str = include_str!("../fixtures/windows_ci_benchmark2.txt");
const LINUX_CLOUD: &str = include_str!("../fixtures/linux_cloud_benchmark1.txt");

#[test]
fn parses_real_macos_ci_benchmark3() {
    let doc = parse_document(MACOS_CI);
    assert_eq!(doc.runs.len(), 1);
    let run = &doc.runs[0];
    assert_eq!(run.format_version, Some(3));
    assert_eq!(run.meta.scene.as_deref(), Some("benchmark.scenario.ron, real simulation"));
    assert_eq!(run.meta.commit.as_deref(), Some("6ad22d12affe818d89eacf291c93654c712fddf3"));
    assert_eq!(run.meta.graphics.as_deref(), Some("Apple Paravirtual device"));
    assert_eq!(run.meta.graphics_backend.as_deref(), Some("metal"));
    assert_eq!(run.meta.graphics_device_type.as_deref(), Some("IntegratedGpu"));
    assert_eq!(run.meta.power.as_deref(), Some("charger"));
    assert_eq!(run.meta.primary_refresh_hz(), Some(60.0));
    assert_eq!(run.meta.gpu_timer_supported, Some(false));
    assert!(run.meta.not_a_speed_measurement.as_deref().unwrap().contains("virtual machine"));
    assert_eq!(run.cameras.len(), 4);

    let water = &run.cameras[0];
    assert_eq!(water.name, "water");
    assert_eq!(water.frame.as_ref().unwrap().median_ms, Some(34.5));
    assert_eq!(water.frame.as_ref().unwrap().p99_ms, Some(123.1));
    assert_eq!(water.notes, vec!["measured again, because the window was hidden"]);
    assert_eq!(water.budget, Some(BudgetVerdict::Within));

    let deck = &run.cameras[1];
    assert_eq!(deck.name, "deck");
    assert!(deck.bench_held_back);
    assert_eq!(deck.bench_held_back_hz, Some(60.0));

    // GPU timer unavailable must be explicitly listed in missing.
    assert!(doc.missing.iter().any(|m| m.detail.contains("no timer")));
}

#[test]
fn parses_real_windows_ci_benchmark2_with_gpu_parts() {
    let doc = parse_document(WINDOWS_CI);
    assert_eq!(doc.runs.len(), 1);
    let run = &doc.runs[0];
    assert_eq!(run.format_version, Some(2));
    assert_eq!(run.meta.graphics.as_deref(), Some("Microsoft Basic Render Driver"));
    assert_eq!(run.meta.graphics_device_type.as_deref(), Some("Cpu"));
    assert_eq!(run.cameras.len(), 4);

    let water = &run.cameras[0];
    let gpu = water.gpu.as_ref().expect("water should have GPU breakdown");
    assert_eq!(gpu.total_ms, Some(875.14));
    assert_eq!(gpu.pictures, Some(1));
    assert_eq!(gpu.parts_ms.len(), 5);
    assert_eq!(gpu.parts_ms.get("ships, things, sea and sky"), Some(&540.23));
    assert_eq!(gpu.parts_ms.get("glow, tones, smooth edges"), Some(&316.46));

    // Only 1 of 4 cameras has GPU timings; parser must explicitly report that!
    assert!(doc.missing.iter().any(|m| m.detail.contains("only 1 of 4 cameras")));
}

#[test]
fn parses_real_linux_cloud_benchmark1() {
    let doc = parse_document(LINUX_CLOUD);
    assert_eq!(doc.runs.len(), 1);
    let run = &doc.runs[0];
    assert_eq!(run.format_version, None);
    assert!(run.has_header);
    assert_eq!(run.cameras.len(), 3);
    assert_eq!(run.cameras[0].name, "outside");
    assert_eq!(run.cameras[0].frame.as_ref().unwrap().median_ms, Some(451.5));
    assert_eq!(run.cameras[0].frame.as_ref().unwrap().p99_ms, Some(2007.1));
    assert_eq!(run.cameras[2].name, "below");
    assert_eq!(run.cameras[2].frame.as_ref().unwrap().median_ms, Some(524.6));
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
    let doc = parse_document(hostile);
    assert_eq!(doc.runs.len(), 1);
    let run = &doc.runs[0];
    assert_eq!(run.format_version, Some(3));
    assert_eq!(run.meta.primary_refresh_hz(), Some(60.0));
    let pic = run.meta.picture.as_ref().unwrap();
    assert_eq!((pic.width, pic.height), (Some(1920), Some(1080)));
    assert_eq!(run.cameras.len(), 1);
    let cam = &run.cameras[0];
    assert_eq!(cam.frame.as_ref().unwrap().median_ms, Some(13.2));
    assert_eq!(cam.frame.as_ref().unwrap().p99_ms, Some(15.8));
    let gpu = cam.gpu.as_ref().unwrap();
    assert_eq!(gpu.parts_ms.len(), 5);
    assert_eq!(gpu.parts_ms.get("ships, things, sea and sky"), Some(&6.20));
    // Negative sea delta from noise must be preserved honestly.
    assert_eq!(gpu.sea_isolated_ms, Some(-0.12));
    // Missing standard benchmark cameras must be explicitly listed.
    assert!(doc.missing.iter().any(|m| m.detail.contains("deck, both, sea")));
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
    let doc = parse_document(truncated);
    assert_eq!(doc.runs.len(), 1);
    let run = &doc.runs[0];
    assert!(!run.has_header);
    assert_eq!(run.cameras.len(), 3);

    let water = &run.cameras[0];
    assert_eq!(water.avg_fps, Some(60.0));
    assert_eq!(water.frame_count, None);
    let frame = water.frame.as_ref().unwrap();
    assert_eq!(frame.median_ms, Some(16.4));
    assert_eq!(frame.p95_ms, Some(17.2));
    assert_eq!(frame.p99_ms, None);
    assert_eq!(frame.worst_ms, None);
    assert!(frame.truncated);

    assert!(run.cameras[1].unmeasured_reason.as_deref().unwrap().contains("disappearing"));
    assert!(run.cameras[2].unmeasured_reason.as_deref().unwrap().contains("not one frame"));

    // Verify all missing pieces are explicitly recorded.
    let all_missing: Vec<&str> = doc.missing.iter().map(|m| m.detail.as_str()).collect();
    assert!(all_missing.iter().any(|d| d.contains("Benchmark header line missing")), "{all_missing:?}");
    assert!(all_missing.iter().any(|d| d.contains("frame count missing/truncated")), "{all_missing:?}");
    assert!(all_missing.iter().any(|d| d.contains("missing: 99%, worst")), "{all_missing:?}");
    assert!(all_missing.iter().any(|d| d.contains("scene stats line partially truncated")), "{all_missing:?}");
    assert!(all_missing.iter().any(|d| d.contains("window kept disappearing")), "{all_missing:?}");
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
    let report = analyze_text(unfinished);
    assert!(report.diagnostics.iter().any(|d| d.kind == DiagnosticKind::Unfinished));
    assert_eq!(report.resolutions.len(), 1);
    assert_eq!(report.resolutions[0].cameras[0].p50_ms, Some(25.0));
    assert!(report.missing.iter().any(|m| m.detail.contains("timer gave no usable times")));
}
