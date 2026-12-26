//! Multi-frame A* pathfinding and Simple Stupid Funnel Algorithm (SSFA) string-pulling.

use crate::error::NavError;
use crate::mesh::{FrameId, LinkKind, NavLocation, NavMesh, NavWorld, check_pos, dist_xz, tri_area2_xz, vec3_len};
use eng_core::DVec3;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};

const FUNNEL_EPS: f64 = 1e-12;
const VERTEX_EQ_SQ: f64 = 1e-18;

/// Locomotion capabilities and path-cost preferences for an agent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentCapabilities {
    pub radius: f64,
    pub standing_height: f64,
    pub crouch_height: f64,
    pub max_slope_rad: f64,
    pub can_climb_ladders: bool,
    pub can_crouch: bool,
    pub can_drop_down: bool,
    pub slope_cost_weight: f64,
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
    pub fn validate(&self) -> Result<(), NavError> {
        check_pos("AgentCapabilities.radius", self.radius)?;
        check_pos("AgentCapabilities.standing_height", self.standing_height)?;
        check_pos("AgentCapabilities.crouch_height", self.crouch_height)?;
        if self.crouch_height > self.standing_height {
            return Err(NavError::invalid_config("AgentCapabilities.crouch_height", "must be <= standing_height"));
        }
        if !self.max_slope_rad.is_finite() || !(0.0..=std::f64::consts::FRAC_PI_2).contains(&self.max_slope_rad) {
            return Err(NavError::invalid_config("AgentCapabilities.max_slope_rad", "must be finite in [0, pi/2]"));
        }
        for (name, val) in [
            ("AgentCapabilities.slope_cost_weight", self.slope_cost_weight),
            ("AgentCapabilities.wetness_cost_weight", self.wetness_cost_weight),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(NavError::invalid_config(name, "must be finite and >= 0"));
            }
        }
        Ok(())
    }

    #[inline]
    pub fn fits_clearance(&self, clearance_height: f64) -> bool {
        clearance_height >= self.standing_height || (self.can_crouch && clearance_height >= self.crouch_height)
    }

    #[inline]
    pub fn can_use_link(&self, kind: LinkKind, clearance_height: f64) -> bool {
        self.fits_clearance(clearance_height)
            && match kind {
                LinkKind::Ladder => self.can_climb_ladders,
                LinkKind::DropDown => self.can_drop_down,
                LinkKind::Stairs | LinkKind::Doorway | LinkKind::Gangplank => true,
            }
    }

    pub fn from_ron(ron_str: &str) -> Result<Self, NavError> {
        let caps: Self = ron::from_str(ron_str)?;
        caps.validate()?;
        Ok(caps)
    }

    pub fn to_ron(&self) -> Result<String, NavError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
}

/// Semantic role of a [`Waypoint`] along a [`NavPath`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaypointKind {
    Walk,
    OffMeshLinkStart { link_id: u64, kind: LinkKind, forward: bool },
    OffMeshLinkEnd { link_id: u64, kind: LinkKind },
    DynamicBridgeStart { bridge_id: u64, kind: LinkKind, from_a_to_b: bool },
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
    pub corridor: Vec<(FrameId, usize)>,
    pub total_cost: f64,
}

impl NavPath {
    pub fn local_length(&self) -> f64 {
        self.waypoints
            .windows(2)
            .filter(|w| w[0].frame_id == w[1].frame_id)
            .map(|w| vec3_len(w[1].local_pos - w[0].local_pos))
            .sum()
    }

    pub fn world_length(&self, world: &NavWorld) -> Option<f64> {
        self.waypoints.windows(2).try_fold(0.0, |acc, w| {
            let p0 = world.point_to_world(w[0].frame_id, w[0].local_pos)?;
            let p1 = world.point_to_world(w[1].frame_id, w[1].local_pos)?;
            Some(acc + vec3_len(p1 - p0))
        })
    }

