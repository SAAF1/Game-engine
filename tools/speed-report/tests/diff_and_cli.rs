use speed_report::{DiagnosticKind, DiffVerdict, diff_texts};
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
    // Old repeats:
    //   water: [14.0, 14.2, 14.4] -> median 14.2, spread 0.4
    //   deck:  [12.0, 12.2, 12.4] -> median 12.2, spread 0.4
    //   both:  [15.0, 15.3, 15.6] -> median 15.3, spread 0.6
    let old = repeated_run("aaaa1111", "Apple M1", &[14.0, 14.2, 14.4], &[12.0, 12.2, 12.4], &[15.0, 15.3, 15.6]);

    // New repeats:
    //   water: [12.0, 12.2, 12.4] -> median 12.2, spread 0.4 -> delta = -2.0 ms (|delta| > 0.4) => Faster
    //   deck:  [11.8, 12.0, 12.2] -> median 12.0, spread 0.4 -> delta = -0.2 ms (|delta| <= 0.4) => NoDifference
    //   both:  [16.5, 16.8, 17.1] -> median 16.8, spread 0.6 -> delta = +1.5 ms (|delta| > 0.6) => Slower
    let new = repeated_run("bbbb2222", "Apple M1", &[12.0, 12.2, 12.4], &[11.8, 12.0, 12.2], &[16.5, 16.8, 17.1]);

    let diff = diff_texts("old.txt", &old, "new.txt", &new);
    let by_name = |name: &str| diff.whole_frame_p50.iter().find(|r| r.name == name).unwrap();

    let water = by_name("water");
    assert_eq!(water.verdict, DiffVerdict::Faster);
    assert!((water.delta_ms - (-2.0)).abs() < 1e-9);
    assert!((water.repeat_spread_ms.unwrap() - 0.4).abs() < 1e-9);

    let deck = by_name("deck");
    assert_eq!(deck.verdict, DiffVerdict::NoDifference);
    assert_eq!(deck.verdict.as_str(), "no difference");
    assert!((deck.delta_ms - (-0.2)).abs() < 1e-9);

    let both = by_name("both");
    assert_eq!(both.verdict, DiffVerdict::Slower);
    assert!((both.delta_ms - 1.5).abs() < 1e-9);
    assert!((both.repeat_spread_ms.unwrap() - 0.6).abs() < 1e-9);
}

#[test]
fn diff_boundary_equal_to_repeat_spread_is_no_difference() {
    // Spread = 0.5 ms on old, 0.5 ms on new, delta = -0.5 ms => |delta| <= 0.5 => no difference!
    let old = repeated_run("aaaa", "Apple M1", &[14.0, 14.2, 14.5], &[12.0, 12.0, 12.0], &[15.0, 15.0, 15.0]);
    let new = repeated_run("bbbb", "Apple M1", &[13.5, 13.7, 14.0], &[12.0, 12.0, 12.0], &[15.0, 15.0, 15.0]);
    let diff = diff_texts("old.txt", &old, "new.txt", &new);
    let water = diff.whole_frame_p50.iter().find(|r| r.name == "water").unwrap();
    assert_eq!(water.verdict, DiffVerdict::NoDifference);
}

#[test]
fn diff_flags_environment_mismatch_between_different_gpus() {
    let old = include_str!("../fixtures/macos_ci_benchmark3.txt");
    let new = include_str!("../fixtures/windows_ci_benchmark2.txt");
    let diff = diff_texts("mac.txt", old, "win.txt", new);
    assert!(diff.diagnostics.iter().any(|d| d.kind == DiagnosticKind::EnvironmentMismatch));
    assert!(diff.diagnostics.iter().any(|d| d.kind == DiagnosticKind::NoRepeats));
}

#[test]
fn cli_single_report_is_one_page_and_starts_with_top3() {
    for fixture in [
        "macos_ci_benchmark3.txt",
        "windows_ci_benchmark2.txt",
        "linux_cloud_benchmark1.txt",
        "synthetic_multi_ablation.txt",
    ] {
        let out = Command::new(bin_path()).arg(fixture_path(fixture)).output().expect("run speed-report");
        assert!(out.status.success(), "{fixture} failed: {}", String::from_utf8_lossy(&out.stderr));
        let stdout = String::from_utf8(out.stdout).unwrap();

        let top3_pos = stdout.find("TOP 3 MOST EXPENSIVE PARTS").expect("missing TOP 3 section");
        let whole_pos = stdout.find("WHOLE FRAME").expect("missing WHOLE FRAME section");
        assert!(top3_pos < whole_pos, "{fixture}: TOP 3 must appear before WHOLE FRAME\n{stdout}");
        assert!(stdout.contains("16.7ms") && stdout.contains("33.3ms"), "{fixture}: missing budget columns\n{stdout}");

        // One-page check: single-resolution real CI reports should be compact (<= 45 lines).
        let line_count = stdout.lines().count();
        if fixture != "synthetic_multi_ablation.txt" {
            assert!(line_count <= 45, "{fixture} exceeded one page ({line_count} lines):\n{stdout}");
        } else {
            assert!(line_count <= 65, "{fixture} too long ({line_count} lines):\n{stdout}");
            assert!(stdout.contains("ISOLATED SUBSYSTEMS"), "{fixture} missing isolated subsystems:\n{stdout}");
        }
    }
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

    // 4. Error paths return non-zero
    let no_args = Command::new(bin_path()).output().unwrap();
    assert!(!no_args.status.success());

    let bad_file = Command::new(bin_path()).arg("/nonexistent/speed_report_missing.txt").output().unwrap();
    assert!(!bad_file.status.success());
}
