//! Statistical aggregation, subsystem isolation, top-3 ranking, and VSync / thermal diagnostics.

use crate::model::{
    BUDGET_30_MS, BUDGET_60_MS, BenchmarkRun, BudgetVerdict, CameraSample, CameraSummary, ConfigKey, CostMetric,
    CostSource, Diagnostic, DiagnosticKind, ExtraDrift, ExtraEntryKind, FrameStats, GpuBreakdown, KNOWN_GPU_PARTS,
    ParsedDocument, PhysicsRowSummary, PhysicsSummary, PictureInfo, ResolutionSummary, RunMeta, Severity, SingleReport,
    SubsystemCost,
};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Standard display refresh rates (Hz) checked when screen refresh rate is unknown or for half/double divisors.
const STANDARD_REFRESH_RATES_HZ: [f64; 7] = [60.0, 120.0, 30.0, 144.0, 90.0, 75.0, 240.0];

/// Returns share of a 60 fps frame (`1000 / 60 ms`) in percent.
pub fn share_60_pct(ms: f64) -> f64 {
    (ms / BUDGET_60_MS) * 100.0
}

/// Returns share of a 30 fps frame (`1000 / 30 ms`) in percent.
pub fn share_30_pct(ms: f64) -> f64 {
    (ms / BUDGET_30_MS) * 100.0
}

/// Exact deterministic median of finite values (`None` if empty).
pub fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) { Some((sorted[mid - 1] + sorted[mid]) * 0.5) } else { Some(sorted[mid]) }
}

/// Peak-to-peak repeat spread (`max - min`), or `None` if fewer than 2 samples exist.
pub fn repeat_spread(values: &[f64]) -> Option<f64> {
    let mut iter = values.iter().copied().filter(|v| v.is_finite());
    let first = iter.next()?;
    let mut min = first;
    let mut max = first;
    let mut count = 1usize;
    for v in iter {
        if v < min {
            min = v;
        }
        if v > max {
            max = v;
        }
        count += 1;
    }
    (count >= 2).then_some(max - min)
}

/// Ordinary least squares slope (ms per repeat step) and Pearson correlation `r` for `y_0, ..., y_{n-1}`.
pub fn ols_slope_and_r(values: &[f64]) -> Option<(f64, f64)> {
    let n = values.len();
    if n < 3 {
        return None;
    }
    let nf = n as f64;
    let mean_x = (nf - 1.0) * 0.5;
    let mean_y = values.iter().sum::<f64>() / nf;
    let mut sxx = 0.0;
    let mut syy = 0.0;
    let mut sxy = 0.0;
    for (i, &y) in values.iter().enumerate() {
        let dx = i as f64 - mean_x;
        let dy = y - mean_y;
        sxx += dx * dx;
        syy += dy * dy;
        sxy += dx * dy;
    }
    if sxx <= 0.0 {
        return None;
    }
    let slope = sxy / sxx;
    let r = if syy <= 1e-18 { 0.0 } else { (sxy / (sxx * syy).sqrt()).clamp(-1.0, 1.0) };
    Some((slope, r))
}

