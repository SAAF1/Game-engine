//! Multi-LOD 2:1-balanced quadtree chunk streaming manager with velocity lookahead,
//! strict memory budgets, multi-viewer support, and crack-free 4-neighbor stitch masks.

use crate::error::{
    WorldError, check_all, check_lod, check_non_negative, check_positive, check_ranges, invalid, parse_ron,
    to_ron_pretty,
};
use crate::origin::{ChunkCoord, MAX_LOD, WorldPos, chunk_size};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_STREAM_LOD: u8 = 12;
const MAX_CHUNK_SPAN_RATIO: f64 = 256.0;
const MAX_LOADED_BUDGET: usize = 1_000_000;

/// A camera, player, or simulation focus point driving chunk streaming.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Viewer {
    pub position: WorldPos,
    pub velocity: DVec3,
}

impl Viewer {
    #[inline]
    pub const fn new(position: WorldPos, velocity: DVec3) -> Self {
        Self { position, velocity }
    }
}

/// 4-neighbor LOD stitching flags (`true` when the resident neighbor across that edge is coarser).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StitchMask {
    pub north: bool,
    pub south: bool,
    pub east: bool,
    pub west: bool,
}

impl StitchMask {
    #[inline]
    pub const fn to_bits(self) -> u8 {
        (self.north as u8) | ((self.south as u8) << 1) | ((self.east as u8) << 2) | ((self.west as u8) << 3)
    }
    #[inline]
    pub const fn any(self) -> bool {
        self.north || self.south || self.east || self.west
    }
}

/// Validated, RON-serializable configuration for [`StreamManager`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamConfig {
    pub base_chunk_m: f64,
    pub max_lod: u8,
    pub lod0_radius_m: f64,
    pub lod_radius_multiplier: f64,
    pub lookahead_time_s: f64,
    pub max_lookahead_m: f64,
    pub forward_priority_bias: f64,
    pub max_loaded_chunks: usize,
    pub max_loads_per_step: usize,
    pub eviction_grace_steps: u64,
}

impl Default for StreamConfig {
    fn default() -> Self {
        Self::flight_preset()
    }
}

impl StreamConfig {
    /// Balanced preset tuned for fast flight (`60–120 m/s`) over multi-kilometre landscapes.
    pub fn flight_preset() -> Self {
        Self {
            base_chunk_m: 64.0,
            max_lod: 4,
            lod0_radius_m: 192.0,
            lod_radius_multiplier: 2.0,
            lookahead_time_s: 2.5,
            max_lookahead_m: 320.0,
            forward_priority_bias: 0.55,
            max_loaded_chunks: 512,
            max_loads_per_step: 8,
            eviction_grace_steps: 30,
        }
    }

    /// Lower-memory preset tuned for sailing vessels (`5–12 m/s`) with long horizons.
    pub fn sailing_preset() -> Self {
        Self {
            max_lod: 5,
            lod0_radius_m: 160.0,
            lookahead_time_s: 3.0,
            max_lookahead_m: 96.0,
            forward_priority_bias: 0.40,
            max_loaded_chunks: 320,
            max_loads_per_step: 6,
            eviction_grace_steps: 45,
            ..Self::flight_preset()
        }
    }

    pub fn from_ron(ron_str: &str) -> Result<Self, WorldError> {
        parse_ron(ron_str, Self::validate)
    }
    pub fn to_ron(&self) -> Result<String, WorldError> {
        to_ron_pretty(self, Self::validate)
    }

