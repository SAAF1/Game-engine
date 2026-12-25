//! Multi-frame A* pathfinding and Simple Stupid Funnel Algorithm (SSFA) string-pulling.
//!
//! # Algorithm
//! 1. **Graph A\*** searches across polygon adjacency portals, same-frame [`OffMeshLink`]s, and
//!    currently active inter-frame [`DynamicBridge`]s, filtering by [`AgentCapabilities`] (slope,
//!    headroom/crouch, ladder/dropdown ability) and applying surface/slope/wetness costs.
//! 2. **SSFA String-Pulling** (Mononen / Recast, 2010) runs on each contiguous single-frame
//!    polygon run, tightening left/right portal boundaries in local XZ coordinates so paths hug
//!    corners with exact shortest Euclidean distance and zero polygon-centroid zigzagging.

use crate::error::NavError;
use crate::mesh::{FrameId, LinkKind, NavLocation, NavMesh, NavWorld, dist_xz, tri_area2_xz, vec3_len};
use eng_core::DVec3;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};

/// Funnel collinearity tolerance (m²).
const FUNNEL_EPS: f64 = 1e-12;

/// Minimum squared XZ distance to consider two funnel vertices distinct (m²).
const VERTEX_EQ_SQ: f64 = 1e-18;

/// Locomotion capabilities and path-cost preferences for an agent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentCapabilities {
    /// Agent collision cylinder radius (m).
    pub radius: f64,
    /// Standing headroom requirement (m).
    pub standing_height: f64,
    /// Crouching headroom requirement (m).
    pub crouch_height: f64,
    /// Maximum traversable effective ground slope relative to world `+Y` (rad).
    pub max_slope_rad: f64,
    pub can_climb_ladders: bool,
    pub can_crouch: bool,
    pub can_drop_down: bool,
    /// Additional traversal cost per radian of effective ground slope.
    pub slope_cost_weight: f64,
    /// Additional traversal cost scaled by `(1.0 - mu)` for slippery wet/icy surfaces.
    pub wetness_cost_weight: f64,
}

impl Default for AgentCapabilities {
    fn default() -> Self {
        Self {
            radius: 0.35,
            standing_height: 1.80,
            crouch_height: 1.15,
            max_slope_rad: 45.0_f64.to_radians(),
            can_climb_ladders: true,
            can_crouch: true,
            can_drop_down: true,
            slope_cost_weight: 0.6,
            wetness_cost_weight: 0.5,
        }
    }
}

impl AgentCapabilities {
    /// Validates that all numeric fields are finite and within physical bounds.
    pub fn validate(&self) -> Result<(), NavError> {
        if !self.radius.is_finite() || self.radius <= 0.0 {
            return Err(NavError::invalid_config("AgentCapabilities.radius", "must be finite and > 0"));
        }
        if !self.standing_height.is_finite() || self.standing_height <= 0.0 {
            return Err(NavError::invalid_config("AgentCapabilities.standing_height", "must be finite and > 0"));
        }
        if !self.crouch_height.is_finite() || self.crouch_height <= 0.0 || self.crouch_height > self.standing_height {
            return Err(NavError::invalid_config(
                "AgentCapabilities.crouch_height",
                "must be finite, > 0, and <= standing_height",
            ));
        }
        if !self.max_slope_rad.is_finite() || !(0.0..=std::f64::consts::FRAC_PI_2).contains(&self.max_slope_rad) {
            return Err(NavError::invalid_config("AgentCapabilities.max_slope_rad", "must be finite in [0, pi/2]"));
        }
        if !self.slope_cost_weight.is_finite() || self.slope_cost_weight < 0.0 {
            return Err(NavError::invalid_config("AgentCapabilities.slope_cost_weight", "must be finite and >= 0"));
        }
        if !self.wetness_cost_weight.is_finite() || self.wetness_cost_weight < 0.0 {
            return Err(NavError::invalid_config("AgentCapabilities.wetness_cost_weight", "must be finite and >= 0"));
        }
        Ok(())
    }

