//! Multi-LOD 2:1-balanced quadtree chunk streaming manager with velocity lookahead,
//! strict memory budgets, multi-viewer support (ADR-010), and crack-free 4-neighbor stitch masks.

use crate::error::{WorldError, check_non_negative, check_positive, check_range};
use crate::origin::{ChunkCoord, MAX_LOD, WorldPos, chunk_size};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A camera, player, or simulation focus point driving chunk streaming.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Viewer {
    /// World-space viewer position in metres.
    pub position: WorldPos,
    /// World-space viewer velocity in `m/s` (horizontal XZ drives velocity lookahead).
    pub velocity: DVec3,
}

impl Viewer {
    /// Creates a viewer from world position and velocity.
    #[inline]
    pub const fn new(position: WorldPos, velocity: DVec3) -> Self {
        Self { position, velocity }
    }
}

/// 4-neighbor LOD stitching flags for a chunk.
///
/// When a direction bit is `true`, the resident neighbor across that edge is strictly coarser
/// (1 LOD higher in a 2:1-balanced tree), so the renderer/mesher must decimate odd vertices along
/// that edge onto the linear interpolation of their even neighbors to eliminate T-junction cracks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StitchMask {
    /// `-Z` (north) neighbor is coarser.
    pub north: bool,
    /// `+Z` (south) neighbor is coarser.
    pub south: bool,
    /// `+X` (east) neighbor is coarser.
    pub east: bool,
    /// `-X` (west) neighbor is coarser.
    pub west: bool,
}

impl StitchMask {
    /// Packs flags into a 4-bit integer: bit 0 = north, bit 1 = south, bit 2 = east, bit 3 = west.
    #[inline]
    pub const fn to_bits(self) -> u8 {
        (self.north as u8) | ((self.south as u8) << 1) | ((self.east as u8) << 2) | ((self.west as u8) << 3)
    }

    /// True if any edge requires LOD stitching.
    #[inline]
    pub const fn any(self) -> bool {
        self.north || self.south || self.east || self.west
    }
}

/// Validated, RON-serializable configuration for [`StreamManager`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StreamConfig {
    /// Edge length of an LOD 0 chunk in metres (typically `64.0` m).
    pub base_chunk_m: f64,
    /// Coarsest LOD level in the quadtree (`0..=12`, typically `4` -> `1024 m` root chunks).
    pub max_lod: u8,
    /// Radius around the viewer lookahead capsule covered by LOD 0 chunks, in metres.
    pub lod0_radius_m: f64,
    /// Geometric radius multiplier per coarser LOD level (`>= 1.5`, typically `2.0`).
    pub lod_radius_multiplier: f64,
    /// Lookahead horizon in seconds along the viewer's horizontal velocity vector.
    pub lookahead_time_s: f64,
    /// Maximum velocity lookahead reach in metres.
    pub max_lookahead_m: f64,
    /// Priority cone weighting in `[0.0, 0.9]` favouring chunks ahead of viewer velocity.
    pub forward_priority_bias: f64,
    /// Hard upper bound on simultaneously resident chunks (strict memory budget).
    pub max_loaded_chunks: usize,
    /// Maximum number of new chunks loaded per streaming step (prevents frame-time spikes).
    pub max_loads_per_step: usize,
    /// Grace period in steps before evicting an out-of-range chunk when budget is not full.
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

    /// Lower-memory preset tuned for sailing ships (`5–12 m/s`) with long ocean/island horizons.
    pub fn sailing_preset() -> Self {
        Self {
            base_chunk_m: 64.0,
            max_lod: 5,
            lod0_radius_m: 160.0,
            lod_radius_multiplier: 2.0,
            lookahead_time_s: 3.0,
            max_lookahead_m: 96.0,
            forward_priority_bias: 0.40,
            max_loaded_chunks: 320,
            max_loads_per_step: 6,
            eviction_grace_steps: 45,
        }
    }

    /// Parses and validates a [`StreamConfig`] from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, WorldError> {
        let cfg: Self = ron::from_str(ron_str)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serializes this configuration to pretty RON text.
    pub fn to_ron(&self) -> Result<String, WorldError> {
        self.validate()?;
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates all streaming parameters.
    pub fn validate(&self) -> Result<(), WorldError> {
        check_positive("base_chunk_m", self.base_chunk_m)?;
        let max_supported = MAX_LOD.min(12);
        if self.max_lod > max_supported {
            return Err(WorldError::InvalidLod { lod: self.max_lod, max_lod: max_supported });
        }
        check_positive("lod0_radius_m", self.lod0_radius_m)?;
        check_range("lod_radius_multiplier", self.lod_radius_multiplier, 1.5, 4.0)?;
        check_non_negative("lookahead_time_s", self.lookahead_time_s)?;
        check_non_negative("max_lookahead_m", self.max_lookahead_m)?;
        check_range("forward_priority_bias", self.forward_priority_bias, 0.0, 0.9)?;
        if self.max_loaded_chunks < 16 {
            return Err(WorldError::InvalidParameter {
                field: "max_loaded_chunks",
                message: format!("must be >= 16, got {}", self.max_loaded_chunks),
            });
        }
        if self.max_loads_per_step == 0 {
            return Err(WorldError::InvalidParameter {
                field: "max_loads_per_step",
                message: "must be >= 1".to_owned(),
            });
        }
        Ok(())
    }

    /// Radius in metres covered by `lod`.
    #[inline]
    pub fn lod_radius_m(&self, lod: u8) -> f64 {
        self.lod0_radius_m * libm::pow(self.lod_radius_multiplier, f64::from(lod))
    }

    /// Outer streaming horizon radius in metres (`lod_radius_m(max_lod)`).
    #[inline]
    pub fn horizon_radius_m(&self) -> f64 {
        self.lod_radius_m(self.max_lod)
    }
}

