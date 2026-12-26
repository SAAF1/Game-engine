//! Noise-gated diff and CLI end-to-end tests.
//!
//! Every test pairs its check predicate against a deliberately damaged result that must fail.

use speed_report::{DiagnosticKind, DiffReport, DiffVerdict, diff_texts};
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures").join(name)
}

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_speed-report")
}

fn repeated_run(commit: &str, gpu: &str, water: &[f64], deck: &[f64], both: &[f64]) -> String {
    let mut s = String::new();
    for i in 0..water.len() {
        s.push_str(&format!(
            "--- repeat {} ---\n\
Benchmark 3\n\
scene: benchmark.scenario.ron, real simulation\n\
commit: {commit}\n\
system: macOS 15.8 aarch64\n\
graphics: {gpu} (metal, IntegratedGpu)\n\
power: charger\n\
screen: 2560 x 1600 at 60 Hz, scale 2\n\
picture: 1920 x 1080, Low, Noon\n\
camera water: 75.0 FPS on average, 900 frames\n\
  whole frame: median {:.1} ms, 95% {:.1}, 99% {:.1}, worst {:.1}\n\
camera deck: 80.0 FPS on average, 960 frames\n\
  whole frame: median {:.1} ms, 95% {:.1}, 99% {:.1}, worst {:.1}\n\
camera both: 70.0 FPS on average, 840 frames\n\
  whole frame: median {:.1} ms, 95% {:.1}, 99% {:.1}, worst {:.1}\n\n",
            i + 1,
            water[i],
            water[i] + 1.0,
            water[i] + 2.0,
            water[i] + 3.0,
            deck[i],
            deck[i] + 1.0,
            deck[i] + 2.0,
            deck[i] + 3.0,
            both[i],
            both[i] + 1.0,
            both[i] + 2.0,
            both[i] + 3.0,
        ));
    }
    s
}

#[test]
fn diff_reports_faster_slower_and_no_difference_against_repeat_spread() {
    let old = repeated_run("aaaa1111", "Apple M1", &[14.0, 14.2, 14.4], &[12.0, 12.2, 12.4], &[15.0, 15.3, 15.6]);
    let new = repeated_run("bbbb2222", "Apple M1", &[12.0, 12.2, 12.4], &[11.8, 12.0, 12.2], &[16.5, 16.8, 17.1]);

    let verify = |diff: &DiffReport| -> Result<(), String> {
        let by_name =
            |name: &str| diff.whole_frame_p50.iter().find(|r| r.name == name).ok_or_else(|| format!("missing {name}"));
        let water = by_name("water")?;
        if water.verdict != DiffVerdict::Faster
            || (water.delta_ms - (-2.0)).abs() > 1e-9
            || (water.repeat_spread_ms.unwrap_or(0.0) - 0.4).abs() > 1e-9
        {
            return Err(format!("unexpected water row: {water:?}"));
        }
        let deck = by_name("deck")?;
        if deck.verdict != DiffVerdict::NoDifference
            || deck.verdict.as_str() != "no difference"
            || (deck.delta_ms - (-0.2)).abs() > 1e-9
        {
            return Err(format!("unexpected deck row: {deck:?}"));
        }
        let both = by_name("both")?;
        if both.verdict != DiffVerdict::Slower
            || (both.delta_ms - 1.5).abs() > 1e-9
            || (both.repeat_spread_ms.unwrap_or(0.0) - 0.6).abs() > 1e-9
        {
            return Err(format!("unexpected both row: {both:?}"));
        }
        Ok(())
    };

    let diff = diff_texts("old.txt", &old, "new.txt", &new);
    assert!(verify(&diff).is_ok(), "{:?}", verify(&diff));

    // Damaged result: marking noise-level -0.2 ms deck change as Faster must fail!
    let mut damaged = diff.clone();
    for r in &mut damaged.whole_frame_p50 {
        if r.name == "deck" {
            r.verdict = DiffVerdict::Faster;
        }
    }
    assert!(verify(&damaged).is_err());
}

#[test]
fn diff_boundary_equal_to_repeat_spread_is_no_difference() {
    // Spread = 0.5 ms on old, 0.5 ms on new, delta = -0.5 ms => |delta| <= 0.5 => no difference!
    let old = repeated_run("aaaa", "Apple M1", &[14.0, 14.2, 14.5], &[12.0, 12.0, 12.0], &[15.0, 15.0, 15.0]);
    let new = repeated_run("bbbb", "Apple M1", &[13.5, 13.7, 14.0], &[12.0, 12.0, 12.0], &[15.0, 15.0, 15.0]);

    let is_water_unchanged = |d: &DiffReport| {
        d.whole_frame_p50.iter().find(|r| r.name == "water").is_some_and(|w| w.verdict == DiffVerdict::NoDifference)
    };
    let diff = diff_texts("old.txt", &old, "new.txt", &new);
    assert!(is_water_unchanged(&diff));

    // Damaged / strictly-beyond-spread result: delta = -0.6 ms (> 0.5 spread) must NOT be NoDifference!
    let faster = repeated_run("bbbb", "Apple M1", &[13.4, 13.6, 13.9], &[12.0, 12.0, 12.0], &[15.0, 15.0, 15.0]);
    assert!(!is_water_unchanged(&diff_texts("old.txt", &old, "faster.txt", &faster)));
}