    /// Validates all streaming parameters and prevents pathological chunk-count explosions.
    pub fn validate(&self) -> Result<(), WorldError> {
        check_all(&[("base_chunk_m", self.base_chunk_m), ("lod0_radius_m", self.lod0_radius_m)], check_positive)?;
        check_lod(self.max_lod, MAX_LOD.min(MAX_STREAM_LOD))?;
        check_ranges(&[
            ("lod_radius_multiplier", self.lod_radius_multiplier, 1.5, 4.0),
            ("forward_priority_bias", self.forward_priority_bias, 0.0, 0.9),
        ])?;
        check_all(
            &[("lookahead_time_s", self.lookahead_time_s), ("max_lookahead_m", self.max_lookahead_m)],
            check_non_negative,
        )?;
        if !(16..=MAX_LOADED_BUDGET).contains(&self.max_loaded_chunks) {
            return Err(invalid(
                "max_loaded_chunks",
                format!("must be in 16..={MAX_LOADED_BUDGET}, got {}", self.max_loaded_chunks),
            ));
        }
        if self.max_loads_per_step == 0 {
            return Err(invalid("max_loads_per_step", "must be >= 1"));
        }
        let (horizon, root_size) = (self.horizon_radius_m(), chunk_size(self.base_chunk_m, self.max_lod));
        if !horizon.is_finite() || !root_size.is_finite() || root_size <= 0.0 {
            return Err(WorldError::NonFinite { field: "horizon_radius_m" });
        }
        let (lod0_span, root_span) =
            (self.lod0_radius_m / self.base_chunk_m, (horizon + self.max_lookahead_m) / root_size);
        if !lod0_span.is_finite() || lod0_span > MAX_CHUNK_SPAN_RATIO {
            return Err(invalid("lod0_radius_m", format!("lod0 span {lod0_span:.1} exceeds {MAX_CHUNK_SPAN_RATIO}")));
        }
        if !root_span.is_finite() || root_span > MAX_CHUNK_SPAN_RATIO {
            return Err(invalid(
                "horizon_radius_m",
                format!("root span {root_span:.1} exceeds {MAX_CHUNK_SPAN_RATIO}"),
            ));
        }
        Ok(())
    }

    #[inline]
    pub fn lod_radius_m(&self, lod: u8) -> f64 {
        self.lod0_radius_m * libm::pow(self.lod_radius_multiplier, f64::from(lod))
    }
    #[inline]
    pub fn horizon_radius_m(&self) -> f64 {
        self.lod_radius_m(self.max_lod)
    }
}

/// Metadata for a loaded or scheduled chunk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChunkTicket {
    pub coord: ChunkCoord,
    pub priority: f64,
    pub stitch: StitchMask,
    pub loaded_at_step: u64,
    pub last_needed_step: u64,
}

/// Telemetry counters reported after every streaming step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamMetrics {
    pub step: u64,
    pub desired_count: usize,
    pub loaded_count: usize,
    pub peak_loaded_count: usize,
    pub loaded_this_step: usize,
    pub unloaded_this_step: usize,
    pub missing_desired_count: usize,
    pub missing_lod0_count: usize,
    pub missing_lod1_count: usize,
    pub total_loads: u64,
    pub total_unloads: u64,
}

/// Delta instructions emitted by [`StreamManager::step`] / [`StreamManager::step_viewers`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StreamUpdate {
    pub to_load: Vec<ChunkTicket>,
    pub to_unload: Vec<ChunkCoord>,
    pub stitch_updates: Vec<(ChunkCoord, StitchMask)>,
    pub metrics: StreamMetrics,
}

#[derive(Clone, Copy, Debug)]
struct ViewerQuery {
    pos: DVec2,
    seg_end: DVec2,
    vel_dir: Option<DVec2>,
}

/// Deterministic multi-LOD quadtree chunk streamer.
#[derive(Clone, Debug)]
pub struct StreamManager {
    config: StreamConfig,
    step: u64,
    loaded: BTreeMap<ChunkCoord, ChunkTicket>,
    desired: BTreeSet<ChunkCoord>,
    metrics: StreamMetrics,
}

impl StreamManager {
    pub fn new(config: StreamConfig) -> Result<Self, WorldError> {
        config.validate()?;
        Ok(Self {
            config,
            step: 0,
            loaded: BTreeMap::new(),
            desired: BTreeSet::new(),
            metrics: StreamMetrics::default(),
        })
    }

