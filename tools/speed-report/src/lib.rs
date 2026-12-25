//! Standalone parser, analyzer, diagnostics engine, and diff tool for `eng-view --benchmark` reports.

#![forbid(unsafe_code)]

pub mod analysis;
pub mod diff;
pub mod model;
pub mod parser;
pub mod render;

pub use analysis::{analyze, median, ols_slope_and_r, repeat_spread, share_30_pct, share_60_pct};
pub use diff::diff_reports;
pub use model::{
    BUDGET_30_MS, BUDGET_60_MS, BenchmarkRun, BudgetVerdict, CameraSample, CameraSummary, ConfigKey, CostSource,
    Diagnostic, DiagnosticKind, DiffReport, DiffRow, DiffVerdict, ExtraEntry, ExtraEntryKind, ExtraSection, FrameStats,
    GpuBreakdown, MissingItem, ParsedDocument, PictureInfo, ResolutionSummary, RunMeta, SceneStats, ScreenInfo,
    Severity, SingleReport, SubsystemCost,
};
pub use parser::parse_document;
pub use render::{render_diff, render_single};

/// Convenience entry point: parse and analyze a single benchmark text blob.
pub fn analyze_text(input: &str) -> SingleReport {
    let doc = parse_document(input);
    analyze(&doc)
}

/// Convenience entry point: parse, analyze, and diff two benchmark text blobs.
pub fn diff_texts(old_label: &str, old_text: &str, new_label: &str, new_text: &str) -> DiffReport {
    let old = analyze_text(old_text);
    let new = analyze_text(new_text);
    diff_reports(old_label, &old, new_label, &new)
}
