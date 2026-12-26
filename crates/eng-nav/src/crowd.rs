//! Deterministic multi-agent crowd simulation with 2D ORCA collision avoidance,
//! capability-aware ray-walk polygon containment, moving-deck/wetness speed coupling,
//! and anti-deadlock off-mesh link queueing.

use crate::error::NavError;
use crate::mesh::{
    FrameId, FramePose, GEOM_EPS, LinkKind, NavLocation, NavMesh, NavPoly, NavWorld, SurfaceCondition, check_pos,
    closest_point_on_segment_xz, dist_xz, tri_area2_xz, vec3_len,
};
use crate::path::{AgentCapabilities, NavPath, WaypointKind, find_path};
use eng_core::DVec3;
use glam::DVec2;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const REF_DRY_FRICTION: f64 = 0.75;

#[inline]
fn det2(a: DVec2, b: DVec2) -> f64 {
    a.x * b.y - a.y * b.x
}

#[inline]
fn len2(v: DVec2) -> f64 {
    libm::sqrt(v.x * v.x + v.y * v.y)
}

#[inline]
fn norm2_or_zero(v: DVec2) -> DVec2 {
    let l = len2(v);
    if l > 1e-15 { v / l } else { DVec2::ZERO }
}

#[inline]
fn is_traversing(loco: AgentLocomotion) -> bool {
    matches!(loco, AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. })
}

#[inline]
fn is_poly_walkable(mesh: &NavMesh, pose: &FramePose, caps: &AgentCapabilities, poly_idx: usize) -> bool {
    let p = &mesh.polygons[poly_idx];
    caps.fits_clearance(p.clearance_height) && p.slope_rad(pose) <= caps.max_slope_rad + 1e-9
}

/// Result of coupling deck slope, frame motion, and surface wetness/friction into walking speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceLocomotion {
    pub speed_multiplier: f64,
    pub accel_multiplier: f64,
    pub slope_rad: f64,
    pub friction_mu: f64,
}

/// Computes effective walking speed & traction multipliers on a tilted/rolling/wet/icy polygon.
pub fn compute_surface_locomotion(
    poly: &NavPoly,
    pose: &FramePose,
    condition: SurfaceCondition,
    local_dir_xz: DVec3,
) -> SurfaceLocomotion {
    let cos_s = pose.vector_to_world(poly.normal()).y.clamp(-1.0, 1.0);
    let slope_rad = libm::acos(cos_s);
    let sin_s = libm::sqrt((1.0 - cos_s * cos_s).max(0.0));
    let tan_s = if cos_s > 0.1 { sin_s / cos_s } else { 10.0 };

    let dir_len = libm::sqrt(local_dir_xz.x * local_dir_xz.x + local_dir_xz.z * local_dir_xz.z);
    let (g_along, g_cross) = if dir_len > 1e-9 {
        let lu = DVec3::new(local_dir_xz.x / dir_len, 0.0, local_dir_xz.z / dir_len);
        let n_loc = poly.normal();
        let tan = lu - n_loc * lu.dot(n_loc);
        let t_len = vec3_len(tan);
        let ga = if t_len > 1e-9 { pose.vector_to_world(tan / t_len).y.clamp(-sin_s, sin_s) } else { 0.0 };
        (ga, libm::sqrt((sin_s * sin_s - ga * ga).max(0.0)))
    } else {
        (0.0, sin_s)
    };

    let friction_mu = condition.effective_friction(poly.surface);
    let traction = (friction_mu / REF_DRY_FRICTION).clamp(0.15, 1.0);
    let f_slope = libm::exp(-2.2 * libm::fabs(g_along) - 1.4 * g_cross);
    let slip = tan_s / friction_mu.max(0.05);
    let f_slip = (1.0 - 0.35 * slip * slip).clamp(0.30, 1.0);
    let f_sway = 1.0 / (1.0 + 0.45 * vec3_len(pose.angular_velocity));

    SurfaceLocomotion {
        speed_multiplier: (f_slope * (0.40 + 0.60 * traction) * f_slip * f_sway).clamp(0.18, 1.0),
        accel_multiplier: (traction * f_sway).clamp(0.20, 1.0),
        slope_rad,
        friction_mu,
    }
}

/// Static configuration parameters for a single crowd agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentSpec {
    pub id: u64,
    pub radius: f64,
    pub max_speed: f64,
    pub max_acceleration: f64,
    pub neighbor_dist: f64,
    pub max_neighbors: usize,
    pub time_horizon: f64,
    pub time_horizon_obst: f64,
    pub capabilities: AgentCapabilities,
}

impl AgentSpec {
    pub fn human(id: u64) -> Self {
        Self {
            id,
            radius: 0.35,
            max_speed: 1.65,
            max_acceleration: 6.0,
            neighbor_dist: 4.0,
            max_neighbors: 12,
            time_horizon: 2.0,
            time_horizon_obst: 0.5,
            capabilities: AgentCapabilities::default(),
        }
    }

    pub fn validate(&self) -> Result<(), NavError> {
        self.capabilities.validate()?;
        for (name, val) in [
            ("AgentSpec.radius", self.radius),
            ("AgentSpec.max_speed", self.max_speed),
            ("AgentSpec.max_acceleration", self.max_acceleration),
            ("AgentSpec.neighbor_dist", self.neighbor_dist),
            ("AgentSpec.time_horizon", self.time_horizon),
            ("AgentSpec.time_horizon_obst", self.time_horizon_obst),
        ] {
            check_pos(name, val)?;
        }
        Ok(())
    }

    pub fn from_ron(ron_str: &str) -> Result<Self, NavError> {
        let spec: Self = ron::from_str(ron_str)?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn to_ron(&self) -> Result<String, NavError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
}

/// Global configuration for [`CrowdSim::step`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrowdStepConfig {
    pub spatial_cell_size: f64,
    pub vertical_collision_height: f64,
    pub waypoint_reach_radius: f64,
    pub goal_reach_radius: f64,
    pub link_entry_radius: f64,
    pub overlap_relaxation_passes: usize,
    pub repath_stuck_timeout_s: f64,
    pub right_hand_bias: f64,
}

impl Default for CrowdStepConfig {
    fn default() -> Self {
        Self {
            spatial_cell_size: 3.0,
            vertical_collision_height: 1.8,
            waypoint_reach_radius: 0.60,
            goal_reach_radius: 0.45,
            link_entry_radius: 1.15,
            overlap_relaxation_passes: 4,
            repath_stuck_timeout_s: 4.0,
            right_hand_bias: 0.05,
        }
    }
}