    #[inline]
    pub fn config(&self) -> &StreamConfig {
        &self.config
    }
    #[inline]
    pub fn loaded_chunks(&self) -> &BTreeMap<ChunkCoord, ChunkTicket> {
        &self.loaded
    }
    #[inline]
    pub fn desired_chunks(&self) -> &BTreeSet<ChunkCoord> {
        &self.desired
    }
    #[inline]
    pub fn is_loaded(&self, coord: ChunkCoord) -> bool {
        self.loaded.contains_key(&coord)
    }
    #[inline]
    pub fn stitch_mask(&self, coord: ChunkCoord) -> Option<StitchMask> {
        self.loaded.get(&coord).map(|t| t.stitch)
    }
    #[inline]
    pub fn metrics(&self) -> StreamMetrics {
        self.metrics
    }

    pub fn step(&mut self, viewer_pos: WorldPos, velocity: DVec3) -> StreamUpdate {
        self.step_viewers(&[Viewer::new(viewer_pos, velocity)])
    }
    pub fn step_viewers(&mut self, viewers: &[Viewer]) -> StreamUpdate {
        self.step_internal(viewers, self.config.max_loads_per_step)
    }
    pub fn warmup(&mut self, viewers: &[Viewer]) -> StreamUpdate {
        self.step_internal(viewers, self.config.max_loaded_chunks)
    }