/// Runs full single-file analysis over a parsed benchmark document.
pub fn analyze(doc: &ParsedDocument) -> SingleReport {
    let meta = merge_primary_meta(&doc.runs);
    let total_runs = doc.runs.len();

    // Collect distinct scenes in first-seen document order so output ordering matches the report.
    let mut scenes: Vec<String> = Vec::new();
    let mut scene_rank: BTreeMap<String, usize> = BTreeMap::new();
    for run in &doc.runs {
        let scene_key = ConfigKey::from_scene_and_picture(run.meta.scene.as_deref(), None).scene;
        if !scene_rank.contains_key(&scene_key) {
            let idx = scenes.len();
            scene_rank.insert(scene_key.clone(), idx);
            scenes.push(scene_key);
        }
    }
    let multi_scene = scenes.len() > 1;

    // Organize samples into baseline and ablation buckets keyed by ConfigKey (includes `scene`).
    let mut baseline_runs_per_config: BTreeMap<ConfigKey, usize> = BTreeMap::new();
    let mut ablation_runs_per_config: BTreeMap<ConfigKey, usize> = BTreeMap::new();
    let mut camera_order_per_config: BTreeMap<ConfigKey, Vec<String>> = BTreeMap::new();

    // Baseline samples: (ConfigKey, camera) -> ordered list of CameraSample references.
    let mut baseline_samples: BTreeMap<(ConfigKey, String), Vec<&CameraSample>> = BTreeMap::new();
    // Ablation samples: (ConfigKey, off_label, camera) -> ordered list of CameraSample references.
    let mut ablation_samples: BTreeMap<(ConfigKey, String, String), Vec<&CameraSample>> = BTreeMap::new();

    let mut total_baseline_runs = 0usize;
    let mut total_ablation_runs = 0usize;

    // Owned synthetic CameraSamples constructed from `bench/extra.rs` baseline & resolution lines.
    let mut extra_cam_samples: Vec<(ConfigKey, bool, CameraSample)> = Vec::new();
    for run in &doc.runs {
        let Some(extra) = &run.extra else { continue };
        let scene = run.meta.scene.as_deref();
        let light = run.meta.picture.as_ref().and_then(|p| p.light.clone());
        let base_size = extra
            .entries
            .iter()
            .find(|e| e.kind == ExtraEntryKind::Baseline)
            .and_then(|e| e.actual_size.or(e.requested_size))
            .unwrap_or((1920, 1080));

        for entry in &extra.entries {
            match entry.kind {
                ExtraEntryKind::Baseline | ExtraEntryKind::RepeatBaseline => {
                    if entry.frame_ms.is_none()
                        && entry.unmeasured_reason.is_none()
                        && entry.skipped_reason.is_none()
                        && entry.not_valid_reason.is_none()
                    {
                        continue;
                    }
                    let size = entry.actual_size.or(entry.requested_size).unwrap_or(base_size);
                    let pic = PictureInfo {
                        width: Some(size.0),
                        height: Some(size.1),
                        quality: Some(extra.quality.clone()),
                        light: light.clone(),
                        vsync_note: None,
                    };
                    let cfg = ConfigKey::from_scene_and_picture(scene, Some(&pic));
                    let is_first = entry.kind == ExtraEntryKind::Baseline;
                    extra_cam_samples.push((cfg, is_first, extra_entry_to_camera(&extra.camera, entry)));
                }
                ExtraEntryKind::Resolution => {
                    if entry.frame_ms.is_none()
                        && entry.unmeasured_reason.is_none()
                        && entry.skipped_reason.is_none()
                        && entry.not_valid_reason.is_none()
                    {
                        continue;
                    }
                    let size = entry.actual_size.or(entry.requested_size).unwrap_or(base_size);
                    let pic = PictureInfo {
                        width: Some(size.0),
                        height: Some(size.1),
                        quality: Some(extra.quality.clone()),
                        light: light.clone(),
                        vsync_note: None,
                    };
                    let cfg = ConfigKey::from_scene_and_picture(scene, Some(&pic));
                    extra_cam_samples.push((cfg, true, extra_entry_to_camera(&extra.camera, entry)));
                }
                ExtraEntryKind::Ablation => {
                    if entry.not_valid_reason.is_none()
                        && (entry.frame_ms.is_some()
                            || entry.frame_delta_ms.is_some()
                            || entry.gpu_ms.is_some()
                            || entry.gpu_delta_ms.is_some())
                    {
                        let pic = PictureInfo {
                            width: Some(base_size.0),
                            height: Some(base_size.1),
                            quality: Some(extra.quality.clone()),
                            light: light.clone(),
                            vsync_note: None,
                        };
                        let cfg = ConfigKey::from_scene_and_picture(scene, Some(&pic));
                        *ablation_runs_per_config.entry(cfg).or_insert(0) += 1;
                    }
                }
            }
        }
    }

    for run in &doc.runs {
        let cfg = ConfigKey::from_scene_and_picture(run.meta.scene.as_deref(), run.meta.picture.as_ref());
        let run_is_ablation = !run.off_parts.is_empty();
        if run_is_ablation {
            total_ablation_runs += 1;
            *ablation_runs_per_config.entry(cfg.clone()).or_insert(0) += 1;
        } else {
            total_baseline_runs += 1;
            *baseline_runs_per_config.entry(cfg.clone()).or_insert(0) += 1;
        }

        for cam in &run.cameras {
            let mut combined_off = run.off_parts.clone();
            for p in &cam.off_parts {
                if !combined_off.contains(p) {
                    combined_off.push(p.clone());
                }
            }
            if combined_off.is_empty() {
                let order = camera_order_per_config.entry(cfg.clone()).or_default();
                if !order.contains(&cam.name) {
                    order.push(cam.name.clone());
                }
                baseline_samples.entry((cfg.clone(), cam.name.clone())).or_default().push(cam);
            } else {
                combined_off.sort();
                let off_label = combined_off.join(" + ");
                ablation_samples.entry((cfg.clone(), off_label, cam.name.clone())).or_default().push(cam);
            }
        }
    }

    for (cfg, counts_as_run, cam) in &extra_cam_samples {
        if *counts_as_run || !baseline_runs_per_config.contains_key(cfg) {
            *baseline_runs_per_config.entry(cfg.clone()).or_insert(0) += 1;
        }
        let order = camera_order_per_config.entry(cfg.clone()).or_default();
        if !order.contains(&cam.name) {
            order.push(cam.name.clone());
        }
        baseline_samples.entry((cfg.clone(), cam.name.clone())).or_default().push(cam);
    }

    // Build ResolutionSummary list (all configs that appeared in baseline or ablation).
    let mut all_configs: BTreeSet<ConfigKey> = BTreeSet::new();
    all_configs.extend(baseline_runs_per_config.keys().cloned());
    all_configs.extend(ablation_runs_per_config.keys().cloned());

    let mut resolutions = Vec::new();
    // Lookup table of baseline camera median p50 & spread & GPU total for ablation comparison.
    let mut baseline_lookup: BTreeMap<(ConfigKey, String), BaselineLookup> = BTreeMap::new();

    for cfg in &all_configs {
        let cam_names = camera_order_per_config.get(cfg).cloned().unwrap_or_default();
        let mut cam_summaries = Vec::new();
        let mut cam_p50s = Vec::new();
        let mut cam_p99s = Vec::new();

        for cam_name in cam_names {
            let samples = baseline_samples.get(&(cfg.clone(), cam_name.clone())).map(Vec::as_slice).unwrap_or(&[]);
            // Exclude any camera marked `NOT VALID` from median and spread calculations.
            let valid_samples: Vec<&CameraSample> =
                samples.iter().copied().filter(|c| c.not_valid_reason.is_none()).collect();
            let invalid_samples: Vec<&CameraSample> =
                samples.iter().copied().filter(|c| c.not_valid_reason.is_some()).collect();

            let p50s: Vec<f64> =
                valid_samples.iter().filter_map(|c| c.frame.as_ref().and_then(|f| f.median_ms)).collect();
            let p95s: Vec<f64> = valid_samples.iter().filter_map(|c| c.frame.as_ref().and_then(|f| f.p95_ms)).collect();
            let p99s: Vec<f64> = valid_samples.iter().filter_map(|c| c.frame.as_ref().and_then(|f| f.p99_ms)).collect();
            let worsts: Vec<f64> =
                valid_samples.iter().filter_map(|c| c.frame.as_ref().and_then(|f| f.worst_ms)).collect();
            let gpu_totals: Vec<f64> =
                valid_samples.iter().filter_map(|c| c.gpu.as_ref().and_then(|g| g.total_ms)).collect();

            let p50_ms = median(&p50s);
            let p95_ms = median(&p95s);
            let p99_ms = median(&p99s);
            let worst_ms = worsts.iter().copied().reduce(f64::max);
            let p50_spread_ms = repeat_spread(&p50s);
            let p99_spread_ms = repeat_spread(&p99s);
            let gpu_total_ms = median(&gpu_totals);
            let gpu_spread_ms = repeat_spread(&gpu_totals);

            if let Some(v) = p50_ms {
                cam_p50s.push(v);
            }
            if let Some(v) = p99_ms {
                cam_p99s.push(v);
            }

            baseline_lookup.insert(
                (cfg.clone(), cam_name.clone()),
                BaselineLookup { p50_ms, p50_spread_ms, gpu_total_ms, gpu_spread_ms },
            );

            let invalid_reason = invalid_samples.first().and_then(|c| c.not_valid_reason.clone());
            let unmeasured_reason = if p50_ms.is_none() && invalid_reason.is_none() {
                valid_samples.iter().find_map(|c| c.unmeasured_reason.clone())
            } else {
                None
            };

            let repeats = if !p50s.is_empty() {
                p50s.len()
            } else if unmeasured_reason.is_some() {
                valid_samples.len()
            } else {
                0
            };

            cam_summaries.push(CameraSummary {
                camera: cam_name,
                repeats,
                p50_ms,
                p95_ms,
                p99_ms,
                worst_ms,
                share_60_pct: p50_ms.map(share_60_pct),
                share_30_pct: p50_ms.map(share_30_pct),
                p50_spread_ms,
                p99_spread_ms,
                repeat_p50s: p50s,
                gpu_total_ms,
                gpu_spread_ms,
                excluded_invalid: invalid_samples.len(),
                invalid_reason,
                unmeasured_reason,
            });
        }

        let overall_p50_ms = median(&cam_p50s);
        let overall_p99_ms = median(&cam_p99s);
        resolutions.push(ResolutionSummary {
            config: cfg.clone(),
            label: if multi_scene { cfg.full_label() } else { cfg.label() },
            baseline_runs: baseline_runs_per_config.get(cfg).copied().unwrap_or(0),
            ablation_runs: ablation_runs_per_config.get(cfg).copied().unwrap_or(0),
            overall_p50_ms,
            overall_p99_ms,
            overall_share_60_pct: overall_p50_ms.map(share_60_pct),
            overall_share_30_pct: overall_p50_ms.map(share_30_pct),
            cameras: cam_summaries,
        });
    }

    // Order resolutions by first-seen scene order, then pixel count, then quality & light.
    resolutions.sort_by(|a, b| {
        let ra = scene_rank.get(&a.config.scene).copied().unwrap_or(usize::MAX);
        let rb = scene_rank.get(&b.config.scene).copied().unwrap_or(usize::MAX);
        ra.cmp(&rb).then_with(|| a.config.cmp(&b.config))
    });

    // Compute `"like the first again"` repeat drifts per `(ConfigKey, camera)` for uncertainty gating.
    let (extra_drifts, drift_by_config) = compute_extra_drifts(doc);

    // Compute isolated subsystems from ablation runs (`baseline - without_X`) and `bench/extra.rs` entries.
    let mut isolated_subsystems =
        compute_ablation_subsystems(&ablation_samples, &baseline_lookup, &resolutions, multi_scene);
    isolated_subsystems.extend(compute_extra_ablation_subsystems(doc, &drift_by_config, multi_scene));

    // Compute GPU passes and built-in `bench.rs` sea-off isolated cost from baseline samples.
    let (gpu_passes, sea_off_costs) = compute_gpu_and_sea_costs(&baseline_samples, &resolutions, multi_scene);
    isolated_subsystems.extend(sea_off_costs);

    // Sort isolated subsystems descending by cost_ms (ties by name, then config).
    isolated_subsystems.sort_by(|a, b| {
        b.cost_ms.total_cmp(&a.cost_ms).then_with(|| a.name.cmp(&b.name)).then_with(|| a.config.cmp(&b.config))
    });

    // Select one consistent `(scene, size, quality, light)` for Top 3 and default one-page display.
    let top_config = select_primary_config(&resolutions, &isolated_subsystems, &gpu_passes, &scene_rank);
    let (top_expensive, top_is_camera_fallback) =
        compute_top_expensive(top_config.as_ref(), &isolated_subsystems, &gpu_passes, &resolutions);

    // Summarize processor physics benchmark section when present.
    let physics = summarize_physics(doc);

    // Run diagnostics: VSync cap, thermal throttling, and integrity checks.
    let diagnostics = run_diagnostics(doc, &meta, &resolutions, &ablation_samples, &baseline_lookup, multi_scene);

    SingleReport {
        meta,
        scenes,
        total_runs,
        baseline_runs: total_baseline_runs,
        ablation_runs: total_ablation_runs,
        top_config,
        top_expensive,
        top_is_camera_fallback,
        resolutions,
        isolated_subsystems,
        gpu_passes,
        extra_drifts,
        physics,
        diagnostics,
        missing: doc.missing.clone(),
        warnings: doc.warnings.clone(),
    }
}

#[derive(Debug, Clone)]
struct BaselineLookup {
    p50_ms: Option<f64>,
    p50_spread_ms: Option<f64>,
    gpu_total_ms: Option<f64>,
    gpu_spread_ms: Option<f64>,
}

fn merge_primary_meta(runs: &[BenchmarkRun]) -> RunMeta {
    let mut merged = RunMeta::default();
    for run in runs {
        let m = &run.meta;
        if merged.scene.is_none() {
            merged.scene = m.scene.clone();
        }
        if merged.missing_models.is_none() {
            merged.missing_models = m.missing_models.clone();
        }
        if merged.commit.is_none() {
            merged.commit = m.commit.clone();
        }
        if merged.system.is_none() {
            merged.system = m.system.clone();
        }
        if merged.chip.is_none() {
            merged.chip = m.chip.clone();
            merged.core_count = m.core_count;
        }
        if merged.memory.is_none() {
            merged.memory = m.memory.clone();
        }
        if merged.graphics.is_none() {
            merged.graphics = m.graphics.clone();
            merged.graphics_backend = m.graphics_backend.clone();
            merged.graphics_device_type = m.graphics_device_type.clone();
        }
        if merged.power.is_none() {
            merged.power = m.power.clone();
        }
        if merged.screens.is_empty() && !m.screens.is_empty() {
            merged.screens = m.screens.clone();
        }
        if merged.picture.is_none() {
            merged.picture = m.picture.clone();
        }
        if merged.upscaler.is_none() {
            merged.upscaler = m.upscaler.clone();
        }
        if merged.small_textures.is_none() {
            merged.small_textures = m.small_textures.clone();
        }
        if merged.speed_gate_note.is_none() {
            merged.speed_gate_note = m.speed_gate_note.clone();
        }
        if merged.not_a_speed_measurement.is_none() {
            merged.not_a_speed_measurement = m.not_a_speed_measurement.clone();
        }
        merged.screen_rate_unknown |= m.screen_rate_unknown;
        if merged.gpu_timer_supported.is_none() {
            merged.gpu_timer_supported = m.gpu_timer_supported;
        }
    }
    merged
}