impl CrowdStepConfig {
    pub fn validate(&self) -> Result<(), NavError> {
        for (name, val) in [
            ("CrowdStepConfig.spatial_cell_size", self.spatial_cell_size),
            ("CrowdStepConfig.vertical_collision_height", self.vertical_collision_height),
            ("CrowdStepConfig.waypoint_reach_radius", self.waypoint_reach_radius),
            ("CrowdStepConfig.goal_reach_radius", self.goal_reach_radius),
            ("CrowdStepConfig.link_entry_radius", self.link_entry_radius),
            ("CrowdStepConfig.repath_stuck_timeout_s", self.repath_stuck_timeout_s),
        ] {
            check_pos(name, val)?;
        }
        if !self.right_hand_bias.is_finite() || !(0.0..=0.5).contains(&self.right_hand_bias) {
            return Err(NavError::invalid_config("CrowdStepConfig.right_hand_bias", "must be finite in [0.0, 0.5]"));
        }
        Ok(())
    }

    pub fn from_ron(ron_str: &str) -> Result<Self, NavError> {
        let cfg: Self = ron::from_str(ron_str)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn to_ron(&self) -> Result<String, NavError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
}

/// Goal destination expressed in a specific frame's local coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavTarget {
    pub frame_id: FrameId,
    pub poly: usize,
    pub local_pos: DVec3,
}

/// Current locomotion sub-state of a crowd agent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum AgentLocomotion {
    Walking,
    WaitingForLink {
        link_id: u64,
        is_dynamic_bridge: bool,
        wait_time: f64,
    },
    TraversingOffMesh {
        link_id: u64,
        kind: LinkKind,
        forward: bool,
        start_local: DVec3,
        end_local: DVec3,
        target_poly: usize,
        progress: f64,
        duration: f64,
    },
    TraversingBridge {
        bridge_id: u64,
        kind: LinkKind,
        from_a_to_b: bool,
        from_frame: FrameId,
        from_local: DVec3,
        to_frame: FrameId,
        to_poly: usize,
        to_local: DVec3,
        progress: f64,
        duration: f64,
    },
    Arrived,
}

/// Complete mutable runtime state of one simulated agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentState {
    pub id: u64,
    pub spec: AgentSpec,
    pub frame_id: FrameId,
    pub current_poly: usize,
    pub local_pos: DVec3,
    pub local_vel: DVec3,
    pub local_facing: DVec3,
    pub goal: Option<NavTarget>,
    pub path: Option<NavPath>,
    pub waypoint_index: usize,
    pub locomotion: AgentLocomotion,
    pub effective_max_speed: f64,
    pub distance_traveled: f64,
    pub stuck_timer: f64,
}

impl AgentState {
    pub fn world_pos(&self, world: &NavWorld) -> Option<DVec3> {
        match self.locomotion {
            AgentLocomotion::TraversingBridge { from_frame, from_local, to_frame, to_local, progress, .. } => {
                let (pa, pb) =
                    (world.point_to_world(from_frame, from_local)?, world.point_to_world(to_frame, to_local)?);
                Some(pa + (pb - pa) * progress.clamp(0.0, 1.0))
            }
            _ => world.point_to_world(self.frame_id, self.local_pos),
        }
    }

    pub fn world_vel(&self, world: &NavWorld) -> Option<DVec3> {
        world.frame(self.frame_id).map(|f| f.pose.world_velocity_at_local(self.local_pos, self.local_vel))
    }
}

/// Per-step diagnostics returned by [`CrowdSim::diagnostics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrowdDiagnostics {
    pub agent_count: usize,
    pub arrived_count: usize,
    pub traversing_link_count: usize,
    pub waiting_link_count: usize,
    pub max_overlap_ratio: f64,
    pub max_boundary_error_m: f64,
    pub has_non_finite: bool,
}