    /// Returns `true` if the agent fits beneath `clearance_height` (standing or crouching).
    #[inline]
    pub fn fits_clearance(&self, clearance_height: f64) -> bool {
        if clearance_height >= self.standing_height {
            true
        } else {
            self.can_crouch && clearance_height >= self.crouch_height
        }
    }

    /// Returns `true` if the agent can traverse a link of `kind` with the given clearance height.
    #[inline]
    pub fn can_use_link(&self, kind: LinkKind, clearance_height: f64) -> bool {
        if !self.fits_clearance(clearance_height) {
            return false;
        }
        match kind {
            LinkKind::Ladder => self.can_climb_ladders,
            LinkKind::DropDown => self.can_drop_down,
            LinkKind::Stairs | LinkKind::Doorway | LinkKind::Gangplank => true,
        }
    }

    /// Deserializes and validates `AgentCapabilities` from RON.
    pub fn from_ron(ron_str: &str) -> Result<Self, NavError> {
        let caps: Self = ron::from_str(ron_str)?;
        caps.validate()?;
        Ok(caps)
    }

    /// Serializes `AgentCapabilities` to pretty-printed RON.
    pub fn to_ron(&self) -> Result<String, NavError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
}

/// Semantic role of a [`Waypoint`] along a [`NavPath`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaypointKind {
    /// Normal walking waypoint on a convex polygon surface.
    Walk,
    /// Departure point of a same-frame [`OffMeshLink`].
    OffMeshLinkStart { link_id: u64, kind: LinkKind, forward: bool },
    /// Arrival point of a same-frame [`OffMeshLink`].
    OffMeshLinkEnd { link_id: u64, kind: LinkKind },
    /// Departure point of an inter-frame [`DynamicBridge`].
    DynamicBridgeStart { bridge_id: u64, kind: LinkKind, from_a_to_b: bool },
    /// Arrival point of an inter-frame [`DynamicBridge`].
    DynamicBridgeEnd { bridge_id: u64, kind: LinkKind },
}

/// A single local-frame waypoint along a multi-frame navigation path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waypoint {
    pub frame_id: FrameId,
    pub poly: usize,
    pub local_pos: DVec3,
    pub kind: WaypointKind,
}

/// Summary smoothness and transition metrics for a [`NavPath`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathMetrics {
    pub total_length_m: f64,
    pub waypoint_count: usize,
    pub max_turn_angle_rad: f64,
    pub mean_turn_angle_rad: f64,
    pub off_mesh_transitions: usize,
    pub frame_transitions: usize,
}

/// Complete string-pulled navigation path across one or more reference frames.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavPath {
    pub waypoints: Vec<Waypoint>,
    /// Underlying sequence of `(frame_id, poly_idx)` corridor polygons returned by A*.
    pub corridor: Vec<(FrameId, usize)>,
    /// Total A* cost of the chosen corridor.
    pub total_cost: f64,
}

impl NavPath {
    /// Sum of Euclidean segment lengths in local frame coordinates (for single-frame paths this
    /// equals exact world length; for multi-frame paths use [`Self::world_length`]).
    pub fn local_length(&self) -> f64 {
        let mut total = 0.0;
        for w in self.waypoints.windows(2) {
            if w[0].frame_id == w[1].frame_id {
                total += vec3_len(w[1].local_pos - w[0].local_pos);
            }
        }
        total
    }

    /// Total world-space Euclidean length evaluated at the current frame poses in `world`.
    pub fn world_length(&self, world: &NavWorld) -> Option<f64> {
        let mut total = 0.0;
        for w in self.waypoints.windows(2) {
            let p0 = world.point_to_world(w[0].frame_id, w[0].local_pos)?;
            let p1 = world.point_to_world(w[1].frame_id, w[1].local_pos)?;
            total += vec3_len(p1 - p0);
        }
        Some(total)
    }