struct AblationEntry {
    camera: String,
    delta_ms: f64,
    frame_delta_ms: Option<f64>,
    metric: CostMetric,
    spread_ms: Option<f64>,
}

fn cfg_tag(cfg: &ConfigKey, multi_scene: bool) -> String {
    if multi_scene { cfg.scene_size_quality_label() } else { cfg.size_quality_label() }
}

fn compute_ablation_subsystems(
    ablation_samples: &BTreeMap<(ConfigKey, String, String), Vec<&CameraSample>>,
    baseline_lookup: &BTreeMap<(ConfigKey, String), BaselineLookup>,
    resolutions: &[ResolutionSummary],
    multi_scene: bool,
) -> Vec<SubsystemCost> {
    let mut grouped: BTreeMap<(ConfigKey, String), Vec<AblationEntry>> = BTreeMap::new();

    for ((cfg, off_label, cam_name), samples) in ablation_samples {
        let Some(base) = baseline_lookup.get(&(cfg.clone(), cam_name.clone())) else { continue };
        let valid_samples: Vec<&CameraSample> =
            samples.iter().copied().filter(|c| c.not_valid_reason.is_none()).collect();

        let off_gpu_totals: Vec<f64> =
            valid_samples.iter().filter_map(|c| c.gpu.as_ref().and_then(|g| g.total_ms)).collect();
        let off_p50s: Vec<f64> =
            valid_samples.iter().filter_map(|c| c.frame.as_ref().and_then(|f| f.median_ms)).collect();
        let frame_delta = base.p50_ms.zip(median(&off_p50s)).map(|(b, o)| b - o);

        // Rank and list by GPU (graphics card) time whenever present; fall back to whole-frame time otherwise.
        if let (Some(base_gpu), Some(off_gpu)) = (base.gpu_total_ms, median(&off_gpu_totals)) {
            let delta = base_gpu - off_gpu;
            let off_spread = repeat_spread(&off_gpu_totals);
            let spread = match (base.gpu_spread_ms, off_spread) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (Some(a), None) | (None, Some(a)) => Some(a),
                (None, None) => None,
            };
            grouped.entry((cfg.clone(), off_label.clone())).or_default().push(AblationEntry {
                camera: cam_name.clone(),
                delta_ms: delta,
                frame_delta_ms: frame_delta,
                metric: CostMetric::GpuCard,
                spread_ms: spread,
            });
        } else if let Some(delta) = frame_delta {
            let off_spread = repeat_spread(&off_p50s);
            let spread = match (base.p50_spread_ms, off_spread) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (Some(a), None) | (None, Some(a)) => Some(a),
                (None, None) => None,
            };
            grouped.entry((cfg.clone(), off_label.clone())).or_default().push(AblationEntry {
                camera: cam_name.clone(),
                delta_ms: delta,
                frame_delta_ms: Some(delta),
                metric: CostMetric::WholeFrame,
                spread_ms: spread,
            });
        }
    }

    let mut out = Vec::new();
    for ((cfg, off_label), entries) in grouped {
        let gpu_entries: Vec<&AblationEntry> = entries.iter().filter(|e| e.metric == CostMetric::GpuCard).collect();
        let (chosen, metric): (Vec<&AblationEntry>, CostMetric) = if !gpu_entries.is_empty() {
            (gpu_entries, CostMetric::GpuCard)
        } else {
            (entries.iter().collect(), CostMetric::WholeFrame)
        };
        let deltas: Vec<f64> = chosen.iter().map(|e| e.delta_ms).collect();
        let Some(cost_ms) = median(&deltas) else { continue };
        let (peak_cam, peak_ms) = chosen
            .iter()
            .max_by(|a, b| a.delta_ms.total_cmp(&b.delta_ms).then_with(|| b.camera.cmp(&a.camera)))
            .map(|e| (Some(e.camera.clone()), Some(e.delta_ms)))
            .unwrap_or((None, None));
        let spreads: Vec<f64> = chosen.iter().filter_map(|e| e.spread_ms).collect();
        let max_spread = spreads.into_iter().reduce(f64::max);
        let base_ref = match metric {
            CostMetric::GpuCard => {
                let gpu_vals: Vec<f64> = resolutions
                    .iter()
                    .find(|r| r.config == cfg)
                    .map(|r| r.cameras.iter().filter_map(|c| c.gpu_total_ms).collect())
                    .unwrap_or_default();
                median(&gpu_vals)
            }
            CostMetric::WholeFrame => resolutions.iter().find(|r| r.config == cfg).and_then(|r| r.overall_p50_ms),
        };
        let share_frame_pct = base_ref.filter(|&b| b > 0.0).map(|b| (cost_ms / b) * 100.0);
        let note = if metric == CostMetric::GpuCard {
            let fdeltas: Vec<f64> = chosen.iter().filter_map(|e| e.frame_delta_ms).collect();
            median(&fdeltas).map(|f| format!("gpu time (frame {f:.1}ms)"))
        } else {
            None
        };

        out.push(SubsystemCost {
            name: off_label,
            config: cfg.clone(),
            config_label: cfg_tag(&cfg, multi_scene),
            source: CostSource::Ablation,
            metric,
            cost_ms,
            share_60_pct: share_60_pct(cost_ms),
            share_30_pct: share_30_pct(cost_ms),
            share_frame_pct,
            peak_camera: peak_cam,
            peak_ms,
            camera_count: chosen.len(),
            spread_ms: max_spread,
            uncertainty_ms: None,
            signed_drift_ms: None,
            too_close_to_tell: false,
            note,
        });
    }
    out
}

struct GpuPartEntry {
    camera: String,
    cost_ms: f64,
    spread_ms: Option<f64>,
}