    fn step_internal(&mut self, viewers: &[Viewer], load_limit: usize) -> StreamUpdate {
        self.step = self.step.saturating_add(1);
        let queries = self.build_viewer_queries(viewers);
        let desired = self.compute_desired_set(&queries);
        let desired_scores: BTreeMap<ChunkCoord, f64> =
            desired.iter().map(|&c| (c, score_chunk(&self.config, c, &queries))).collect();

        for (&coord, ticket) in &mut self.loaded {
            if let Some(&score) = desired_scores.get(&coord) {
                (ticket.priority, ticket.last_needed_step) = (score, self.step);
            } else {
                ticket.priority = score_chunk(&self.config, coord, &queries);
            }
        }

        let mut unloaded_set: BTreeSet<ChunkCoord> = BTreeSet::new();
        // 1. Evict non-desired chunks superseded by loaded children/ancestors or grace-expired.
        let (step, grace) = (self.step, self.config.eviction_grace_steps);
        let doomed: Vec<ChunkCoord> = self
            .loaded
            .iter()
            .filter(|&(&c, t)| {
                !desired.contains(&c)
                    && (self.is_superseded(c, &desired)
                        || (step.saturating_sub(t.last_needed_step) >= grace && !self.is_fallback_parent(c, &desired)))
            })
            .map(|(&c, _)| c)
            .collect();
        for c in doomed {
            self.loaded.remove(&c);
            unloaded_set.insert(c);
        }

        // 2. Sort missing desired chunks by urgency (lowest priority score first).
        let mut missing: Vec<(ChunkCoord, f64)> =
            desired_scores.iter().filter(|&(c, _)| !self.loaded.contains_key(c)).map(|(&c, &s)| (c, s)).collect();
        missing.sort_by(|(ca, sa), (cb, sb)| sa.total_cmp(sb).then_with(|| ca.cmp(cb)));

        // 3. Load up to `load_limit` chunks while maintaining budget and non-overlapping LODs.
        let mut loaded_order = Vec::new();
        for &(coord, score) in missing.iter().take(load_limit) {
            if coord.lod > 0 {
                let stale: Vec<_> = self
                    .loaded
                    .keys()
                    .copied()
                    .filter(|&c| !desired.contains(&c) && c.is_descendant_of(coord))
                    .collect();
                for c in stale {
                    self.loaded.remove(&c);
                    unloaded_set.insert(c);
                }
            }
            if self.loaded.len() >= self.config.max_loaded_chunks {
                let Some(victim) = self.pick_eviction_victim(&desired, score) else { break };
                self.loaded.remove(&victim);
                unloaded_set.insert(victim);
            }
            self.loaded.insert(
                coord,
                ChunkTicket {
                    coord,
                    priority: score,
                    stitch: StitchMask::default(),
                    loaded_at_step: self.step,
                    last_needed_step: self.step,
                },
            );
            loaded_order.push(coord);

            let mut cursor = coord;
            while let Some(parent) = cursor.parent() {
                if parent.lod > self.config.max_lod {
                    break;
                }
                if self.loaded.contains_key(&parent) && !desired.contains(&parent) && self.all_children_loaded(parent) {
                    self.loaded.remove(&parent);
                    unloaded_set.insert(parent);
                }
                cursor = parent;
            }
        }

        // 4. Recompute 4-neighbor stitch masks for all resident chunks.
        let newly_loaded: BTreeSet<ChunkCoord> = loaded_order.iter().copied().collect();
        let all_coords: Vec<ChunkCoord> = self.loaded.keys().copied().collect();
        let mut stitch_updates = Vec::new();
        for coord in all_coords {
            let new_mask = self.compute_stitch_mask(coord);
            if let Some(ticket) = self.loaded.get_mut(&coord) {
                let changed = ticket.stitch != new_mask;
                ticket.stitch = new_mask;
                if changed && !newly_loaded.contains(&coord) {
                    stitch_updates.push((coord, new_mask));
                }
            }
        }

        let to_load: Vec<ChunkTicket> = loaded_order.into_iter().filter_map(|c| self.loaded.get(&c).copied()).collect();
        let to_unload: Vec<ChunkCoord> = unloaded_set.into_iter().collect();

        // 5. Update step metrics.
        let (m_all, m0, m1) = desired
            .iter()
            .filter(|c| !self.loaded.contains_key(c))
            .fold((0, 0, 0), |(a, l0, l1), c| (a + 1, l0 + usize::from(c.lod == 0), l1 + usize::from(c.lod == 1)));
        self.desired = desired;
        self.metrics = StreamMetrics {
            step: self.step,
            desired_count: self.desired.len(),
            loaded_count: self.loaded.len(),
            peak_loaded_count: self.metrics.peak_loaded_count.max(self.loaded.len()),
            loaded_this_step: to_load.len(),
            unloaded_this_step: to_unload.len(),
            missing_desired_count: m_all,
            missing_lod0_count: m0,
            missing_lod1_count: m1,
            total_loads: self.metrics.total_loads.saturating_add(to_load.len() as u64),
            total_unloads: self.metrics.total_unloads.saturating_add(to_unload.len() as u64),
        };
        StreamUpdate { to_load, to_unload, stitch_updates, metrics: self.metrics }
    }

    fn build_viewer_queries(&self, viewers: &[Viewer]) -> Vec<ViewerQuery> {
        let mut queries = Vec::with_capacity(viewers.len());
        for v in viewers {
            if !v.position.is_finite() {
                continue;
            }
            let (pos, vx, vz) = (v.position.xz(), v.velocity.x, v.velocity.z);
            let speed = if vx.is_finite() && vz.is_finite() { libm::hypot(vx, vz) } else { 0.0 };
            if speed.is_finite() && speed > 0.5 {
                let dir = DVec2::new(vx / speed, vz / speed);
                let seg_end = pos + dir * (speed * self.config.lookahead_time_s).min(self.config.max_lookahead_m);
                if seg_end.is_finite() {
                    queries.push(ViewerQuery { pos, seg_end, vel_dir: Some(dir) });
                    continue;
                }
            }
            queries.push(ViewerQuery { pos, seg_end: pos, vel_dir: None });
        }
        queries
    }