    /// Computes smoothness metrics (turn angles, length, link/frame counts) in world coordinates.
    pub fn smoothness_metrics(&self, world: &NavWorld) -> Option<PathMetrics> {
        let mut world_pts = Vec::with_capacity(self.waypoints.len());
        for wp in &self.waypoints {
            world_pts.push(world.point_to_world(wp.frame_id, wp.local_pos)?);
        }

        let mut total_length_m = 0.0;
        for seg in world_pts.windows(2) {
            total_length_m += vec3_len(seg[1] - seg[0]);
        }

        let mut max_turn = 0.0_f64;
        let mut sum_turn = 0.0_f64;
        let mut turn_count = 0usize;
        for tri in world_pts.windows(3) {
            let d0 = tri[1] - tri[0];
            let d1 = tri[2] - tri[1];
            let l0 = vec3_len(d0);
            let l1 = vec3_len(d1);
            if l0 > 1e-9 && l1 > 1e-9 {
                let cos_a = (d0.dot(d1) / (l0 * l1)).clamp(-1.0, 1.0);
                let angle = libm::acos(cos_a);
                max_turn = max_turn.max(angle);
                sum_turn += angle;
                turn_count += 1;
            }
        }

        let mut off_mesh_transitions = 0usize;
        let mut frame_transitions = 0usize;
        for wp in &self.waypoints {
            match wp.kind {
                WaypointKind::OffMeshLinkStart { .. } => off_mesh_transitions += 1,
                WaypointKind::DynamicBridgeStart { .. } => frame_transitions += 1,
                _ => {}
            }
        }

        Some(PathMetrics {
            total_length_m,
            waypoint_count: self.waypoints.len(),
            max_turn_angle_rad: max_turn,
            mean_turn_angle_rad: if turn_count > 0 { sum_turn / (turn_count as f64) } else { 0.0 },
            off_mesh_transitions,
            frame_transitions,
        })
    }

    /// Validates that every waypoint lies on its declared frame and polygon within `tol` metres.
    pub fn validate(&self, world: &NavWorld, tol: f64) -> bool {
        if self.waypoints.is_empty() {
            return false;
        }
        for wp in &self.waypoints {
            let Some(frame) = world.frame(wp.frame_id) else {
                return false;
            };
            let Some(poly) = frame.mesh.polygons.get(wp.poly) else {
                return false;
            };
            let closest = poly.closest_point_3d(wp.local_pos);
            if vec3_len(wp.local_pos - closest) > tol {
                return false;
            }
        }
        true
    }
}

/// Internal A* node identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct NodeKey {
    frame_id: FrameId,
    poly: usize,
}

/// Edge transition recorded in the A* parent map.
#[derive(Clone, Copy, Debug)]
enum ParentEdge {
    /// Standard shared portal edge between two polygons in the same frame.
    Portal { prev: NodeKey },
    /// Same-frame off-mesh link transition.
    OffMesh { prev: NodeKey, link_idx: usize, forward: bool },
    /// Inter-frame dynamic bridge transition.
    Bridge { prev: NodeKey, bridge_id: u64, from_a_to_b: bool },
}

/// Deterministic min-heap entry for A*.
#[derive(Clone, Copy, Debug)]
struct OpenEntry {
    f_score: f64,
    g_score: f64,
    node: NodeKey,
}

impl PartialEq for OpenEntry {
    fn eq(&self, other: &Self) -> bool {
        self.f_score.to_bits() == other.f_score.to_bits()
            && self.g_score.to_bits() == other.g_score.to_bits()
            && self.node == other.node
    }
}

impl Eq for OpenEntry {}

impl Ord for OpenEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse order for BinaryHeap (min-heap on f_score, then g_score, then NodeKey).
        other
            .f_score
            .total_cmp(&self.f_score)
            .then_with(|| other.g_score.total_cmp(&self.g_score))
            .then_with(|| other.node.cmp(&self.node))
    }
}