fn compute_gpu_and_sea_costs(
    baseline_samples: &BTreeMap<(ConfigKey, String), Vec<&CameraSample>>,
    resolutions: &[ResolutionSummary],
    multi_scene: bool,
) -> (Vec<SubsystemCost>, Vec<SubsystemCost>) {
    let mut gpu_grouped: BTreeMap<(ConfigKey, String), Vec<GpuPartEntry>> = BTreeMap::new();
    let mut sea_grouped: BTreeMap<ConfigKey, Vec<GpuPartEntry>> = BTreeMap::new();

    for ((cfg, cam_name), samples) in baseline_samples {
        let mut part_series: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        let mut sea_series: Vec<f64> = Vec::new();
        for s in samples {
            if s.not_valid_reason.is_some() {
                continue;
            }
            if let Some(gpu) = &s.gpu {
                for (part, &val) in &gpu.parts_ms {
                    part_series.entry(part.clone()).or_default().push(val);
                }
                if let Some(sea) = gpu.sea_isolated_ms {
                    sea_series.push(sea);
                }
            }
        }
        for (part, vals) in part_series {
            if let Some(med) = median(&vals) {
                gpu_grouped.entry((cfg.clone(), part)).or_default().push(GpuPartEntry {
                    camera: cam_name.clone(),
                    cost_ms: med,
                    spread_ms: repeat_spread(&vals),
                });
            }
        }
        if let Some(med_sea) = median(&sea_series) {
            sea_grouped.entry(cfg.clone()).or_default().push(GpuPartEntry {
                camera: cam_name.clone(),
                cost_ms: med_sea,
                spread_ms: repeat_spread(&sea_series),
            });
        }
    }

    let mut sea_costs = Vec::new();
    let mut sea_by_config: BTreeMap<ConfigKey, f64> = BTreeMap::new();
    for (cfg, entries) in sea_grouped {
        let vals: Vec<f64> = entries.iter().map(|e| e.cost_ms).collect();
        let Some(cost_ms) = median(&vals) else { continue };
        sea_by_config.insert(cfg.clone(), cost_ms);
        let (peak_cam, peak_ms) = entries
            .iter()
            .max_by(|a, b| a.cost_ms.total_cmp(&b.cost_ms).then_with(|| b.camera.cmp(&a.camera)))
            .map(|e| (Some(e.camera.clone()), Some(e.cost_ms)))
            .unwrap_or((None, None));
        let max_spread = entries.iter().filter_map(|e| e.spread_ms).reduce(f64::max);
        let base_overall = resolutions.iter().find(|r| r.config == cfg).and_then(|r| r.overall_p50_ms);
        let share_frame_pct = base_overall.filter(|&b| b > 0.0).map(|b| (cost_ms / b) * 100.0);

        sea_costs.push(SubsystemCost {
            name: "sea".to_owned(),
            config: cfg.clone(),
            config_label: cfg_tag(&cfg, multi_scene),
            source: CostSource::SeaOff,
            metric: CostMetric::GpuCard,
            cost_ms,
            share_60_pct: share_60_pct(cost_ms),
            share_30_pct: share_30_pct(cost_ms),
            share_frame_pct,
            peak_camera: peak_cam,
            peak_ms,
            camera_count: entries.len(),
            spread_ms: max_spread,
            uncertainty_ms: None,
            signed_drift_ms: None,
            too_close_to_tell: false,
            note: Some("bench.rs sea-off GPU pass".to_owned()),
        });
    }

    let mut gpu_passes = Vec::new();
    for ((cfg, part), entries) in gpu_grouped {
        let vals: Vec<f64> = entries.iter().map(|e| e.cost_ms).collect();
        let Some(cost_ms) = median(&vals) else { continue };
        let (peak_cam, peak_ms) = entries
            .iter()
            .max_by(|a, b| a.cost_ms.total_cmp(&b.cost_ms).then_with(|| b.camera.cmp(&a.camera)))
            .map(|e| (Some(e.camera.clone()), Some(e.cost_ms)))
            .unwrap_or((None, None));
        let max_spread = entries.iter().filter_map(|e| e.spread_ms).reduce(f64::max);
        let base_overall = resolutions.iter().find(|r| r.config == cfg).and_then(|r| r.overall_p50_ms);
        let share_frame_pct = base_overall.filter(|&b| b > 0.0).map(|b| (cost_ms / b) * 100.0);

        // Annotate `ships, things, sea and sky` with the isolated sea share when available.
        let note = if part == KNOWN_GPU_PARTS[3] {
            sea_by_config.get(&cfg).map(|sea_ms| format!("incl. {sea_ms:.2} ms sea"))
        } else {
            None
        };

        gpu_passes.push(SubsystemCost {
            name: part,
            config: cfg.clone(),
            config_label: cfg_tag(&cfg, multi_scene),
            source: CostSource::GpuPass,
            metric: CostMetric::GpuCard,
            cost_ms,
            share_60_pct: share_60_pct(cost_ms),
            share_30_pct: share_30_pct(cost_ms),
            share_frame_pct,
            peak_camera: peak_cam,
            peak_ms,
            camera_count: entries.len(),
            spread_ms: max_spread,
            uncertainty_ms: None,
            signed_drift_ms: None,
            too_close_to_tell: false,
            note,
        });
    }

    gpu_passes.sort_by(|a, b| {
        b.cost_ms.total_cmp(&a.cost_ms).then_with(|| a.name.cmp(&b.name)).then_with(|| a.config.cmp(&b.config))
    });

    (gpu_passes, sea_costs)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PrimaryConfigScore {
    has_ablations: bool,
    has_gpu_ablations: bool,
    ablation_count: usize,
    has_gpu_passes: bool,
    has_sea_off: bool,
    measured_cams: usize,
    baseline_runs: usize,
    scene_order: Reverse<usize>,
    pixels: u64,
}

/// Chooses one consistent `(scene, size, quality, light)` for Top 3 and default one-page display.
///
/// Prefers the config with the richest part-cost evidence: part-off ablations (GPU-timed first, then count),
/// then GPU pass timings, then sea-off, then measured baseline cameras and repeats.
fn select_primary_config(
    resolutions: &[ResolutionSummary],
    isolated: &[SubsystemCost],
    gpu_passes: &[SubsystemCost],
    scene_rank: &BTreeMap<String, usize>,
) -> Option<ConfigKey> {
    let mut best: Option<(ConfigKey, PrimaryConfigScore)> = None;

    for res in resolutions {
        let cfg = &res.config;
        let ablations: Vec<&SubsystemCost> =
            isolated.iter().filter(|s| s.config == *cfg && s.source == CostSource::Ablation).collect();
        let ablation_count = ablations.len();
        let has_gpu_ablations = ablations.iter().any(|s| s.metric == CostMetric::GpuCard);
        let has_gpu_passes = gpu_passes.iter().any(|g| g.config == *cfg);
        let has_sea_off = isolated.iter().any(|s| s.config == *cfg && s.source == CostSource::SeaOff);
        let measured_cams = res.cameras.iter().filter(|c| c.p50_ms.is_some() || c.gpu_total_ms.is_some()).count();
        let s_rank = scene_rank.get(&cfg.scene).copied().unwrap_or(usize::MAX);

        let key = PrimaryConfigScore {
            has_ablations: ablation_count > 0,
            has_gpu_ablations,
            ablation_count,
            has_gpu_passes,
            has_sea_off,
            measured_cams,
            baseline_runs: res.baseline_runs,
            scene_order: Reverse(s_rank),
            pixels: cfg.pixels,
        };

        let replace = match &best {
            None => true,
            Some((_, best_key)) => key > *best_key,
        };
        if replace {
            best = Some((cfg.clone(), key));
        }
    }

    best.map(|(cfg, _)| cfg)
}

fn compute_top_expensive(
    primary_config: Option<&ConfigKey>,
    isolated: &[SubsystemCost],
    gpu_passes: &[SubsystemCost],
    resolutions: &[ResolutionSummary],
) -> (Vec<SubsystemCost>, bool) {
    let Some(primary) = primary_config else {
        return (Vec::new(), false);
    };

    let ablations: Vec<&SubsystemCost> =
        isolated.iter().filter(|s| s.config == *primary && s.source == CostSource::Ablation).collect();
    let sea_offs: Vec<&SubsystemCost> =
        isolated.iter().filter(|s| s.config == *primary && s.source == CostSource::SeaOff).collect();
    let primary_gpu_passes: Vec<&SubsystemCost> = gpu_passes.iter().filter(|g| g.config == *primary).collect();

    let mut candidates: Vec<SubsystemCost> = Vec::new();
    if !ablations.is_empty() && primary_gpu_passes.is_empty() {
        candidates.extend(ablations.into_iter().cloned());
    } else if !primary_gpu_passes.is_empty() && ablations.is_empty() {
        // Use the mutually-exclusive GPU passes (the main pass already carries an `incl. X ms sea` note).
        candidates.extend(primary_gpu_passes.into_iter().cloned());
    } else if !ablations.is_empty() && !primary_gpu_passes.is_empty() {
        candidates.extend(ablations.into_iter().cloned());
        candidates.extend(primary_gpu_passes.into_iter().cloned());
    } else if !sea_offs.is_empty() {
        candidates.extend(sea_offs.into_iter().cloned());
    }

    if !candidates.is_empty() {
        candidates.sort_by(|a, b| {
            b.cost_ms.total_cmp(&a.cost_ms).then_with(|| a.name.cmp(&b.name)).then_with(|| a.config.cmp(&b.config))
        });
        let mut seen_names = BTreeSet::new();
        candidates.retain(|item| seen_names.insert(item.name.clone()));
        candidates.truncate(3);
        return (candidates, false);
    }

    // Fallback: neither GPU pass timings nor ablation runs are present for `primary`.
    // Rank slowest cameras in `primary` (by GPU card time if present, otherwise whole-frame p50).
    let mut fallbacks = Vec::new();
    if let Some(res) = resolutions.iter().find(|r| r.config == *primary) {
        let any_gpu = res.cameras.iter().any(|c| c.gpu_total_ms.is_some());
        for cam in &res.cameras {
            let (cost_opt, metric) = if any_gpu {
                (
                    cam.gpu_total_ms.or(cam.p50_ms),
                    if cam.gpu_total_ms.is_some() { CostMetric::GpuCard } else { CostMetric::WholeFrame },
                )
            } else {
                (cam.p50_ms, CostMetric::WholeFrame)
            };
            if let Some(cost_ms) = cost_opt {
                fallbacks.push(SubsystemCost {
                    name: format!("camera {}", cam.camera),
                    config: res.config.clone(),
                    config_label: res.config.size_quality_label(),
                    source: CostSource::CameraFallback,
                    metric,
                    cost_ms,
                    share_60_pct: share_60_pct(cost_ms),
                    share_30_pct: share_30_pct(cost_ms),
                    share_frame_pct: Some(100.0),
                    peak_camera: Some(cam.camera.clone()),
                    peak_ms: cam.p99_ms,
                    camera_count: 1,
                    spread_ms: if metric == CostMetric::GpuCard { cam.gpu_spread_ms } else { cam.p50_spread_ms },
                    uncertainty_ms: None,
                    signed_drift_ms: None,
                    too_close_to_tell: false,
                    note: cam.p99_ms.map(|p99| format!("p99 {p99:.1} ms")),
                });
            }
        }
    }
    fallbacks.sort_by(|a, b| {
        b.cost_ms.total_cmp(&a.cost_ms).then_with(|| a.name.cmp(&b.name)).then_with(|| a.config.cmp(&b.config))
    });
    fallbacks.truncate(3);
    (fallbacks, true)
}

fn run_diagnostics(
    doc: &ParsedDocument,
    meta: &RunMeta,
    resolutions: &[ResolutionSummary],
    ablation_samples: &BTreeMap<(ConfigKey, String, String), Vec<&CameraSample>>,
    baseline_lookup: &BTreeMap<(ConfigKey, String), BaselineLookup>,
    multi_scene: bool,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();

    if doc.unfinished_markers > 0 {
        diags.push(Diagnostic {
            severity: Severity::Critical,
            kind: DiagnosticKind::Unfinished,
            title: "UNFINISHED RUN".to_owned(),
            detail: "Report contains `NOT FINISHED` marker; benchmark was interrupted before completing.".to_owned(),
        });
    }

    if let Some(reason) = &meta.not_a_speed_measurement {
        diags.push(Diagnostic {
            severity: Severity::Critical,
            kind: DiagnosticKind::NotASpeedMeasurement,
            title: "NOT A SPEED MEASUREMENT".to_owned(),
            detail: format!("{reason} (do not compare these numbers against real M1/desktop GPU targets)"),
        });
    }

    if meta.has_power_caveat()
        && let Some(power) = &meta.power
    {
        diags.push(Diagnostic {
            severity: Severity::Warning,
            kind: DiagnosticKind::PowerMode,
            title: "POWER / CLOCK LIMIT".to_owned(),
            detail: format!("power reported as `{power}`; plug in charger and disable Low Power Mode"),
        });
    }

    if meta.has_stand_in_models()
        && let Some(models) = &meta.missing_models
    {
        diags.push(Diagnostic {
            severity: Severity::Warning,
            kind: DiagnosticKind::StandInModels,
            title: "STAND-IN MODELS".to_owned(),
            detail: format!("missing models drawn as collision shapes: {models}"),
        });
    }

    // VSync / refresh-rate cap detection (per scene and config).
    detect_vsync(doc, meta, resolutions, ablation_samples, baseline_lookup, multi_scene, &mut diags);

    // Thermal throttling / heat drift detection (multi-run repeats per scene AND `extra.rs` "like the first again").
    detect_thermal_drift(doc, resolutions, multi_scene, &mut diags);

    // Window disturbances, shader-not-ready notes, & over-budget checks from camera notes/verdicts and `extra.rs`.
    let mut window_notes: BTreeSet<String> = BTreeSet::new();
    let mut over_budget: BTreeSet<String> = BTreeSet::new();
    for run in &doc.runs {
        let scene_prefix = if multi_scene {
            let s = ConfigKey::from_scene_and_picture(run.meta.scene.as_deref(), None);
            format!("{} / ", s.short_scene())
        } else {
            String::new()
        };
        for cam in &run.cameras {
            for note in &cam.notes {
                window_notes.insert(format!("{scene_prefix}{}: {note}", cam.name));
            }
            if let Some(BudgetVerdict::Over(details)) = &cam.budget {
                over_budget.insert(format!("{scene_prefix}{}: {details}", cam.name));
            }
        }
        if let Some(extra) = &run.extra {
            for entry in &extra.entries {
                if let (Some((rw, rh)), Some((aw, ah))) = (entry.requested_size, entry.actual_size)
                    && (rw, rh) != (aw, ah)
                {
                    window_notes.insert(format!(
                        "{scene_prefix}{} ({}): requested {rw}x{rh}, window didn't fit — measured {aw}x{ah}",
                        extra.quality, entry.name
                    ));
                }
                if entry.never_got_steady {
                    window_notes.insert(format!("{scene_prefix}{} ({}): never got steady", extra.quality, entry.name));
                }
                if let Some(reason) = &entry.unmeasured_reason
                    && reason.to_ascii_lowercase().contains("shader")
                {
                    window_notes.insert(format!("{scene_prefix}{} ({}): {reason}", extra.quality, entry.name));
                }
                if let Some(reason) = &entry.not_valid_reason {
                    window_notes.insert(format!("{scene_prefix}{} ({}): {reason}", extra.quality, entry.name));
                }
            }
        }
    }
    if !window_notes.is_empty() {
        let summary: Vec<String> = window_notes.into_iter().take(4).collect();
        diags.push(Diagnostic {
            severity: Severity::Warning,
            kind: DiagnosticKind::WindowDisturbed,
            title: "WINDOW / SETTLE NOTE".to_owned(),
            detail: summary.join("; "),
        });
    }
    if !over_budget.is_empty() {
        let summary: Vec<String> = over_budget.into_iter().take(4).collect();
        diags.push(Diagnostic {
            severity: Severity::Warning,
            kind: DiagnosticKind::OverBudget,
            title: "OVER SCENE BUDGET".to_owned(),
            detail: summary.join("; "),
        });
    }

    diags
}

/// Detects VSync / refresh-rate capping from tight clustering at refresh intervals and/or ablation invariance.
fn detect_vsync(
    doc: &ParsedDocument,
    meta: &RunMeta,
    resolutions: &[ResolutionSummary],
    ablation_samples: &BTreeMap<(ConfigKey, String, String), Vec<&CameraSample>>,
    baseline_lookup: &BTreeMap<(ConfigKey, String), BaselineLookup>,
    multi_scene: bool,
    diags: &mut Vec<Diagnostic>,
) {
    let known_hz = meta.primary_refresh_hz();
    let candidate_targets = build_refresh_targets(known_hz);

    // 1. Check tight clustering at a refresh interval per resolution.
    let mut evidence: Vec<String> = Vec::new();
    let mut strong_vsync = false;

    for res in resolutions {
        // Count how many cameras pin tightly to each target period.
        let mut pinned_by_target: BTreeMap<usize, Vec<(String, f64, Option<f64>)>> = BTreeMap::new();
        let mut near_by_target: BTreeMap<usize, Vec<(String, f64)>> = BTreeMap::new();

        for cam in &res.cameras {
            let Some(p50) = cam.p50_ms else { continue };
            if p50 <= 0.0 {
                continue;
            }
            if let Some((t_idx, target)) = closest_refresh_target(p50, &candidate_targets, 0.025) {
                near_by_target.entry(t_idx).or_default().push((cam.camera.clone(), p50));
                if is_tightly_clustered(cam, target.period_ms) {
                    pinned_by_target.entry(t_idx).or_default().push((cam.camera.clone(), p50, cam.p99_ms));
                }
            }
        }

        // Single or multiple tightly pinned cameras.
        for (t_idx, cams) in &pinned_by_target {
            let target = &candidate_targets[*t_idx];
            let measured_cams = res.cameras.iter().filter(|c| c.p50_ms.is_some()).count();
            // Trigger if at least half of cameras (or >= 2 cameras, or the only camera) are tightly pinned.
            if cams.len() >= 2 || (measured_cams <= 2 && !cams.is_empty()) {
                strong_vsync = true;
                let p50_vals: Vec<f64> = cams.iter().map(|(_, v, _)| *v).collect();
                let med = median(&p50_vals).unwrap_or(target.period_ms);
                let cam_names: Vec<&str> = cams.iter().map(|(n, _, _)| n.as_str()).collect();
                evidence.push(format!(
                    "{}: {} tightly clustered at {:.2} ms ({}) with low spread",
                    cfg_tag(&res.config, multi_scene),
                    cam_names.join("/"),
                    med,
                    target.label,
                ));
            }
        }

        // Cross-camera lock: >= 2 distinct cameras all sitting within 2.5% of the same refresh period
        // AND agreeing with each other within 3% despite viewing different scenes.
        if !strong_vsync {
            for (t_idx, cams) in &near_by_target {
                if cams.len() >= 2 {
                    let target = &candidate_targets[*t_idx];
                    let p50s: Vec<f64> = cams.iter().map(|(_, v)| *v).collect();
                    if let Some(cam_spread) = repeat_spread(&p50s)
                        && cam_spread / target.period_ms <= 0.03
                    {
                        strong_vsync = true;
                        let med = median(&p50s).unwrap_or(target.period_ms);
                        evidence.push(format!(
                            "{}: {} cameras locked to {:.2} ms ({}, cross-camera spread {:.2} ms)",
                            cfg_tag(&res.config, multi_scene),
                            cams.len(),
                            med,
                            target.label,
                            cam_spread,
                        ));
                    }
                }
            }
        }
    }

    // 2. Check ablation invariance: toggling effects off does NOT lower whole-frame time.
    let mut invariant_effects: BTreeMap<ConfigKey, Vec<(String, f64, Option<f64>)>> = BTreeMap::new();
    for ((cfg, off_label, cam_name), samples) in ablation_samples {
        let Some(base) = baseline_lookup.get(&(cfg.clone(), cam_name.clone())) else { continue };
        let Some(base_p50) = base.p50_ms else { continue };
        let valid: Vec<&CameraSample> = samples.iter().copied().filter(|c| c.not_valid_reason.is_none()).collect();
        let off_p50s: Vec<f64> = valid.iter().filter_map(|c| c.frame.as_ref().and_then(|f| f.median_ms)).collect();
        let Some(off_p50) = median(&off_p50s) else { continue };
        let frame_drop = base_p50 - off_p50;

        let off_gpu_totals: Vec<f64> = valid.iter().filter_map(|c| c.gpu.as_ref().and_then(|g| g.total_ms)).collect();
        let gpu_drop = match (base.gpu_total_ms, median(&off_gpu_totals)) {
            (Some(b), Some(o)) => Some(b - o),
            _ => None,
        };

        let near_refresh = closest_refresh_target(base_p50, &candidate_targets, 0.03).is_some();
        let negligible_frame_drop = frame_drop.abs() <= 0.4 || (base_p50 > 0.0 && frame_drop.abs() / base_p50 <= 0.02);

        if negligible_frame_drop && (near_refresh || gpu_drop.is_some_and(|d| d >= 0.5)) {
            invariant_effects.entry(cfg.clone()).or_default().push((off_label.clone(), frame_drop, gpu_drop));
        }
    }

    for (cfg, items) in &invariant_effects {
        let distinct_effects: BTreeSet<&str> = items.iter().map(|(e, _, _)| e.as_str()).collect();
        let any_gpu_dropped = items.iter().any(|(_, _, g)| g.is_some_and(|d| d >= 0.5));
        if distinct_effects.len() >= 2 || any_gpu_dropped || strong_vsync || !items.is_empty() {
            // Require either >= 2 effects invariant, GPU dropped while frame didn't, or baseline sits on a refresh interval.
            let near_any = resolutions
                .iter()
                .find(|r| r.config == *cfg)
                .and_then(|r| r.overall_p50_ms)
                .is_some_and(|p| closest_refresh_target(p, &candidate_targets, 0.03).is_some());
            if distinct_effects.len() >= 2 || any_gpu_dropped || near_any {
                strong_vsync = true;
                let names: Vec<&str> = distinct_effects.into_iter().collect();
                let gpu_note = if any_gpu_dropped { " even though GPU time dropped" } else { "" };
                evidence.push(format!(
                    "{}: disabling {} did not lower frame time (|delta| <= 0.4 ms{})",
                    cfg_tag(cfg, multi_scene),
                    names.join(", "),
                    gpu_note,
                ));
            }
        }
    }

    // 2b. Check `bench/extra.rs` ablation invariance (per scene; toggling off effects doesn't lower frame time).
    let mut extra_held_back_entries: BTreeSet<String> = BTreeSet::new();
    for run in &doc.runs {
        let Some(extra) = &run.extra else { continue };
        let scene_prefix = if multi_scene {
            let s = ConfigKey::from_scene_and_picture(run.meta.scene.as_deref(), None);
            format!("{} / ", s.short_scene())
        } else {
            String::new()
        };
        let first = extra.entries.iter().find(|e| e.kind == ExtraEntryKind::Baseline && e.not_valid_reason.is_none());
        let first_frame = first.and_then(|e| e.frame_ms);
        let first_gpu = first.and_then(|e| e.gpu_ms);
        let mut extra_inv_names: BTreeSet<String> = BTreeSet::new();
        let mut extra_gpu_dropped = false;
        let mut extra_near_refresh = first_frame
            .is_some_and(|f| closest_refresh_target(f, &candidate_targets, 0.03).is_some())
            || first.is_some_and(|e| e.held_back_hz.is_some());

        for entry in &extra.entries {
            if entry.not_valid_reason.is_some() {
                continue;
            }
            if entry.held_back_hz.is_some() {
                extra_held_back_entries.insert(format!("{scene_prefix}{} ({})", extra.quality, entry.name));
                if entry.kind == ExtraEntryKind::Baseline {
                    extra_near_refresh = true;
                }
            }
            if entry.kind != ExtraEntryKind::Ablation {
                continue;
            }
            let frame_drop = match (entry.frame_delta_ms, first_frame, entry.frame_ms) {
                (Some(d), _, _) => Some(-d),
                (None, Some(f0), Some(f)) => Some(f0 - f),
                _ => None,
            };
            let gpu_drop = match (entry.gpu_delta_ms, first_gpu, entry.gpu_ms) {
                (Some(d), _, _) => Some(-d),
                (None, Some(g0), Some(g)) => Some(g0 - g),
                _ => None,
            };
            let Some(drop_ms) = frame_drop else { continue };
            let base_ref = first_frame.unwrap_or(16.67);
            let negligible = drop_ms.abs() <= 0.4 || (base_ref > 0.0 && drop_ms.abs() / base_ref <= 0.02);
            if negligible && (extra_near_refresh || gpu_drop.is_some_and(|d| d >= 0.5)) {
                if let Some(sub) = &entry.subsystem {
                    extra_inv_names.insert(sub.clone());
                }
                if gpu_drop.is_some_and(|d| d >= 0.5) {
                    extra_gpu_dropped = true;
                }
            }
        }

        if extra_inv_names.len() >= 2 || extra_gpu_dropped {
            strong_vsync = true;
            let names: Vec<String> = extra_inv_names.into_iter().collect();
            let gpu_note = if extra_gpu_dropped { " even though GPU time dropped" } else { "" };
            evidence.push(format!(
                "{scene_prefix}{} ({}): disabling {} did not lower frame time (|delta| <= 0.4 ms{})",
                extra.quality,
                extra.camera,
                names.join(", "),
                gpu_note,
            ));
        }
    }

    // 3. Check `bench.rs`'s own `MAYBE HELD BACK` markers (and `extra.rs`'s `. Maybe held back by...`).
    let mut bench_flagged_cams: BTreeSet<String> = doc
        .runs
        .iter()
        .flat_map(|r| {
            let prefix = if multi_scene {
                let s = ConfigKey::from_scene_and_picture(r.meta.scene.as_deref(), None);
                format!("{} / ", s.short_scene())
            } else {
                String::new()
            };
            r.cameras
                .iter()
                .filter(|c| c.bench_held_back && c.not_valid_reason.is_none())
                .map(move |c| format!("{prefix}{}", c.name))
        })
        .collect();
    bench_flagged_cams.extend(extra_held_back_entries);

    if strong_vsync {
        if !bench_flagged_cams.is_empty() {
            let cams: Vec<String> = bench_flagged_cams.into_iter().collect();
            evidence.push(format!("bench.rs also flagged MAYBE HELD BACK on {}", cams.join(", ")));
        }
        diags.push(Diagnostic {
            severity: Severity::Warning,
            kind: DiagnosticKind::VsyncCapped,
            title: "VSYNC / REFRESH-RATE CAP".to_owned(),
            detail: format!("{} — frame times likely reflect display sync, not true GPU speed", evidence.join("; ")),
        });
    } else if !bench_flagged_cams.is_empty() {
        let cams: Vec<String> = bench_flagged_cams.into_iter().collect();
        diags.push(Diagnostic {
            severity: Severity::Info,
            kind: DiagnosticKind::VsyncCapped,
            title: "MAYBE HELD BACK (WIDE SPREAD)".to_owned(),
            detail: format!(
                "bench.rs flagged {} near screen refresh rate, but wide p95/p99 spread suggests uncapped jitter rather than hard VSync",
                cams.join(", ")
            ),
        });
    }
}

#[derive(Debug, Clone)]
struct RefreshTarget {
    period_ms: f64,
    label: String,
    from_screen: bool,
}

fn build_refresh_targets(known_hz: Option<f64>) -> Vec<RefreshTarget> {
    let mut targets = Vec::new();
    if let Some(hz) = known_hz
        && hz > 0.0
    {
        for k in 1..=3 {
            let period = 1000.0 * (k as f64) / hz;
            let label = if k == 1 {
                format!("{hz:.0} Hz VSync")
            } else {
                format!("{hz:.0} Hz / {k} = {:.0} fps VSync", hz / (k as f64))
            };
            targets.push(RefreshTarget { period_ms: period, label, from_screen: true });
        }
    }
    for &hz in &STANDARD_REFRESH_RATES_HZ {
        let period = 1000.0 / hz;
        // Skip duplicates already covered within 1% by screen refresh targets.
        if targets.iter().any(|t| (t.period_ms - period).abs() / period < 0.01) {
            continue;
        }
        targets.push(RefreshTarget { period_ms: period, label: format!("{hz:.0} Hz"), from_screen: false });
    }
    targets
}

fn closest_refresh_target(p50_ms: f64, targets: &[RefreshTarget], rel_tol: f64) -> Option<(usize, &RefreshTarget)> {
    let mut best: Option<(usize, &RefreshTarget, f64)> = None;
    for (idx, t) in targets.iter().enumerate() {
        let rel = (p50_ms - t.period_ms).abs() / t.period_ms;
        if rel <= rel_tol {
            // Prefer screen-reported rate on near ties.
            let better = match best {
                None => true,
                Some((_, prev_t, prev_rel)) => {
                    (t.from_screen && !prev_t.from_screen && rel <= prev_rel + 0.01)
                        || (t.from_screen == prev_t.from_screen && rel < prev_rel)
                }
            };
            if better {
                best = Some((idx, t, rel));
            }
        }
    }
    best.map(|(idx, t, _)| (idx, t))
}

fn is_tightly_clustered(cam: &CameraSummary, target_ms: f64) -> bool {
    let Some(p50) = cam.p50_ms else { return false };
    // Check intra-run tail tightness (p95 first so a single dropped frame in p99 doesn't mask VSync).
    if let Some(p95) = cam.p95_ms {
        let tail = (p95 - p50).max(0.0);
        if tail <= 0.5 || tail / p50 <= 0.05 {
            return true;
        }
        // Wide p95 tail means not tightly pinned!
        return false;
    }
    if let Some(p99) = cam.p99_ms {
        let tail = (p99 - p50).max(0.0);
        return tail <= 1.0 || tail / p50 <= 0.08;
    }
    // If p95/p99 were truncated, fall back to repeat spread when available.
    cam.p50_spread_ms.is_some_and(|s| s / target_ms <= 0.02)
}

/// Detects thermal throttling / heat drift across repeats AND via `bench/extra.rs`'s `"like the first again"` check.
fn detect_thermal_drift(
    doc: &ParsedDocument,
    resolutions: &[ResolutionSummary],
    multi_scene: bool,
    diags: &mut Vec<Diagnostic>,
) {
    let mut findings: Vec<String> = Vec::new();

    for res in resolutions {
        let mut cam_drifts: Vec<(String, f64, f64, f64, f64, usize)> = Vec::new();
        let mut two_repeat_slowdowns: Vec<(String, f64, f64)> = Vec::new();
        let mut two_repeat_total = 0usize;

        for cam in &res.cameras {
            let series = &cam.repeat_p50s;
            let k = series.len();
            if k < 2 {
                continue;
            }
            let first = series[0];
            let last = series[k - 1];
            if first <= 0.0 {
                continue;
            }
            let abs_inc = last - first;
            let rel_inc = abs_inc / first;

            if k == 2 {
                two_repeat_total += 1;
                if abs_inc >= 0.5 && rel_inc >= 0.05 {
                    two_repeat_slowdowns.push((cam.camera.clone(), abs_inc, rel_inc * 100.0));
                }
                continue;
            }

            // k >= 3: full statistical trend check (OLS slope + Pearson r + early-vs-late half + step consistency).
            let Some((slope, r)) = ols_slope_and_r(series) else { continue };
            let half = k / 2;
            let early_mean = series[..half].iter().sum::<f64>() / (half as f64);
            let late_mean = series[k - half..].iter().sum::<f64>() / (half as f64);
            let half_rel = if early_mean > 0.0 { (late_mean - early_mean) / early_mean } else { 0.0 };
            let non_decreasing_steps = series.windows(2).filter(|w| w[1] >= w[0] - 0.05).count();
            let mono_frac = non_decreasing_steps as f64 / (k - 1) as f64;

            if slope > 0.0 && r >= 0.75 && abs_inc >= 0.5 && (rel_inc >= 0.05 || half_rel >= 0.05) && mono_frac >= 0.60
            {
                cam_drifts.push((cam.camera.clone(), abs_inc, rel_inc * 100.0, slope, r, k));
            }
        }

        if !cam_drifts.is_empty() {
            cam_drifts.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
            let worst = &cam_drifts[0];
            let cam_list: Vec<&str> = cam_drifts.iter().map(|(c, _, _, _, _, _)| c.as_str()).collect();
            findings.push(format!(
                "{}: {} slowed across {} repeats (peak {}: +{:.1} ms / +{:.1}%, +{:.2} ms/repeat, r={:.2})",
                cfg_tag(&res.config, multi_scene),
                cam_list.join("/"),
                worst.5,
                worst.0,
                worst.1,
                worst.2,
                worst.3,
                worst.4,
            ));
        } else if two_repeat_total >= 2 && two_repeat_slowdowns.len() == two_repeat_total {
            let pcts: Vec<f64> = two_repeat_slowdowns.iter().map(|(_, _, p)| *p).collect();
            let med_pct = median(&pcts).unwrap_or(0.0);
            if med_pct >= 7.0 {
                findings.push(format!(
                    "{}: all {} cameras slowed in repeat 2 (median +{:.1}% — only 2 repeats, confirm with 3+)",
                    cfg_tag(&res.config, multi_scene),
                    two_repeat_total,
                    med_pct,
                ));
            }
        }
    }

    // Check `bench/extra.rs`'s end-of-run drift check (`like the first again` vs `1920 x 1080`), per scene.
    for run in &doc.runs {
        let Some(extra) = &run.extra else { continue };
        let scene_prefix = if multi_scene {
            let s = ConfigKey::from_scene_and_picture(run.meta.scene.as_deref(), None);
            format!("{} / ", s.short_scene())
        } else {
            String::new()
        };
        let first = extra.entries.iter().find(|e| e.kind == ExtraEntryKind::Baseline && e.not_valid_reason.is_none());
        let again =
            extra.entries.iter().find(|e| e.kind == ExtraEntryKind::RepeatBaseline && e.not_valid_reason.is_none());
        let (Some(first), Some(again)) = (first, again) else { continue };

        // Check GPU drift first when card timing is present (catches heating even under VSync cap).
        if let (Some(g0), Some(g1)) = (first.gpu_ms, again.gpu_ms)
            && g0 > 0.0
        {
            let delta = again.gpu_delta_ms.unwrap_or(g1 - g0);
            let rel = delta / g0;
            if delta >= 0.5 && rel >= 0.05 {
                findings.push(format!(
                    "{scene_prefix}{} ({}): \"like the first again\" GPU slowed by +{:.2} ms (+{:.1}%, {:.2} -> {:.2} ms)",
                    extra.quality,
                    extra.camera,
                    delta,
                    rel * 100.0,
                    g0,
                    g1,
                ));
                continue;
            }
        }

        if let (Some(f0), Some(f1)) = (first.frame_ms, again.frame_ms)
            && f0 > 0.0
        {
            let delta = again.frame_delta_ms.unwrap_or(f1 - f0);
            let rel = delta / f0;
            if delta >= 0.5 && rel >= 0.05 {
                findings.push(format!(
                    "{scene_prefix}{} ({}): \"like the first again\" slowed by +{:.1} ms (+{:.1}%, {:.1} -> {:.1} ms)",
                    extra.quality,
                    extra.camera,
                    delta,
                    rel * 100.0,
                    f0,
                    f1,
                ));
            }
        }
    }

    if !findings.is_empty() {
        diags.push(Diagnostic {
            severity: Severity::Warning,
            kind: DiagnosticKind::ThermalThrottling,
            title: "THERMAL THROTTLING / HEAT DRIFT".to_owned(),
            detail: format!("later repeats systematically slower than earlier repeats: {}", findings.join("; ")),
        });
    }
}

/// Converts a baseline or resolution `ExtraEntry` into a `CameraSample` so it integrates cleanly into
/// the whole-frame table, GPU pass breakdown, and diff engine.
fn extra_entry_to_camera(camera: &str, entry: &crate::model::ExtraEntry) -> CameraSample {
    let frame = entry.frame_ms.map(|m| FrameStats {
        median_ms: Some(m),
        p95_ms: None,
        p99_ms: None,
        worst_ms: None,
        truncated: false,
    });
    let gpu = if entry.gpu_ms.is_some() || !entry.gpu_parts_ms.is_empty() {
        Some(GpuBreakdown {
            total_ms: entry.gpu_ms,
            pictures: None,
            parts_ms: entry.gpu_parts_ms.clone(),
            sea_isolated_ms: None,
            sea_unmeasured_reason: None,
        })
    } else {
        None
    };
    CameraSample {
        name: camera.to_owned(),
        frame,
        gpu,
        bench_held_back: entry.held_back_hz.is_some(),
        bench_held_back_hz: entry.held_back_hz,
        not_valid_reason: entry.not_valid_reason.clone(),
        unmeasured_reason: entry.unmeasured_reason.clone().or_else(|| entry.skipped_reason.clone()),
        ..CameraSample::default()
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DriftPair {
    frame: Option<f64>,
    gpu: Option<f64>,
}

type DriftMap = BTreeMap<ConfigKey, DriftPair>;

/// Extracts `"like the first again"` repeat drifts per `(ConfigKey, camera)` for uncertainty gating.
fn compute_extra_drifts(doc: &ParsedDocument) -> (Vec<ExtraDrift>, DriftMap) {
    let mut drifts = Vec::new();
    let mut by_config: DriftMap = BTreeMap::new();

    for run in &doc.runs {
        let Some(extra) = &run.extra else { continue };
        let first = extra.entries.iter().find(|e| e.kind == ExtraEntryKind::Baseline && e.not_valid_reason.is_none());
        let again =
            extra.entries.iter().find(|e| e.kind == ExtraEntryKind::RepeatBaseline && e.not_valid_reason.is_none());
        let (Some(first), Some(again)) = (first, again) else { continue };

        let base_size = first.actual_size.or(first.requested_size).unwrap_or((1920, 1080));
        let light = run.meta.picture.as_ref().and_then(|p| p.light.clone());
        let pic = PictureInfo {
            width: Some(base_size.0),
            height: Some(base_size.1),
            quality: Some(extra.quality.clone()),
            light,
            vsync_note: None,
        };
        let cfg = ConfigKey::from_scene_and_picture(run.meta.scene.as_deref(), Some(&pic));

        let frame_drift_ms =
            again.frame_delta_ms.or_else(|| first.frame_ms.zip(again.frame_ms).map(|(f0, f1)| f1 - f0));
        let gpu_drift_ms = again.gpu_delta_ms.or_else(|| first.gpu_ms.zip(again.gpu_ms).map(|(g0, g1)| g1 - g0));

        if frame_drift_ms.is_none() && gpu_drift_ms.is_none() {
            continue;
        }

        drifts.push(ExtraDrift { config: cfg.clone(), camera: extra.camera.clone(), frame_drift_ms, gpu_drift_ms });

        // Keep the largest-magnitude drift conservatively when multiple runs share the exact same ConfigKey.
        let slot = by_config.entry(cfg).or_default();
        if let Some(fd) = frame_drift_ms
            && slot.frame.is_none_or(|prev| fd.abs() > prev.abs())
        {
            slot.frame = Some(fd);
        }
        if let Some(gd) = gpu_drift_ms
            && slot.gpu.is_none_or(|prev| gd.abs() > prev.abs())
        {
            slot.gpu = Some(gd);
        }
    }

    (drifts, by_config)
}

struct ExtraAblationBucket {
    camera: String,
    quality: String,
    frame_costs: Vec<f64>,
    gpu_costs: Vec<f64>,
    base_frames: Vec<f64>,
    base_gpus: Vec<f64>,
}

/// Extracts isolated subsystem costs from `bench/extra.rs` ablation lines (`without shadows`, `without SSAO`, etc.).
///
/// Keyed by full [`ConfigKey`] (including `scene`) so scenes never mix, ranked by GPU (card) time whenever
/// present, and gated against `"like the first again"` repeat drift (`too_close_to_tell` when `cost <= |drift|`).
fn compute_extra_ablation_subsystems(
    doc: &ParsedDocument,
    drift_by_config: &DriftMap,
    multi_scene: bool,
) -> Vec<SubsystemCost> {
    let mut buckets: BTreeMap<(ConfigKey, String), ExtraAblationBucket> = BTreeMap::new();

    for run in &doc.runs {
        let Some(extra) = &run.extra else { continue };
        let first = extra.entries.iter().find(|e| e.kind == ExtraEntryKind::Baseline && e.not_valid_reason.is_none());
        let first_frame = first.and_then(|e| e.frame_ms);
        let first_gpu = first.and_then(|e| e.gpu_ms);
        let base_size = first.and_then(|e| e.actual_size.or(e.requested_size)).unwrap_or((1920, 1080));
        let light = run.meta.picture.as_ref().and_then(|p| p.light.clone());
        let pic = PictureInfo {
            width: Some(base_size.0),
            height: Some(base_size.1),
            quality: Some(extra.quality.clone()),
            light,
            vsync_note: None,
        };
        let cfg = ConfigKey::from_scene_and_picture(run.meta.scene.as_deref(), Some(&pic));

        for entry in &extra.entries {
            if entry.kind != ExtraEntryKind::Ablation || entry.not_valid_reason.is_some() {
                continue;
            }
            let Some(sub_name) = &entry.subsystem else { continue };
            // `extra.rs` prints `val - first` from unrounded floats, so prefer `-delta` when present.
            let frame_cost = match (entry.frame_delta_ms, first_frame, entry.frame_ms) {
                (Some(d), _, _) => Some(-d),
                (None, Some(f0), Some(f)) => Some(f0 - f),
                _ => None,
            };
            let gpu_cost = match (entry.gpu_delta_ms, first_gpu, entry.gpu_ms) {
                (Some(d), _, _) => Some(-d),
                (None, Some(g0), Some(g)) => Some(g0 - g),
                _ => None,
            };
            if frame_cost.is_none() && gpu_cost.is_none() {
                continue;
            }

            let bucket = buckets.entry((cfg.clone(), sub_name.clone())).or_insert_with(|| ExtraAblationBucket {
                camera: extra.camera.clone(),
                quality: extra.quality.clone(),
                frame_costs: Vec::new(),
                gpu_costs: Vec::new(),
                base_frames: Vec::new(),
                base_gpus: Vec::new(),
            });
            if let Some(fc) = frame_cost {
                bucket.frame_costs.push(fc);
            }
            if let Some(gc) = gpu_cost {
                bucket.gpu_costs.push(gc);
            }
            if let Some(f0) = first_frame {
                bucket.base_frames.push(f0);
            }
            if let Some(g0) = first_gpu {
                bucket.base_gpus.push(g0);
            }
        }
    }

    let mut out = Vec::new();
    for ((cfg, sub_name), bucket) in buckets {
        let gpu_med = median(&bucket.gpu_costs);
        let frame_med = median(&bucket.frame_costs);
        let (cost_ms, metric, base_med, spread_ms) = if let Some(g) = gpu_med {
            (g, CostMetric::GpuCard, median(&bucket.base_gpus), repeat_spread(&bucket.gpu_costs))
        } else if let Some(f) = frame_med {
            (f, CostMetric::WholeFrame, median(&bucket.base_frames), repeat_spread(&bucket.frame_costs))
        } else {
            continue;
        };

        let share_frame_pct = base_med.filter(|&b| b > 0.0).map(|b| (cost_ms / b) * 100.0);

        let signed_drift_ms = drift_by_config.get(&cfg).and_then(|d| match metric {
            CostMetric::GpuCard => d.gpu,
            CostMetric::WholeFrame => d.frame,
        });
        let uncertainty_ms = signed_drift_ms.map(f64::abs);
        let too_close_to_tell = uncertainty_ms.is_some_and(|u| cost_ms <= u + 1e-9);

        let note = match metric {
            CostMetric::GpuCard => match frame_med {
                Some(f) => Some(format!("{} {}, gpu (frame {f:.1}ms)", bucket.camera, bucket.quality)),
                None => Some(format!("{} {}, gpu", bucket.camera, bucket.quality)),
            },
            CostMetric::WholeFrame => Some(format!("{} {}, frame", bucket.camera, bucket.quality)),
        };

        out.push(SubsystemCost {
            name: sub_name,
            config_label: cfg_tag(&cfg, multi_scene),
            config: cfg,
            source: CostSource::Ablation,
            metric,
            cost_ms,
            share_60_pct: share_60_pct(cost_ms),
            share_30_pct: share_30_pct(cost_ms),
            share_frame_pct,
            peak_camera: Some(bucket.camera),
            peak_ms: Some(cost_ms),
            camera_count: 1,
            spread_ms,
            uncertainty_ms,
            signed_drift_ms,
            too_close_to_tell,
            note,
        });
    }
    out
}

/// Aggregates parsed `physics, on 1 of N processor cores...` sections across runs.
fn summarize_physics(doc: &ParsedDocument) -> Option<PhysicsSummary> {
    if doc.physics.is_empty() {
        return None;
    }

    let first = &doc.physics[0];
    let cores_used = doc.physics.iter().find_map(|p| p.cores_used);
    let cores_total = doc.physics.iter().find_map(|p| p.cores_total);
    let step_budget_ms = doc.physics.iter().find_map(|p| p.step_budget_ms);
    let steps_per_second = doc.physics.iter().find_map(|p| p.steps_per_second);
    let budget_ref = step_budget_ms.unwrap_or(BUDGET_60_MS);

    let mut row_order: Vec<String> = Vec::new();
    let mut row_samples: BTreeMap<String, Vec<&crate::model::PhysicsRow>> = BTreeMap::new();
    for phys in &doc.physics {
        for row in &phys.rows {
            if !row_samples.contains_key(&row.name) {
                row_order.push(row.name.clone());
            }
            row_samples.entry(row.name.clone()).or_default().push(row);
        }
    }

    let mut rows = Vec::with_capacity(row_order.len());
    for name in row_order {
        let samples = &row_samples[&name];
        let medians: Vec<f64> = samples.iter().filter_map(|r| r.median_ms).collect();
        let p95s: Vec<f64> = samples.iter().filter_map(|r| r.p95_ms).collect();
        let worsts: Vec<f64> = samples.iter().filter_map(|r| r.worst_ms).collect();
        let median_ms = median(&medians);
        let p95_ms = median(&p95s);
        let worst_ms = worsts.iter().copied().reduce(f64::max);
        let steps = samples.iter().rev().find_map(|r| r.steps);
        let status = samples.iter().rev().find_map(|r| r.status.clone());
        let unmeasured_reason =
            if median_ms.is_none() { samples.iter().find_map(|r| r.unmeasured_reason.clone()) } else { None };
        let share_budget_pct = median_ms.filter(|_| budget_ref > 0.0).map(|m| (m / budget_ref) * 100.0);

        rows.push(PhysicsRowSummary {
            name,
            repeats: medians.len().max(if unmeasured_reason.is_some() { samples.len() } else { 0 }),
            median_ms,
            p95_ms,
            worst_ms,
            steps,
            share_budget_pct,
            spread_ms: repeat_spread(&medians),
            status,
            unmeasured_reason,
        });
    }

    let _ = first;
    Some(PhysicsSummary { cores_used, cores_total, step_budget_ms, steps_per_second, runs: doc.physics.len(), rows })
}
