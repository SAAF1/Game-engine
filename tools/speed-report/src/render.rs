//! Compact one-page text renderer for single-run reports and two-file diffs.

use crate::model::{CostSource, DiffReport, DiffRow, DiffVerdict, Severity, SingleReport};
use std::fmt::Write as _;

/// Renders a single-file benchmark analysis as a crisp one-page text report.
pub fn render_single(source_label: &str, report: &SingleReport) -> String {
    let mut out = String::with_capacity(2048);

    // 1. Compact machine & run header.
    let gpu = report.meta.graphics.as_deref().unwrap_or("unknown GPU");
    let sys = report.meta.system.as_deref().unwrap_or("unknown OS");
    let commit = report.meta.commit.as_deref().map(short_commit).unwrap_or("unknown");
    writeln!(out, "SPEED REPORT: {source_label}").unwrap();
    let mut meta_bits = vec![format!("gpu: {gpu}"), format!("os: {sys}"), format!("commit: {commit}")];
    if let Some(power) = &report.meta.power {
        meta_bits.push(format!("power: {power}"));
    }
    writeln!(out, "  {}", meta_bits.join(" | ")).unwrap();
    writeln!(
        out,
        "  runs: {} total ({} baseline, {} part-off) | scene: {}",
        report.total_runs,
        report.baseline_runs,
        report.ablation_runs,
        report.meta.scene.as_deref().unwrap_or("unknown"),
    )
    .unwrap();

    // 2. TOP 3 MOST EXPENSIVE PARTS (starts the report!).
    writeln!(out).unwrap();
    if report.top_expensive.is_empty() {
        writeln!(out, "TOP 3 MOST EXPENSIVE PARTS").unwrap();
        writeln!(out, "  (none readable — see MISSING below)").unwrap();
    } else if report.top_is_camera_fallback {
        writeln!(out, "TOP 3 MOST EXPENSIVE PARTS (no GPU pass timer or part-off runs; showing slowest cameras)")
            .unwrap();
        for (i, item) in report.top_expensive.iter().enumerate() {
            let note = item.note.as_deref().map(|n| format!(" ({n})")).unwrap_or_default();
            writeln!(
                out,
                "  {}. {:<34} {:>7.1} ms  ({:>5.1}% of 16.7ms | {:>5.1}% of 33.3ms)  [{}]{}",
                i + 1,
                item.name,
                item.cost_ms,
                item.share_60_pct,
                item.share_30_pct,
                item.config_label,
                note,
            )
            .unwrap();
        }
    } else {
        writeln!(out, "TOP 3 MOST EXPENSIVE PARTS").unwrap();
        for (i, item) in report.top_expensive.iter().enumerate() {
            let src = source_tag(item.source);
            let note = item.note.as_deref().map(|n| format!(" ({n})")).unwrap_or_default();
            writeln!(
                out,
                "  {}. {:<38} {:>7.2} ms  ({:>5.1}% of 16.7ms | {:>5.1}% of 33.3ms)  [{}, {}]{}",
                i + 1,
                item.name,
                item.cost_ms,
                item.share_60_pct,
                item.share_30_pct,
                src,
                item.config_label,
                note,
            )
            .unwrap();
        }
    }

    // 3. DIAGNOSTICS (VSync, thermal drift, validity caveats).
    writeln!(out).unwrap();
    if report.diagnostics.is_empty() {
        writeln!(out, "DIAGNOSTICS: ok (no VSync cap, thermal drift, or validity caveats detected)").unwrap();
    } else {
        writeln!(out, "DIAGNOSTICS").unwrap();
        for diag in &report.diagnostics {
            writeln!(out, "  {} {}: {}", severity_badge(diag.severity), diag.title, diag.detail).unwrap();
        }
    }

    // 4. WHOLE FRAME TABLE BY RESOLUTION / SIZE.
    writeln!(out).unwrap();
    writeln!(out, "WHOLE FRAME (baseline; budgets: 16.7ms = 60fps, 33.3ms = 30fps)").unwrap();
    if report.resolutions.is_empty() {
        writeln!(out, "  (no whole-frame measurements found)").unwrap();
    } else {
        writeln!(
            out,
            "  {:<28} {:>4} {:>8} {:>8} {:>8} {:>8} {:>10}",
            "Size / Camera", "Runs", "p50 ms", "p99 ms", "%16.7ms", "%33.3ms", "Spread"
        )
        .unwrap();
        for res in &report.resolutions {
            let p50 = opt_f64_1(res.overall_p50_ms);
            let p99 = opt_f64_1(res.overall_p99_ms);
            let s60 = opt_pct(res.overall_share_60_pct);
            let s30 = opt_pct(res.overall_share_30_pct);
            writeln!(
                out,
                "  {:<28} {:>4} {:>8} {:>8} {:>8} {:>8} {:>10}",
                res.label, res.baseline_runs, p50, p99, s60, s30, "median"
            )
            .unwrap();
            for cam in &res.cameras {
                if let Some(reason) = &cam.unmeasured_reason {
                    writeln!(out, "    {:<26} {:>4}  UNMEASURED ({reason})", cam.camera, cam.repeats).unwrap();
                    continue;
                }
                let sp = cam.p50_spread_ms.map(|v| format!("{v:.1} ms")).unwrap_or_else(|| "-".to_owned());
                writeln!(
                    out,
                    "    {:<26} {:>4} {:>8} {:>8} {:>8} {:>8} {:>10}",
                    cam.camera,
                    cam.repeats,
                    opt_f64_1(cam.p50_ms),
                    opt_f64_1(cam.p99_ms),
                    opt_pct(cam.share_60_pct),
                    opt_pct(cam.share_30_pct),
                    sp,
                )
                .unwrap();
            }
        }
    }

    // 5. ISOLATED SUBSYSTEM COSTS (part-off ablation runs + bench/extra.rs + bench.rs sea-off pass).
    if !report.isolated_subsystems.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "ISOLATED SUBSYSTEMS (from runs with that part switched off)").unwrap();
        writeln!(
            out,
            "  {:<36} {:<17} {:>8} {:>8} {:>8} {:>8}  Basis",
            "Subsystem", "Size / Quality", "Cost ms", "%16.7ms", "%33.3ms", "%Frame"
        )
        .unwrap();
        for item in &report.isolated_subsystems {
            let basis = match item.source {
                CostSource::Ablation => {
                    if let Some(note) = &item.note {
                        format!("extra: {note}")
                    } else {
                        let peak = item
                            .peak_camera
                            .as_deref()
                            .zip(item.peak_ms)
                            .map(|(c, m)| format!(", peak {c} {m:.1}ms"))
                            .unwrap_or_default();
                        format!("off: {} ({} cam{}){peak}", item.name, item.camera_count, plural(item.camera_count))
                    }
                }
                CostSource::SeaOff => {
                    format!("bench.rs sea-off ({} cam{})", item.camera_count, plural(item.camera_count))
                }
                _ => source_tag(item.source).to_owned(),
            };
            writeln!(
                out,
                "  {:<36} {:<17} {:>8.2} {:>7.1}% {:>7.1}% {:>8}  {}",
                item.name,
                item.config_label,
                item.cost_ms,
                item.share_60_pct,
                item.share_30_pct,
                opt_pct(item.share_frame_pct),
                basis,
            )
            .unwrap();
        }
    }

    // 6. GPU PASS BREAKDOWN (from gputime.rs when present).
    if !report.gpu_passes.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "GPU PASSES (median across timed cameras)").unwrap();
        writeln!(
            out,
            "  {:<40} {:<17} {:>8} {:>8} {:>8}  Note",
            "Pass", "Size / Quality", "Cost ms", "%16.7ms", "%33.3ms"
        )
        .unwrap();
        for item in &report.gpu_passes {
            let note = item.note.clone().unwrap_or_else(|| {
                item.peak_camera
                    .as_deref()
                    .zip(item.peak_ms)
                    .map(|(c, m)| format!("peak {c} {m:.2}ms"))
                    .unwrap_or_default()
            });
            writeln!(
                out,
                "  {:<40} {:<17} {:>8.2} {:>7.1}% {:>7.1}%  {}",
                item.name, item.config_label, item.cost_ms, item.share_60_pct, item.share_30_pct, note,
            )
            .unwrap();
        }
    }

    // 7. MISSING / INCOMPLETE SECTIONS.
    if !report.missing.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "MISSING / INCOMPLETE ({})", report.missing.len()).unwrap();
        for item in &report.missing {
            writeln!(out, "  - [{}] {}", item.scope, item.detail).unwrap();
        }
    }

    out
}

