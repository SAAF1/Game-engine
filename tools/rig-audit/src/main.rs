//! CLI for auditing GLB and `.model.ron` assets for structural, geometry, skin/rig, morph, animation, and LOD defects.
//!
//! Usage:
//!   cargo run -- [--root <workspace>] [--path <dir_or_file>] [--forbid-embedded-images] [--json] [--check]

#![forbid(unsafe_code)]

use rig_audit::audit::{audit_paths, format_text_report};
use rig_audit::checks::AuditPolicy;
use std::path::PathBuf;
use std::process::ExitCode;

fn default_repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn main() -> ExitCode {
    let mut root = default_repo_root();
    let mut explicit_paths: Vec<PathBuf> = Vec::new();
    let mut policy = AuditPolicy::default();
    let mut json = false;
    let mut check = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" => {
                let Some(val) = args.next() else {
                    eprintln!("error: --root requires a path");
                    return ExitCode::from(2);
                };
                root = PathBuf::from(val);
            }
            "--path" | "--file" => {
                let Some(val) = args.next() else {
                    eprintln!("error: {arg} requires a path");
                    return ExitCode::from(2);
                };
                explicit_paths.push(PathBuf::from(val));
            }
            "--forbid-embedded-images" => policy.forbid_embedded_images = true,
            "--json" => json = true,
            "--check" => check = true,
            "--help" | "-h" => {
                println!(
                    "Usage: rig-audit [--root <workspace>] [--path <dir_or_file>] [--forbid-embedded-images] [--json] [--check]\n\
                     \n\
                     Audits GLB and `.model.ron` files for structural, geometry, skin/rig, morph-target,\n\
                     animation, and LOD integrity."
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("error: unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    let scan_roots = if explicit_paths.is_empty() {
        let mut defaults = vec![root.join("assets")];
        let tools_dir = root.join("tools");
        if let Ok(entries) = std::fs::read_dir(&tools_dir) {
            let mut extra: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("props"))
                })
                .map(|p| p.join("out"))
                .filter(|p| p.exists())
                .collect();
            extra.sort();
            defaults.extend(extra);
        }
        defaults
    } else {
        explicit_paths
    };

    let report = match audit_paths(&root, &scan_roots, policy) {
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

    if check && report.has_errors() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
