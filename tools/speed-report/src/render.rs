//! Compact one-page text renderer for single-run reports and two-file diffs.

use crate::model::{
    ConfigKey, CostMetric, CostSource, DiffReport, DiffRow, DiffVerdict, ExtraDrift, PhysicsSummary, Severity,
    SingleReport, SubsystemCost,
};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Options controlling single-report text rendering.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderOptions {
    /// When `false` (default), show only the chosen primary `(scene, size, quality)` to fit cleanly on one page.
    /// When `true` (`--all`), show every scene, size, and quality level present in the report.
    pub show_all: bool,
}

/// Renders a single-file benchmark analysis as a crisp one-page text report (primary scene/size by default).
pub fn render_single(source_label: &str, report: &SingleReport) -> String {
    render_single_with_options(source_label, report, RenderOptions::default())
}

/// Renders a single-file benchmark analysis with explicit [`RenderOptions`].
pub fn render_single_with_options(source_label: &str, report: &SingleReport, options: RenderOptions) -> String {
    let mut out = String::with_capacity(2048);
    let primary = report.top_config.as_ref();
    let multi_scene = report.scenes.len() > 1;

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
    let scene_summary = if report.scenes.is_empty() {
        report.meta.scene.as_deref().unwrap_or("unknown").to_owned()
    } else if report.scenes.len() == 1 {
        report.scenes[0].clone()
    } else {
        report.scenes.iter().map(|s| s.strip_suffix(", real simulation").unwrap_or(s)).collect::<Vec<_>>().join(", ")
    };
    let scene_word = if report.scenes.len() > 1 { "scenes" } else { "scene" };
    writeln!(
        out,
        "  runs: {} total ({} baseline, {} part-off) | {scene_word}: {scene_summary}",
        report.total_runs, report.baseline_runs, report.ablation_runs,
    )
    .unwrap();

    // 2. TOP 3 MOST EXPENSIVE PARTS (starts the report, strictly from one consistent (scene, size, quality)).
    writeln!(out).unwrap();
    let top_scope = primary.map(ConfigKey::scene_size_quality_label);
    if report.top_expensive.is_empty() {
        writeln!(out, "TOP 3 MOST EXPENSIVE PARTS").unwrap();
        writeln!(out, "  (none readable — see MISSING below)").unwrap();
    } else if report.top_is_camera_fallback {
        match &top_scope {
            Some(scope) => {
                writeln!(out, "TOP 3 MOST EXPENSIVE PARTS ({scope}; no GPU pass timer or part-off — slowest cameras)")
                    .unwrap();
            }
            None => {
                writeln!(
                    out,
                    "TOP 3 MOST EXPENSIVE PARTS (no GPU pass timer or part-off runs; showing slowest cameras)"
                )
                .unwrap();
            }
        }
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
                metric_tag(item.metric),
                note,
            )
            .unwrap();
        }
    } else {
        match &top_scope {
            Some(scope) => writeln!(out, "TOP 3 MOST EXPENSIVE PARTS ({scope})").unwrap(),
            None => writeln!(out, "TOP 3 MOST EXPENSIVE PARTS").unwrap(),
        }
        for (i, item) in report.top_expensive.iter().enumerate() {
            let src = source_and_metric_tag(item.source, item.metric);
            let mut extra_notes = Vec::new();
            if item.too_close_to_tell {
                if let Some(u) = item.uncertainty_ms {
                    extra_notes.push(format!("too close to tell; <= {}ms drift", fmt_uncertainty(u, item.metric)));
                } else {
                    extra_notes.push("too close to tell".to_owned());
                }
            } else if let Some(u) = item.uncertainty_ms {
                extra_notes.push(format!("±{}ms drift", fmt_uncertainty(u, item.metric)));
            }
            if let Some(n) = &item.note
                && item.source == CostSource::GpuPass
            {
                extra_notes.push(n.clone());
            }
            let suffix = if extra_notes.is_empty() { String::new() } else { format!(" ({})", extra_notes.join("; ")) };
            writeln!(
                out,
                "  {}. {:<38} {:>7.2} ms  ({:>5.1}% of 16.7ms | {:>5.1}% of 33.3ms)  [{}]{}",
                i + 1,
                item.name,
                item.cost_ms,
                item.share_60_pct,
                item.share_30_pct,
                src,
                suffix,
            )
            .unwrap();
        }
    }

    // 3. DIAGNOSTICS (VSync, thermal drift, validity caveats — always shown in full).
    writeln!(out).unwrap();
    if report.diagnostics.is_empty() {
        writeln!(out, "DIAGNOSTICS: ok (no VSync cap, thermal drift, or validity caveats detected)").unwrap();
    } else {
        writeln!(out, "DIAGNOSTICS").unwrap();
        for diag in &report.diagnostics {
            writeln!(out, "  {} {}: {}", severity_badge(diag.severity), diag.title, diag.detail).unwrap();
        }
    }

    // 4. WHOLE FRAME TABLE BY SCENE / RESOLUTION / SIZE.
    let shown_resolutions: Vec<_> =
        report.resolutions.iter().filter(|r| options.show_all || primary.is_none_or(|p| r.config == *p)).collect();
    let hidden_resolutions: Vec<_> = if options.show_all {
        Vec::new()
    } else {
        report.resolutions.iter().filter(|r| primary.is_some_and(|p| r.config != *p)).collect()
    };

    writeln!(out).unwrap();
    writeln!(out, "WHOLE FRAME (baseline; budgets: 16.7ms = 60fps, 33.3ms = 30fps)").unwrap();
    if shown_resolutions.is_empty() {
        writeln!(out, "  (no whole-frame measurements found)").unwrap();
    } else {
        let label_w = shown_resolutions.iter().map(|r| r.label.len()).max().unwrap_or(28).clamp(28, 60);
        writeln!(
            out,
            "  {:<width$} {:>4} {:>8} {:>8} {:>8} {:>8} {:>10}",
            "Scene / Size / Camera",
            "Runs",
            "p50 ms",
            "p99 ms",
            "%16.7ms",
            "%33.3ms",
            "Spread",
            width = label_w
        )
        .unwrap();
        for res in &shown_resolutions {
            let p50 = opt_f64_1(res.overall_p50_ms);
            let p99 = opt_f64_1(res.overall_p99_ms);
            let s60 = opt_pct(res.overall_share_60_pct);
            let s30 = opt_pct(res.overall_share_30_pct);
            writeln!(
                out,
                "  {:<width$} {:>4} {:>8} {:>8} {:>8} {:>8} {:>10}",
                res.label,
                res.baseline_runs,
                p50,
                p99,
                s60,
                s30,
                "median",
                width = label_w
            )
            .unwrap();
            for cam in &res.cameras {
                if cam.p50_ms.is_none()
                    && let Some(reason) = &cam.invalid_reason
                {
                    writeln!(out, "    {:<width$} {:>4}  NOT VALID ({reason})", cam.camera, 0, width = label_w - 2)
                        .unwrap();
                    continue;
                }
                if let Some(reason) = &cam.unmeasured_reason {
                    writeln!(
                        out,
                        "    {:<width$} {:>4}  UNMEASURED ({reason})",
                        cam.camera,
                        cam.repeats,
                        width = label_w - 2
                    )
                    .unwrap();
                    continue;
                }
                let mut sp = cam.p50_spread_ms.map(|v| format!("{v:.1} ms")).unwrap_or_else(|| "-".to_owned());
                if cam.excluded_invalid > 0 {
                    sp.push_str(&format!(" ({} NOT VALID excluded)", cam.excluded_invalid));
                }
                writeln!(
                    out,
                    "    {:<width$} {:>4} {:>8} {:>8} {:>8} {:>8} {:>10}",
                    cam.camera,
                    cam.repeats,
                    opt_f64_1(cam.p50_ms),
                    opt_f64_1(cam.p99_ms),
                    opt_pct(cam.share_60_pct),
                    opt_pct(cam.share_30_pct),
                    sp,
                    width = label_w - 2
                )
                .unwrap();
            }
        }
    }

    // 5. ISOLATED SUBSYSTEM COSTS (grouped cleanly per ConfigKey with `"like the first again"` drift beside each table).
    let shown_isolated: Vec<&SubsystemCost> = report
        .isolated_subsystems
        .iter()
        .filter(|item| options.show_all || primary.is_none_or(|p| item.config == *p))
        .collect();
    if !shown_isolated.is_empty() {
        let config_order: Vec<&ConfigKey> = report.resolutions.iter().map(|r| &r.config).collect();
        render_isolated_section(&mut out, &shown_isolated, &report.extra_drifts, &config_order, multi_scene);
    }

    // 6. GPU PASS BREAKDOWN (from gputime.rs when present — primary config only by default so it stays one page!).
    let shown_gpu: Vec<&SubsystemCost> =
        report.gpu_passes.iter().filter(|item| options.show_all || primary.is_none_or(|p| item.config == *p)).collect();
    if !shown_gpu.is_empty() {
        writeln!(out).unwrap();
        if !options.show_all
            && let Some(scope) = &top_scope
        {
            writeln!(out, "GPU PASSES ({scope}; median across timed cameras)").unwrap();
        } else {
            writeln!(out, "GPU PASSES (median across timed cameras)").unwrap();
        }
        let cfg_w = shown_gpu.iter().map(|i| i.config_label.len()).max().unwrap_or(17).max(17);
        writeln!(out, "  {:<40} {:<cfg_w$} {:>8} {:>8} {:>8}  Note", "Pass", "Config", "Cost ms", "%16.7ms", "%33.3ms")
            .unwrap();
        for item in &shown_gpu {
            let note = item.note.clone().unwrap_or_else(|| {
                item.peak_camera
                    .as_deref()
                    .zip(item.peak_ms)
                    .map(|(c, m)| format!("peak {c} {m:.2}ms"))
                    .unwrap_or_default()
            });
            writeln!(
                out,
                "  {:<40} {:<cfg_w$} {:>8.2} {:>7.1}% {:>7.1}%  {}",
                item.name, item.config_label, item.cost_ms, item.share_60_pct, item.share_30_pct, note,
            )
            .unwrap();
        }
    }

    // 7. PHYSICS SECTION (`physics, on 1 of N processor cores...`).
    if let Some(phys) = &report.physics {
        render_physics_section(&mut out, phys);
    }

    // 8. MISSING / INCOMPLETE SECTIONS.
    if !report.missing.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "MISSING / INCOMPLETE ({})", report.missing.len()).unwrap();
        for item in &report.missing {
            writeln!(out, "  - [{}] {}", item.scope, item.detail).unwrap();
        }
    }

    // 9. Compact hint when extra scenes/sizes were omitted to fit one page.
    if !hidden_resolutions.is_empty() {
        let hidden_names: Vec<&str> = hidden_resolutions.iter().map(|r| r.label.as_str()).collect();
        let scope_txt = top_scope.as_deref().unwrap_or("primary");
        writeln!(out).unwrap();
        writeln!(
            out,
            "NOTE: showing primary config ({scope_txt}); {} other config{} hidden ({}). Pass --all to show all.",
            hidden_resolutions.len(),
            plural(hidden_resolutions.len()),
            hidden_names.join(", "),
        )
        .unwrap();
    }

    out
}