/// Renders a two-file comparison as a compact, noise-gated diff report.
pub fn render_diff(diff: &DiffReport) -> String {
    let mut out = String::with_capacity(2048);

    let old_commit = diff.old_meta.commit.as_deref().map(short_commit).unwrap_or("unknown");
    let new_commit = diff.new_meta.commit.as_deref().map(short_commit).unwrap_or("unknown");
    writeln!(out, "SPEED DIFF: {} -> {}", diff.old_label, diff.new_label).unwrap();
    writeln!(
        out,
        "  commits: {old_commit} -> {new_commit} | gpu: {}",
        diff.new_meta.graphics.as_deref().or(diff.old_meta.graphics.as_deref()).unwrap_or("unknown"),
    )
    .unwrap();

    // Summary line of verdicts across whole-frame p50.
    let faster = diff.whole_frame_p50.iter().filter(|r| r.verdict == DiffVerdict::Faster).count();
    let slower = diff.whole_frame_p50.iter().filter(|r| r.verdict == DiffVerdict::Slower).count();
    let unchanged = diff.whole_frame_p50.iter().filter(|r| r.verdict == DiffVerdict::NoDifference).count();
    writeln!(out, "  summary (p50): {faster} faster, {slower} slower, {unchanged} no difference").unwrap();

    // Diagnostics / caveats.
    if !diff.diagnostics.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "DIAGNOSTICS").unwrap();
        for diag in &diff.diagnostics {
            writeln!(out, "  {} {}: {}", severity_badge(diag.severity), diag.title, diag.detail).unwrap();
        }
    }

    // Whole-frame p50 diff table.
    writeln!(out).unwrap();
    writeln!(out, "WHOLE FRAME p50 DIFF (|delta| <= repeat spread => \"no difference\")").unwrap();
    if diff.whole_frame_p50.is_empty() {
        writeln!(out, "  (no matching resolution/camera pairs to compare)").unwrap();
    } else {
        render_diff_table(&mut out, &diff.whole_frame_p50, 1);
    }

    // Whole-frame p99 diff table (compact, shown whenever p99 rows exist).
    if !diff.whole_frame_p99.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "WHOLE FRAME p99 DIFF (slowest 1%)").unwrap();
        render_diff_table(&mut out, &diff.whole_frame_p99, 1);
    }

    // Isolated subsystems diff.
    if !diff.subsystems.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "ISOLATED SUBSYSTEMS DIFF").unwrap();
        render_diff_table(&mut out, &diff.subsystems, 2);
    }

    // GPU passes diff.
    if !diff.gpu_passes.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "GPU PASSES DIFF").unwrap();
        render_diff_table(&mut out, &diff.gpu_passes, 2);
    }

    if !diff.only_in_old.is_empty() || !diff.only_in_new.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "UNMATCHED ENTRIES").unwrap();
        for item in &diff.only_in_old {
            writeln!(out, "  - only in {}: {item}", diff.old_label).unwrap();
        }
        for item in &diff.only_in_new {
            writeln!(out, "  - only in {}: {item}", diff.new_label).unwrap();
        }
    }

    if !diff.missing_old.is_empty() || !diff.missing_new.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "MISSING / INCOMPLETE").unwrap();
        for item in &diff.missing_old {
            writeln!(out, "  - [{} / {}] {}", diff.old_label, item.scope, item.detail).unwrap();
        }
        for item in &diff.missing_new {
            writeln!(out, "  - [{} / {}] {}", diff.new_label, item.scope, item.detail).unwrap();
        }
    }

    out
}

