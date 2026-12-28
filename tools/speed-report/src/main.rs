//! CLI entry point for `speed-report`.
//!
//! Usage:
//!   speed-report <run.txt> [--all] [--json]
//!   speed-report <old.txt> <new.txt> [--json]

#![forbid(unsafe_code)]

use speed_report::{RenderOptions, analyze_text, diff_reports, render_diff, render_single_with_options};
use std::io::Read as _;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "\
speed-report — parse, diagnose, summarize, and diff eng-view benchmark reports

USAGE:
  speed-report <run.txt> [--all] [--json]
  speed-report <old.txt> <new.txt> [--json]
  speed-report - [--all] [--json]          (read a single report from stdin)

OPTIONS:
  --all        Show all scenes, sizes, and quality levels (default shows the primary scene/size on one page)
  --json       Emit structured JSON instead of the one-page text table
  -h, --help   Print this help text
  -V, --version Print version
";

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut json = false;
    let mut show_all = false;
    let mut files: Vec<String> = Vec::new();
    let mut after_double_dash = false;

    for arg in args {
        if !after_double_dash {
            match arg.as_str() {
                "-h" | "--help" => {
                    print!("{USAGE}");
                    return Ok(());
                }
                "-V" | "--version" => {
                    println!("speed-report {}", env!("CARGO_PKG_VERSION"));
                    return Ok(());
                }
                "--json" => {
                    json = true;
                    continue;
                }
                "--all" => {
                    show_all = true;
                    continue;
                }
                "--" => {
                    after_double_dash = true;
                    continue;
                }
                s if s.starts_with('-') && s.len() > 1 => {
                    return Err(format!("unknown option `{s}`\n\n{USAGE}"));
                }
                _ => {}
            }
        }
        files.push(arg);
    }

    match files.as_slice() {
        [single] => {
            let text = read_input(single)?;
            let label = display_label(single);
            let report = analyze_text(&text);
            if json {
                let out = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
                println!("{out}");
            } else {
                print!("{}", render_single_with_options(&label, &report, RenderOptions { show_all }));
            }
            Ok(())
        }
        [old_path, new_path] => {
            if old_path == "-" && new_path == "-" {
                return Err("cannot read both old and new reports from stdin (`-`)".to_owned());
            }
            let old_text = read_input(old_path)?;
            let new_text = read_input(new_path)?;
            let old_label = display_label(old_path);
            let new_label = display_label(new_path);
            let old_report = analyze_text(&old_text);
            let new_report = analyze_text(&new_text);
            let diff = diff_reports(old_label, &old_report, new_label, &new_report);
            if json {
                let out = serde_json::to_string_pretty(&diff).map_err(|e| e.to_string())?;
                println!("{out}");
            } else {
                print!("{}", render_diff(&diff));
            }
            Ok(())
        }
        [] => Err(format!("missing input file\n\n{USAGE}")),
        _ => Err(format!("expected 1 or 2 input files, got {}\n\n{USAGE}", files.len())),
    }
}

fn read_input(spec: &str) -> Result<String, String> {
    if spec == "-" {
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf).map_err(|e| format!("failed to read stdin: {e}"))?;
        return Ok(buf);
    }
    std::fs::read_to_string(spec).map_err(|e| format!("failed to read `{spec}`: {e}"))
}

fn display_label(spec: &str) -> String {
    if spec == "-" {
        return "stdin".to_owned();
    }
    Path::new(spec).file_name().and_then(|n| n.to_str()).unwrap_or(spec).to_owned()
}