fn render_isolated_section(
    out: &mut String,
    items: &[&SubsystemCost],
    extra_drifts: &[ExtraDrift],
    config_order: &[&ConfigKey],
    multi_scene: bool,
) {
    // Group items by ConfigKey in resolution/document order, preserving descending-cost order within each group.
    let mut grouped: BTreeMap<ConfigKey, Vec<&SubsystemCost>> = BTreeMap::new();
    for &item in items {
        grouped.entry(item.config.clone()).or_default().push(item);
    }
    let mut group_order: Vec<ConfigKey> = Vec::new();
    for &cfg in config_order {
        if grouped.contains_key(cfg) && !group_order.contains(cfg) {
            group_order.push(cfg.clone());
        }
    }
    for cfg in grouped.keys() {
        if !group_order.contains(cfg) {
            group_order.push(cfg.clone());
        }
    }

    let drift_map: BTreeMap<&ConfigKey, &ExtraDrift> = extra_drifts.iter().map(|d| (&d.config, d)).collect();

    for cfg in &group_order {
        let rows = &grouped[cfg];
        let scope = if multi_scene || cfg.scene != "unknown" {
            cfg.scene_size_quality_label()
        } else {
            cfg.size_quality_label()
        };
        let drift_suffix = drift_map.get(cfg).map(|d| format_drift_banner(d)).unwrap_or_default();

        writeln!(out).unwrap();
        writeln!(out, "ISOLATED SUBSYSTEMS ({scope}{drift_suffix})").unwrap();
        writeln!(
            out,
            "  {:<36} {:>8} {:>8} {:>8} {:>8}  Basis / Uncertainty",
            "Subsystem", "Cost ms", "%16.7ms", "%33.3ms", "%Base"
        )
        .unwrap();
        for item in rows {
            let mut basis = match item.source {
                CostSource::Ablation => {
                    if let Some(note) = &item.note {
                        note.clone()
                    } else {
                        let peak = item
                            .peak_camera
                            .as_deref()
                            .zip(item.peak_ms)
                            .map(|(c, m)| format!(", peak {c} {m:.1}ms"))
                            .unwrap_or_default();
                        format!(
                            "off: {} ({}, {} cam{}){peak}",
                            item.name,
                            metric_tag(item.metric),
                            item.camera_count,
                            plural(item.camera_count)
                        )
                    }
                }
                CostSource::SeaOff => {
                    format!("bench.rs sea-off ({} cam{})", item.camera_count, plural(item.camera_count))
                }
                _ => source_tag(item.source).to_owned(),
            };
            if item.too_close_to_tell {
                if let Some(u) = item.uncertainty_ms {
                    basis.push_str(&format!(" | too close to tell (<= {}ms drift)", fmt_uncertainty(u, item.metric)));
                } else {
                    basis.push_str(" | too close to tell");
                }
            } else if let Some(u) = item.uncertainty_ms {
                basis.push_str(&format!(" | ±{}ms drift", fmt_uncertainty(u, item.metric)));
            }
            writeln!(
                out,
                "  {:<36} {:>8.2} {:>7.1}% {:>7.1}% {:>8}  {}",
                item.name,
                item.cost_ms,
                item.share_60_pct,
                item.share_30_pct,
                opt_pct(item.share_frame_pct),
                basis,
            )
            .unwrap();
        }
    }
}

