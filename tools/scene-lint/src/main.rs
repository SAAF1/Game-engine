#![forbid(unsafe_code)]

use scene_lint::{LintOptions, lint_repo};
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> &'static str {
    "Usage: scene-lint [--shaders] [--assets] [--root <DIR>] [--strict] [--json]\n\
     \n\
     Options:\n\
       --shaders       Run WGSL/WESL shader static safety checks\n\
       --assets        Run scenario, sea, look, sky, model, surface & CREDITS checks\n\
       --root <DIR>    Repository root to scan (default: current directory)\n\
       --strict        Exit non-zero on warnings as well as errors\n\
       --json          Emit report as JSON\n\
       -h, --help      Print this help message"
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut shaders = false;
    let mut assets = false;
    let mut strict = false;
    let mut as_json = false;
    let mut root = PathBuf::from(".");

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--shaders" => shaders = true,
            "--assets" => assets = true,
            "--strict" => strict = true,
            "--json" => as_json = true,
            "--root" => {
                let Some(dir) = args.next() else {
                    eprintln!("error: --root requires a directory argument");
                    return ExitCode::from(2);
                };
                root = PathBuf::from(dir);
            }
            "-h" | "--help" => {
                println!("{}", usage());
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("error: unknown argument `{other}`\n{}", usage());
                return ExitCode::from(2);
            }
        }
    }

    let options = if !shaders && !assets { LintOptions::default() } else { LintOptions { shaders, assets } };

    let report = lint_repo(&root, options);
    if as_json {
        match serde_json::to_string_pretty(&report) {
            Ok(json) => println!("{json}"),
            Err(err) => {
                eprintln!("error: failed to serialize report: {err}");
                return ExitCode::from(2);
            }
        }
    } else {
        for finding in &report.findings {
            println!(
                "{}:{}: {} [{}]: {}",
                finding.file.display(),
                finding.line,
                finding.severity,
                finding.rule,
                finding.message
            );
        }
        println!(
            "Checked {} file(s): {} error(s), {} warning(s)",
            report.files_checked,
            report.error_count(),
            report.warning_count()
        );
    }

    if report.error_count() > 0 || (strict && report.warning_count() > 0) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