    fn compute_desired_set(&self, queries: &[ViewerQuery]) -> BTreeSet<ChunkCoord> {
        if queries.is_empty() {
            return BTreeSet::new();
        }
        let max_lod = self.config.max_lod;
        let root_size = chunk_size(self.config.base_chunk_m, max_lod);
        let mut lod_radii = [0.0_f64; (MAX_LOD as usize) + 1];
        for lod in 0..=max_lod {
            lod_radii[lod as usize] = self.config.lod_radius_m(lod);
        }
        let horizon = lod_radii[max_lod as usize];

        let mut subdivided: BTreeSet<ChunkCoord> = BTreeSet::new();
        if self.config.eviction_grace_steps > 0 {
            for &c in self.loaded.keys() {
                let mut p = c;
                while let Some(parent) = p.parent() {
                    if parent.lod > max_lod || !subdivided.insert(parent) {
                        break;
                    }
                    p = parent;
                }
            }
        }

        let mut roots: BTreeSet<ChunkCoord> = BTreeSet::new();
        for q in queries {
            let b = [
                (q.pos.x.min(q.seg_end.x) - horizon) / root_size,
                (q.pos.x.max(q.seg_end.x) + horizon) / root_size,
                (q.pos.y.min(q.seg_end.y) - horizon) / root_size,
                (q.pos.y.max(q.seg_end.y) + horizon) / root_size,
            ];
            if b.iter().any(|&v| !v.is_finite() || v.abs() > 1e15) {
                continue;
            }
            for iz in (libm::floor(b[2]) as i64)..=(libm::floor(b[3]) as i64) {
                for ix in (libm::floor(b[0]) as i64)..=(libm::floor(b[1]) as i64) {
                    let root = ChunkCoord::new(max_lod, ix, iz);
                    if root.distance_to_segment_xz(q.pos, q.seg_end, self.config.base_chunk_m) <= horizon {
                        roots.insert(root);
                    }
                }
            }
        }

        let mut desired: BTreeSet<ChunkCoord> = BTreeSet::new();
        let mut stack: Vec<ChunkCoord> = roots.into_iter().collect();
        while let Some(chunk) = stack.pop() {
            if chunk.lod > 0 {
                let split_r = lod_radii[(chunk.lod - 1) as usize];
                let thresh = if subdivided.contains(&chunk) {
                    split_r + (0.1 * split_r).min(0.5 * chunk_size(self.config.base_chunk_m, chunk.lod - 1))
                } else {
                    split_r
                };
                if queries
                    .iter()
                    .any(|q| chunk.distance_to_segment_xz(q.pos, q.seg_end, self.config.base_chunk_m) < thresh)
                    && let Some(children) = chunk.children()
                {
                    stack.extend(children);
                    continue;
                }
            }
            desired.insert(chunk);
        }

        // Bottom-up 2:1 balancing sweep: every cardinal neighbor differs by at most 1 LOD.
        if max_lod >= 2 {
            let mut level = Vec::new();
            let mut lineage = [ChunkCoord::new(0, 0, 0); (MAX_LOD as usize) + 1];
            for lod in 0..=(max_lod - 2) {
                level.clear();
                level.extend(desired.iter().copied().filter(|c| c.lod == lod));
                for &chunk in &level {
                    for nb in chunk.neighbors_4() {
                        let (mut len, mut probe) = (0usize, nb);
                        while probe.lod < max_lod {
                            let Some(parent) = probe.parent() else { break };
                            lineage[len] = parent;
                            len += 1;
                            if parent.lod >= lod + 2 && desired.contains(&parent) {
                                for &to_split in lineage[..len].iter().rev() {
                                    if to_split.lod <= lod + 1 {
                                        break;
                                    }
                                    if desired.remove(&to_split)
                                        && let Some(ch) = to_split.children()
                                    {
                                        desired.extend(ch);
                                    }
                                }
                                break;
                            }
                            probe = parent;
                        }
                    }
                }
            }
        }
        desired
    }

