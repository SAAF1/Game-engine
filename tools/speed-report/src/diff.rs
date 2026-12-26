//! Noise-gated diff engine comparing `old.txt` vs `new.txt` against between-repeat spread.

use crate::model::{
    CameraSummary, ConfigKey, CostMetric, CostSource, Diagnostic, DiagnosticKind, DiffReport, DiffRow, DiffVerdict,
    PhysicsSummary, Severity, SingleReport, SubsystemCost,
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

    let mut all_scenes: BTreeSet<&str> = BTreeSet::new();
    for s in &old.scenes {
        all_scenes.insert(s.as_str());
    }
    for s in &new.scenes {
        all_scenes.insert(s.as_str());
    }
    let multi_scene = all_scenes.len() > 1;

    let mut old_cams: BTreeMap<(ConfigKey, String), (String, &CameraSummary)> = BTreeMap::new();
    for res in &old.resolutions {
        let grp = if multi_scene { res.config.full_label() } else { res.config.label() };
        for cam in &res.cameras {
            old_cams.insert((res.config.clone(), cam.camera.clone()), (grp.clone(), cam));
        }
    }

    let mut new_cams: BTreeMap<(ConfigKey, String), (String, &CameraSummary)> = BTreeMap::new();
    for res in &new.resolutions {
        let grp = if multi_scene { res.config.full_label() } else { res.config.label() };
        for cam in &res.cameras {
            new_cams.insert((res.config.clone(), cam.camera.clone()), (grp.clone(), cam));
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
            (Some((group, o)), Some((_, n))) => {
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
            (Some((group, o)), None) => {
                only_in_old.insert(format!("{group} / camera {}", o.camera));
            }
            (None, Some((group, n))) => {
                only_in_new.insert(format!("{group} / camera {}", n.camera));
            }
            (None, None) => {}
        }
    }

    let subsystems = diff_subsystem_lists(&old.isolated_subsystems, &new.isolated_subsystems, multi_scene);
    let gpu_passes = diff_subsystem_lists(&old.gpu_passes, &new.gpu_passes, multi_scene);
    let physics = diff_physics(old.physics.as_ref(), new.physics.as_ref(), &mut only_in_old, &mut only_in_new);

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
        physics,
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

fn diff_subsystem_lists(old_list: &[SubsystemCost], new_list: &[SubsystemCost], multi_scene: bool) -> Vec<DiffRow> {
    let mut old_map: BTreeMap<(ConfigKey, CostSource, String), &SubsystemCost> = BTreeMap::new();
    for item in old_list {
        old_map.insert((item.config.clone(), item.source, item.name.clone()), item);
    }
    let mut new_map: BTreeMap<(ConfigKey, CostSource, String), &SubsystemCost> = BTreeMap::new();
    for item in new_list {
        new_map.insert((item.config.clone(), item.source, item.name.clone()), item);
    }

    let mut rows = Vec::new();
    for (key, o) in &old_map {
        if let Some(n) = new_map.get(key) {
            let floor = match o.metric {
                CostMetric::GpuCard => GPU_PART_PRECISION_MS,
                CostMetric::WholeFrame => WHOLE_FRAME_PRECISION_MS,
            };
            let o_noise = combine_noise(o.spread_ms, o.uncertainty_ms);
            let n_noise = combine_noise(n.spread_ms, n.uncertainty_ms);
            let group = if multi_scene { o.config.scene_size_quality_label() } else { o.config.size_quality_label() };
            rows.push(make_diff_row(
                &group,
                &o.name,
                o.cost_ms,
                n.cost_ms,
                o_noise,
                n_noise,
                o.camera_count,
                n.camera_count,
                floor,
            ));
        }
    }
    rows
}

fn combine_noise(spread: Option<f64>, uncertainty: Option<f64>) -> Option<f64> {
    match (spread, uncertainty) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    }
}

fn diff_physics(
    old_phys: Option<&PhysicsSummary>,
    new_phys: Option<&PhysicsSummary>,
    only_in_old: &mut BTreeSet<String>,
    only_in_new: &mut BTreeSet<String>,
) -> Vec<DiffRow> {
    let mut old_map: BTreeMap<&str, &crate::model::PhysicsRowSummary> = BTreeMap::new();
    if let Some(op) = old_phys {
        for r in &op.rows {
            old_map.insert(r.name.as_str(), r);
        }
    }
    let mut new_map: BTreeMap<&str, &crate::model::PhysicsRowSummary> = BTreeMap::new();
    if let Some(np) = new_phys {
        for r in &np.rows {
            new_map.insert(r.name.as_str(), r);
        }
    }

    let mut all_names: BTreeSet<&str> = BTreeSet::new();
    all_names.extend(old_map.keys().copied());
    all_names.extend(new_map.keys().copied());

    let mut rows = Vec::new();
    for name in all_names {
        match (old_map.get(name), new_map.get(name)) {
            (Some(o), Some(n)) => {
                if let (Some(om), Some(nm)) = (o.median_ms, n.median_ms) {
                    rows.push(make_diff_row(
                        "physics",
                        name,
                        om,
                        nm,
                        o.spread_ms,
                        n.spread_ms,
                        o.repeats,
                        n.repeats,
                        GPU_PART_PRECISION_MS,
                    ));
                }
            }
            (Some(_), None) => {
                only_in_old.insert(format!("physics / {name}"));
            }
            (None, Some(_)) => {
                only_in_new.insert(format!("physics / {name}"));
            }
            (None, None) => {}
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
    let old_scenes: BTreeSet<&str> = old.scenes.iter().map(String::as_str).filter(|s| *s != "unknown").collect();
    let new_scenes: BTreeSet<&str> = new.scenes.iter().map(String::as_str).filter(|s| *s != "unknown").collect();
    if !old_scenes.is_empty() && !new_scenes.is_empty() && old_scenes != new_scenes {
        let a: Vec<&str> = old_scenes.into_iter().collect();
        let b: Vec<&str> = new_scenes.into_iter().collect();
        diffs.push(format!("scenes `{}` vs `{}`", a.join(", "), b.join(", ")));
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