fn render_diff_table(out: &mut String, rows: &[DiffRow], decimals: usize) {
    writeln!(
        out,
        "  {:<36} {:>8} {:>8} {:>9} {:>8} {:>9}  Verdict",
        "Group / Name", "Old ms", "New ms", "Delta ms", "Delta %", "Spread"
    )
    .unwrap();
    let mut last_group = "";
    for row in rows {
        if row.group != last_group {
            writeln!(out, "  {}", row.group).unwrap();
            last_group = &row.group;
        }
        let old_s = format!("{:.*}", decimals, row.old_ms);
        let new_s = format!("{:.*}", decimals, row.new_ms);
        let delta_s = format!("{:+.*}", decimals, row.delta_ms);
        let pct_s = row.delta_pct.map(|p| format!("{p:+.1}%")).unwrap_or_else(|| "-".to_owned());
        let spread_s =
            row.repeat_spread_ms.map(|s| format!("{:.*} ms", decimals, s)).unwrap_or_else(|| "n/a".to_owned());
        writeln!(
            out,
            "    {:<34} {:>8} {:>8} {:>9} {:>8} {:>9}  {}",
            row.name,
            old_s,
            new_s,
            delta_s,
            pct_s,
            spread_s,
            row.verdict.as_str(),
        )
        .unwrap();
    }
}

fn severity_badge(sev: Severity) -> &'static str {
    match sev {
        Severity::Critical => "[!]",
        Severity::Warning => "[WARN]",
        Severity::Info => "[INFO]",
    }
}

fn source_tag(src: CostSource) -> &'static str {
    match src {
        CostSource::Ablation => "part-off",
        CostSource::SeaOff => "sea-off",
        CostSource::GpuPass => "GPU pass",
        CostSource::CameraFallback => "camera",
    }
}

fn short_commit(c: &str) -> &str {
    if c.len() > 12 { &c[..12] } else { c }
}

fn opt_f64_1(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "-".to_owned())
}

fn opt_pct(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.1}%")).unwrap_or_else(|| "-".to_owned())
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