/// Metadata for a loaded or scheduled chunk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChunkTicket {
    /// Coordinate of the chunk.
    pub coord: ChunkCoord,
    /// Load urgency score (smaller value = higher priority).
    pub priority: f64,
    /// Active 4-neighbor LOD stitching flags.
    pub stitch: StitchMask,
    /// Step index at which this chunk entered the resident set.
    pub loaded_at_step: u64,
    /// Most recent step index at which this chunk was in the desired set.
    pub last_needed_step: u64,
}

/// Telemetry counters reported after every streaming step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamMetrics {
    /// Monotonic streaming step counter.
    pub step: u64,
    /// Total chunks in the 2:1-balanced desired set this step.
    pub desired_count: usize,
    /// Currently resident chunks (always `<= config.max_loaded_chunks`).
    pub loaded_count: usize,
    /// High-water mark of `loaded_count` across the lifetime of this manager.
    pub peak_loaded_count: usize,
    /// Chunks newly loaded during this step.
    pub loaded_this_step: usize,
    /// Chunks evicted during this step.
    pub unloaded_this_step: usize,
    /// Desired chunks not yet resident at the end of this step.
    pub missing_desired_count: usize,
    /// Desired LOD 0 chunks not yet resident at the end of this step.
    pub missing_lod0_count: usize,
    /// Desired LOD 1 chunks not yet resident at the end of this step.
    pub missing_lod1_count: usize,
    /// Cumulative chunks loaded over the manager's lifetime.
    pub total_loads: u64,
    /// Cumulative chunks unloaded over the manager's lifetime.
    pub total_unloads: u64,
}