    fn all_children_loaded(&self, coord: ChunkCoord) -> bool {
        coord
            .children()
            .is_some_and(|ch| ch.iter().all(|c| self.loaded.contains_key(c) || self.all_children_loaded(*c)))
    }

    fn is_superseded(&self, coord: ChunkCoord, desired: &BTreeSet<ChunkCoord>) -> bool {
        if self.all_children_loaded(coord) {
            return true;
        }
        let mut p = coord;
        while let Some(parent) = p.parent() {
            if parent.lod > self.config.max_lod {
                break;
            }
            if desired.contains(&parent) && self.loaded.contains_key(&parent) {
                return true;
            }
            p = parent;
        }
        false
    }

    fn is_fallback_parent(&self, coord: ChunkCoord, desired: &BTreeSet<ChunkCoord>) -> bool {
        coord.lod > 0 && desired.iter().any(|&d| d.is_descendant_of(coord) && !self.loaded.contains_key(&d))
    }

    fn pick_eviction_victim(&self, desired: &BTreeSet<ChunkCoord>, incoming_priority: f64) -> Option<ChunkCoord> {
        let best_non = self.loaded.iter().filter(|&(c, _)| !desired.contains(c)).max_by(|&(ca, ta), &(cb, tb)| {
            ta.priority
                .total_cmp(&tb.priority)
                .then_with(|| tb.last_needed_step.cmp(&ta.last_needed_step))
                .then_with(|| ca.cmp(cb))
        });
        if let Some((&victim, _)) = best_non {
            return Some(victim);
        }
        self.loaded
            .iter()
            .filter(|(_, t)| t.priority > incoming_priority + 1e-9)
            .max_by(|&(ca, ta), &(cb, tb)| ta.priority.total_cmp(&tb.priority).then_with(|| ca.cmp(cb)))
            .map(|(&c, _)| c)
    }

    fn compute_stitch_mask(&self, coord: ChunkCoord) -> StitchMask {
        StitchMask {
            north: self.has_coarser_neighbor(coord, 0, -1),
            south: self.has_coarser_neighbor(coord, 0, 1),
            east: self.has_coarser_neighbor(coord, 1, 0),
            west: self.has_coarser_neighbor(coord, -1, 0),
        }
    }

    fn has_coarser_neighbor(&self, coord: ChunkCoord, dx: i64, dz: i64) -> bool {
        let (Some(nx), Some(nz)) = (coord.x.checked_add(dx), coord.z.checked_add(dz)) else { return false };
        let adj = ChunkCoord::new(coord.lod, nx, nz);
        if self.loaded.contains_key(&adj) {
            return false;
        }
        let mut p = adj;
        while p.lod < self.config.max_lod {
            let Some(parent) = p.parent() else { break };
            if self.loaded.contains_key(&parent) && !coord.is_descendant_of(parent) {
                return true;
            }
            p = parent;
        }
        false
    }
}

fn score_chunk(config: &StreamConfig, coord: ChunkCoord, queries: &[ViewerQuery]) -> f64 {
    let center = coord.center_world_xz(config.base_chunk_m);
    let lod_pen = f64::from(coord.lod) * config.base_chunk_m * 0.5;
    queries.iter().fold(f64::INFINITY, |best, q| {
        let d_seg = coord.distance_to_segment_xz(q.pos, q.seg_end, config.base_chunk_m);
        let d_pt = coord.distance_to_point_xz(q.pos, config.base_chunk_m);
        let dir_w = match q.vel_dir {
            Some(dir) => {
                let rel = center - q.pos;
                let len = libm::hypot(rel.x, rel.y);
                let cos_a = if len > 1e-6 && len.is_finite() {
                    ((rel.x * dir.x + rel.y * dir.y) / len).clamp(-1.0, 1.0)
                } else {
                    1.0
                };
                1.0 - config.forward_priority_bias * cos_a
            }
            None => 1.0,
        };
        best.min((d_seg + 0.25 * d_pt) * dir_w + lod_pen)
    })
}