impl PartialOrd for OpenEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Computes the minimum cost factor in the world so the A* Euclidean heuristic remains admissible.
fn min_admissible_cost_scale(world: &NavWorld) -> f64 {
    let mut min_scale = 1.0_f64;
    for (_, frame) in world.frames() {
        for poly in &frame.mesh.polygons {
            min_scale = min_scale.min(poly.cost_multiplier);
        }
        for link in &frame.mesh.off_mesh_links {
            min_scale = min_scale.min(link.cost_multiplier / link.speed_multiplier);
        }
    }
    for (_, bridge) in world.bridges() {
        min_scale = min_scale.min(bridge.cost_multiplier / bridge.speed_multiplier);
    }
    min_scale.clamp(0.05, 1.0)
}

/// Computes effective traversal cost multiplier for entering a polygon.
fn poly_traversal_multiplier(world: &NavWorld, node: NodeKey, caps: &AgentCapabilities) -> Option<f64> {
    let frame = world.frame(node.frame_id)?;
    let poly = frame.mesh.polygons.get(node.poly)?;
    if !caps.fits_clearance(poly.clearance_height) {
        return None;
    }
    let slope = poly.slope_rad(&frame.pose);
    if slope > caps.max_slope_rad + 1e-9 {
        return None;
    }
    let mu = frame.surface_condition.effective_friction(poly.surface);
    let slip_penalty = (1.0 - mu).max(0.0);
    let factor =
        poly.cost_multiplier * (1.0 + caps.slope_cost_weight * slope + caps.wetness_cost_weight * slip_penalty);
    Some(factor.max(1e-6))
}

/// Heuristic lower bound from `(node, local_pos)` to `goal`.
fn heuristic(world: &NavWorld, node: NodeKey, local_pos: DVec3, goal: &NavLocation, min_scale: f64) -> f64 {
    if node.frame_id == goal.frame_id {
        // Staying in local space avoids world-translation precision loss and preserves exact moving-frame invariance.
        min_scale * vec3_len(goal.local_pos - local_pos)
    } else if let Some(p_world) = world.point_to_world(node.frame_id, local_pos) {
        min_scale * vec3_len(goal.world_pos - p_world)
    } else {
        0.0
    }
}