fn format_drift_banner(drift: &ExtraDrift) -> String {
    let mut parts = Vec::new();
    if let Some(g) = drift.gpu_drift_ms {
        parts.push(format!("{g:+.2} ms gpu"));
    }
    if let Some(f) = drift.frame_drift_ms {
        parts.push(format!("{f:+.1} ms frame"));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" | repeat drift (like the first again): {}", parts.join(", "))
    }
}

fn render_physics_section(out: &mut String, phys: &PhysicsSummary) {
    writeln!(out).unwrap();
    let cores_txt = match (phys.cores_used, phys.cores_total) {
        (Some(u), Some(t)) => format!("{u} of {t} cores"),
        (Some(u), None) => format!("{u} core{}", plural(u as usize)),
        _ => "processor".to_owned(),
    };
    let budget_ms = phys.step_budget_ms.unwrap_or(crate::model::BUDGET_60_MS);
    let hz_txt = phys.steps_per_second.map(|hz| format!(" at {hz:.0} Hz")).unwrap_or_default();
    writeln!(out, "PHYSICS ({cores_txt} | step budget: {budget_ms:.1}ms{hz_txt})").unwrap();

    if phys.rows.is_empty() {
        writeln!(out, "  (no physics rows recorded)").unwrap();
        return;
    }

    let name_w = phys.rows.iter().map(|r| r.name.len()).max().unwrap_or(28).clamp(28, 68);
    writeln!(
        out,
        "  {:<name_w$} {:>7} {:>7} {:>8} {:>7} {:>8}  Status",
        "Case", "p50 ms", "p95 ms", "worst ms", "Steps", "%Budget"
    )
    .unwrap();
    for row in &phys.rows {
        if let Some(reason) = &row.unmeasured_reason {
            writeln!(out, "  {:<name_w$}  NOT MEASURED ({reason})", row.name).unwrap();
            continue;
        }
        let steps_s = row.steps.map(|s| s.to_string()).unwrap_or_else(|| "-".to_owned());
        let status_s = row.status.as_deref().unwrap_or("-");
        writeln!(
            out,
            "  {:<name_w$} {:>7} {:>7} {:>8} {:>7} {:>8}  {}",
            row.name,
            opt_f64_2(row.median_ms),
            opt_f64_2(row.p95_ms),
            opt_f64_2(row.worst_ms),
            steps_s,
            opt_pct(row.share_budget_pct),
            status_s,
        )
        .unwrap();
    }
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

    // Physics diff.
    if !diff.physics.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "PHYSICS DIFF").unwrap();
        render_diff_table(&mut out, &diff.physics, 2);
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

fn metric_tag(metric: CostMetric) -> &'static str {
    match metric {
        CostMetric::GpuCard => "gpu",
        CostMetric::WholeFrame => "frame",
    }
}

fn source_and_metric_tag(src: CostSource, metric: CostMetric) -> String {
    match src {
        CostSource::Ablation => format!("part-off, {}", metric_tag(metric)),
        CostSource::SeaOff => "sea-off, gpu".to_owned(),
        CostSource::GpuPass => "GPU pass".to_owned(),
        CostSource::CameraFallback => format!("camera, {}", metric_tag(metric)),
    }
}

fn fmt_uncertainty(u: f64, metric: CostMetric) -> String {
    match metric {
        CostMetric::GpuCard => format!("{u:.2}"),
        CostMetric::WholeFrame => format!("{u:.1}"),
    }
}

fn short_commit(c: &str) -> &str {
    if c.len() > 12 { &c[..12] } else { c }
}

fn opt_f64_1(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "-".to_owned())
}

fn opt_f64_2(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.2}")).unwrap_or_else(|| "-".to_owned())
}

fn opt_pct(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.1}%")).unwrap_or_else(|| "-".to_owned())
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
