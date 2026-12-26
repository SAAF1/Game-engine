//! CLI for auditing simulation crates for cross-CPU determinism hazards.
//!
//! Usage:
//!   cargo run -- [--root <workspace>] [--crates c1,c2,...] [--json] [--check]

#![forbid(unsafe_code)]

use determinism_audit::audit::{DEFAULT_SIM_CRATES, audit_workspace, format_text_report};
use std::path::PathBuf;
use std::process::ExitCode;

fn default_workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn main() -> ExitCode {
    let mut root = default_workspace_root();
    let mut crates: Vec<String> = DEFAULT_SIM_CRATES.iter().map(|s| (*s).to_string()).collect();
    let mut json = false;
    let mut check = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" => {
                let Some(val) = args.next() else {
                    eprintln!("error: --root requires a path argument");
                    return ExitCode::from(2);
                };
                root = PathBuf::from(val);
            }
            "--crates" => {
                let Some(val) = args.next() else {
                    eprintln!("error: --crates requires a comma-separated list");
                    return ExitCode::from(2);
                };
                crates = val.split(',').map(str::trim).filter(|s| !s.is_empty()).map(ToOwned::to_owned).collect();
            }
            "--json" => json = true,
            "--check" => check = true,
            "--help" | "-h" => {
                println!(
                    "Usage: determinism-audit [--root <workspace>] [--crates c1,c2,...] [--json] [--check]\n\
                     \n\
                     Audits simulation crates for OS-libm transcendentals, glam std trig, HashMap/HashSet,\n\
                     wall-clock/entropy sources, and hardware FMA (`mul_add`)."
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("error: unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    let report = match audit_workspace(&root, &crates) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: audit failed: {e}");
            return ExitCode::from(2);
        }
    };

    if json {
        match serde_json::to_string_pretty(&report) {
            Ok(text) => println!("{text}"),
            Err(e) => {
                eprintln!("error: JSON serialization failed: {e}");
                return ExitCode::from(2);
            }
        }
    } else {
        print!("{}", format_text_report(&report));
    }

    if check && report.has_errors() { ExitCode::from(1) } else { ExitCode::SUCCESS }
}