/// Finds an optimal, string-pulled multi-frame path from `start` to `goal` respecting `caps`.
///
/// Returns `Ok(Some(path))` if reachable, `Ok(None)` if no valid path exists under the agent's
/// capabilities and currently active dynamic bridges, or `Err(NavError)` if `caps` is invalid.
pub fn find_path(
    world: &NavWorld,
    start: NavLocation,
    goal: NavLocation,
    caps: &AgentCapabilities,
) -> Result<Option<NavPath>, NavError> {
    caps.validate()?;

    let start_key = NodeKey { frame_id: start.frame_id, poly: start.poly };
    let goal_key = NodeKey { frame_id: goal.frame_id, poly: goal.poly };

    // Verify start and goal polygons exist and are walkable by this agent.
    if poly_traversal_multiplier(world, start_key, caps).is_none()
        || poly_traversal_multiplier(world, goal_key, caps).is_none()
    {
        return Ok(None);
    }

    // Fast path: start and goal on the exact same polygon in the same frame.
    if start_key == goal_key {
        let mult = poly_traversal_multiplier(world, start_key, caps).unwrap_or(1.0);
        let dist = vec3_len(goal.local_pos - start.local_pos);
        let mut waypoints = vec![Waypoint {
            frame_id: start.frame_id,
            poly: start.poly,
            local_pos: start.local_pos,
            kind: WaypointKind::Walk,
        }];
        if dist > 1e-9 {
            waypoints.push(Waypoint {
                frame_id: goal.frame_id,
                poly: goal.poly,
                local_pos: goal.local_pos,
                kind: WaypointKind::Walk,
            });
        }
        return Ok(Some(NavPath { waypoints, corridor: vec![(start.frame_id, start.poly)], total_cost: dist * mult }));
    }

    let min_scale = min_admissible_cost_scale(world);
    let mut open = BinaryHeap::new();
    let mut g_scores: BTreeMap<NodeKey, f64> = BTreeMap::new();
    let mut entry_pos: BTreeMap<NodeKey, DVec3> = BTreeMap::new();
    let mut parents: BTreeMap<NodeKey, ParentEdge> = BTreeMap::new();

    g_scores.insert(start_key, 0.0);
    entry_pos.insert(start_key, start.local_pos);
    open.push(OpenEntry {
        f_score: heuristic(world, start_key, start.local_pos, &goal, min_scale),
        g_score: 0.0,
        node: start_key,
    });

    let mut reached = false;
    let mut goal_cost = 0.0;

    while let Some(current) = open.pop() {
        let best_g = g_scores.get(&current.node).copied().unwrap_or(f64::INFINITY);
        if current.g_score > best_g + 1e-12 {
            continue;
        }
        if current.node == goal_key {
            let cur_pos = entry_pos[&current.node];
            let mult = poly_traversal_multiplier(world, goal_key, caps).unwrap_or(1.0);
            goal_cost = current.g_score + vec3_len(goal.local_pos - cur_pos) * mult;
            reached = true;
            break;
        }

        let cur_pos = entry_pos[&current.node];
        let Some(frame) = world.frame(current.node.frame_id) else {
            continue;
        };
        let poly = &frame.mesh.polygons[current.node.poly];

        // 1. Expand polygon neighbor portals in the same frame.
        for nb_opt in &poly.neighbors {
            let Some(nb_poly) = *nb_opt else {
                continue;
            };
            let next_key = NodeKey { frame_id: current.node.frame_id, poly: nb_poly };
            let Some(mult) = poly_traversal_multiplier(world, next_key, caps) else {
                continue;
            };
            let portal_mid =
                poly.portal_midpoint_to(nb_poly).unwrap_or_else(|| frame.mesh.polygons[nb_poly].centroid());
            let step_dist = vec3_len(portal_mid - cur_pos);
            let tentative_g = current.g_score + step_dist * mult;
            if tentative_g + 1e-12 < g_scores.get(&next_key).copied().unwrap_or(f64::INFINITY) {
                g_scores.insert(next_key, tentative_g);
                entry_pos.insert(next_key, portal_mid);
                parents.insert(next_key, ParentEdge::Portal { prev: current.node });
                let f = tentative_g + heuristic(world, next_key, portal_mid, &goal, min_scale);
                open.push(OpenEntry { f_score: f, g_score: tentative_g, node: next_key });
            }
        }

        // 2. Expand same-frame off-mesh links.
        for (link_idx, link) in frame.mesh.off_mesh_links.iter().enumerate() {
            if !caps.can_use_link(link.kind, link.clearance_height) {
                continue;
            }
            let transition = if link.start_poly == current.node.poly {
                Some((link.end_poly, link.start_pos, link.end_pos, true))
            } else if link.bidirectional && link.end_poly == current.node.poly {
                Some((link.start_poly, link.end_pos, link.start_pos, false))
            } else {
                None
            };
            let Some((dst_poly, depart_pos, arrive_pos, forward)) = transition else {
                continue;
            };
            let next_key = NodeKey { frame_id: current.node.frame_id, poly: dst_poly };
            if poly_traversal_multiplier(world, next_key, caps).is_none() {
                continue;
            }
            let cur_mult = poly_traversal_multiplier(world, current.node, caps).unwrap_or(1.0);
            let approach_cost = vec3_len(depart_pos - cur_pos) * cur_mult;
            let link_cost = (link.span_length().max(0.1) / link.speed_multiplier) * link.cost_multiplier;
            let tentative_g = current.g_score + approach_cost + link_cost;
            if tentative_g + 1e-12 < g_scores.get(&next_key).copied().unwrap_or(f64::INFINITY) {
                g_scores.insert(next_key, tentative_g);
                entry_pos.insert(next_key, arrive_pos);
                parents.insert(next_key, ParentEdge::OffMesh { prev: current.node, link_idx, forward });
                let f = tentative_g + heuristic(world, next_key, arrive_pos, &goal, min_scale);
                open.push(OpenEntry { f_score: f, g_score: tentative_g, node: next_key });
            }
        }

        // 3. Expand active dynamic bridges leaving this frame & polygon.
        for (&bridge_id, bridge) in world.bridges() {
            if !caps.can_use_link(bridge.kind, bridge.clearance_height) {
                continue;
            }
            let transition = if bridge.frame_a == current.node.frame_id && bridge.poly_a == current.node.poly {
                Some((bridge.frame_b, bridge.poly_b, bridge.local_pos_a, bridge.local_pos_b, true))
            } else if bridge.bidirectional
                && bridge.frame_b == current.node.frame_id
                && bridge.poly_b == current.node.poly
            {
                Some((bridge.frame_a, bridge.poly_a, bridge.local_pos_b, bridge.local_pos_a, false))
            } else {
                None
            };
            let Some((dst_frame, dst_poly, depart_local, arrive_local, from_a_to_b)) = transition else {
                continue;
            };
            let (Some(fa), Some(fb)) = (world.frame(bridge.frame_a), world.frame(bridge.frame_b)) else {
                continue;
            };
            if !bridge.is_active(&fa.pose, &fb.pose) {
                continue;
            }
            let next_key = NodeKey { frame_id: dst_frame, poly: dst_poly };
            if poly_traversal_multiplier(world, next_key, caps).is_none() {
                continue;
            }
            let cur_mult = poly_traversal_multiplier(world, current.node, caps).unwrap_or(1.0);
            let approach_cost = vec3_len(depart_local - cur_pos) * cur_mult;
            let span = bridge.world_span(&fa.pose, &fb.pose).max(0.1);
            let bridge_cost = (span / bridge.speed_multiplier) * bridge.cost_multiplier;
            let tentative_g = current.g_score + approach_cost + bridge_cost;
            if tentative_g + 1e-12 < g_scores.get(&next_key).copied().unwrap_or(f64::INFINITY) {
                g_scores.insert(next_key, tentative_g);
                entry_pos.insert(next_key, arrive_local);
                parents.insert(next_key, ParentEdge::Bridge { prev: current.node, bridge_id, from_a_to_b });
                let f = tentative_g + heuristic(world, next_key, arrive_local, &goal, min_scale);
                open.push(OpenEntry { f_score: f, g_score: tentative_g, node: next_key });
            }
        }
    }

    if !reached {
        return Ok(None);
    }

    // Reconstruct corridor steps in forward order.
    let mut rev_steps: Vec<(NodeKey, Option<ParentEdge>)> = Vec::new();
    let mut cursor = goal_key;
    while cursor != start_key {
        let edge = parents[&cursor];
        rev_steps.push((cursor, Some(edge)));
        cursor = match edge {
            ParentEdge::Portal { prev } | ParentEdge::OffMesh { prev, .. } | ParentEdge::Bridge { prev, .. } => prev,
        };
    }
    rev_steps.push((start_key, None));
    rev_steps.reverse();

    let corridor: Vec<(FrameId, usize)> = rev_steps.iter().map(|(k, _)| (k.frame_id, k.poly)).collect();

    // Split corridor into contiguous single-frame polygon runs separated by off-mesh/bridge links,
    // and run exact SSFA funnel string-pulling on each run!
    let mut waypoints: Vec<Waypoint> = Vec::new();
    let mut run_frame = start.frame_id;
    let mut run_polys: Vec<usize> = vec![start.poly];
    let mut run_start = start.local_pos;
    let mut run_start_kind = WaypointKind::Walk;

    for &(node, edge_opt) in rev_steps.iter().skip(1) {
        match edge_opt.expect("non-start node always has a parent edge") {
            ParentEdge::Portal { .. } => {
                run_polys.push(node.poly);
            }
            ParentEdge::OffMesh { link_idx, forward, .. } => {
                let frame = world.frame(run_frame).expect("frame exists");
                let link = &frame.mesh.off_mesh_links[link_idx];
                let (depart_pos, arrive_pos) =
                    if forward { (link.start_pos, link.end_pos) } else { (link.end_pos, link.start_pos) };

                // String-pull the polygon run ending at `depart_pos`.
                append_funnel_run(
                    &frame.mesh,
                    run_frame,
                    &run_polys,
                    run_start,
                    run_start_kind,
                    depart_pos,
                    WaypointKind::OffMeshLinkStart { link_id: link.id, kind: link.kind, forward },
                    &mut waypoints,
                );

                // Start the next run at the off-mesh arrival point.
                run_polys.clear();
                run_polys.push(node.poly);
                run_start = arrive_pos;
                run_start_kind = WaypointKind::OffMeshLinkEnd { link_id: link.id, kind: link.kind };
            }
            ParentEdge::Bridge { bridge_id, from_a_to_b, .. } => {
                let frame = world.frame(run_frame).expect("frame exists");
                let bridge = world.bridge(bridge_id).expect("bridge exists");
                let (depart_pos, arrive_pos) = if from_a_to_b {
                    (bridge.local_pos_a, bridge.local_pos_b)
                } else {
                    (bridge.local_pos_b, bridge.local_pos_a)
                };

                append_funnel_run(
                    &frame.mesh,
                    run_frame,
                    &run_polys,
                    run_start,
                    run_start_kind,
                    depart_pos,
                    WaypointKind::DynamicBridgeStart { bridge_id: bridge.id, kind: bridge.kind, from_a_to_b },
                    &mut waypoints,
                );

                run_frame = node.frame_id;
                run_polys.clear();
                run_polys.push(node.poly);
                run_start = arrive_pos;
                run_start_kind = WaypointKind::DynamicBridgeEnd { bridge_id: bridge.id, kind: bridge.kind };
            }
        }
    }

    // String-pull the final contiguous polygon run ending at `goal.local_pos`.
    let final_frame = world.frame(run_frame).expect("final frame exists");
    append_funnel_run(
        &final_frame.mesh,
        run_frame,
        &run_polys,
        run_start,
        run_start_kind,
        goal.local_pos,
        WaypointKind::Walk,
        &mut waypoints,
    );

    Ok(Some(NavPath { waypoints, corridor, total_cost: goal_cost }))
}