    pub fn smoothness_metrics(&self, world: &NavWorld) -> Option<PathMetrics> {
        let pts: Vec<DVec3> =
            self.waypoints.iter().map(|w| world.point_to_world(w.frame_id, w.local_pos)).collect::<Option<_>>()?;
        let total_length_m = pts.windows(2).map(|s| vec3_len(s[1] - s[0])).sum();
        let (mut max_t, mut sum_t, mut turns) = (0.0_f64, 0.0_f64, 0usize);
        for tri in pts.windows(3) {
            let (d0, d1) = (tri[1] - tri[0], tri[2] - tri[1]);
            let (l0, l1) = (vec3_len(d0), vec3_len(d1));
            if l0 > 1e-9 && l1 > 1e-9 {
                let a = libm::acos((d0.dot(d1) / (l0 * l1)).clamp(-1.0, 1.0));
                max_t = max_t.max(a);
                sum_t += a;
                turns += 1;
            }
        }
        Some(PathMetrics {
            total_length_m,
            waypoint_count: self.waypoints.len(),
            max_turn_angle_rad: max_t,
            mean_turn_angle_rad: if turns > 0 { sum_t / (turns as f64) } else { 0.0 },
            off_mesh_transitions: self
                .waypoints
                .iter()
                .filter(|w| matches!(w.kind, WaypointKind::OffMeshLinkStart { .. }))
                .count(),
            frame_transitions: self
                .waypoints
                .iter()
                .filter(|w| matches!(w.kind, WaypointKind::DynamicBridgeStart { .. }))
                .count(),
        })
    }

