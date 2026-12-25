//! Noise-gated diff engine comparing `old.txt` vs `new.txt` against between-repeat spread.

use crate::model::{
    CameraSummary, ConfigKey, CostSource, Diagnostic, DiagnosticKind, DiffReport, DiffRow, DiffVerdict, Severity,
    SingleReport, SubsystemCost,
};
use std::collections::{BTreeMap, BTreeSet};

/// Half of `bench.rs`'s `0.1 ms` formatting step for whole-frame times.
const WHOLE_FRAME_PRECISION_MS: f64 = 0.05;

/// Half of `bench.rs`'s `0.01 ms` formatting step for GPU pass times.
const GPU_PART_PRECISION_MS: f64 = 0.005;

/// Compares two analyzed benchmark reports, reporting any delta within repeat spread as `"no difference"`.
pub fn diff_reports(
    old_label: impl Into<String>,
    old: &SingleReport,
    new_label: impl Into<String>,
    new: &SingleReport,
) -> DiffReport {
    let old_label = old_label.into();
    let new_label = new_label.into();

    let mut old_cams: BTreeMap<(ConfigKey, String), (&str, &CameraSummary)> = BTreeMap::new();
    for res in &old.resolutions {
        for cam in &res.cameras {
            old_cams.insert((res.config.clone(), cam.camera.clone()), (res.label.as_str(), cam));
        }
    }

    let mut new_cams: BTreeMap<(ConfigKey, String), (&str, &CameraSummary)> = BTreeMap::new();
    for res in &new.resolutions {
        for cam in &res.cameras {
            new_cams.insert((res.config.clone(), cam.camera.clone()), (res.label.as_str(), cam));
        }
    }

    let mut all_keys: BTreeSet<(ConfigKey, String)> = BTreeSet::new();
    all_keys.extend(old_cams.keys().cloned());
    all_keys.extend(new_cams.keys().cloned());

    let mut whole_frame_p50 = Vec::new();
    let mut whole_frame_p99 = Vec::new();
    let mut only_in_old = BTreeSet::new();
    let mut only_in_new = BTreeSet::new();
    let mut any_repeats = false;

    for key in all_keys {
        match (old_cams.get(&key), new_cams.get(&key)) {
            (Some(&(group, o)), Some(&(_, n))) => {
                if o.repeats >= 2 || n.repeats >= 2 {
                    any_repeats = true;
                }
                if let (Some(o_p50), Some(n_p50)) = (o.p50_ms, n.p50_ms) {
                    whole_frame_p50.push(make_diff_row(
                        group,
                        &o.camera,
                        o_p50,
                        n_p50,
                        o.p50_spread_ms,
                        n.p50_spread_ms,
                        o.repeats,
                        n.repeats,
                        WHOLE_FRAME_PRECISION_MS,
                    ));
                }
                if let (Some(o_p99), Some(n_p99)) = (o.p99_ms, n.p99_ms) {
                    whole_frame_p99.push(make_diff_row(
                        group,
                        &o.camera,
                        o_p99,
                        n_p99,
                        o.p99_spread_ms,
                        n.p99_spread_ms,
                        o.repeats,
                        n.repeats,
                        WHOLE_FRAME_PRECISION_MS,
                    ));
                }
            }
            (Some(&(group, o)), None) => {
                only_in_old.insert(format!("{group} / camera {}", o.camera));
            }
            (None, Some(&(group, n))) => {
                only_in_new.insert(format!("{group} / camera {}", n.camera));
            }
            (None, None) => {}
        }
    }

    let subsystems = diff_subsystem_lists(&old.isolated_subsystems, &new.isolated_subsystems);
    let gpu_passes = diff_subsystem_lists(&old.gpu_passes, &new.gpu_passes);

    let mut diagnostics = Vec::new();
    check_env_compatibility(&old_label, old, &new_label, new, &mut diagnostics);

    if !whole_frame_p50.is_empty() && !any_repeats {
        diagnostics.push(Diagnostic {
            severity: Severity::Info,
            kind: DiagnosticKind::NoRepeats,
            title: "SINGLE REPEAT ONLY".to_owned(),
            detail: "neither file has repeated runs for matched cameras; repeat spread is unknown, so only report precision (0.05 ms) gates small deltas".to_owned(),
        });
    }

    // Surface critical/warning diagnostics from either input report so VSync/thermal/VM caveats stay visible.
    for (tag, report) in [(&old_label, old), (&new_label, new)] {
        for d in &report.diagnostics {
            if matches!(
                d.kind,
                DiagnosticKind::VsyncCapped
                    | DiagnosticKind::ThermalThrottling
                    | DiagnosticKind::NotASpeedMeasurement
                    | DiagnosticKind::PowerMode
                    | DiagnosticKind::Unfinished
            ) && d.severity != Severity::Info
            {
                diagnostics.push(Diagnostic {
                    severity: d.severity,
                    kind: d.kind,
                    title: format!("{} ({tag})", d.title),
                    detail: d.detail.clone(),
                });
            }
        }
    }

    DiffReport {
        old_label,
        new_label,
        old_meta: old.meta.clone(),
        new_meta: new.meta.clone(),
        whole_frame_p50,
        whole_frame_p99,
        subsystems,
        gpu_passes,
        only_in_old,
        only_in_new,
        diagnostics,
        missing_old: old.missing.clone(),
        missing_new: new.missing.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
fn make_diff_row(
    group: &str,
    name: &str,
    old_ms: f64,
    new_ms: f64,
    old_spread: Option<f64>,
    new_spread: Option<f64>,
    old_repeats: usize,
    new_repeats: usize,
    precision_floor_ms: f64,
) -> DiffRow {
    let delta_ms = new_ms - old_ms;
    let delta_pct = (old_ms.abs() > 1e-9).then_some((delta_ms / old_ms) * 100.0);
    let repeat_spread_ms = match (old_spread, new_spread) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    };
    let threshold_ms = repeat_spread_ms.unwrap_or(precision_floor_ms).max(precision_floor_ms);
    let verdict = if delta_ms.abs() <= threshold_ms {
        DiffVerdict::NoDifference
    } else if delta_ms < 0.0 {
        DiffVerdict::Faster
    } else {
        DiffVerdict::Slower
    };

    DiffRow {
        group: group.to_owned(),
        name: name.to_owned(),
        old_ms,
        new_ms,
        delta_ms,
        delta_pct,
        repeat_spread_ms,
        threshold_ms,
        old_repeats,
        new_repeats,
        verdict,
    }
}

fn diff_subsystem_lists(old_list: &[SubsystemCost], new_list: &[SubsystemCost]) -> Vec<DiffRow> {
    let mut old_map: BTreeMap<(String, CostSource, String), &SubsystemCost> = BTreeMap::new();
    for item in old_list {
        old_map.insert((item.config_label.clone(), item.source, item.name.clone()), item);
    }
    let mut new_map: BTreeMap<(String, CostSource, String), &SubsystemCost> = BTreeMap::new();
    for item in new_list {
        new_map.insert((item.config_label.clone(), item.source, item.name.clone()), item);
    }

    let mut rows = Vec::new();
    for (key, o) in &old_map {
        if let Some(n) = new_map.get(key) {
            let floor = match o.source {
                CostSource::Ablation | CostSource::CameraFallback => WHOLE_FRAME_PRECISION_MS,
                CostSource::GpuPass | CostSource::SeaOff => GPU_PART_PRECISION_MS,
            };
            rows.push(make_diff_row(
                &o.config_label,
                &o.name,
                o.cost_ms,
                n.cost_ms,
                o.spread_ms,
                n.spread_ms,
                o.camera_count,
                n.camera_count,
                floor,
            ));
        }
    }
    rows
}

fn check_env_compatibility(
    old_label: &str,
    old: &SingleReport,
    new_label: &str,
    new: &SingleReport,
    diags: &mut Vec<Diagnostic>,
) {
    let mut diffs = Vec::new();
    if let (Some(a), Some(b)) = (&old.meta.graphics, &new.meta.graphics)
        && a != b
    {
        diffs.push(format!("graphics `{a}` ({old_label}) vs `{b}` ({new_label})"));
    }
    if let (Some(a), Some(b)) = (&old.meta.chip, &new.meta.chip)
        && a != b
    {
        diffs.push(format!("chip `{a}` vs `{b}`"));
    }
    if let (Some(a), Some(b)) = (&old.meta.scene, &new.meta.scene)
        && a != b
    {
        diffs.push(format!("scene `{a}` vs `{b}`"));
    }
    if let (Some(a), Some(b)) = (&old.meta.power, &new.meta.power)
        && a != b
    {
        diffs.push(format!("power `{a}` vs `{b}`"));
    }
    if let (Some(a), Some(b)) = (&old.meta.upscaler, &new.meta.upscaler)
        && a != b
    {
        diffs.push(format!("upscaler `{a}` vs `{b}`"));
    }

    if !diffs.is_empty() {
        diags.push(Diagnostic {
            severity: Severity::Warning,
            kind: DiagnosticKind::EnvironmentMismatch,
            title: "ENVIRONMENT MISMATCH".to_owned(),
            detail: format!("apples-to-oranges warning: {}", diffs.join("; ")),
        });
    }
}