#[inline]
fn v_eq_xz(a: DVec3, b: DVec3) -> bool {
    let dx = a.x - b.x;
    let dz = a.z - b.z;
    dx * dx + dz * dz <= VERTEX_EQ_SQ
}

/// Runs the Simple Stupid Funnel Algorithm (SSFA) on a single contiguous polygon run inside `mesh`
/// and appends the resulting corner-hugging waypoints to `out`.
#[allow(clippy::too_many_arguments)]
fn append_funnel_run(
    mesh: &NavMesh,
    frame_id: FrameId,
    run_polys: &[usize],
    start_pos: DVec3,
    start_kind: WaypointKind,
    end_pos: DVec3,
    end_kind: WaypointKind,
    out: &mut Vec<Waypoint>,
) {
    let start_poly = run_polys[0];
    let end_poly = *run_polys.last().expect("run_polys non-empty");

    // Push start waypoint (avoid duplicating identical Walk points, always keep semantic link ends).
    let push_start = match out.last() {
        None => true,
        Some(prev) => {
            prev.frame_id != frame_id
                || !matches!(start_kind, WaypointKind::Walk)
                || dist_xz(prev.local_pos, start_pos) > 1e-9
        }
    };
    if push_start {
        out.push(Waypoint { frame_id, poly: start_poly, local_pos: start_pos, kind: start_kind });
    }

    if run_polys.len() == 1 {
        let should_push_end =
            !matches!(end_kind, WaypointKind::Walk) || vec3_len(end_pos - start_pos) > 1e-9 || out.is_empty();
        if should_push_end {
            out.push(Waypoint { frame_id, poly: end_poly, local_pos: end_pos, kind: end_kind });
        }
        return;
    }

    // Build portal sequence: `(left, right, poly_idx)`.
    let mut portals: Vec<(DVec3, DVec3, usize)> = Vec::with_capacity(run_polys.len() + 1);
    portals.push((start_pos, start_pos, start_poly));
    for pair in run_polys.windows(2) {
        let p_from = pair[0];
        let p_to = pair[1];
        if let Some((left, right)) = mesh.polygons[p_from].portal_to(p_to) {
            portals.push((left, right, p_from));
        }
    }
    portals.push((end_pos, end_pos, end_poly));

    // Exact SSFA loop using right-handed Y-up `tri_area2_xz`:
    // `tri_area2_xz(apex, a, b) > 0` iff `b` lies strictly to the LEFT (CCW from +Y) of `apex -> a`.
    let mut portal_apex = portals[0].0;
    let mut portal_left = portals[0].0;
    let mut portal_right = portals[0].1;
    let mut left_index: usize = 0;
    let mut right_index: usize = 0;

    let mut i: usize = 1;
    let max_iters = portals.len() * 8 + 32;
    let mut iters = 0;

    while i < portals.len() && iters < max_iters {
        iters += 1;
        let (left, right, _) = portals[i];

        // 1. Update right boundary (tighten inward = to the LEFT of current right ray).
        if tri_area2_xz(portal_apex, portal_right, right) >= -FUNNEL_EPS {
            if v_eq_xz(portal_apex, portal_right) || tri_area2_xz(portal_apex, portal_left, right) <= FUNNEL_EPS {
                // Tighten the right side of the funnel.
                portal_right = right;
                right_index = i;
            } else {
                // Right crossed over left: emit `portal_left` as a corner waypoint and restart funnel.
                let wp_poly = portals[left_index].2;
                if out
                    .last()
                    .is_none_or(|prev| prev.frame_id != frame_id || vec3_len(prev.local_pos - portal_left) > 1e-9)
                {
                    out.push(Waypoint { frame_id, poly: wp_poly, local_pos: portal_left, kind: WaypointKind::Walk });
                }
                let apex_index = left_index;
                portal_apex = portal_left;
                portal_right = portal_apex;
                left_index = apex_index;
                right_index = apex_index;
                i = apex_index + 1;
                continue;
            }
        }

        // 2. Update left boundary (tighten inward = to the RIGHT of current left ray).
        if tri_area2_xz(portal_apex, portal_left, left) <= FUNNEL_EPS {
            if v_eq_xz(portal_apex, portal_left) || tri_area2_xz(portal_apex, portal_right, left) >= -FUNNEL_EPS {
                // Tighten the left side of the funnel.
                portal_left = left;
                left_index = i;
            } else {
                // Left crossed over right: emit `portal_right` as a corner waypoint and restart funnel.
                let wp_poly = portals[right_index].2;
                if out
                    .last()
                    .is_none_or(|prev| prev.frame_id != frame_id || vec3_len(prev.local_pos - portal_right) > 1e-9)
                {
                    out.push(Waypoint { frame_id, poly: wp_poly, local_pos: portal_right, kind: WaypointKind::Walk });
                }
                let apex_index = right_index;
                portal_apex = portal_right;
                portal_left = portal_apex;
                left_index = apex_index;
                right_index = apex_index;
                i = apex_index + 1;
                continue;
            }
        }

        i += 1;
    }

    // Always append the final endpoint (updating kind if the last point coincides with an off-mesh start).
    if let Some(last) = out.last_mut()
        && last.frame_id == frame_id
        && vec3_len(last.local_pos - end_pos) <= 1e-9
    {
        if !matches!(end_kind, WaypointKind::Walk) {
            if matches!(last.kind, WaypointKind::Walk) {
                last.kind = end_kind;
                last.poly = end_poly;
            } else {
                out.push(Waypoint { frame_id, poly: end_poly, local_pos: end_pos, kind: end_kind });
            }
        }
        return;
    }

    out.push(Waypoint { frame_id, poly: end_poly, local_pos: end_pos, kind: end_kind });
}