    pub fn validate(&self, world: &NavWorld, tol: f64) -> bool {
        !self.waypoints.is_empty()
            && tol.is_finite()
            && tol >= 0.0
            && self.waypoints.iter().all(|w| {
                w.local_pos.is_finite()
                    && world
                        .frame(w.frame_id)
                        .and_then(|f| f.mesh.polygons.get(w.poly))
                        .is_some_and(|p| vec3_len(w.local_pos - p.closest_point_3d(w.local_pos)) <= tol)
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct NodeKey {
    frame_id: FrameId,
    poly: usize,
}

#[derive(Clone, Copy, Debug)]
enum ParentEdge {
    Portal { prev: NodeKey },
    OffMesh { prev: NodeKey, link_idx: usize, forward: bool },
    Bridge { prev: NodeKey, bridge_id: u64, from_a_to_b: bool },
}

impl ParentEdge {
    fn prev(self) -> NodeKey {
        match self {
            Self::Portal { prev } | Self::OffMesh { prev, .. } | Self::Bridge { prev, .. } => prev,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct OpenEntry {
    f_score: f64,
    g_score: f64,
    node: NodeKey,
}

impl PartialEq for OpenEntry {
    fn eq(&self, o: &Self) -> bool {
        self.f_score.to_bits() == o.f_score.to_bits()
            && self.g_score.to_bits() == o.g_score.to_bits()
            && self.node == o.node
    }
}
impl Eq for OpenEntry {}
impl Ord for OpenEntry {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f_score
            .total_cmp(&self.f_score)
            .then_with(|| o.g_score.total_cmp(&self.g_score))
            .then_with(|| o.node.cmp(&self.node))
    }
}
impl PartialOrd for OpenEntry {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

struct AStarState<'a> {
    world: &'a NavWorld,
    goal: NavLocation,
    goal_key: NodeKey,
    goal_mult: f64,
    min_scale: f64,
    open: BinaryHeap<OpenEntry>,
    g_scores: BTreeMap<NodeKey, f64>,
    entry_pos: BTreeMap<NodeKey, DVec3>,
    parents: BTreeMap<NodeKey, ParentEdge>,
    best_goal_cost: f64,
    best_goal_edge: Option<ParentEdge>,
}

impl<'a> AStarState<'a> {
    fn heuristic(&self, node: NodeKey, local_pos: DVec3) -> f64 {
        if node.frame_id == self.goal.frame_id {
            self.min_scale * vec3_len(self.goal.local_pos - local_pos)
        } else {
            self.world
                .point_to_world(node.frame_id, local_pos)
                .map_or(0.0, |p| self.min_scale * vec3_len(self.goal.world_pos - p))
        }
    }

    fn relax(&mut self, next_key: NodeKey, tentative_g: f64, arrive_pos: DVec3, edge: ParentEdge) {
        if next_key == self.goal_key {
            let total = tentative_g + vec3_len(self.goal.local_pos - arrive_pos) * self.goal_mult;
            if total + 1e-12 < self.best_goal_cost {
                self.best_goal_cost = total;
                self.best_goal_edge = Some(edge);
            }
            return;
        }
        if tentative_g + 1e-12 < self.g_scores.get(&next_key).copied().unwrap_or(f64::INFINITY) {
            self.g_scores.insert(next_key, tentative_g);
            self.entry_pos.insert(next_key, arrive_pos);
            self.parents.insert(next_key, edge);
            let f = tentative_g + self.heuristic(next_key, arrive_pos);
            if f < self.best_goal_cost {
                self.open.push(OpenEntry { f_score: f, g_score: tentative_g, node: next_key });
            }
        }
    }
}

fn min_admissible_cost_scale(world: &NavWorld) -> f64 {
    let mut s = 1.0_f64;
    for (_, f) in world.frames() {
        for p in &f.mesh.polygons {
            s = s.min(p.cost_multiplier);
        }
        for l in &f.mesh.off_mesh_links {
            s = s.min(l.cost_multiplier / l.speed_multiplier);
        }
    }
    for (_, b) in world.bridges() {
        s = s.min(b.cost_multiplier / b.speed_multiplier);
    }
    s.clamp(1e-6, 1.0)
}

fn poly_traversal_multiplier(world: &NavWorld, node: NodeKey, caps: &AgentCapabilities) -> Option<f64> {
    let frame = world.frame(node.frame_id)?;
    let poly = frame.mesh.polygons.get(node.poly)?;
    let slope = poly.slope_rad(&frame.pose);
    if !caps.fits_clearance(poly.clearance_height) || slope > caps.max_slope_rad + 1e-9 {
        return None;
    }
    let slip = (1.0 - frame.surface_condition.effective_friction(poly.surface)).max(0.0);
    Some((poly.cost_multiplier * (1.0 + caps.slope_cost_weight * slope + caps.wetness_cost_weight * slip)).max(1e-6))
}

/// Finds an optimal, string-pulled multi-frame path from `start` to `goal` respecting `caps`.
pub fn find_path(
    world: &NavWorld,
    start: NavLocation,
    goal: NavLocation,
    caps: &AgentCapabilities,
) -> Result<Option<NavPath>, NavError> {
    caps.validate()?;
    if !start.local_pos.is_finite() || !start.world_pos.is_finite() {
        return Err(NavError::invalid_config("start", "location coordinates must be finite"));
    }
    if !goal.local_pos.is_finite() || !goal.world_pos.is_finite() {
        return Err(NavError::invalid_config("goal", "location coordinates must be finite"));
    }

    let start_key = NodeKey { frame_id: start.frame_id, poly: start.poly };
    let goal_key = NodeKey { frame_id: goal.frame_id, poly: goal.poly };
    let (Some(start_mult), Some(goal_mult)) =
        (poly_traversal_multiplier(world, start_key, caps), poly_traversal_multiplier(world, goal_key, caps))
    else {
        return Ok(None);
    };

    if start_key == goal_key {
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
        return Ok(Some(NavPath {
            waypoints,
            corridor: vec![(start.frame_id, start.poly)],
            total_cost: dist * start_mult,
        }));
    }

    let mut st = AStarState {
        world,
        goal,
        goal_key,
        goal_mult,
        min_scale: min_admissible_cost_scale(world),
        open: BinaryHeap::new(),
        g_scores: BTreeMap::from([(start_key, 0.0)]),
        entry_pos: BTreeMap::from([(start_key, start.local_pos)]),
        parents: BTreeMap::new(),
        best_goal_cost: f64::INFINITY,
        best_goal_edge: None,
    };
    let h0 = st.heuristic(start_key, start.local_pos);
    st.open.push(OpenEntry { f_score: h0, g_score: 0.0, node: start_key });

    while let Some(cur) = st.open.pop() {
        if cur.f_score >= st.best_goal_cost - 1e-12 {
            break;
        }
        if cur.g_score > st.g_scores.get(&cur.node).copied().unwrap_or(f64::INFINITY) + 1e-12 {
            continue;
        }
        let cur_pos = st.entry_pos[&cur.node];
        let (Some(frame), Some(cur_mult)) =
            (world.frame(cur.node.frame_id), poly_traversal_multiplier(world, cur.node, caps))
        else {
            continue;
        };
        let poly = &frame.mesh.polygons[cur.node.poly];

        // 1. Polygon neighbor portals (charge traversed `cur.node` cost along `cur_pos -> portal_mid`).
        for &nb_poly in poly.neighbors.iter().flatten() {
            let next_key = NodeKey { frame_id: cur.node.frame_id, poly: nb_poly };
            if poly_traversal_multiplier(world, next_key, caps).is_some() {
                let mid = poly.portal_midpoint_to(nb_poly).unwrap_or_else(|| frame.mesh.polygons[nb_poly].centroid());
                st.relax(
                    next_key,
                    cur.g_score + vec3_len(mid - cur_pos) * cur_mult,
                    mid,
                    ParentEdge::Portal { prev: cur.node },
                );
            }
        }

        // 2. Same-frame off-mesh links.
        for (link_idx, link) in frame.mesh.off_mesh_links.iter().enumerate() {
            if !caps.can_use_link(link.kind, link.clearance_height) {
                continue;
            }
            let (dst_poly, depart, arrive, forward) = if link.start_poly == cur.node.poly {
                (link.end_poly, link.start_pos, link.end_pos, true)
            } else if link.bidirectional && link.end_poly == cur.node.poly {
                (link.start_poly, link.end_pos, link.start_pos, false)
            } else {
                continue;
            };
            let next_key = NodeKey { frame_id: cur.node.frame_id, poly: dst_poly };
            if poly_traversal_multiplier(world, next_key, caps).is_some() {
                let g = cur.g_score
                    + vec3_len(depart - cur_pos) * cur_mult
                    + (link.span_length().max(0.1) / link.speed_multiplier) * link.cost_multiplier;
                st.relax(next_key, g, arrive, ParentEdge::OffMesh { prev: cur.node, link_idx, forward });
            }
        }

        // 3. Active dynamic bridges.
        for (&bridge_id, b) in world.bridges() {
            if !caps.can_use_link(b.kind, b.clearance_height) {
                continue;
            }
            let (dst_frame, dst_poly, depart, arrive, from_a_to_b) =
                if b.frame_a == cur.node.frame_id && b.poly_a == cur.node.poly {
                    (b.frame_b, b.poly_b, b.local_pos_a, b.local_pos_b, true)
                } else if b.bidirectional && b.frame_b == cur.node.frame_id && b.poly_b == cur.node.poly {
                    (b.frame_a, b.poly_a, b.local_pos_b, b.local_pos_a, false)
                } else {
                    continue;
                };
            let (Some(fa), Some(fb)) = (world.frame(b.frame_a), world.frame(b.frame_b)) else {
                continue;
            };
            let next_key = NodeKey { frame_id: dst_frame, poly: dst_poly };
            if b.is_active(&fa.pose, &fb.pose) && poly_traversal_multiplier(world, next_key, caps).is_some() {
                let g = cur.g_score
                    + vec3_len(depart - cur_pos) * cur_mult
                    + (b.world_span(&fa.pose, &fb.pose).max(0.1) / b.speed_multiplier) * b.cost_multiplier;
                st.relax(next_key, g, arrive, ParentEdge::Bridge { prev: cur.node, bridge_id, from_a_to_b });
            }
        }
    }

    let Some(goal_edge) = st.best_goal_edge else {
        return Ok(None);
    };

    let mut rev_steps = vec![(goal_key, Some(goal_edge))];
    let mut cursor = goal_edge.prev();
    while cursor != start_key {
        let edge = st.parents[&cursor];
        rev_steps.push((cursor, Some(edge)));
        cursor = edge.prev();
    }
    rev_steps.push((start_key, None));
    rev_steps.reverse();

    let corridor = rev_steps.iter().map(|(k, _)| (k.frame_id, k.poly)).collect();
    let mut waypoints = Vec::new();
    let (mut run_frame, mut run_polys, mut run_start, mut run_start_kind) =
        (start.frame_id, vec![start.poly], start.local_pos, WaypointKind::Walk);

    for &(node, edge_opt) in rev_steps.iter().skip(1) {
        let edge = edge_opt.expect("non-start node has parent edge");
        if matches!(edge, ParentEdge::Portal { .. }) {
            run_polys.push(node.poly);
            continue;
        }
        let frame = world.frame(run_frame).expect("frame exists");
        let (depart, arrive, start_kind, end_kind) = match edge {
            ParentEdge::OffMesh { link_idx, forward, .. } => {
                let l = &frame.mesh.off_mesh_links[link_idx];
                let (d, a) = if forward { (l.start_pos, l.end_pos) } else { (l.end_pos, l.start_pos) };
                (
                    d,
                    a,
                    WaypointKind::OffMeshLinkStart { link_id: l.id, kind: l.kind, forward },
                    WaypointKind::OffMeshLinkEnd { link_id: l.id, kind: l.kind },
                )
            }
            ParentEdge::Bridge { bridge_id, from_a_to_b, .. } => {
                let b = world.bridge(bridge_id).expect("bridge exists");
                let (d, a) = if from_a_to_b { (b.local_pos_a, b.local_pos_b) } else { (b.local_pos_b, b.local_pos_a) };
                (
                    d,
                    a,
                    WaypointKind::DynamicBridgeStart { bridge_id: b.id, kind: b.kind, from_a_to_b },
                    WaypointKind::DynamicBridgeEnd { bridge_id: b.id, kind: b.kind },
                )
            }
            ParentEdge::Portal { .. } => unreachable!(),
        };
        append_funnel_run(
            &frame.mesh,
            run_frame,
            &run_polys,
            run_start,
            run_start_kind,
            depart,
            start_kind,
            &mut waypoints,
        );
        run_frame = node.frame_id;
        run_polys.clear();
        run_polys.push(node.poly);
        run_start = arrive;
        run_start_kind = end_kind;
    }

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
    Ok(Some(NavPath { waypoints, corridor, total_cost: st.best_goal_cost }))
}

#[inline]
fn v_eq_xz(a: DVec3, b: DVec3) -> bool {
    let (dx, dz) = (a.x - b.x, a.z - b.z);
    dx * dx + dz * dz <= VERTEX_EQ_SQ
}

fn push_walk_if_distinct(out: &mut Vec<Waypoint>, frame_id: FrameId, poly: usize, pos: DVec3) {
    if out.last().is_none_or(|p| p.frame_id != frame_id || vec3_len(p.local_pos - pos) > 1e-9) {
        out.push(Waypoint { frame_id, poly, local_pos: pos, kind: WaypointKind::Walk });
    }
}

/// Simple Stupid Funnel Algorithm (SSFA) on a single contiguous polygon run.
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
    let (start_poly, end_poly) = (run_polys[0], *run_polys.last().expect("run_polys non-empty"));
    if out.last().is_none_or(|p| {
        p.frame_id != frame_id || !matches!(start_kind, WaypointKind::Walk) || dist_xz(p.local_pos, start_pos) > 1e-9
    }) {
        out.push(Waypoint { frame_id, poly: start_poly, local_pos: start_pos, kind: start_kind });
    }
    if run_polys.len() == 1 {
        if !matches!(end_kind, WaypointKind::Walk) || vec3_len(end_pos - start_pos) > 1e-9 || out.is_empty() {
            out.push(Waypoint { frame_id, poly: end_poly, local_pos: end_pos, kind: end_kind });
        }
        return;
    }

    let mut portals = Vec::with_capacity(run_polys.len() + 1);
    portals.push((start_pos, start_pos, start_poly));
    for pair in run_polys.windows(2) {
        if let Some((l, r)) = mesh.polygons[pair[0]].portal_to(pair[1]) {
            portals.push((l, r, pair[0]));
        }
    }
    portals.push((end_pos, end_pos, end_poly));

    let (mut apex, mut left_v, mut right_v) = (portals[0].0, portals[0].0, portals[0].1);
    let (mut left_idx, mut right_idx, mut i, mut iters) = (0usize, 0usize, 1usize, 0usize);
    let max_iters = portals.len().saturating_mul(portals.len()).max(64);

    while i < portals.len() && iters < max_iters {
        iters += 1;
        let (left, right, _) = portals[i];
        if tri_area2_xz(apex, right_v, right) >= -FUNNEL_EPS {
            if v_eq_xz(apex, right_v) || tri_area2_xz(apex, left_v, right) <= FUNNEL_EPS {
                (right_v, right_idx) = (right, i);
            } else {
                push_walk_if_distinct(out, frame_id, portals[left_idx].2, left_v);
                (apex, right_v, right_idx, i) = (left_v, left_v, left_idx, left_idx + 1);
                continue;
            }
        }
        if tri_area2_xz(apex, left_v, left) <= FUNNEL_EPS {
            if v_eq_xz(apex, left_v) || tri_area2_xz(apex, right_v, left) >= -FUNNEL_EPS {
                (left_v, left_idx) = (left, i);
            } else {
                push_walk_if_distinct(out, frame_id, portals[right_idx].2, right_v);
                (apex, left_v, left_idx, i) = (right_v, right_v, right_idx, right_idx + 1);
                continue;
            }
        }
        i += 1;
    }

    if let Some(last) = out.last_mut()
        && last.frame_id == frame_id
        && vec3_len(last.local_pos - end_pos) <= 1e-9
    {
        if !matches!(end_kind, WaypointKind::Walk) {
            if matches!(last.kind, WaypointKind::Walk) {
                (last.kind, last.poly) = (end_kind, end_poly);
            } else {
                out.push(Waypoint { frame_id, poly: end_poly, local_pos: end_pos, kind: end_kind });
            }
        }
        return;
    }
    out.push(Waypoint { frame_id, poly: end_poly, local_pos: end_pos, kind: end_kind });
}
