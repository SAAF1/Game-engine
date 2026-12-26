//! Campaign runner: drives deterministic adversarial scenes over a time or scene budget,
//! deduplicates faults into root-cause clusters, automatically shrinks each cluster's exemplar,
//! and prints a clean summary table.

use crate::checks::{Fault, FaultKind, evaluate};
use crate::scenes::{SceneKind, SceneSpec, generate};
use crate::shrink::{ShrinkResult, shrink};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct CampaignConfig {
    pub seed: u64,
    pub minutes: Option<f64>,
    pub scenes: Option<usize>,
    pub only_kind: Option<SceneKind>,
    pub shrink_faults: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FaultCluster {
    pub fault_kind: FaultKind,
    pub signature: String,
    pub count: usize,
    pub first_scene_kind: SceneKind,
    pub first_seed: u64,
    pub detail: String,
    pub shrink_summary: Option<String>,
    pub minimal_ron: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CampaignSummary {
    pub seed: u64,
    pub elapsed_secs: f64,
    pub total_scenes: usize,
    pub total_faults: usize,
    pub counts_by_kind: BTreeMap<String, usize>,
    pub faults_by_scene_kind: BTreeMap<String, usize>,
    pub faults_by_fault_kind: BTreeMap<String, usize>,
    pub clusters: Vec<FaultCluster>,
}

pub fn run_campaign(cfg: &CampaignConfig) -> CampaignSummary {
    let start = Instant::now();
    let deadline = cfg.minutes.map(|m| start + Duration::from_secs_f64((m * 60.0).max(0.01)));
    let max_scenes = cfg.scenes.unwrap_or(usize::MAX);

    let kinds: Vec<SceneKind> = match cfg.only_kind {
        Some(k) => vec![k],
        None => SceneKind::ALL.to_vec(),
    };

    let mut counts_by_kind: BTreeMap<SceneKind, usize> = kinds.iter().map(|&k| (k, 0)).collect();
    let mut faults_by_scene_kind: BTreeMap<SceneKind, usize> = kinds.iter().map(|&k| (k, 0)).collect();
    let mut faults_by_fault_kind: BTreeMap<FaultKind, usize> = BTreeMap::new();
    let mut cluster_map: BTreeMap<(FaultKind, String), (FaultCluster, Option<SceneSpec>, Fault)> = BTreeMap::new();

    let mut total_scenes = 0usize;
    let mut total_faults = 0usize;
    let mut seq = 0u64;

    while total_scenes < max_scenes {
        if let Some(end) = deadline
            && Instant::now() >= end
        {
            break;
        }
        let kind = kinds[(seq as usize) % kinds.len()];
        let scene_seed = cfg.seed.wrapping_add(seq / kinds.len() as u64);
        seq += 1;

        let spec = generate(kind, scene_seed);
        *counts_by_kind.entry(kind).or_default() += 1;
        total_scenes += 1;

        if let Some(fault) = evaluate(&spec) {
            total_faults += 1;
            *faults_by_scene_kind.entry(kind).or_default() += 1;
            *faults_by_fault_kind.entry(fault.kind).or_default() += 1;

            let key = (fault.kind, fault.signature.clone());
            cluster_map.entry(key).and_modify(|(c, _, _)| c.count += 1).or_insert_with(|| {
                (
                    FaultCluster {
                        fault_kind: fault.kind,
                        signature: fault.signature.clone(),
                        count: 1,
                        first_scene_kind: kind,
                        first_seed: scene_seed,
                        detail: fault.detail.clone(),
                        shrink_summary: None,
                        minimal_ron: None,
                    },
                    Some(spec),
                    fault,
                )
            });
        }
    }

    // Shrink one exemplar per unique root-cause cluster (up to 40 clusters so shrinking stays fast).
    let mut clusters: Vec<FaultCluster> = Vec::with_capacity(cluster_map.len());
    for (idx, (_, (mut cluster, spec_opt, fault))) in cluster_map.into_iter().enumerate() {
        if cfg.shrink_faults
            && idx < 40
            && let Some(spec) = spec_opt
        {
            let ShrinkResult { minimal, fault: min_fault, summary, .. } = shrink(&spec, &fault);
            cluster.detail = min_fault.detail;
            cluster.shrink_summary = Some(summary);
            cluster.minimal_ron = ron::ser::to_string_pretty(&minimal, ron::ser::PrettyConfig::default()).ok();
        }
        clusters.push(cluster);
    }

    // Sort clusters worst-first: Panics, NonFinite, NonDeterminism, Tunneling, ShipFailure, CharacterFailure, EnergyGrowth, StepTimeSpike, BadRon, then by count desc.
    clusters.sort_by(|a, b| a.fault_kind.cmp(&b.fault_kind).then_with(|| b.count.cmp(&a.count)));

    CampaignSummary {
        seed: cfg.seed,
        elapsed_secs: start.elapsed().as_secs_f64(),
        total_scenes,
        total_faults,
        counts_by_kind: counts_by_kind.into_iter().map(|(k, v)| (k.name().to_string(), v)).collect(),
        faults_by_scene_kind: faults_by_scene_kind.into_iter().map(|(k, v)| (k.name().to_string(), v)).collect(),
        faults_by_fault_kind: faults_by_fault_kind.into_iter().map(|(k, v)| (k.name().to_string(), v)).collect(),
        clusters,
    }
}

pub fn print_summary(summary: &CampaignSummary) {
    let rate = summary.total_scenes as f64 / summary.elapsed_secs.max(1e-6);
    println!("=========================================================================");
    println!(
        "BREAKER SUMMARY  |  seed={}  |  {:.2}s  |  {} scenes ({:.1}/s)  |  {} faults ({} unique)",
        summary.seed,
        summary.elapsed_secs,
        summary.total_scenes,
        rate,
        summary.total_faults,
        summary.clusters.len()
    );
    println!("=========================================================================");
    println!("{:<20} | {:>10} | {:>10}", "Scene kind", "Scenes", "Faults");
    println!("{:-<20}-+-{:-<10}-+-{:-<10}", "", "", "");
    for (kind, &count) in &summary.counts_by_kind {
        let faults = summary.faults_by_scene_kind.get(kind).copied().unwrap_or(0);
        println!("{:<20} | {:>10} | {:>10}", kind, count, faults);
    }
    println!("{:-<20}-+-{:-<10}-+-{:-<10}", "", "", "");
    println!("{:<20} | {:>10} | {:>10}", "TOTAL", summary.total_scenes, summary.total_faults);

    if !summary.faults_by_fault_kind.is_empty() {
        println!("\nFaults by oracle:");
        for (fk, &count) in &summary.faults_by_fault_kind {
            println!("  {:<18}: {}", fk, count);
        }
    }

    if !summary.clusters.is_empty() {
        println!("\nUnique fault clusters (worst first):");
        for (i, c) in summary.clusters.iter().enumerate() {
            println!(
                "  [{:>2}] {:<16} x{:<5} | kind={:<16} seed={:<6} | {}",
                i + 1,
                c.fault_kind.name(),
                c.count,
                c.first_scene_kind.name(),
                c.first_seed,
                c.signature,
            );
            println!("       detail: {}", c.detail);
            if let Some(ref s) = c.shrink_summary {
                println!("       shrunk: {s}");
            }
        }
    }
}