#[test]
fn diff_flags_environment_mismatch_between_different_gpus() {
    let old = include_str!("../fixtures/macos_ci_benchmark3.txt");
    let new = include_str!("../fixtures/windows_ci_benchmark2.txt");

    let verify = |diff: &DiffReport| -> Result<(), String> {
        if !diff.diagnostics.iter().any(|d| d.kind == DiagnosticKind::EnvironmentMismatch) {
            return Err("missing EnvironmentMismatch diagnostic".to_owned());
        }
        if !diff.diagnostics.iter().any(|d| d.kind == DiagnosticKind::NoRepeats) {
            return Err("missing NoRepeats diagnostic".to_owned());
        }
        Ok(())
    };

    let diff = diff_texts("mac.txt", old, "win.txt", new);
    assert!(verify(&diff).is_ok(), "{:?}", verify(&diff));

    // Damaged / same-machine control: identical files must NOT flag EnvironmentMismatch.
    let same = diff_texts("mac1.txt", old, "mac2.txt", old);
    assert!(verify(&same).is_err());
}

#[test]
fn cli_single_report_is_one_page_and_starts_with_top3() {
    let verify_page = |fixture: &str, stdout: &str| -> Result<(), String> {
        let top3_pos = stdout.find("TOP 3 MOST EXPENSIVE PARTS").ok_or("missing TOP 3 section")?;
        let whole_pos = stdout.find("WHOLE FRAME").ok_or("missing WHOLE FRAME section")?;
        if top3_pos >= whole_pos {
            return Err(format!("{fixture}: TOP 3 must appear before WHOLE FRAME"));
        }
        if !stdout.contains("16.7ms") || !stdout.contains("33.3ms") {
            return Err(format!("{fixture}: missing budget columns"));
        }
        let line_count = stdout.lines().count();
        if line_count > 45 {
            return Err(format!("{fixture} exceeded one page ({line_count} lines):\n{stdout}"));
        }
        Ok(())
    };

    for fixture in [
        "macos_ci_benchmark3.txt",
        "windows_ci_benchmark2.txt",
        "linux_cloud_benchmark1.txt",
        "benchmark3_extra_8cd302a.txt",
        "synthetic_multi_ablation.txt",
        "macos_ci_multi_scene_physics.txt",
    ] {
        let out = Command::new(bin_path()).arg(fixture_path(fixture)).output().expect("run speed-report");
        assert!(out.status.success(), "{fixture} failed: {}", String::from_utf8_lossy(&out.stderr));
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(verify_page(fixture, &stdout).is_ok(), "{:?}", verify_page(fixture, &stdout));
        if fixture == "synthetic_multi_ablation.txt" {
            assert!(stdout.contains("ISOLATED SUBSYSTEMS"), "{fixture} missing isolated subsystems:\n{stdout}");
        }
    }

    // Damaged result: a 50-line bloated report or swapped section order must fail the one-page check!
    let bloated = format!("WHOLE FRAME\nTOP 3 MOST EXPENSIVE PARTS\n16.7ms 33.3ms\n{}", "line\n".repeat(50));
    assert!(verify_page("bloated", &bloated).is_err());
}

#[test]
fn cli_json_and_stdin_and_diff_and_error_paths() {
    // 1. JSON single report
    let json_out =
        Command::new(bin_path()).args(["--json"]).arg(fixture_path("windows_ci_benchmark2.txt")).output().unwrap();
    assert!(json_out.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&json_out.stdout).expect("valid JSON");
    assert_eq!(parsed["top_expensive"][0]["name"], "ships, things, sea and sky");

    // 2. Stdin `-`
    let mut child = Command::new(bin_path()).arg("-").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.as_mut().unwrap().write_all(include_bytes!("../fixtures/linux_cloud_benchmark1.txt")).unwrap();
    let stdin_out = child.wait_with_output().unwrap();
    assert!(stdin_out.status.success());
    let stdout = String::from_utf8(stdin_out.stdout).unwrap();
    assert!(stdout.contains("SPEED REPORT: stdin"));
    assert!(stdout.contains("camera below"));

    // 3. Two-file diff CLI
    let diff_out = Command::new(bin_path())
        .arg(fixture_path("macos_ci_benchmark3.txt"))
        .arg(fixture_path("macos_ci_benchmark3.txt"))
        .output()
        .unwrap();
    assert!(diff_out.status.success());
    let diff_stdout = String::from_utf8(diff_out.stdout).unwrap();
    assert!(diff_stdout.contains("no difference"), "identical files must report no difference:\n{diff_stdout}");

    // 4. Damaged invocations / error paths must return non-zero exit code!
    let no_args = Command::new(bin_path()).output().unwrap();
    assert!(!no_args.status.success());

    let bad_flag = Command::new(bin_path()).arg("--not-a-real-flag").output().unwrap();
    assert!(!bad_flag.status.success());

    let bad_file = Command::new(bin_path()).arg("/nonexistent/speed_report_missing.txt").output().unwrap();
    assert!(!bad_file.status.success());
}