/// Delta instructions emitted by [`StreamManager::step`] / [`StreamManager::step_viewers`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StreamUpdate {
    /// Newly resident chunks to mesh/generate, ordered from highest to lowest priority.
    pub to_load: Vec<ChunkTicket>,
    /// Evicted chunks to free, sorted deterministically by [`ChunkCoord`].
    pub to_unload: Vec<ChunkCoord>,
    /// Existing resident chunks whose [`StitchMask`] changed this step.
    pub stitch_updates: Vec<(ChunkCoord, StitchMask)>,
    /// Snapshot of streaming metrics after applying this step.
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
    /// Constructs a new empty [`StreamManager`] from a validated [`StreamConfig`].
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

    /// Returns the active [`StreamConfig`].
    #[inline]
    pub fn config(&self) -> &StreamConfig {
        &self.config
    }

    /// Returns all currently resident chunks keyed deterministically by [`ChunkCoord`].
    #[inline]
    pub fn loaded_chunks(&self) -> &BTreeMap<ChunkCoord, ChunkTicket> {
        &self.loaded
    }

    /// Returns the 2:1-balanced desired chunk set from the most recent step.
    #[inline]
    pub fn desired_chunks(&self) -> &BTreeSet<ChunkCoord> {
        &self.desired
    }

    /// Returns true if `coord` is currently resident.
    #[inline]
    pub fn is_loaded(&self, coord: ChunkCoord) -> bool {
        self.loaded.contains_key(&coord)
    }

    /// Returns the current [`StitchMask`] of a resident chunk, if loaded.
    #[inline]
    pub fn stitch_mask(&self, coord: ChunkCoord) -> Option<StitchMask> {
        self.loaded.get(&coord).map(|t| t.stitch)
    }

    /// Returns the latest [`StreamMetrics`].
    #[inline]
    pub fn metrics(&self) -> StreamMetrics {
        self.metrics
    }

    /// Advances streaming by one step for a single viewer.
    pub fn step(&mut self, viewer_pos: WorldPos, velocity: DVec3) -> StreamUpdate {
        self.step_viewers(&[Viewer::new(viewer_pos, velocity)])
    }

    /// Advances streaming by one step for one or more viewers (ADR-010 multi-player/camera support).
    pub fn step_viewers(&mut self, viewers: &[Viewer]) -> StreamUpdate {
        self.step_internal(viewers, self.config.max_loads_per_step)
    }

    /// Immediately loads all desired chunks (up to `max_loaded_chunks`) in a single pre-pass.
    ///
    /// Useful at level spawn or teleportation so the initial horizon is populated before motion begins.
    pub fn warmup(&mut self, viewers: &[Viewer]) -> StreamUpdate {
        self.step_internal(viewers, self.config.max_loaded_chunks)
    }

    fn step_internal(&mut self, viewers: &[Viewer], load_limit: usize) -> StreamUpdate {
        self.step = self.step.saturating_add(1);
        let queries = self.build_viewer_queries(viewers);
        let desired = self.compute_desired_set(&queries);

        // Score every desired chunk deterministically.
        let mut desired_scores: BTreeMap<ChunkCoord, f64> = BTreeMap::new();
        for &coord in &desired {
            desired_scores.insert(coord, score_chunk(&self.config, coord, &queries));
        }

        // Update timestamps and priority scores on all currently loaded chunks.
        for (&coord, ticket) in &mut self.loaded {
            if let Some(&score) = desired_scores.get(&coord) {
                ticket.priority = score;
                ticket.last_needed_step = self.step;
            } else {
                ticket.priority = score_chunk(&self.config, coord, &queries);
            }
        }

        let mut unloaded_set: BTreeSet<ChunkCoord> = BTreeSet::new();

        // 1. Immediately unload non-desired chunks that are completely superseded by loaded children
        //    or by a loaded desired ancestor, preventing double-rendering of overlapping LODs.
        let superseded: Vec<ChunkCoord> =
            self.loaded.keys().copied().filter(|&c| !desired.contains(&c) && self.is_superseded(c, &desired)).collect();
        for c in superseded {
            self.loaded.remove(&c);
            unloaded_set.insert(c);
        }

        // 2. Evict non-desired chunks whose grace period has expired (unless acting as a temporary
        //    coarse parent holding the place for desired children that are still loading).
        let grace_expired: Vec<ChunkCoord> = self
            .loaded
            .iter()
            .filter(|&(&c, ticket)| {
                !desired.contains(&c)
                    && self.step.saturating_sub(ticket.last_needed_step) >= self.config.eviction_grace_steps
                    && !self.is_fallback_parent(c, &desired)
            })
            .map(|(&c, _)| c)
            .collect();
        for c in grace_expired {
            self.loaded.remove(&c);
            unloaded_set.insert(c);
        }

        // 3. Sort missing desired chunks by urgency (lowest priority score first, deterministic tie-break).
        let mut missing: Vec<(ChunkCoord, f64)> = desired_scores
            .iter()
            .filter(|&(c, _)| !self.loaded.contains_key(c))
            .map(|(&c, &score)| (c, score))
            .collect();
        missing.sort_by(|(ca, sa), (cb, sb)| sa.total_cmp(sb).then_with(|| ca.cmp(cb)));

        // 4. Load up to `load_limit` chunks while strictly upholding `loaded.len() <= max_loaded_chunks`.
        let mut loaded_order: Vec<ChunkCoord> = Vec::new();
        for &(coord, score) in missing.iter().take(load_limit) {
            if self.loaded.len() >= self.config.max_loaded_chunks {
                match self.pick_eviction_victim(&desired, score) {
                    Some(victim) => {
                        self.loaded.remove(&victim);
                        unloaded_set.insert(victim);
                    }
                    None => break,
                }
            }

            let ticket = ChunkTicket {
                coord,
                priority: score,
                stitch: StitchMask::default(),
                loaded_at_step: self.step,
                last_needed_step: self.step,
            };
            self.loaded.insert(coord, ticket);
            loaded_order.push(coord);

            // If completing this child supersedes a loaded non-desired parent, release the parent now.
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

        debug_assert!(self.loaded.len() <= self.config.max_loaded_chunks);

        // 5. Recompute exact 4-neighbor stitch masks for all resident chunks.
        let newly_loaded_set: BTreeSet<ChunkCoord> = loaded_order.iter().copied().collect();
        let all_coords: Vec<ChunkCoord> = self.loaded.keys().copied().collect();
        let mut stitch_updates: Vec<(ChunkCoord, StitchMask)> = Vec::new();

        for coord in all_coords {
            let new_mask = self.compute_stitch_mask(coord);
            if let Some(ticket) = self.loaded.get_mut(&coord) {
                let changed = ticket.stitch != new_mask;
                ticket.stitch = new_mask;
                if changed && !newly_loaded_set.contains(&coord) {
                    stitch_updates.push((coord, new_mask));
                }
            }
        }

        let to_load: Vec<ChunkTicket> = loaded_order.into_iter().filter_map(|c| self.loaded.get(&c).copied()).collect();
        let to_unload: Vec<ChunkCoord> = unloaded_set.into_iter().collect();

        // 6. Compute step metrics.
        let mut missing_desired_count = 0usize;
        let mut missing_lod0_count = 0usize;
        let mut missing_lod1_count = 0usize;
        for &c in &desired {
            if !self.loaded.contains_key(&c) {
                missing_desired_count += 1;
                if c.lod == 0 {
                    missing_lod0_count += 1;
                } else if c.lod == 1 {
                    missing_lod1_count += 1;
                }
            }
        }

        self.desired = desired;
        self.metrics.step = self.step;
        self.metrics.desired_count = self.desired.len();
        self.metrics.loaded_count = self.loaded.len();
        if self.metrics.loaded_count > self.metrics.peak_loaded_count {
            self.metrics.peak_loaded_count = self.metrics.loaded_count;
        }
        self.metrics.loaded_this_step = to_load.len();
        self.metrics.unloaded_this_step = to_unload.len();
        self.metrics.missing_desired_count = missing_desired_count;
        self.metrics.missing_lod0_count = missing_lod0_count;
        self.metrics.missing_lod1_count = missing_lod1_count;
        self.metrics.total_loads = self.metrics.total_loads.saturating_add(to_load.len() as u64);
        self.metrics.total_unloads = self.metrics.total_unloads.saturating_add(to_unload.len() as u64);

        StreamUpdate { to_load, to_unload, stitch_updates, metrics: self.metrics }
    }

    fn build_viewer_queries(&self, viewers: &[Viewer]) -> Vec<ViewerQuery> {
        let mut queries = Vec::with_capacity(viewers.len());
        for v in viewers {
            if !v.position.is_finite()
                || !v.velocity.x.is_finite()
                || !v.velocity.y.is_finite()
                || !v.velocity.z.is_finite()
            {
                continue;
            }
            let pos = v.position.xz();
            let vx = v.velocity.x;
            let vz = v.velocity.z;
            let speed = libm::sqrt(vx * vx + vz * vz);
            if speed > 0.5 {
                let dir = DVec2::new(vx / speed, vz / speed);
                let reach = (speed * self.config.lookahead_time_s).min(self.config.max_lookahead_m);
                queries.push(ViewerQuery { pos, seg_end: pos + dir * reach, vel_dir: Some(dir) });
            } else {
                queries.push(ViewerQuery { pos, seg_end: pos, vel_dir: None });
            }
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

        // Collect all root chunks within horizon of any viewer lookahead segment.
        let mut roots: BTreeSet<ChunkCoord> = BTreeSet::new();
        for q in queries {
            let min_x = q.pos.x.min(q.seg_end.x) - horizon;
            let max_x = q.pos.x.max(q.seg_end.x) + horizon;
            let min_z = q.pos.y.min(q.seg_end.y) - horizon;
            let max_z = q.pos.y.max(q.seg_end.y) + horizon;

            let ix0 = libm::floor(min_x / root_size) as i64;
            let ix1 = libm::floor(max_x / root_size) as i64;
            let iz0 = libm::floor(min_z / root_size) as i64;
            let iz1 = libm::floor(max_z / root_size) as i64;

            for iz in iz0..=iz1 {
                for ix in ix0..=ix1 {
                    let root = ChunkCoord::new(max_lod, ix, iz);
                    if root.distance_to_segment_xz(q.pos, q.seg_end, self.config.base_chunk_m) <= horizon {
                        roots.insert(root);
                    }
                }
            }
        }

        // Recursively subdivide roots wherever any viewer lookahead segment enters the finer LOD radius.
        let mut desired: BTreeSet<ChunkCoord> = BTreeSet::new();
        let mut stack: Vec<ChunkCoord> = roots.into_iter().collect();
        while let Some(chunk) = stack.pop() {
            if chunk.lod > 0 {
                let split_radius = lod_radii[(chunk.lod - 1) as usize];
                let should_split = queries
                    .iter()
                    .any(|q| chunk.distance_to_segment_xz(q.pos, q.seg_end, self.config.base_chunk_m) < split_radius);
                if should_split && let Some(children) = chunk.children() {
                    stack.extend(children);
                    continue;
                }
            }
            desired.insert(chunk);
        }

        // Single bottom-up 2:1 balancing sweep: guarantees every cardinal neighbor differs by at most 1 LOD.
        if max_lod >= 2 {
            let mut level_chunks: Vec<ChunkCoord> = Vec::new();
            let mut lineage = [ChunkCoord::new(0, 0, 0); (MAX_LOD as usize) + 1];
            for lod in 0..=(max_lod - 2) {
                level_chunks.clear();
                level_chunks.extend(desired.iter().copied().filter(|c| c.lod == lod));
                for &chunk in &level_chunks {
                    for neighbor in chunk.neighbors_4() {
                        // Find any ancestor of `neighbor` at LOD >= lod + 2 that is currently a leaf.
                        let mut lineage_len = 0usize;
                        let mut probe = neighbor;
                        while probe.lod < max_lod {
                            let Some(parent) = probe.parent() else { break };
                            lineage[lineage_len] = parent;
                            lineage_len += 1;
                            if parent.lod >= lod + 2 && desired.contains(&parent) {
                                // Split from `parent` down to `lod + 1` along `neighbor`'s lineage.
                                for &to_split in lineage[..lineage_len].iter().rev() {
                                    if to_split.lod <= lod + 1 {
                                        break;
                                    }
                                    if desired.remove(&to_split)
                                        && let Some(children) = to_split.children()
                                    {
                                        for child in children {
                                            desired.insert(child);
                                        }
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
        let Some(children) = coord.children() else {
            return false;
        };
        children.iter().all(|ch| self.loaded.contains_key(ch) || self.all_children_loaded(*ch))
    }

    fn is_superseded(&self, coord: ChunkCoord, desired: &BTreeSet<ChunkCoord>) -> bool {
        if self.all_children_loaded(coord) {
            return true;
        }
        let mut probe = coord;
        while let Some(parent) = probe.parent() {
            if parent.lod > self.config.max_lod {
                break;
            }
            if desired.contains(&parent) && self.loaded.contains_key(&parent) {
                return true;
            }
            probe = parent;
        }
        false
    }

    fn is_fallback_parent(&self, coord: ChunkCoord, desired: &BTreeSet<ChunkCoord>) -> bool {
        if coord.lod == 0 {
            return false;
        }
        desired.iter().any(|&d| d.is_descendant_of(coord) && !self.loaded.contains_key(&d))
    }

    fn pick_eviction_victim(&self, desired: &BTreeSet<ChunkCoord>, incoming_priority: f64) -> Option<ChunkCoord> {
        // First priority for eviction: chunks NOT in `desired` (lowest urgency / oldest LRU first).
        let mut best_non_desired: Option<(ChunkCoord, f64, u64)> = None;
        for (&coord, ticket) in &self.loaded {
            if desired.contains(&coord) {
                continue;
            }
            let replace = match best_non_desired {
                None => true,
                Some((bc, bp, bt)) => {
                    ticket.priority > bp
                        || (ticket.priority == bp && ticket.last_needed_step < bt)
                        || (ticket.priority == bp && ticket.last_needed_step == bt && coord > bc)
                }
            };
            if replace {
                best_non_desired = Some((coord, ticket.priority, ticket.last_needed_step));
            }
        }
        if let Some((victim, _, _)) = best_non_desired {
            return Some(victim);
        }

        // Budget is completely full of desired chunks: only evict if strictly lower priority than incoming.
        let mut worst_desired: Option<(ChunkCoord, f64)> = None;
        for (&coord, ticket) in &self.loaded {
            if ticket.priority > incoming_priority + 1e-9 {
                let replace = match worst_desired {
                    None => true,
                    Some((bc, bp)) => ticket.priority > bp || (ticket.priority == bp && coord > bc),
                };
                if replace {
                    worst_desired = Some((coord, ticket.priority));
                }
            }
        }
        worst_desired.map(|(c, _)| c)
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
        let adj = ChunkCoord::new(coord.lod, coord.x + dx, coord.z + dz);
        if self.loaded.contains_key(&adj) {
            return false;
        }
        let mut probe = adj;
        while probe.lod < self.config.max_lod {
            let Some(parent) = probe.parent() else { break };
            if self.loaded.contains_key(&parent) && !coord.is_descendant_of(parent) {
                return true;
            }
            probe = parent;
        }
        false
    }
}

fn score_chunk(config: &StreamConfig, coord: ChunkCoord, queries: &[ViewerQuery]) -> f64 {
    let mut best = f64::INFINITY;
    let center = coord.center_world_xz(config.base_chunk_m);
    for q in queries {
        let d_seg = coord.distance_to_segment_xz(q.pos, q.seg_end, config.base_chunk_m);
        let d_pt = coord.distance_to_point_xz(q.pos, config.base_chunk_m);
        let directional = if let Some(dir) = q.vel_dir {
            let rel = center - q.pos;
            let rel_len = libm::sqrt(rel.x * rel.x + rel.y * rel.y);
            if rel_len > 1e-6 {
                let cos_angle = ((rel.x * dir.x + rel.y * dir.y) / rel_len).clamp(-1.0, 1.0);
                1.0 - config.forward_priority_bias * cos_angle
            } else {
                1.0 - config.forward_priority_bias
            }
        } else {
            1.0
        };
        let lod_penalty = f64::from(coord.lod) * config.base_chunk_m * 0.5;
        let score = (d_seg + 0.25 * d_pt) * directional + lod_penalty;
        if score < best {
            best = score;
        }
    }
    best
}
