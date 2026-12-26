//! Workspace walker and structured audit report generator for simulation crates.

use crate::rules::{Category, Finding, ScanOptions, Severity, check_cargo_toml_glam_libm, scan_rust_source};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// Default simulation crates audited for cross-CPU determinism.
pub const DEFAULT_SIM_CRATES: &[&str] = &["eng-core", "eng-env", "eng-ocean", "eng-physics", "eng-sim", "eng-audio"];

/// Complete structured output of an audit run.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditReport {
    pub workspace_root: String,
    pub crates_audited: Vec<String>,
    pub files_scanned: usize,
    pub workspace_glam_has_libm: bool,
    pub findings: Vec<Finding>,
    pub counts_by_crate: BTreeMap<String, usize>,
    pub counts_by_category: BTreeMap<String, usize>,
    pub error_count: usize,
    pub warning_count: usize,
}

impl AuditReport {
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }

    pub fn has_errors(&self) -> bool {
        self.error_count > 0
    }
}

/// Audits `workspace_root` across `crate_names` (scanning `crates/<name>/src/**/*.rs` plus `Cargo.toml` manifests).
pub fn audit_workspace(workspace_root: &Path, crate_names: &[String]) -> io::Result<AuditReport> {
    let mut findings = Vec::new();
    let mut files_scanned = 0usize;

    // 1. Inspect root Cargo.toml for `[workspace.dependencies] glam` `"libm"` feature.
    let root_toml_path = workspace_root.join("Cargo.toml");
    let mut workspace_glam_has_libm = false;
    if root_toml_path.exists() {
        let text = std::fs::read_to_string(&root_toml_path)?;
        let (_declared, has_libm, finding) = check_cargo_toml_glam_libm("workspace", "Cargo.toml", &text);
        workspace_glam_has_libm = has_libm;
        if let Some(f) = finding {
            findings.push(f);
        }
    }

    // 2. Audit each requested crate in deterministic order.
    for crate_name in crate_names {
        let crate_dir = workspace_root.join("crates").join(crate_name);
        let crate_toml_path = crate_dir.join("Cargo.toml");
        let mut crate_glam_has_libm = workspace_glam_has_libm;
        if crate_toml_path.exists() {
            let text = std::fs::read_to_string(&crate_toml_path)?;
            let rel = format!("crates/{crate_name}/Cargo.toml");
            let (declared, has_libm, finding) = check_cargo_toml_glam_libm(crate_name, &rel, &text);
            if declared {
                crate_glam_has_libm = has_libm;
            }
            if let Some(f) = finding {
                findings.push(f);
            }
        }

        let src_dir = crate_dir.join("src");
        if !src_dir.exists() {
            continue;
        }
        let rs_files = collect_rust_files(&src_dir)?;
        let options = ScanOptions { glam_libm_enabled: crate_glam_has_libm };

        for path in rs_files {
            files_scanned += 1;
            let text = std::fs::read_to_string(&path)?;
            let rel = path.strip_prefix(workspace_root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            findings.extend(scan_rust_source(crate_name, &rel, &text, options));
        }
    }

    // Deterministic ordering by (file, line, col, category).
    findings.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.col.cmp(&b.col))
            .then_with(|| a.category.cmp(&b.category))
    });

    let mut counts_by_crate: BTreeMap<String, usize> = BTreeMap::new();
    for c in crate_names {
        counts_by_crate.insert(c.clone(), 0);
    }
    let mut counts_by_category: BTreeMap<String, usize> = BTreeMap::new();
    let mut error_count = 0usize;
    let mut warning_count = 0usize;

    for f in &findings {
        *counts_by_crate.entry(f.crate_name.clone()).or_insert(0) += 1;
        *counts_by_category.entry(f.category.as_str().to_string()).or_insert(0) += 1;
        match f.severity {
            Severity::Error => error_count += 1,
            Severity::Warning => warning_count += 1,
        }
    }

    Ok(AuditReport {
        workspace_root: workspace_root.display().to_string(),
        crates_audited: crate_names.to_vec(),
        files_scanned,
        workspace_glam_has_libm,
        findings,
        counts_by_crate,
        counts_by_category,
        error_count,
        warning_count,
    })
}

/// Recursively collects `.rs` files in sorted deterministic order.
fn collect_rust_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut entries: Vec<PathBuf> =
        std::fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?.into_iter().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            out.extend(collect_rust_files(&path)?);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    Ok(out)
}

/// Formats a concise human-readable audit report table.
pub fn format_text_report(report: &AuditReport) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "=== Cross-Platform Determinism Audit ===\nWorkspace: {}\nCrates: {}\nFiles scanned: {}\nWorkspace glam `libm` feature: {}\nFindings: {} total ({} errors, {} warnings)\n\n",
        report.workspace_root,
        report.crates_audited.join(", "),
        report.files_scanned,
        if report.workspace_glam_has_libm { "enabled" } else { "MISSING" },
        report.findings.len(),
        report.error_count,
        report.warning_count,
    ));

    out.push_str("--- Findings by Crate ---\n");
    for (k, v) in &report.counts_by_crate {
        out.push_str(&format!("  {k:<16} {v}\n"));
    }

    out.push_str("\n--- Findings by Category ---\n");
    for cat in [
        Category::GlamMissingLibmFeature,
        Category::StdTranscendental,
        Category::GlamStdTrig,
        Category::NonDeterministicCollection,
        Category::WallClockOrEntropy,
        Category::HardwareFma,
    ] {
        let count = report.counts_by_category.get(cat.as_str()).copied().unwrap_or(0);
        out.push_str(&format!("  {:<24} {count}\n", cat.as_str()));
    }

    if !report.findings.is_empty() {
        out.push_str("\n--- Detailed Findings ---\n");
        for f in &report.findings {
            let sev = match f.severity {
                Severity::Error => "ERR ",
                Severity::Warning => "WARN",
            };
            out.push_str(&format!(
                "[{sev}] {}:{}  ({:<22})  {:<20} | {}\n",
                f.file,
                f.line,
                f.category.as_str(),
                f.symbol,
                f.snippet
            ));
        }
    }
    out
}
