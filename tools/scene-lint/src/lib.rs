#![forbid(unsafe_code)]

//! Static safety linter for WGSL/WESL shaders, RON/JSON scenarios, sea states,
//! skies, models, surfaces, and `assets/CREDITS.md` coverage.

pub mod assets;
pub mod wgsl;

use serde::Serialize;
use std::path::{Path, PathBuf};

/// Severity of a lint diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
    Error,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Warning => f.write_str("warning"),
            Self::Error => f.write_str("error"),
        }
    }
}

/// One static-lint diagnostic anchored to a file and 1-based line number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub rule: &'static str,
    pub severity: Severity,
    pub file: PathBuf,
    pub line: usize,
    pub message: String,
}

impl Finding {
    pub fn error(rule: &'static str, file: impl Into<PathBuf>, line: usize, message: impl Into<String>) -> Self {
        Self { rule, severity: Severity::Error, file: file.into(), line, message: message.into() }
    }

    pub fn warning(rule: &'static str, file: impl Into<PathBuf>, line: usize, message: impl Into<String>) -> Self {
        Self { rule, severity: Severity::Warning, file: file.into(), line, message: message.into() }
    }
}

/// Aggregated lint output across shaders and/or assets.
#[derive(Clone, Debug, Default, Serialize)]
pub struct LintReport {
    pub files_checked: usize,
    pub findings: Vec<Finding>,
}

impl LintReport {
    pub fn error_count(&self) -> usize {
        self.findings.iter().filter(|f| f.severity == Severity::Error).count()
    }

    pub fn warning_count(&self) -> usize {
        self.findings.iter().filter(|f| f.severity == Severity::Warning).count()
    }

    pub fn extend(&mut self, other: LintReport) {
        self.files_checked += other.files_checked;
        self.findings.extend(other.findings);
    }

    pub fn sort(&mut self) {
        self.findings.sort_by(|a, b| {
            (&a.file, a.line, b.severity, a.rule, &a.message).cmp(&(&b.file, b.line, a.severity, b.rule, &b.message))
        });
    }
}

/// Options selecting which lint suites to run.
#[derive(Clone, Copy, Debug)]
pub struct LintOptions {
    pub shaders: bool,
    pub assets: bool,
}

impl Default for LintOptions {
    fn default() -> Self {
        Self { shaders: true, assets: true }
    }
}

/// Runs the selected lint suites against a repository root directory.
pub fn lint_repo(root: &Path, options: LintOptions) -> LintReport {
    let mut report = LintReport::default();
    if options.shaders {
        report.extend(wgsl::lint_shaders_in_dir(root));
    }
    if options.assets {
        report.extend(assets::lint_assets_in_dir(root));
    }
    report.sort();
    report
}

/// Recursively collects files under `dir`, skipping build artifacts and VCS directories.
pub(crate) fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut items: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    items.sort();
    for path in items {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if path.is_dir() {
            if matches!(name, ".git" | "target" | "node_modules" | "vendor" | "out" | ".venv" | "__pycache__") {
                continue;
            }
            collect_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

/// Formats `path` relative to `root` when possible, using forward slashes.
pub(crate) fn display_rel(root: &Path, path: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}