#[derive(Clone, Copy, Debug)]
struct OrcaLine {
    point: DVec2,
    direction: DVec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum LinkKey {
    OffMesh(FrameId, u64),
    Bridge(u64),
}

#[derive(Clone, Copy, Debug, Default)]
struct LinkQueueState {
    preferred_forward: bool,
    batch_served: usize,
}

#[derive(Clone, Copy, Debug)]
struct ActiveOccupancy {
    fwd_count: usize,
    bwd_count: usize,
    fwd_min_progress: f64,
    bwd_min_progress: f64,
}

impl Default for ActiveOccupancy {
    fn default() -> Self {
        Self { fwd_count: 0, bwd_count: 0, fwd_min_progress: 1.0, bwd_min_progress: 1.0 }
    }
}

impl ActiveOccupancy {
    fn record(&mut self, forward: bool, progress: f64) {
        if forward {
            self.fwd_count += 1;
            self.fwd_min_progress = self.fwd_min_progress.min(progress);
        } else {
            self.bwd_count += 1;
            self.bwd_min_progress = self.bwd_min_progress.min(progress);
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct LinkRequest {
    agent_idx: usize,
    agent_id: u64,
    forward: bool,
    wait_time: f64,
    dist_to_entry: f64,
}

/// Deterministic spatial grid sorted by `(frame_id, cell_x, cell_z, agent_idx)` using `i64` cells.
#[derive(Clone, Debug, Default)]
struct SpatialGrid {
    cell_size: f64,
    entries: Vec<(FrameId, i64, i64, usize)>,
}

impl SpatialGrid {
    fn rebuild(&mut self, cell_size: f64, agents: &[AgentState]) {
        self.cell_size = cell_size;
        self.entries.clear();
        let inv = 1.0 / cell_size;
        for (idx, a) in agents.iter().enumerate() {
            if !is_traversing(a.locomotion) {
                self.entries.push((
                    a.frame_id,
                    libm::floor(a.local_pos.x * inv) as i64,
                    libm::floor(a.local_pos.z * inv) as i64,
                    idx,
                ));
            }
        }
        self.entries.sort_unstable();
    }

    fn query(&self, frame_id: FrameId, pos: DVec3, radius: f64, out: &mut Vec<usize>) {
        out.clear();
        let inv = 1.0 / self.cell_size;
        let (min_x, max_x) = (libm::floor((pos.x - radius) * inv) as i64, libm::floor((pos.x + radius) * inv) as i64);
        let (min_z, max_z) = (libm::floor((pos.z - radius) * inv) as i64, libm::floor((pos.z + radius) * inv) as i64);
        for cx in min_x..=max_x {
            let mut k = self.entries.partition_point(|&(f, x, z, _)| (f, x, z) < (frame_id, cx, min_z));
            while let Some(&(f, x, z, idx)) = self.entries.get(k) {
                if f != frame_id || x != cx || z > max_z {
                    break;
                }
                out.push(idx);
                k += 1;
            }
        }
    }
}

/// Deterministic multi-agent crowd simulator operating over a [`NavWorld`].
#[derive(Clone, Debug)]
pub struct CrowdSim {
    config: CrowdStepConfig,
    agents: Vec<AgentState>,
    link_queues: BTreeMap<LinkKey, LinkQueueState>,
    grid: SpatialGrid,
    scratch_neighbors: Vec<usize>,
    scratch_sorted_nb: Vec<(f64, usize)>,
    scratch_orca_lines: Vec<OrcaLine>,
    scratch_new_vels: Vec<DVec2>,
    scratch_eff_speeds: Vec<f64>,
    scratch_corrections: Vec<DVec2>,
}

impl CrowdSim {
    pub fn new(config: CrowdStepConfig) -> Result<Self, NavError> {
        config.validate()?;
        Ok(Self {
            config,
            agents: Vec::new(),
            link_queues: BTreeMap::new(),
            grid: SpatialGrid::default(),
            scratch_neighbors: Vec::with_capacity(32),
            scratch_sorted_nb: Vec::with_capacity(32),
            scratch_orca_lines: Vec::with_capacity(32),
            scratch_new_vels: Vec::new(),
            scratch_eff_speeds: Vec::new(),
            scratch_corrections: Vec::new(),
        })
    }

    pub fn config(&self) -> &CrowdStepConfig {
        &self.config
    }

    pub fn agents(&self) -> &[AgentState] {
        &self.agents
    }

    pub fn agent(&self, id: u64) -> Option<&AgentState> {
        self.agents.binary_search_by_key(&id, |a| a.id).ok().map(|idx| &self.agents[idx])
    }

    pub fn add_agent(
        &mut self,
        world: &NavWorld,
        spec: AgentSpec,
        frame_id: FrameId,
        local_pos: DVec3,
    ) -> Result<(), NavError> {
        spec.validate()?;
        if !local_pos.is_finite() {
            return Err(NavError::invalid_config("local_pos", "must be finite"));
        }
        if self.agents.binary_search_by_key(&spec.id, |a| a.id).is_ok() {
            return Err(NavError::DuplicateAgentId(spec.id));
        }
        let loc = world
            .locate_local(frame_id, local_pos, 4.0)
            .ok_or_else(|| NavError::invalid_config("local_pos", "could not snap spawn point onto frame navmesh"))?;
        let state = AgentState {
            id: spec.id,
            effective_max_speed: spec.max_speed,
            spec,
            frame_id: loc.frame_id,
            current_poly: loc.poly,
            local_pos: loc.local_pos,
            local_vel: DVec3::ZERO,
            local_facing: DVec3::NEG_Z,
            goal: None,
            path: None,
            waypoint_index: 0,
            locomotion: AgentLocomotion::Arrived,
            distance_traveled: 0.0,
            stuck_timer: 0.0,
        };
        let pos = self.agents.partition_point(|a| a.id < state.id);
        self.agents.insert(pos, state);
        Ok(())
    }

    pub fn set_agent_goal(
        &mut self,
        world: &NavWorld,
        agent_id: u64,
        goal_frame: FrameId,
        goal_local_pos: DVec3,
    ) -> Result<bool, NavError> {
        if !goal_local_pos.is_finite() {
            return Err(NavError::invalid_config("goal_local_pos", "must be finite"));
        }
        let idx =
            self.agents.binary_search_by_key(&agent_id, |a| a.id).map_err(|_| NavError::UnknownAgent(agent_id))?;
        let Some(goal_loc) = world.locate_local(goal_frame, goal_local_pos, 4.0) else {
            return Ok(false);
        };
        let a = &self.agents[idx];
        let start_world = world.point_to_world(a.frame_id, a.local_pos).ok_or(NavError::UnknownFrame(a.frame_id.0))?;
        let start_loc =
            NavLocation { frame_id: a.frame_id, poly: a.current_poly, local_pos: a.local_pos, world_pos: start_world };
        let path_opt = find_path(world, start_loc, goal_loc, &a.spec.capabilities)?;
        let a = &mut self.agents[idx];
        a.goal = Some(NavTarget { frame_id: goal_loc.frame_id, poly: goal_loc.poly, local_pos: goal_loc.local_pos });
        if let Some(path) = path_opt {
            a.waypoint_index = usize::from(path.waypoints.len() > 1);
            a.path = Some(path);
            a.locomotion = AgentLocomotion::Walking;
            a.stuck_timer = 0.0;
            Ok(true)
        } else {
            a.path = None;
            a.waypoint_index = 0;
            a.locomotion = AgentLocomotion::Arrived;
            Ok(false)
        }
    }

    /// Advances the entire crowd simulation by `dt` seconds deterministically.
    pub fn step(&mut self, world: &NavWorld, dt: f64) -> Result<(), NavError> {
        check_pos("dt", dt)?;
        let n = self.agents.len();
        if n == 0 {
            return Ok(());
        }

        // Phase 1: Advance active off-mesh & bridge traversals; abort bridge safely if disconnected mid-crossing.
        let mut active_occ: BTreeMap<LinkKey, ActiveOccupancy> = BTreeMap::new();
        for agent in &mut self.agents {
            match &mut agent.locomotion {
                AgentLocomotion::TraversingOffMesh {
                    link_id,
                    forward,
                    start_local,
                    end_local,
                    target_poly,
                    progress,
                    duration,
                    ..
                } => {
                    let (lid, fwd, s_loc, e_loc, t_poly, dur) =
                        (*link_id, *forward, *start_local, *end_local, *target_poly, *duration);
                    let prev = agent.local_pos;
                    *progress += dt / dur.max(1e-4);
                    if *progress >= 1.0 {
                        (agent.local_pos, agent.current_poly, agent.local_vel) = (e_loc, t_poly, DVec3::ZERO);
                        agent.distance_traveled += vec3_len(e_loc - prev);
                        advance_past_link_end(agent);
                        (agent.locomotion, agent.stuck_timer) = (AgentLocomotion::Walking, 0.0);
                    } else {
                        let next = s_loc + (e_loc - s_loc) * *progress;
                        (agent.local_vel, agent.local_pos) = ((next - prev) / dt, next);
                        agent.distance_traveled += vec3_len(next - prev);
                        active_occ.entry(LinkKey::OffMesh(agent.frame_id, lid)).or_default().record(fwd, *progress);
                    }
                }
                AgentLocomotion::TraversingBridge {
                    bridge_id,
                    from_a_to_b,
                    from_frame,
                    from_local,
                    to_frame,
                    to_poly,
                    to_local,
                    progress,
                    duration,
                    ..
                } => {
                    let (bid, fwd, ff, fl, tf, tp, tl, dur) =
                        (*bridge_id, *from_a_to_b, *from_frame, *from_local, *to_frame, *to_poly, *to_local, *duration);
                    if !world.is_bridge_active(bid) {
                        if let Some(loc) = world.locate_local(ff, fl, 4.0) {
                            (agent.frame_id, agent.current_poly, agent.local_pos) =
                                (loc.frame_id, loc.poly, loc.local_pos);
                        }
                        (agent.local_vel, agent.path, agent.waypoint_index) = (DVec3::ZERO, None, 0);
                        (agent.locomotion, agent.stuck_timer) =
                            (AgentLocomotion::Walking, self.config.repath_stuck_timeout_s);
                        continue;
                    }
                    let pa = world.point_to_world(ff, fl).unwrap_or(DVec3::ZERO);
                    let pb = world.point_to_world(tf, tl).unwrap_or(pa);
                    let prev_w = pa + (pb - pa) * progress.clamp(0.0, 1.0);
                    *progress += dt / dur.max(1e-4);
                    let p_val = *progress;
                    if p_val >= 1.0 {
                        (agent.frame_id, agent.current_poly, agent.local_pos, agent.local_vel) =
                            (tf, tp, tl, DVec3::ZERO);
                        agent.distance_traveled += vec3_len(pb - prev_w);
                        advance_past_link_end(agent);
                        (agent.locomotion, agent.stuck_timer) = (AgentLocomotion::Walking, 0.0);
                    } else {
                        let new_w = pa + (pb - pa) * p_val.clamp(0.0, 1.0);
                        agent.distance_traveled += vec3_len(new_w - prev_w);
                        if let Some(frame) = world.frame(agent.frame_id) {
                            agent.local_pos = frame.pose.point_to_local(new_w);
                            agent.local_vel = frame.pose.vector_to_local((new_w - prev_w) / dt);
                        }
                        active_occ.entry(LinkKey::Bridge(bid)).or_default().record(fwd, p_val);
                    }
                }
                _ => {}
            }
        }

        // Phase 2: Waypoint progression & anti-deadlock link queueing.
        let mut link_requests: BTreeMap<LinkKey, Vec<LinkRequest>> = BTreeMap::new();
        for (idx, a) in self.agents.iter_mut().enumerate() {
            if is_traversing(a.locomotion) {
                continue;
            }
            if let AgentLocomotion::WaitingForLink { wait_time, .. } = &mut a.locomotion {
                *wait_time += dt;
            }
            let Some(path) = a.path.as_ref() else {
                a.locomotion = AgentLocomotion::Arrived;
                continue;
            };
            while let Some(wp) = path.waypoints.get(a.waypoint_index) {
                let dy_ok = libm::fabs(a.local_pos.y - wp.local_pos.y) <= self.config.vertical_collision_height;
                match wp.kind {
                    WaypointKind::Walk
                    | WaypointKind::OffMeshLinkEnd { .. }
                    | WaypointKind::DynamicBridgeEnd { .. } => {
                        let reach = if a.waypoint_index + 1 >= path.waypoints.len() {
                            self.config.goal_reach_radius
                        } else {
                            self.config.waypoint_reach_radius
                        };
                        if wp.frame_id == a.frame_id && dy_ok && dist_xz(a.local_pos, wp.local_pos) <= reach {
                            a.waypoint_index += 1;
                            a.stuck_timer = 0.0;
                        } else {
                            break;
                        }
                    }
                    WaypointKind::OffMeshLinkStart { link_id, forward, .. }
                    | WaypointKind::DynamicBridgeStart { bridge_id: link_id, from_a_to_b: forward, .. } => {
                        let d = dist_xz(a.local_pos, wp.local_pos);
                        if wp.frame_id == a.frame_id && dy_ok && d <= self.config.link_entry_radius {
                            let wait_time = match a.locomotion {
                                AgentLocomotion::WaitingForLink { wait_time, .. } => wait_time,
                                _ => 0.0,
                            };
                            let key = if matches!(wp.kind, WaypointKind::OffMeshLinkStart { .. }) {
                                LinkKey::OffMesh(a.frame_id, link_id)
                            } else {
                                LinkKey::Bridge(link_id)
                            };
                            link_requests.entry(key).or_default().push(LinkRequest {
                                agent_idx: idx,
                                agent_id: a.id,
                                forward,
                                wait_time,
                                dist_to_entry: d,
                            });
                        } else if matches!(a.locomotion, AgentLocomotion::WaitingForLink { .. }) {
                            a.locomotion = AgentLocomotion::Walking;
                        }
                        break;
                    }
                }
            }
            if a.waypoint_index >= path.waypoints.len() {
                a.locomotion = AgentLocomotion::Arrived;
            }
        }
        self.arbitrate_link_queues(world, &mut active_occ, link_requests);

        // Phase 3 & 4: Spatial grid + ORCA collision-free velocity solve.
        self.grid.rebuild(self.config.spatial_cell_size, &self.agents);
        self.scratch_new_vels.clear();
        self.scratch_new_vels.resize(n, DVec2::ZERO);
        self.scratch_eff_speeds.clear();
        self.scratch_eff_speeds.resize(n, 0.0);

        for i in 0..n {
            let a = &self.agents[i];
            if is_traversing(a.locomotion) {
                continue;
            }
            let Some(frame) = world.frame(a.frame_id) else {
                continue;
            };
            let (pref_vel, desired_dir) = compute_preferred_velocity(a, &self.config, dt);
            let loco = compute_surface_locomotion(
                &frame.mesh.polygons[a.current_poly],
                &frame.pose,
                frame.surface_condition,
                desired_dir,
            );
            let (eff_spd, eff_acc) =
                (a.spec.max_speed * loco.speed_multiplier, a.spec.max_acceleration * loco.accel_multiplier);
            self.scratch_eff_speeds[i] = eff_spd;

            let pref_len = len2(pref_vel);
            let mut clamped_pref = if pref_len > eff_spd { pref_vel * (eff_spd / pref_len) } else { pref_vel };

            self.grid.query(a.frame_id, a.local_pos, a.spec.neighbor_dist, &mut self.scratch_neighbors);
            self.scratch_sorted_nb.clear();
            let nb_sq = a.spec.neighbor_dist * a.spec.neighbor_dist;
            for &j in &self.scratch_neighbors {
                if j == i {
                    continue;
                }
                let o = &self.agents[j];
                if libm::fabs(o.local_pos.y - a.local_pos.y) >= self.config.vertical_collision_height {
                    continue;
                }
                let (dx, dz) = (o.local_pos.x - a.local_pos.x, o.local_pos.z - a.local_pos.z);
                let d_sq = dx * dx + dz * dz;
                if d_sq <= nb_sq {
                    self.scratch_sorted_nb.push((d_sq, j));
                }
            }
            self.scratch_sorted_nb.sort_unstable_by(|x, y| x.0.total_cmp(&y.0).then_with(|| x.1.cmp(&y.1)));
            self.scratch_sorted_nb.truncate(a.spec.max_neighbors);

            // Rightward lane preference + deterministic symmetry-breaker when neighbors are nearby.
            if pref_len > 0.1 {
                let mut bias = self.config.right_hand_bias * 0.25;
                if !self.scratch_sorted_nb.is_empty() {
                    bias = bias.max(0.03 + if a.stuck_timer > 0.15 { 0.18 } else { 0.0 });
                }
                if bias > 0.0 {
                    let u = clamped_pref / len2(clamped_pref).max(1e-9);
                    clamped_pref += DVec2::new(-u.y, u.x) * (bias * eff_spd);
                    let l = len2(clamped_pref);
                    if l > eff_spd {
                        clamped_pref *= eff_spd / l;
                    }
                }
            }

            self.scratch_orca_lines.clear();
            append_boundary_orca_lines(
                &frame.mesh,
                &frame.pose,
                &a.spec.capabilities,
                a.current_poly,
                a.local_pos,
                a.spec.radius,
                a.spec.time_horizon_obst,
                &mut self.scratch_orca_lines,
            );
            let num_obst = self.scratch_orca_lines.len();
            for &(_, j) in &self.scratch_sorted_nb {
                self.scratch_orca_lines.push(agent_orca_line(a, &self.agents[j], dt));
            }

            let mut solved = DVec2::ZERO;
            let fail = linear_program2(&self.scratch_orca_lines, eff_spd, clamped_pref, false, &mut solved);
            if fail < self.scratch_orca_lines.len() {
                linear_program3(&self.scratch_orca_lines, num_obst, fail, eff_spd, &mut solved);
            }
            let vel_a = DVec2::new(a.local_vel.x, a.local_vel.z);
            let dv = solved - vel_a;
            let dv_len = len2(dv);
            let max_dv = eff_acc * dt;
            let mut v = if dv_len > max_dv && dv_len > 1e-12 { vel_a + dv * (max_dv / dv_len) } else { solved };
            let vl = len2(v);
            if vl > a.spec.max_speed {
                v *= a.spec.max_speed / vl;
            }
            self.scratch_new_vels[i] = v;
        }

        // Phase 5: Integrate walking positions via capability-aware ray-walk containment.
        for i in 0..n {
            let a = &mut self.agents[i];
            if is_traversing(a.locomotion) {
                continue;
            }
            a.effective_max_speed = self.scratch_eff_speeds[i];
            let Some(frame) = world.frame(a.frame_id) else {
                continue;
            };
            let (v2, prev) = (self.scratch_new_vels[i], a.local_pos);
            let proposed = DVec3::new(prev.x + v2.x * dt, prev.y, prev.z + v2.y * dt);
            let (new_poly, clamped, hit_wall) =
                move_along_navmesh(&frame.mesh, &frame.pose, &a.spec.capabilities, a.current_poly, prev, proposed);
            (a.current_poly, a.local_pos) = (new_poly, clamped);
            let disp = clamped - prev;
            let step_len = vec3_len(disp);
            a.distance_traveled += step_len;

            let (mut vx, mut vz) = if hit_wall { (disp.x / dt, disp.z / dt) } else { (v2.x, v2.y) };
            let h_spd = libm::sqrt(vx * vx + vz * vz);
            let hs = if h_spd > a.spec.max_speed && h_spd > 1e-12 {
                let s = a.spec.max_speed / h_spd;
                (vx, vz) = (vx * s, vz * s);
                a.spec.max_speed
            } else {
                h_spd
            };
            a.local_vel = DVec3::new(vx, disp.y / dt, vz);
            if hs > 0.05 {
                a.local_facing = DVec3::new(vx / hs, 0.0, vz / hs);
            }
            if matches!(a.locomotion, AgentLocomotion::Walking) {
                if step_len < 0.05 * a.effective_max_speed * dt {
                    a.stuck_timer += dt;
                } else {
                    a.stuck_timer = (a.stuck_timer - 0.5 * dt).max(0.0);
                }
            }
        }

        // Phase 6: Overlap relaxation + Phase 7: Stuck repath.
        for _ in 0..self.config.overlap_relaxation_passes {
            self.grid.rebuild(self.config.spatial_cell_size, &self.agents);
            self.relax_overlaps(world);
        }
        let repaths: Vec<(u64, NavTarget)> = self
            .agents
            .iter()
            .filter_map(|a| {
                (matches!(a.locomotion, AgentLocomotion::Walking)
                    && a.stuck_timer >= self.config.repath_stuck_timeout_s)
                    .then(|| a.goal.map(|g| (a.id, g)))
                    .flatten()
            })
            .collect();
        for (id, goal) in repaths {
            let _ = self.set_agent_goal(world, id, goal.frame_id, goal.local_pos);
        }
        Ok(())
    }

    fn arbitrate_link_queues(
        &mut self,
        world: &NavWorld,
        active_occ: &mut BTreeMap<LinkKey, ActiveOccupancy>,
        link_requests: BTreeMap<LinkKey, Vec<LinkRequest>>,
    ) {
        for (key, mut reqs) in link_requests {
            reqs.sort_unstable_by(|a, b| {
                b.wait_time
                    .total_cmp(&a.wait_time)
                    .then_with(|| a.dist_to_entry.total_cmp(&b.dist_to_entry))
                    .then_with(|| a.agent_id.cmp(&b.agent_id))
            });
            let mut q = self.link_queues.get(&key).copied().unwrap_or_default();
            let occ = active_occ.entry(key).or_default();
            let (width, active) = match key {
                LinkKey::OffMesh(fid, lid) => (
                    world
                        .frame(fid)
                        .and_then(|f| f.mesh.off_mesh_links.iter().find(|l| l.id == lid))
                        .map_or(0.8, |l| l.width),
                    true,
                ),
                LinkKey::Bridge(bid) => (world.bridge(bid).map_or(1.0, |b| b.width), world.is_bridge_active(bid)),
            };
            if !active {
                for r in reqs {
                    let a = &mut self.agents[r.agent_idx];
                    (a.locomotion, a.path, a.stuck_timer) =
                        (AgentLocomotion::Walking, None, self.config.repath_stuck_timeout_s);
                }
                continue;
            }
            let is_wide = width >= 1.4;
            let per_dir = ((width / 0.70) as usize).max(1);
            let (want_f, want_b) = (reqs.iter().any(|r| r.forward), reqs.iter().any(|r| !r.forward));
            let narrow_dir = (!is_wide).then(|| {
                if occ.fwd_count > 0 {
                    true
                } else if occ.bwd_count > 0 {
                    false
                } else {
                    if q.preferred_forward && (!want_f || (want_b && q.batch_served >= 3)) {
                        (q.preferred_forward, q.batch_served) = (false, 0);
                    } else if !q.preferred_forward && (!want_b || (want_f && q.batch_served >= 3)) {
                        (q.preferred_forward, q.batch_served) = (true, 0);
                    }
                    q.preferred_forward
                }
            });

            for r in reqs {
                let (cnt, min_p) = if r.forward {
                    (occ.fwd_count, occ.fwd_min_progress)
                } else {
                    (occ.bwd_count, occ.bwd_min_progress)
                };
                let admit = if is_wide {
                    cnt < per_dir * 2 && (cnt == 0 || min_p >= 0.25)
                } else {
                    let opp = if r.forward { want_b } else { want_f };
                    narrow_dir == Some(r.forward)
                        && (!opp || q.batch_served < 3)
                        && cnt < 2
                        && (cnt == 0 || min_p >= 0.45)
                };
                if admit && self.start_link_traversal(world, r.agent_idx, key, r.forward, is_wide, width) {
                    occ.record(r.forward, 0.0);
                    if !is_wide {
                        q.batch_served += 1;
                    }
                } else if !admit {
                    let a = &mut self.agents[r.agent_idx];
                    let wait_time = match a.locomotion {
                        AgentLocomotion::WaitingForLink { wait_time, .. } => wait_time,
                        _ => 0.0,
                    };
                    let (link_id, is_dynamic_bridge) = match key {
                        LinkKey::OffMesh(_, id) => (id, false),
                        LinkKey::Bridge(id) => (id, true),
                    };
                    a.locomotion = AgentLocomotion::WaitingForLink { link_id, is_dynamic_bridge, wait_time };
                }
            }
            self.link_queues.insert(key, q);
        }
    }

    fn start_link_traversal(
        &mut self,
        world: &NavWorld,
        idx: usize,
        key: LinkKey,
        forward: bool,
        is_wide: bool,
        width: f64,
    ) -> bool {
        let a = &mut self.agents[idx];
        match key {
            LinkKey::OffMesh(fid, lid) => {
                let Some(f) = world.frame(fid) else { return false };
                let Some(l) = f.mesh.off_mesh_links.iter().find(|l| l.id == lid) else { return false };
                let (mut s, mut e, t_poly) =
                    if forward { (l.start_pos, l.end_pos, l.end_poly) } else { (l.end_pos, l.start_pos, l.start_poly) };
                if is_wide {
                    let d = e - s;
                    let hl = libm::sqrt(d.x * d.x + d.z * d.z);
                    if hl > 1e-6 {
                        let r = DVec3::new(-d.z / hl, 0.0, d.x / hl) * (0.18 * width).min(0.35);
                        s = f.mesh.polygons[a.current_poly].clamp_point_xz(s + r);
                        e = f.mesh.polygons[t_poly].clamp_point_xz(e + r);
                    }
                }
                let duration =
                    (vec3_len(e - s).max(0.25) / (a.spec.max_speed * l.speed_multiplier).max(0.25)).max(0.25);
                a.locomotion = AgentLocomotion::TraversingOffMesh {
                    link_id: l.id,
                    kind: l.kind,
                    forward,
                    start_local: s,
                    end_local: e,
                    target_poly: t_poly,
                    progress: 0.0,
                    duration,
                };
                true
            }
            LinkKey::Bridge(bid) => {
                let Some(b) = world.bridge(bid) else { return false };
                let (Some(fa), Some(fb)) = (world.frame(b.frame_a), world.frame(b.frame_b)) else { return false };
                let duration = (b.world_span(&fa.pose, &fb.pose).max(0.25)
                    / (a.spec.max_speed * b.speed_multiplier).max(0.25))
                .max(0.25);
                let (ff, fl, tf, tp, tl) = if forward {
                    (b.frame_a, b.local_pos_a, b.frame_b, b.poly_b, b.local_pos_b)
                } else {
                    (b.frame_b, b.local_pos_b, b.frame_a, b.poly_a, b.local_pos_a)
                };
                a.locomotion = AgentLocomotion::TraversingBridge {
                    bridge_id: b.id,
                    kind: b.kind,
                    from_a_to_b: forward,
                    from_frame: ff,
                    from_local: fl,
                    to_frame: tf,
                    to_poly: tp,
                    to_local: tl,
                    progress: 0.0,
                    duration,
                };
                true
            }
        }
    }

    fn relax_overlaps(&mut self, world: &NavWorld) {
        let n = self.agents.len();
        self.scratch_corrections.clear();
        self.scratch_corrections.resize(n, DVec2::ZERO);
        for i in 0..n {
            let a = &self.agents[i];
            if is_traversing(a.locomotion) {
                continue;
            }
            self.grid.query(a.frame_id, a.local_pos, a.spec.radius * 3.0, &mut self.scratch_neighbors);
            for &j in &self.scratch_neighbors {
                if j <= i {
                    continue;
                }
                let b = &self.agents[j];
                if libm::fabs(a.local_pos.y - b.local_pos.y) >= self.config.vertical_collision_height {
                    continue;
                }
                let (dx, dz) = (b.local_pos.x - a.local_pos.x, b.local_pos.z - a.local_pos.z);
                let min_d = a.spec.radius + b.spec.radius;
                let d_sq = dx * dx + dz * dz;
                if d_sq < min_d * min_d {
                    let dist = libm::sqrt(d_sq);
                    let push = 0.55 * (min_d - dist);
                    let (nx, nz) = if dist > 1e-9 { (dx / dist, dz / dist) } else { (1.0, 0.0) };
                    self.scratch_corrections[i] -= DVec2::new(nx * push, nz * push);
                    self.scratch_corrections[j] += DVec2::new(nx * push, nz * push);
                }
            }
        }
        for i in 0..n {
            let corr = self.scratch_corrections[i];
            if corr.length_squared() <= 1e-18 {
                continue;
            }
            let a = &mut self.agents[i];
            let Some(frame) = world.frame(a.frame_id) else {
                continue;
            };
            let prev = a.local_pos;
            let (new_poly, clamped, _) = move_along_navmesh(
                &frame.mesh,
                &frame.pose,
                &a.spec.capabilities,
                a.current_poly,
                prev,
                DVec3::new(prev.x + corr.x, prev.y, prev.z + corr.y),
            );
            (a.current_poly, a.local_pos) = (new_poly, clamped);
        }
    }

    pub fn diagnostics(&self, world: &NavWorld) -> CrowdDiagnostics {
        let (mut arrived, mut traversing, mut waiting) = (0usize, 0usize, 0usize);
        let (mut max_boundary, mut max_overlap, mut non_finite) = (0.0_f64, 0.0_f64, false);
        for a in &self.agents {
            non_finite |= !a.local_pos.is_finite() || !a.local_vel.is_finite();
            match a.locomotion {
                AgentLocomotion::Arrived => arrived += 1,
                AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. } => {
                    traversing += 1;
                    continue;
                }
                AgentLocomotion::WaitingForLink { .. } => waiting += 1,
                AgentLocomotion::Walking => {}
            }
            if let Some(poly) = world.frame(a.frame_id).and_then(|f| f.mesh.polygons.get(a.current_poly)) {
                max_boundary = max_boundary.max(vec3_len(a.local_pos - poly.closest_point_3d(a.local_pos)));
            }
        }
        for (i, a) in self.agents.iter().enumerate() {
            if is_traversing(a.locomotion) {
                continue;
            }
            for b in &self.agents[(i + 1)..] {
                if a.frame_id != b.frame_id
                    || is_traversing(b.locomotion)
                    || libm::fabs(a.local_pos.y - b.local_pos.y) >= self.config.vertical_collision_height
                {
                    continue;
                }
                let (d, min_d) = (dist_xz(a.local_pos, b.local_pos), a.spec.radius + b.spec.radius);
                if d < min_d {
                    max_overlap = max_overlap.max((min_d - d) / a.spec.radius.min(b.spec.radius));
                }
            }
        }
        CrowdDiagnostics {
            agent_count: self.agents.len(),
            arrived_count: arrived,
            traversing_link_count: traversing,
            waiting_link_count: waiting,
            max_overlap_ratio: max_overlap,
            max_boundary_error_m: max_boundary,
            has_non_finite: non_finite,
        }
    }
}

fn agent_orca_line(a: &AgentState, b: &AgentState, dt: f64) -> OrcaLine {
    let vel_a = DVec2::new(a.local_vel.x, a.local_vel.z);
    let rel_pos = DVec2::new(b.local_pos.x - a.local_pos.x, b.local_pos.z - a.local_pos.z);
    let rel_vel = vel_a - DVec2::new(b.local_vel.x, b.local_vel.z);
    let dist_sq = rel_pos.length_squared();
    let comb_r = a.spec.radius + b.spec.radius + 0.02;
    let comb_r_sq = comb_r * comb_r;
    let inv_tau = 1.0 / a.spec.time_horizon;

    let (dir, u) = if dist_sq > comb_r_sq {
        let w = rel_vel - inv_tau * rel_pos;
        let w_sq = w.length_squared();
        let dot1 = w.dot(rel_pos);
        if dot1 < 0.0 && dot1 * dot1 > comb_r_sq * w_sq {
            let w_len = libm::sqrt(w_sq);
            let uw = if w_len > 1e-12 { w / w_len } else { DVec2::X };
            (DVec2::new(uw.y, -uw.x), (comb_r * inv_tau - w_len) * uw)
        } else {
            let leg = libm::sqrt((dist_sq - comb_r_sq).max(0.0));
            let dir = if det2(rel_pos, w) > 0.0 {
                DVec2::new(rel_pos.x * leg - rel_pos.y * comb_r, rel_pos.x * comb_r + rel_pos.y * leg) / dist_sq
            } else {
                -DVec2::new(rel_pos.x * leg + rel_pos.y * comb_r, -rel_pos.x * comb_r + rel_pos.y * leg) / dist_sq
            };
            (dir, rel_vel.dot(dir) * dir - rel_vel)
        }
    } else {
        let inv_dt = 1.0 / dt;
        let w = rel_vel - inv_dt * rel_pos;
        let w_len = len2(w);
        let uw = if w_len > 1e-12 {
            w / w_len
        } else if dist_sq > 1e-12 {
            -rel_pos / libm::sqrt(dist_sq)
        } else if a.id < b.id {
            DVec2::NEG_X
        } else {
            DVec2::X
        };
        (DVec2::new(uw.y, -uw.x), (comb_r * inv_dt - w_len) * uw)
    };
    let stat_a = matches!(a.locomotion, AgentLocomotion::Arrived | AgentLocomotion::WaitingForLink { .. });
    let stat_b = matches!(b.locomotion, AgentLocomotion::Arrived | AgentLocomotion::WaitingForLink { .. });
    let resp = match (stat_a, stat_b) {
        (false, true) => 0.95,
        (true, false) => 0.10,
        _ => 0.5,
    };
    OrcaLine { point: vel_a + resp * u, direction: dir }
}

fn advance_past_link_end(agent: &mut AgentState) {
    let Some(path) = agent.path.as_ref() else { return };
    if agent.waypoint_index < path.waypoints.len() {
        agent.waypoint_index += 1;
    }
    if path
        .waypoints
        .get(agent.waypoint_index)
        .is_some_and(|w| matches!(w.kind, WaypointKind::OffMeshLinkEnd { .. } | WaypointKind::DynamicBridgeEnd { .. }))
    {
        agent.waypoint_index += 1;
    }
}

fn compute_preferred_velocity(agent: &AgentState, cfg: &CrowdStepConfig, dt: f64) -> (DVec2, DVec3) {
    match agent.locomotion {
        AgentLocomotion::WaitingForLink { .. } => {
            if let Some(wp) = agent.path.as_ref().and_then(|p| p.waypoints.get(agent.waypoint_index)) {
                let (dx, dz) = (agent.local_pos.x - wp.local_pos.x, agent.local_pos.z - wp.local_pos.z);
                let d = libm::sqrt(dx * dx + dz * dz);
                if d < 0.75 && d > 1e-6 {
                    let hold = DVec2::new(dx / d, dz / d) * 0.45;
                    return (hold, DVec3::new(hold.x, 0.0, hold.y));
                }
            }
            (DVec2::ZERO, DVec3::ZERO)
        }
        AgentLocomotion::Walking => {
            let Some(path) = agent.path.as_ref() else { return (DVec2::ZERO, DVec3::ZERO) };
            let Some(wp) = path.waypoints.get(agent.waypoint_index).filter(|w| w.frame_id == agent.frame_id) else {
                return (DVec2::ZERO, DVec3::ZERO);
            };
            let (dx, dz) = (wp.local_pos.x - agent.local_pos.x, wp.local_pos.z - agent.local_pos.z);
            let dist = libm::sqrt(dx * dx + dz * dz);
            if dist <= 1e-9 {
                return (DVec2::ZERO, DVec3::ZERO);
            }
            let is_final = agent.waypoint_index + 1 >= path.waypoints.len();
            let slow_r = if is_final { (cfg.goal_reach_radius * 2.5).max(0.8) } else { 0.4 };
            let mut spd = if is_final && dist < slow_r {
                agent.spec.max_speed * (dist / slow_r).clamp(0.15, 1.0)
            } else {
                agent.spec.max_speed
            };
            if is_final {
                spd = spd.min(dist / dt);
            }
            (DVec2::new(dx / dist * spd, dz / dist * spd), DVec3::new(dx / dist, 0.0, dz / dist))
        }
        _ => (DVec2::ZERO, DVec3::ZERO),
    }
}

#[allow(clippy::too_many_arguments)]
fn append_boundary_orca_lines(
    mesh: &NavMesh,
    pose: &FramePose,
    caps: &AgentCapabilities,
    poly_idx: usize,
    pos: DVec3,
    radius: f64,
    time_horizon_obst: f64,
    out: &mut Vec<OrcaLine>,
) {
    let mut visited = [usize::MAX; 10];
    visited[0] = poly_idx;
    let mut vlen = 1usize;
    for &nb in mesh.polygons[poly_idx].neighbors.iter().flatten() {
        if vlen < visited.len() && is_poly_walkable(mesh, pose, caps, nb) && !visited[..vlen].contains(&nb) {
            visited[vlen] = nb;
            vlen += 1;
        }
    }
    let (check_dist, inv_tau) = (radius + 0.50, 1.0 / time_horizon_obst);
    for &pi in &visited[..vlen] {
        let poly = &mesh.polygons[pi];
        let nv = poly.vertices.len();
        for ei in 0..nv {
            if poly.neighbors[ei].is_some_and(|nb| is_poly_walkable(mesh, pose, caps, nb)) {
                continue;
            }
            let (a, b) = (poly.vertices[ei], poly.vertices[(ei + 1) % nv]);
            let (qx, qz, t) = closest_point_on_segment_xz(pos, a, b);
            let (dx, dz) = (pos.x - qx, pos.z - qz);
            let d_seg = libm::sqrt(dx * dx + dz * dz);
            let Some((in_nx, in_nz)) = (d_seg < check_dist).then(|| poly.edge_inward_normal_xz(ei)).flatten() else {
                continue;
            };
            let (n_in, clear_d) = if t > 1e-6 && t < 1.0 - 1e-6 {
                let sd = (pos.x - a.x) * in_nx + (pos.z - a.z) * in_nz;
                if sd < -0.05 {
                    continue;
                }
                (DVec2::new(in_nx, in_nz), sd.max(0.0))
            } else if d_seg <= 1e-9 {
                (DVec2::new(in_nx, in_nz), 0.0)
            } else {
                (DVec2::new(dx / d_seg, dz / d_seg), d_seg)
            };
            out.push(OrcaLine { point: n_in * ((radius - clear_d) * inv_tau), direction: DVec2::new(n_in.y, -n_in.x) });
        }
    }
}

/// Capability-aware Cyrus-Beck ray-walk across connected convex polygons with wall sliding.
fn move_along_navmesh(
    mesh: &NavMesh,
    pose: &FramePose,
    caps: &AgentCapabilities,
    start_poly: usize,
    from_pos: DVec3,
    target: DVec3,
) -> (usize, DVec3, bool) {
    let (mut cur_poly, mut cur, mut dst) =
        (start_poly, DVec2::new(from_pos.x, from_pos.z), DVec2::new(target.x, target.z));
    let (mut prev_poly, mut hit_wall, mut slides) = (None, false, 0u8);

    for _ in 0..64 {
        let poly = &mesh.polygons[cur_poly];
        let dst_3d = DVec3::new(dst.x, 0.0, dst.y);
        if poly.contains_xz(dst_3d, GEOM_EPS) {
            return (cur_poly, DVec3::new(dst.x, poly.height_at_xz(dst.x, dst.y), dst.y), hit_wall);
        }
        let cur_3d = DVec3::new(cur.x, 0.0, cur.y);
        let nv = poly.vertices.len();
        let mut best: Option<(usize, f64, bool)> = None;
        for ei in 0..nv {
            let (a, b) = (poly.vertices[ei], poly.vertices[(ei + 1) % nv]);
            let (da, db) = (tri_area2_xz(a, b, cur_3d), tri_area2_xz(a, b, dst_3d));
            if db >= -GEOM_EPS || da <= db + 1e-15 {
                continue;
            }
            let t = (da / (da - db)).clamp(0.0, 1.0);
            let nb = poly.neighbors[ei];
            if nb == prev_poly && t <= 1e-9 {
                continue;
            }
            let open = nb.is_some_and(|n| is_poly_walkable(mesh, pose, caps, n));
            if best.is_none_or(|(_, bt, bo)| t + 1e-12 < bt || (libm::fabs(t - bt) <= 1e-12 && open && !bo)) {
                best = Some((ei, t, open));
            }
        }
        let Some((ei, t_exit, open)) = best else { break };
        let hit = cur + (dst - cur) * t_exit;
        if open {
            prev_poly = Some(cur_poly);
            cur_poly = poly.neighbors[ei].expect("open edge has neighbor");
            cur = hit;
            continue;
        }
        hit_wall = true;
        if slides >= 2 {
            return (cur_poly, poly.clamp_point_xz(DVec3::new(hit.x, 0.0, hit.y)), true);
        }
        slides += 1;
        let (a, b) = (poly.vertices[ei], poly.vertices[(ei + 1) % nv]);
        let e_u = norm2_or_zero(DVec2::new(b.x - a.x, b.z - a.z));
        let rem = (dst - hit).dot(e_u);
        if libm::fabs(rem) <= 1e-9 {
            return (cur_poly, poly.clamp_point_xz(DVec3::new(hit.x, 0.0, hit.y)), true);
        }
        (cur, dst, prev_poly) = (hit, hit + e_u * rem, None);
    }
    (cur_poly, mesh.polygons[cur_poly].clamp_point_xz(DVec3::new(dst.x, 0.0, dst.y)), true)
}

fn linear_program1(
    lines: &[OrcaLine],
    line_no: usize,
    radius: f64,
    opt_vel: DVec2,
    dir_opt: bool,
    res: &mut DVec2,
) -> bool {
    let line = lines[line_no];
    let dp = line.point.dot(line.direction);
    let disc = dp * dp + radius * radius - line.point.length_squared();
    if disc < 0.0 {
        return false;
    }
    let sd = libm::sqrt(disc);
    let (mut t_l, mut t_r) = (-dp - sd, -dp + sd);
    for prev in &lines[..line_no] {
        let (den, num) = (det2(line.direction, prev.direction), det2(prev.direction, line.point - prev.point));
        if libm::fabs(den) <= 1e-12 {
            if num < 0.0 {
                return false;
            }
            continue;
        }
        let t = num / den;
        if den >= 0.0 {
            t_r = t_r.min(t);
        } else {
            t_l = t_l.max(t);
        }
        if t_l > t_r {
            return false;
        }
    }
    let t = if dir_opt {
        if opt_vel.dot(line.direction) > 0.0 { t_r } else { t_l }
    } else {
        line.direction.dot(opt_vel - line.point).clamp(t_l, t_r)
    };
    *res = line.point + t * line.direction;
    true
}

fn linear_program2(lines: &[OrcaLine], radius: f64, opt_vel: DVec2, dir_opt: bool, res: &mut DVec2) -> usize {
    *res = if dir_opt {
        opt_vel * radius
    } else if opt_vel.length_squared() > radius * radius {
        norm2_or_zero(opt_vel) * radius
    } else {
        opt_vel
    };
    for i in 0..lines.len() {
        if det2(lines[i].direction, lines[i].point - *res) > 0.0 {
            let tmp = *res;
            if !linear_program1(lines, i, radius, opt_vel, dir_opt, res) {
                *res = tmp;
                return i;
            }
        }
    }
    lines.len()
}

fn linear_program3(lines: &[OrcaLine], num_obst: usize, begin: usize, radius: f64, res: &mut DVec2) {
    let mut dist = 0.0;
    let mut proj = Vec::with_capacity(lines.len());
    for i in begin..lines.len() {
        if det2(lines[i].direction, lines[i].point - *res) > dist {
            proj.clear();
            proj.extend_from_slice(&lines[..num_obst]);
            for j in num_obst..i {
                let det = det2(lines[i].direction, lines[j].direction);
                let pt = if libm::fabs(det) <= 1e-12 {
                    if lines[i].direction.dot(lines[j].direction) > 0.0 {
                        continue;
                    }
                    0.5 * (lines[i].point + lines[j].point)
                } else {
                    lines[i].point
                        + (det2(lines[j].direction, lines[i].point - lines[j].point) / det) * lines[i].direction
                };
                let dir = norm2_or_zero(lines[j].direction - lines[i].direction);
                if dir.length_squared() > 1e-12 {
                    proj.push(OrcaLine { point: pt, direction: dir });
                }
            }
            let tmp = *res;
            if linear_program2(&proj, radius, DVec2::new(-lines[i].direction.y, lines[i].direction.x), true, res)
                < proj.len()
            {
                *res = tmp;
            }
            dist = det2(lines[i].direction, lines[i].point - *res);
        }
    }
}
