//! Deterministic multi-agent crowd simulation with 2D ORCA collision avoidance,
//! local-frame polygon containment, moving-deck/wetness speed coupling, and
//! anti-deadlock off-mesh link queueing.
//!
//! # References
//! - J. van den Berg, S. J. Guy, M. Lin, and D. Manocha, *"Reciprocal n-Body Collision Avoidance"*,
//!   ISRR 2011 (RVO2 / ORCA half-plane linear programming).
//! - W. Tobler, *"Three Presentations on Geographical Analysis and Modeling"*, NCGIA 1993
//!   (exponential slope-walking speed relation, adapted for tilted/wet ship decks).

use crate::error::NavError;
use crate::mesh::{
    FrameId, FramePose, GEOM_EPS, LinkKind, NavLocation, NavMesh, NavPoly, NavWorld, SurfaceCondition,
    closest_point_on_segment_xz, dist_xz, vec3_len,
};
use crate::path::{AgentCapabilities, NavPath, WaypointKind, find_path};
use eng_core::DVec3;
use glam::DVec2;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Reference static friction coefficient of dry oak decking used to normalize traction factors.
const REF_DRY_FRICTION: f64 = 0.75;

/// Deterministic 2D determinant `a.x * b.y - a.y * b.x`.
#[inline]
fn det2(a: DVec2, b: DVec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Deterministic 2D vector length using `libm::sqrt`.
#[inline]
fn len2(v: DVec2) -> f64 {
    libm::sqrt(v.x * v.x + v.y * v.y)
}

/// Deterministic 2D unit normalization, returning `DVec2::ZERO` if near-zero.
#[inline]
fn norm2_or_zero(v: DVec2) -> DVec2 {
    let l = len2(v);
    if l > 1e-15 { v / l } else { DVec2::ZERO }
}

/// Result of coupling deck slope, ship motion, and surface wetness/friction into walking speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceLocomotion {
    /// Multiplier on agent max walking speed in `[0.18, 1.0]`.
    pub speed_multiplier: f64,
    /// Multiplier on agent max acceleration in `[0.20, 1.0]`.
    pub accel_multiplier: f64,
    /// Effective ground slope angle relative to world `+Y` (rad).
    pub slope_rad: f64,
    /// Effective static friction coefficient `mu`.
    pub friction_mu: f64,
}

/// Computes effective walking speed & traction multipliers on a (possibly tilted, rolling, wet/icy)
/// polygon surface in local direction `local_dir_xz`.
pub fn compute_surface_locomotion(
    poly: &NavPoly,
    pose: &FramePose,
    condition: SurfaceCondition,
    local_dir_xz: DVec3,
) -> SurfaceLocomotion {
    let world_n = pose.vector_to_world(poly.normal());
    let cos_slope = world_n.y.clamp(-1.0, 1.0);
    let slope_rad = libm::acos(cos_slope);
    let sin_slope = libm::sqrt((1.0 - cos_slope * cos_slope).max(0.0));
    let tan_slope = if cos_slope > 0.1 { sin_slope / cos_slope } else { 10.0 };

    let dir_xz_len = libm::sqrt(local_dir_xz.x * local_dir_xz.x + local_dir_xz.z * local_dir_xz.z);
    let (grade_along, grade_cross) = if dir_xz_len > 1e-9 {
        let local_unit = DVec3::new(local_dir_xz.x / dir_xz_len, 0.0, local_dir_xz.z / dir_xz_len);
        // Project travel direction onto polygon tangent plane in local space before rotating to world.
        let n_loc = poly.normal();
        let tangent = local_unit - n_loc * local_unit.dot(n_loc);
        let t_len = vec3_len(tangent);
        let dir_world = if t_len > 1e-9 { pose.vector_to_world(tangent / t_len) } else { DVec3::ZERO };
        let g_along = dir_world.y.clamp(-sin_slope, sin_slope);
        let g_cross = libm::sqrt((sin_slope * sin_slope - g_along * g_along).max(0.0));
        (g_along, g_cross)
    } else {
        (0.0, sin_slope)
    };

    let friction_mu = condition.effective_friction(poly.surface);
    let traction_ratio = (friction_mu / REF_DRY_FRICTION).clamp(0.15, 1.0);

    // Tobler-inspired slope slowdown (uphill/downhill + cross-slope stability).
    let f_slope = libm::exp(-2.2 * libm::fabs(grade_along) - 1.4 * grade_cross);
    // Cautious footwork on wet or icy decks even when level.
    let f_traction = 0.40 + 0.60 * traction_ratio;
    // Reduced slip margin when slope approaches static friction limit `tan(theta) / mu`.
    let slip_ratio = tan_slope / friction_mu.max(0.05);
    let f_slip = (1.0 - 0.35 * slip_ratio * slip_ratio).clamp(0.30, 1.0);
    // Deck sway penalty from ship pitch/roll angular rate.
    let omega = vec3_len(pose.angular_velocity);
    let f_sway = 1.0 / (1.0 + 0.45 * omega);

    let speed_multiplier = (f_slope * f_traction * f_slip * f_sway).clamp(0.18, 1.0);
    let accel_multiplier = (traction_ratio * f_sway).clamp(0.20, 1.0);

    SurfaceLocomotion { speed_multiplier, accel_multiplier, slope_rad, friction_mu }
}

/// Static configuration parameters for a single crowd agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentSpec {
    pub id: u64,
    /// Horizontal collision radius (m).
    pub radius: f64,
    /// Nominal level dry walking speed (m/s).
    pub max_speed: f64,
    /// Nominal horizontal acceleration limit (m/s²).
    pub max_acceleration: f64,
    /// Neighbor search distance for ORCA collision avoidance (m).
    pub neighbor_dist: f64,
    /// Maximum number of nearest neighbors considered per step.
    pub max_neighbors: usize,
    /// ORCA agent-to-agent collision lookahead horizon (s).
    pub time_horizon: f64,
    /// Boundary wall avoidance lookahead horizon (s).
    pub time_horizon_obst: f64,
    /// Pathfinding capability and cost filters.
    pub capabilities: AgentCapabilities,
}

impl AgentSpec {
    /// Creates a standard human crew/pedestrian agent specification with the given `id`.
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

    /// Validates all numeric parameters for finiteness and physical ranges.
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
            if !val.is_finite() || val <= 0.0 {
                return Err(NavError::invalid_config(name, format!("must be finite and > 0, got {val}")));
            }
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
    /// Spatial lookup grid cell size in local XZ (m).
    pub spatial_cell_size: f64,
    /// Vertical separation threshold below which two agents in the same frame can collide (m).
    pub vertical_collision_height: f64,
    /// Distance to advance past intermediate walking waypoints (m).
    pub waypoint_reach_radius: f64,
    /// Distance to consider final goal reached (m).
    pub goal_reach_radius: f64,
    /// Distance around an off-mesh/bridge departure point to enter the link queue (m).
    pub link_entry_radius: f64,
    /// Deterministic post-step pair overlap relaxation passes (guarantees tight overlap bounds).
    pub overlap_relaxation_passes: usize,
    /// Time without progress before automatically re-running A* pathfinding (s).
    pub repath_stuck_timeout_s: f64,
    /// Small starboard/rightward velocity bias in head-on encounters to encourage lane formation.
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
            if !val.is_finite() || val <= 0.0 {
                return Err(NavError::invalid_config(name, format!("must be finite and > 0, got {val}")));
            }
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
    /// Walking across convex navmesh polygons under ORCA collision avoidance.
    Walking,
    /// Queued near a narrow off-mesh link or dynamic bridge entrance waiting for a slot.
    WaitingForLink { link_id: u64, is_dynamic_bridge: bool, wait_time: f64 },
    /// Actively climbing/descending an off-mesh link (ladder, stairs, doorway, drop-down).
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
    /// Actively crossing a dynamic bridge between two frames (e.g., ship gangplank to dock).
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
    /// Reached the assigned goal.
    Arrived,
}

/// Complete mutable runtime state of one simulated agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentState {
    pub id: u64,
    pub spec: AgentSpec,
    pub frame_id: FrameId,
    pub current_poly: usize,
    /// Agent foot position in `frame_id`'s local coordinates (m).
    pub local_pos: DVec3,
    /// Agent velocity in `frame_id`'s local coordinates (m/s).
    pub local_vel: DVec3,
    /// Unit horizontal facing direction in `frame_id`'s local XZ plane.
    pub local_facing: DVec3,
    pub goal: Option<NavTarget>,
    pub path: Option<NavPath>,
    pub waypoint_index: usize,
    pub locomotion: AgentLocomotion,
    /// Effective max walking speed after slope/wetness/sway coupling on the most recent step (m/s).
    pub effective_max_speed: f64,
    /// Total cumulative distance traveled (m).
    pub distance_traveled: f64,
    /// Seconds elapsed since last meaningful movement toward current waypoint.
    pub stuck_timer: f64,
}

impl AgentState {
    /// Current world-space position of this agent (handling mid-bridge interpolation across moving frames).
    pub fn world_pos(&self, world: &NavWorld) -> Option<DVec3> {
        match self.locomotion {
            AgentLocomotion::TraversingBridge { from_frame, from_local, to_frame, to_local, progress, .. } => {
                let pa = world.point_to_world(from_frame, from_local)?;
                let pb = world.point_to_world(to_frame, to_local)?;
                let t = progress.clamp(0.0, 1.0);
                Some(pa + (pb - pa) * t)
            }
            _ => world.point_to_world(self.frame_id, self.local_pos),
        }
    }

    /// Current world-space velocity of this agent including its parent frame's linear and angular motion.
    pub fn world_vel(&self, world: &NavWorld) -> Option<DVec3> {
        let frame = world.frame(self.frame_id)?;
        Some(frame.pose.world_velocity_at_local(self.local_pos, self.local_vel))
    }
}

/// Per-step diagnostics returned by [`CrowdSim::diagnostics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrowdDiagnostics {
    pub agent_count: usize,
    pub arrived_count: usize,
    pub traversing_link_count: usize,
    pub waiting_link_count: usize,
    /// Maximum agent-to-agent overlap penetration divided by minimum radius (0.0 = no overlap).
    pub max_overlap_ratio: f64,
    /// Maximum distance of any walking/arrived agent outside its declared polygon boundary (m).
    pub max_boundary_error_m: f64,
    /// True if any agent has a non-finite position or velocity.
    pub has_non_finite: bool,
}

/// Half-plane velocity constraint for 2D ORCA linear programming.
///
/// Permitted velocities `v` satisfy `det2(direction, v - point) >= 0.0`.
#[derive(Clone, Copy, Debug)]
struct OrcaLine {
    point: DVec2,
    direction: DVec2,
}

/// Identifier for link queueing state (either same-frame off-mesh link or inter-frame dynamic bridge).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum LinkKey {
    OffMesh(FrameId, u64),
    Bridge(u64),
}

/// Anti-deadlock directional alternation state for a narrow off-mesh link or bridge.
#[derive(Clone, Copy, Debug, Default)]
struct LinkQueueState {
    preferred_forward: bool,
    batch_served: usize,
}

/// Reusable deterministic spatial lookup grid sorted by `(frame_id, cell_x, cell_z, agent_idx)`.
#[derive(Clone, Debug, Default)]
struct SpatialGrid {
    cell_size: f64,
    entries: Vec<(FrameId, i32, i32, usize)>,
}

impl SpatialGrid {
    fn rebuild(&mut self, cell_size: f64, agents: &[AgentState]) {
        self.cell_size = cell_size;
        self.entries.clear();
        let inv = 1.0 / cell_size;
        for (idx, a) in agents.iter().enumerate() {
            if matches!(
                a.locomotion,
                AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. }
            ) {
                continue;
            }
            let cx = libm::floor(a.local_pos.x * inv) as i32;
            let cz = libm::floor(a.local_pos.z * inv) as i32;
            self.entries.push((a.frame_id, cx, cz, idx));
        }
        self.entries.sort_unstable();
    }

    fn query(&self, frame_id: FrameId, pos: DVec3, radius: f64, out: &mut Vec<usize>) {
        out.clear();
        let inv = 1.0 / self.cell_size;
        let min_x = libm::floor((pos.x - radius) * inv) as i32;
        let max_x = libm::floor((pos.x + radius) * inv) as i32;
        let min_z = libm::floor((pos.z - radius) * inv) as i32;
        let max_z = libm::floor((pos.z + radius) * inv) as i32;

        for cx in min_x..=max_x {
            let start = self.entries.partition_point(|&(f, x, z, _)| (f, x, z) < (frame_id, cx, min_z));
            let mut k = start;
            while k < self.entries.len() {
                let (f, x, z, idx) = self.entries[k];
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
    /// Agents stored in ascending `id` order for strictly deterministic iteration.
    agents: Vec<AgentState>,
    link_queues: BTreeMap<LinkKey, LinkQueueState>,
    grid: SpatialGrid,
    // Reusable scratch buffers to keep steady-state stepping nearly allocation-free.
    scratch_neighbors: Vec<usize>,
    scratch_sorted_nb: Vec<(f64, usize)>,
    scratch_orca_lines: Vec<OrcaLine>,
    scratch_new_vels: Vec<DVec2>,
    scratch_desired_dirs: Vec<DVec3>,
    scratch_eff_speeds: Vec<f64>,
    scratch_eff_accels: Vec<f64>,
    scratch_corrections: Vec<DVec2>,
}

impl CrowdSim {
    /// Creates a new crowd simulator with validated configuration.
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
            scratch_desired_dirs: Vec::new(),
            scratch_eff_speeds: Vec::new(),
            scratch_eff_accels: Vec::new(),
            scratch_corrections: Vec::new(),
        })
    }

    pub fn config(&self) -> &CrowdStepConfig {
        &self.config
    }

    /// Read-only slice of all agents in deterministic ID order.
    pub fn agents(&self) -> &[AgentState] {
        &self.agents
    }

    /// Looks up an agent by ID.
    pub fn agent(&self, id: u64) -> Option<&AgentState> {
        self.agents.binary_search_by_key(&id, |a| a.id).ok().map(|idx| &self.agents[idx])
    }

    /// Spawns a new agent snapped onto `frame_id`'s navmesh near `local_pos`.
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
        let insert_pos = self.agents.partition_point(|a| a.id < state.id);
        self.agents.insert(insert_pos, state);
        Ok(())
    }

    /// Assigns a local-frame goal to `agent_id` and immediately computes its multi-frame funnel path.
    ///
    /// Returns `Ok(true)` if a valid path was found, or `Ok(false)` if the destination is currently
    /// unreachable under the agent's capabilities / active dynamic bridges.
    pub fn set_agent_goal(
        &mut self,
        world: &NavWorld,
        agent_id: u64,
        goal_frame: FrameId,
        goal_local_pos: DVec3,
    ) -> Result<bool, NavError> {
        let idx =
            self.agents.binary_search_by_key(&agent_id, |a| a.id).map_err(|_| NavError::UnknownAgent(agent_id))?;
        let goal_loc = match world.locate_local(goal_frame, goal_local_pos, 4.0) {
            Some(loc) => loc,
            None => return Ok(false),
        };
        let agent = &self.agents[idx];
        let start_world =
            world.point_to_world(agent.frame_id, agent.local_pos).ok_or(NavError::UnknownFrame(agent.frame_id.0))?;
        let start_loc = NavLocation {
            frame_id: agent.frame_id,
            poly: agent.current_poly,
            local_pos: agent.local_pos,
            world_pos: start_world,
        };
        let path_opt = find_path(world, start_loc, goal_loc, &agent.spec.capabilities)?;
        let agent = &mut self.agents[idx];
        agent.goal =
            Some(NavTarget { frame_id: goal_loc.frame_id, poly: goal_loc.poly, local_pos: goal_loc.local_pos });
        if let Some(path) = path_opt {
            agent.waypoint_index = if path.waypoints.len() > 1 { 1 } else { 0 };
            agent.path = Some(path);
            agent.locomotion = AgentLocomotion::Walking;
            agent.stuck_timer = 0.0;
            Ok(true)
        } else {
            agent.path = None;
            agent.waypoint_index = 0;
            agent.locomotion = AgentLocomotion::Arrived;
            Ok(false)
        }
    }

    /// Advances the entire crowd simulation by `dt` seconds deterministically.
    pub fn step(&mut self, world: &NavWorld, dt: f64) -> Result<(), NavError> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err(NavError::invalid_config("dt", format!("must be finite and > 0, got {dt}")));
        }
        let n = self.agents.len();
        if n == 0 {
            return Ok(());
        }

        // Phase 1: Advance active off-mesh link and dynamic bridge traversals, and collect occupancy.
        let mut active_occ: BTreeMap<LinkKey, ActiveOccupancy> = BTreeMap::new();
        for agent in &mut self.agents {
            match agent.locomotion {
                AgentLocomotion::TraversingOffMesh {
                    link_id,
                    kind,
                    forward,
                    start_local,
                    end_local,
                    target_poly,
                    mut progress,
                    duration,
                } => {
                    let prev_pos = agent.local_pos;
                    progress += dt / duration.max(1e-4);
                    if progress >= 1.0 {
                        agent.local_pos = end_local;
                        agent.current_poly = target_poly;
                        agent.local_vel = DVec3::ZERO;
                        agent.distance_traveled += vec3_len(end_local - prev_pos);
                        // Advance past both `*Start` and `*End` waypoints.
                        advance_past_link_end(agent);
                        agent.locomotion = AgentLocomotion::Walking;
                        agent.stuck_timer = 0.0;
                    } else {
                        let new_pos = start_local + (end_local - start_local) * progress;
                        agent.local_vel = (new_pos - prev_pos) / dt;
                        agent.local_pos = new_pos;
                        agent.distance_traveled += vec3_len(new_pos - prev_pos);
                        agent.locomotion = AgentLocomotion::TraversingOffMesh {
                            link_id,
                            kind,
                            forward,
                            start_local,
                            end_local,
                            target_poly,
                            progress,
                            duration,
                        };
                        let key = LinkKey::OffMesh(agent.frame_id, link_id);
                        active_occ.entry(key).or_default().record(forward, progress);
                    }
                }
                AgentLocomotion::TraversingBridge {
                    bridge_id,
                    kind,
                    from_a_to_b,
                    from_frame,
                    from_local,
                    to_frame,
                    to_poly,
                    to_local,
                    mut progress,
                    duration,
                } => {
                    let prev_world = agent.world_pos(world).unwrap_or(DVec3::ZERO);
                    progress += dt / duration.max(1e-4);
                    if progress >= 1.0 {
                        agent.frame_id = to_frame;
                        agent.current_poly = to_poly;
                        agent.local_pos = to_local;
                        agent.local_vel = DVec3::ZERO;
                        let end_world = world.point_to_world(to_frame, to_local).unwrap_or(prev_world);
                        agent.distance_traveled += vec3_len(end_world - prev_world);
                        advance_past_link_end(agent);
                        agent.locomotion = AgentLocomotion::Walking;
                        agent.stuck_timer = 0.0;
                    } else {
                        agent.locomotion = AgentLocomotion::TraversingBridge {
                            bridge_id,
                            kind,
                            from_a_to_b,
                            from_frame,
                            from_local,
                            to_frame,
                            to_poly,
                            to_local,
                            progress,
                            duration,
                        };
                        let new_world = agent.world_pos(world).unwrap_or(prev_world);
                        let step_dist = vec3_len(new_world - prev_world);
                        agent.distance_traveled += step_dist;
                        if let Some(frame) = world.frame(agent.frame_id) {
                            agent.local_pos = frame.pose.point_to_local(new_world);
                            agent.local_vel = frame.pose.vector_to_local((new_world - prev_world) / dt);
                        }
                        let key = LinkKey::Bridge(bridge_id);
                        active_occ.entry(key).or_default().record(from_a_to_b, progress);
                    }
                }
                _ => {}
            }
        }

        // Phase 2: Process waypoint progression & anti-deadlock link queueing requests.
        let mut link_requests: BTreeMap<LinkKey, Vec<LinkRequest>> = BTreeMap::new();
        for (idx, agent) in self.agents.iter_mut().enumerate() {
            if matches!(
                agent.locomotion,
                AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. }
            ) {
                continue;
            }
            if let AgentLocomotion::WaitingForLink { wait_time, .. } = &mut agent.locomotion {
                *wait_time += dt;
            }
            let Some(path) = agent.path.as_ref() else {
                agent.locomotion = AgentLocomotion::Arrived;
                continue;
            };
            // Advance past any reached walking waypoints (or link-end markers already behind us).
            while agent.waypoint_index < path.waypoints.len() {
                let wp = &path.waypoints[agent.waypoint_index];
                let is_last = agent.waypoint_index + 1 >= path.waypoints.len();
                match wp.kind {
                    WaypointKind::Walk
                    | WaypointKind::OffMeshLinkEnd { .. }
                    | WaypointKind::DynamicBridgeEnd { .. } => {
                        let reach =
                            if is_last { self.config.goal_reach_radius } else { self.config.waypoint_reach_radius };
                        if wp.frame_id == agent.frame_id && dist_xz(agent.local_pos, wp.local_pos) <= reach {
                            agent.waypoint_index += 1;
                            agent.stuck_timer = 0.0;
                        } else {
                            break;
                        }
                    }
                    WaypointKind::OffMeshLinkStart { link_id, forward, .. } => {
                        let d = dist_xz(agent.local_pos, wp.local_pos);
                        if wp.frame_id == agent.frame_id && d <= self.config.link_entry_radius {
                            let wait_time = match agent.locomotion {
                                AgentLocomotion::WaitingForLink { wait_time, .. } => wait_time,
                                _ => 0.0,
                            };
                            let key = LinkKey::OffMesh(agent.frame_id, link_id);
                            link_requests.entry(key).or_default().push(LinkRequest {
                                agent_idx: idx,
                                agent_id: agent.id,
                                forward,
                                wait_time,
                                dist_to_entry: d,
                            });
                        } else if matches!(agent.locomotion, AgentLocomotion::WaitingForLink { .. }) {
                            // Agent was nudged outside the entry radius: walk back to the entrance.
                            agent.locomotion = AgentLocomotion::Walking;
                        }
                        break;
                    }
                    WaypointKind::DynamicBridgeStart { bridge_id, from_a_to_b, .. } => {
                        let d = dist_xz(agent.local_pos, wp.local_pos);
                        if wp.frame_id == agent.frame_id && d <= self.config.link_entry_radius {
                            let wait_time = match agent.locomotion {
                                AgentLocomotion::WaitingForLink { wait_time, .. } => wait_time,
                                _ => 0.0,
                            };
                            let key = LinkKey::Bridge(bridge_id);
                            link_requests.entry(key).or_default().push(LinkRequest {
                                agent_idx: idx,
                                agent_id: agent.id,
                                forward: from_a_to_b,
                                wait_time,
                                dist_to_entry: d,
                            });
                        } else if matches!(agent.locomotion, AgentLocomotion::WaitingForLink { .. }) {
                            agent.locomotion = AgentLocomotion::Walking;
                        }
                        break;
                    }
                }
            }
            if agent.waypoint_index >= path.waypoints.len() {
                agent.locomotion = AgentLocomotion::Arrived;
            }
        }

        // Arbitrate link admissions deterministically.
        self.arbitrate_link_queues(world, &mut active_occ, link_requests);

        // Phase 3: Rebuild deterministic spatial grid for walking/waiting/arrived agents.
        self.grid.rebuild(self.config.spatial_cell_size, &self.agents);

        // Phase 4: Compute desired velocities and ORCA collision-free velocities.
        self.scratch_new_vels.clear();
        self.scratch_new_vels.resize(n, DVec2::ZERO);
        self.scratch_desired_dirs.clear();
        self.scratch_desired_dirs.resize(n, DVec3::ZERO);
        self.scratch_eff_speeds.clear();
        self.scratch_eff_speeds.resize(n, 0.0);
        self.scratch_eff_accels.clear();
        self.scratch_eff_accels.resize(n, 0.0);

        for i in 0..n {
            let agent = &self.agents[i];
            if matches!(
                agent.locomotion,
                AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. }
            ) {
                continue;
            }
            let Some(frame) = world.frame(agent.frame_id) else {
                continue;
            };
            let poly = &frame.mesh.polygons[agent.current_poly];

            // Compute preferred velocity toward current waypoint (or gentle hold if Waiting/Arrived).
            let (pref_vel, desired_dir) = compute_preferred_velocity(agent, &self.config);
            let loco = compute_surface_locomotion(poly, &frame.pose, frame.surface_condition, desired_dir);
            let eff_max_speed = agent.spec.max_speed * loco.speed_multiplier;
            let eff_max_accel = agent.spec.max_acceleration * loco.accel_multiplier;
            self.scratch_desired_dirs[i] = desired_dir;
            self.scratch_eff_speeds[i] = eff_max_speed;
            self.scratch_eff_accels[i] = eff_max_accel;

            let pref_len = len2(pref_vel);
            let mut clamped_pref =
                if pref_len > eff_max_speed { pref_vel * (eff_max_speed / pref_len) } else { pref_vel };

            // Subtle rightward passing preference when moving to form clean opposing lanes.
            if pref_len > 0.1 && self.config.right_hand_bias > 0.0 {
                // In XZ (x, z), right-hand perpendicular to moving direction (dx, dz) when viewed from +Y is (-dz, dx).
                let dir_u = clamped_pref / len2(clamped_pref).max(1e-9);
                let right_u = DVec2::new(-dir_u.y, dir_u.x);
                clamped_pref += right_u * (self.config.right_hand_bias * eff_max_speed * 0.25);
                let l = len2(clamped_pref);
                if l > eff_max_speed {
                    clamped_pref *= eff_max_speed / l;
                }
            }

            // Build ORCA half-plane constraints: first boundary walls, then nearby agents.
            self.scratch_orca_lines.clear();
            append_boundary_orca_lines(
                &frame.mesh,
                agent.current_poly,
                agent.local_pos,
                agent.spec.radius,
                agent.spec.time_horizon_obst,
                &mut self.scratch_orca_lines,
            );
            let num_obst_lines = self.scratch_orca_lines.len();

            // Query deterministic spatial grid neighbors in the same frame & vertical band.
            self.grid.query(agent.frame_id, agent.local_pos, agent.spec.neighbor_dist, &mut self.scratch_neighbors);
            self.scratch_sorted_nb.clear();
            let nb_dist_sq = agent.spec.neighbor_dist * agent.spec.neighbor_dist;
            for &j in &self.scratch_neighbors {
                if j == i {
                    continue;
                }
                let other = &self.agents[j];
                if libm::fabs(other.local_pos.y - agent.local_pos.y) >= self.config.vertical_collision_height {
                    continue;
                }
                let dx = other.local_pos.x - agent.local_pos.x;
                let dz = other.local_pos.z - agent.local_pos.z;
                let d_sq = dx * dx + dz * dz;
                if d_sq <= nb_dist_sq {
                    self.scratch_sorted_nb.push((d_sq, j));
                }
            }
            self.scratch_sorted_nb.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            if self.scratch_sorted_nb.len() > agent.spec.max_neighbors {
                self.scratch_sorted_nb.truncate(agent.spec.max_neighbors);
            }

            let pos_a = DVec2::new(agent.local_pos.x, agent.local_pos.z);
            let vel_a = DVec2::new(agent.local_vel.x, agent.local_vel.z);
            let inv_time_horizon = 1.0 / agent.spec.time_horizon;

            for &(_, j) in &self.scratch_sorted_nb {
                let other = &self.agents[j];
                let pos_b = DVec2::new(other.local_pos.x, other.local_pos.z);
                let vel_b = DVec2::new(other.local_vel.x, other.local_vel.z);
                let rel_pos = pos_b - pos_a;
                let rel_vel = vel_a - vel_b;
                let dist_sq = rel_pos.length_squared();
                let combined_radius = agent.spec.radius + other.spec.radius + 0.02;
                let combined_radius_sq = combined_radius * combined_radius;

                let (line_dir, u) = if dist_sq > combined_radius_sq {
                    let w = rel_vel - inv_time_horizon * rel_pos;
                    let w_len_sq = w.length_squared();
                    let dot1 = w.dot(rel_pos);
                    if dot1 < 0.0 && dot1 * dot1 > combined_radius_sq * w_len_sq {
                        let w_len = libm::sqrt(w_len_sq);
                        let unit_w = if w_len > 1e-12 { w / w_len } else { DVec2::new(1.0, 0.0) };
                        let dir = DVec2::new(unit_w.y, -unit_w.x);
                        let u_vec = (combined_radius * inv_time_horizon - w_len) * unit_w;
                        (dir, u_vec)
                    } else {
                        let leg = libm::sqrt((dist_sq - combined_radius_sq).max(0.0));
                        let dir = if det2(rel_pos, w) > 0.0 {
                            DVec2::new(
                                rel_pos.x * leg - rel_pos.y * combined_radius,
                                rel_pos.x * combined_radius + rel_pos.y * leg,
                            ) / dist_sq
                        } else {
                            -DVec2::new(
                                rel_pos.x * leg + rel_pos.y * combined_radius,
                                -rel_pos.x * combined_radius + rel_pos.y * leg,
                            ) / dist_sq
                        };
                        let dot2 = rel_vel.dot(dir);
                        (dir, dot2 * dir - rel_vel)
                    }
                } else {
                    let inv_dt = 1.0 / dt;
                    let w = rel_vel - inv_dt * rel_pos;
                    let w_len = len2(w);
                    let unit_w = if w_len > 1e-12 {
                        w / w_len
                    } else if dist_sq > 1e-12 {
                        -rel_pos / libm::sqrt(dist_sq)
                    } else if agent.id < other.id {
                        DVec2::new(-1.0, 0.0)
                    } else {
                        DVec2::new(1.0, 0.0)
                    };
                    let dir = DVec2::new(unit_w.y, -unit_w.x);
                    let u_vec = (combined_radius * inv_dt - w_len) * unit_w;
                    (dir, u_vec)
                };

                let other_stationary =
                    matches!(other.locomotion, AgentLocomotion::Arrived | AgentLocomotion::WaitingForLink { .. });
                let self_stationary =
                    matches!(agent.locomotion, AgentLocomotion::Arrived | AgentLocomotion::WaitingForLink { .. });
                let responsibility = if other_stationary && !self_stationary {
                    0.95
                } else if self_stationary && !other_stationary {
                    0.10
                } else {
                    0.5
                };
                self.scratch_orca_lines.push(OrcaLine { point: vel_a + responsibility * u, direction: line_dir });
            }

            let mut solved_vel = DVec2::ZERO;
            let line_fail =
                linear_program2(&self.scratch_orca_lines, eff_max_speed, clamped_pref, false, &mut solved_vel);
            if line_fail < self.scratch_orca_lines.len() {
                linear_program3(&self.scratch_orca_lines, num_obst_lines, line_fail, eff_max_speed, &mut solved_vel);
            }

            // Limit acceleration cleanly for smooth steering and realistic wet/icy traction inertia.
            let dv = solved_vel - vel_a;
            let dv_len = len2(dv);
            let max_dv = eff_max_accel * dt;
            let final_vel = if dv_len > max_dv && dv_len > 1e-12 { vel_a + dv * (max_dv / dv_len) } else { solved_vel };
            self.scratch_new_vels[i] = final_vel;
        }

        // Phase 5: Integrate walking positions and enforce strict polygon boundary containment.
        for i in 0..n {
            let agent = &mut self.agents[i];
            if matches!(
                agent.locomotion,
                AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. }
            ) {
                continue;
            }
            agent.effective_max_speed = self.scratch_eff_speeds[i];
            let Some(frame) = world.frame(agent.frame_id) else {
                continue;
            };
            let v2 = self.scratch_new_vels[i];
            let prev_pos = agent.local_pos;
            let proposed = DVec3::new(prev_pos.x + v2.x * dt, prev_pos.y, prev_pos.z + v2.y * dt);

            let (new_poly, clamped_pos, hit_boundary) = move_along_navmesh(&frame.mesh, agent.current_poly, proposed);
            agent.current_poly = new_poly;
            agent.local_pos = clamped_pos;
            let actual_disp = clamped_pos - prev_pos;
            let actual_step = vec3_len(actual_disp);
            agent.distance_traveled += actual_step;

            if hit_boundary {
                agent.local_vel = actual_disp / dt;
            } else {
                agent.local_vel = DVec3::new(v2.x, actual_disp.y / dt, v2.y);
            }

            let horiz_speed = libm::sqrt(agent.local_vel.x * agent.local_vel.x + agent.local_vel.z * agent.local_vel.z);
            if horiz_speed > 0.05 {
                agent.local_facing = DVec3::new(agent.local_vel.x / horiz_speed, 0.0, agent.local_vel.z / horiz_speed);
            }

            if matches!(agent.locomotion, AgentLocomotion::Walking) {
                if actual_step < 0.05 * agent.effective_max_speed * dt {
                    agent.stuck_timer += dt;
                } else {
                    agent.stuck_timer = (agent.stuck_timer - 0.5 * dt).max(0.0);
                }
            }
        }

        // Phase 6: Deterministic pair overlap relaxation + boundary re-clamping.
        for _ in 0..self.config.overlap_relaxation_passes {
            self.grid.rebuild(self.config.spatial_cell_size, &self.agents);
            self.relax_overlaps(world);
        }

        // Phase 7: Automatic repath if a walking agent has been stuck past timeout.
        let mut repath_ids = Vec::new();
        for agent in &self.agents {
            if matches!(agent.locomotion, AgentLocomotion::Walking)
                && agent.stuck_timer >= self.config.repath_stuck_timeout_s
                && let Some(goal) = agent.goal
            {
                repath_ids.push((agent.id, goal));
            }
        }
        for (id, goal) in repath_ids {
            let _ = self.set_agent_goal(world, id, goal.frame_id, goal.local_pos);
        }

        Ok(())
    }

    /// Arbitrates off-mesh link and dynamic bridge queue requests deterministically without deadlock.
    fn arbitrate_link_queues(
        &mut self,
        world: &NavWorld,
        active_occ: &mut BTreeMap<LinkKey, ActiveOccupancy>,
        link_requests: BTreeMap<LinkKey, Vec<LinkRequest>>,
    ) {
        for (key, mut reqs) in link_requests {
            // Longest waiter first, then closest to entrance, then deterministic agent ID.
            reqs.sort_unstable_by(|a, b| {
                b.wait_time
                    .total_cmp(&a.wait_time)
                    .then_with(|| a.dist_to_entry.total_cmp(&b.dist_to_entry))
                    .then_with(|| a.agent_id.cmp(&b.agent_id))
            });

            let mut qstate = self.link_queues.get(&key).copied().unwrap_or_default();
            let occ = active_occ.entry(key).or_default();

            let (width, is_active_bridge) = match key {
                LinkKey::OffMesh(frame_id, link_id) => {
                    let w = world
                        .frame(frame_id)
                        .and_then(|f| f.mesh.off_mesh_links.iter().find(|l| l.id == link_id))
                        .map_or(0.8, |l| l.width);
                    (w, true)
                }
                LinkKey::Bridge(bridge_id) => {
                    let w = world.bridge(bridge_id).map_or(1.0, |b| b.width);
                    (w, world.is_bridge_active(bridge_id))
                }
            };

            if !is_active_bridge {
                // Bridge disconnected while waiting: stop waiting and mark arrived/repath needed.
                for req in reqs {
                    let agent = &mut self.agents[req.agent_idx];
                    agent.locomotion = AgentLocomotion::Walking;
                    agent.path = None;
                    agent.stuck_timer = self.config.repath_stuck_timeout_s;
                }
                continue;
            }

            let is_wide = width >= 1.4;
            let per_dir_cap = ((width / 0.70) as usize).max(1);
            let want_fwd = reqs.iter().any(|r| r.forward);
            let want_bwd = reqs.iter().any(|r| !r.forward);

            // For narrow single-file links (e.g. ladders), pick active flow direction and alternate
            // fairly when opposing queues exist.
            let allowed_narrow_dir = if !is_wide {
                if occ.fwd_count > 0 {
                    Some(true)
                } else if occ.bwd_count > 0 {
                    Some(false)
                } else {
                    // Link is currently empty: switch direction if the preferred direction has no waiters
                    // or has already served a batch while the opposite side is waiting.
                    if qstate.preferred_forward {
                        if !want_fwd || (want_bwd && qstate.batch_served >= 3) {
                            qstate.preferred_forward = false;
                            qstate.batch_served = 0;
                        }
                    } else if !want_bwd || (want_fwd && qstate.batch_served >= 3) {
                        qstate.preferred_forward = true;
                        qstate.batch_served = 0;
                    }
                    Some(qstate.preferred_forward)
                }
            } else {
                None
            };

            for req in reqs {
                let can_admit = if is_wide {
                    let (dir_count, min_prog) = if req.forward {
                        (occ.fwd_count, occ.fwd_min_progress)
                    } else {
                        (occ.bwd_count, occ.bwd_min_progress)
                    };
                    dir_count < per_dir_cap * 2 && (dir_count == 0 || min_prog >= 0.25)
                } else {
                    let dir_ok = allowed_narrow_dir == Some(req.forward);
                    let opposing_waiting = if req.forward { want_bwd } else { want_fwd };
                    let (dir_count, min_prog) = if req.forward {
                        (occ.fwd_count, occ.fwd_min_progress)
                    } else {
                        (occ.bwd_count, occ.bwd_min_progress)
                    };
                    let batch_ok = !opposing_waiting || qstate.batch_served < 3;
                    dir_ok && batch_ok && dir_count < 2 && (dir_count == 0 || min_prog >= 0.45)
                };

                if can_admit {
                    if self.start_link_traversal(world, req.agent_idx, key, req.forward, is_wide, width) {
                        occ.record(req.forward, 0.0);
                        if !is_wide {
                            qstate.batch_served += 1;
                        }
                    }
                } else {
                    let agent = &mut self.agents[req.agent_idx];
                    let prev_wait = match agent.locomotion {
                        AgentLocomotion::WaitingForLink { wait_time, .. } => wait_time,
                        _ => 0.0,
                    };
                    let (link_id, is_dynamic_bridge) = match key {
                        LinkKey::OffMesh(_, id) => (id, false),
                        LinkKey::Bridge(id) => (id, true),
                    };
                    agent.locomotion =
                        AgentLocomotion::WaitingForLink { link_id, is_dynamic_bridge, wait_time: prev_wait };
                }
            }
            self.link_queues.insert(key, qstate);
        }
    }

    fn start_link_traversal(
        &mut self,
        world: &NavWorld,
        agent_idx: usize,
        key: LinkKey,
        forward: bool,
        is_wide: bool,
        width: f64,
    ) -> bool {
        let agent = &mut self.agents[agent_idx];
        match key {
            LinkKey::OffMesh(frame_id, link_id) => {
                let Some(frame) = world.frame(frame_id) else {
                    return false;
                };
                let Some(link) = frame.mesh.off_mesh_links.iter().find(|l| l.id == link_id) else {
                    return false;
                };
                let (mut start_local, mut end_local, target_poly) = if forward {
                    (link.start_pos, link.end_pos, link.end_poly)
                } else {
                    (link.end_pos, link.start_pos, link.start_poly)
                };
                // On wide stairs/gangplanks, offset slightly to the right lane so opposing streams pass cleanly.
                if is_wide {
                    let d = end_local - start_local;
                    let hlen = libm::sqrt(d.x * d.x + d.z * d.z);
                    if hlen > 1e-6 {
                        let right = DVec3::new(-d.z / hlen, 0.0, d.x / hlen) * (0.18 * width).min(0.35);
                        let s_cand = frame.mesh.polygons[agent.current_poly].clamp_point_xz(start_local + right);
                        let e_cand = frame.mesh.polygons[target_poly].clamp_point_xz(end_local + right);
                        start_local = s_cand;
                        end_local = e_cand;
                    }
                }
                let span = vec3_len(end_local - start_local).max(0.25);
                let speed = (agent.spec.max_speed * link.speed_multiplier).max(0.25);
                let duration = (span / speed).max(0.25);
                agent.locomotion = AgentLocomotion::TraversingOffMesh {
                    link_id: link.id,
                    kind: link.kind,
                    forward,
                    start_local,
                    end_local,
                    target_poly,
                    progress: 0.0,
                    duration,
                };
                true
            }
            LinkKey::Bridge(bridge_id) => {
                let Some(bridge) = world.bridge(bridge_id) else {
                    return false;
                };
                let (Some(fa), Some(fb)) = (world.frame(bridge.frame_a), world.frame(bridge.frame_b)) else {
                    return false;
                };
                let span = bridge.world_span(&fa.pose, &fb.pose).max(0.25);
                let speed = (agent.spec.max_speed * bridge.speed_multiplier).max(0.25);
                let duration = (span / speed).max(0.25);
                let (from_frame, from_local, to_frame, to_poly, to_local) = if forward {
                    (bridge.frame_a, bridge.local_pos_a, bridge.frame_b, bridge.poly_b, bridge.local_pos_b)
                } else {
                    (bridge.frame_b, bridge.local_pos_b, bridge.frame_a, bridge.poly_a, bridge.local_pos_a)
                };
                agent.locomotion = AgentLocomotion::TraversingBridge {
                    bridge_id: bridge.id,
                    kind: bridge.kind,
                    from_a_to_b: forward,
                    from_frame,
                    from_local,
                    to_frame,
                    to_poly,
                    to_local,
                    progress: 0.0,
                    duration,
                };
                true
            }
        }
    }

    /// Deterministic pair-overlap relaxation followed by strict navmesh polygon re-clamping.
    fn relax_overlaps(&mut self, world: &NavWorld) {
        let n = self.agents.len();
        self.scratch_corrections.clear();
        self.scratch_corrections.resize(n, DVec2::ZERO);

        for i in 0..n {
            let a = &self.agents[i];
            if matches!(
                a.locomotion,
                AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. }
            ) {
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
                let dx = b.local_pos.x - a.local_pos.x;
                let dz = b.local_pos.z - a.local_pos.z;
                let min_dist = a.spec.radius + b.spec.radius;
                let d_sq = dx * dx + dz * dz;
                if d_sq < min_dist * min_dist {
                    let dist = libm::sqrt(d_sq);
                    let overlap = min_dist - dist;
                    let (nx, nz) = if dist > 1e-9 { (dx / dist, dz / dist) } else { (1.0, 0.0) };
                    let push = 0.55 * overlap;
                    self.scratch_corrections[i].x -= nx * push;
                    self.scratch_corrections[i].y -= nz * push;
                    self.scratch_corrections[j].x += nx * push;
                    self.scratch_corrections[j].y += nz * push;
                }
            }
        }

        for i in 0..n {
            let corr = self.scratch_corrections[i];
            if corr.length_squared() <= 1e-18 {
                continue;
            }
            let agent = &mut self.agents[i];
            let Some(frame) = world.frame(agent.frame_id) else {
                continue;
            };
            let proposed = DVec3::new(agent.local_pos.x + corr.x, agent.local_pos.y, agent.local_pos.z + corr.y);
            let (new_poly, clamped, _) = move_along_navmesh(&frame.mesh, agent.current_poly, proposed);
            agent.current_poly = new_poly;
            agent.local_pos = clamped;
        }
    }

    /// Computes overlap, boundary containment, arrival, and numerical health diagnostics.
    pub fn diagnostics(&self, world: &NavWorld) -> CrowdDiagnostics {
        let mut arrived_count = 0usize;
        let mut traversing_link_count = 0usize;
        let mut waiting_link_count = 0usize;
        let mut max_boundary_error_m = 0.0_f64;
        let mut has_non_finite = false;

        for a in &self.agents {
            if !a.local_pos.is_finite() || !a.local_vel.is_finite() {
                has_non_finite = true;
            }
            match a.locomotion {
                AgentLocomotion::Arrived => arrived_count += 1,
                AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. } => {
                    traversing_link_count += 1;
                    continue;
                }
                AgentLocomotion::WaitingForLink { .. } => waiting_link_count += 1,
                AgentLocomotion::Walking => {}
            }
            if let Some(frame) = world.frame(a.frame_id)
                && let Some(poly) = frame.mesh.polygons.get(a.current_poly)
            {
                let clamped = poly.closest_point_3d(a.local_pos);
                let err = vec3_len(a.local_pos - clamped);
                if err > max_boundary_error_m {
                    max_boundary_error_m = err;
                }
            }
        }

        let mut max_overlap_ratio = 0.0_f64;
        for i in 0..self.agents.len() {
            let a = &self.agents[i];
            if matches!(
                a.locomotion,
                AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. }
            ) {
                continue;
            }
            for j in (i + 1)..self.agents.len() {
                let b = &self.agents[j];
                if a.frame_id != b.frame_id
                    || matches!(
                        b.locomotion,
                        AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. }
                    )
                    || libm::fabs(a.local_pos.y - b.local_pos.y) >= self.config.vertical_collision_height
                {
                    continue;
                }
                let d = dist_xz(a.local_pos, b.local_pos);
                let min_d = a.spec.radius + b.spec.radius;
                if d < min_d {
                    let ratio = (min_d - d) / a.spec.radius.min(b.spec.radius);
                    if ratio > max_overlap_ratio {
                        max_overlap_ratio = ratio;
                    }
                }
            }
        }

        CrowdDiagnostics {
            agent_count: self.agents.len(),
            arrived_count,
            traversing_link_count,
            waiting_link_count,
            max_overlap_ratio,
            max_boundary_error_m,
            has_non_finite,
        }
    }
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

fn advance_past_link_end(agent: &mut AgentState) {
    let Some(path) = agent.path.as_ref() else {
        return;
    };
    if agent.waypoint_index < path.waypoints.len() {
        agent.waypoint_index += 1;
    }
    if agent.waypoint_index < path.waypoints.len()
        && matches!(
            path.waypoints[agent.waypoint_index].kind,
            WaypointKind::OffMeshLinkEnd { .. } | WaypointKind::DynamicBridgeEnd { .. }
        )
    {
        agent.waypoint_index += 1;
    }
}

fn compute_preferred_velocity(agent: &AgentState, cfg: &CrowdStepConfig) -> (DVec2, DVec3) {
    match agent.locomotion {
        AgentLocomotion::Arrived => (DVec2::ZERO, DVec3::ZERO),
        AgentLocomotion::WaitingForLink { .. } => {
            // Stand softly slightly clear of the link entrance so exiting traffic can step off cleanly.
            if let Some(path) = agent.path.as_ref()
                && let Some(wp) = path.waypoints.get(agent.waypoint_index)
            {
                let dx = agent.local_pos.x - wp.local_pos.x;
                let dz = agent.local_pos.z - wp.local_pos.z;
                let d = libm::sqrt(dx * dx + dz * dz);
                if d < 0.75 && d > 1e-6 {
                    let hold = DVec2::new(dx / d, dz / d) * 0.45;
                    return (hold, DVec3::new(hold.x, 0.0, hold.y));
                }
            }
            (DVec2::ZERO, DVec3::ZERO)
        }
        AgentLocomotion::Walking => {
            let Some(path) = agent.path.as_ref() else {
                return (DVec2::ZERO, DVec3::ZERO);
            };
            let Some(wp) = path.waypoints.get(agent.waypoint_index) else {
                return (DVec2::ZERO, DVec3::ZERO);
            };
            if wp.frame_id != agent.frame_id {
                return (DVec2::ZERO, DVec3::ZERO);
            }
            let dx = wp.local_pos.x - agent.local_pos.x;
            let dz = wp.local_pos.z - agent.local_pos.z;
            let dist = libm::sqrt(dx * dx + dz * dz);
            if dist <= 1e-9 {
                return (DVec2::ZERO, DVec3::ZERO);
            }
            let dir_x = dx / dist;
            let dir_z = dz / dist;
            let is_final = agent.waypoint_index + 1 >= path.waypoints.len();
            let slow_radius = if is_final { (cfg.goal_reach_radius * 2.5).max(0.8) } else { 0.4 };
            let speed = if is_final && dist < slow_radius {
                agent.spec.max_speed * (dist / slow_radius).clamp(0.15, 1.0)
            } else {
                agent.spec.max_speed
            };
            (DVec2::new(dir_x * speed, dir_z * speed), DVec3::new(dir_x, 0.0, dir_z))
        }
        AgentLocomotion::TraversingOffMesh { .. } | AgentLocomotion::TraversingBridge { .. } => {
            (DVec2::ZERO, DVec3::ZERO)
        }
    }
}

/// Adds ORCA half-plane constraints for solid boundary edges (`neighbors[e] == None`) of `poly_idx`
/// and its immediate 1-hop neighbors so agents smoothly steer along railings and walls.
fn append_boundary_orca_lines(
    mesh: &NavMesh,
    poly_idx: usize,
    pos: DVec3,
    radius: f64,
    time_horizon_obst: f64,
    out: &mut Vec<OrcaLine>,
) {
    let mut visited = [usize::MAX; 10];
    let mut visit_len = 0usize;
    visited[visit_len] = poly_idx;
    visit_len += 1;

    for nb in mesh.polygons[poly_idx].neighbors.iter().flatten() {
        if visit_len < visited.len() && !visited[..visit_len].contains(nb) {
            visited[visit_len] = *nb;
            visit_len += 1;
        }
    }

    let check_dist = radius + 0.50;
    let inv_tau = 1.0 / time_horizon_obst;

    for &pi in &visited[..visit_len] {
        let poly = &mesh.polygons[pi];
        let nv = poly.vertices.len();
        for ei in 0..nv {
            if poly.neighbors[ei].is_some() {
                continue;
            }
            let a = poly.vertices[ei];
            let b = poly.vertices[(ei + 1) % nv];
            let (qx, qz, t) = closest_point_on_segment_xz(pos, a, b);
            let dx = pos.x - qx;
            let dz = pos.z - qz;
            let dist_seg = libm::sqrt(dx * dx + dz * dz);
            if dist_seg >= check_dist {
                continue;
            }
            let Some((in_nx, in_nz)) = poly.edge_inward_normal_xz(ei) else {
                continue;
            };

            let (n_in, clearance_d) = if t > 1e-6 && t < 1.0 - 1e-6 {
                // Directly facing the wall segment interior: use exact inward wall normal.
                let signed_d = (pos.x - a.x) * in_nx + (pos.z - a.z) * in_nz;
                if signed_d < -0.05 {
                    // Agent is behind an adjacent polygon's wall plane; do not project phantom wall.
                    continue;
                }
                (DVec2::new(in_nx, in_nz), signed_d.max(0.0))
            } else {
                // Rounding a corner vertex: treat the corner endpoint as a point obstacle with radial normal.
                if dist_seg <= 1e-9 {
                    (DVec2::new(in_nx, in_nz), 0.0)
                } else {
                    (DVec2::new(dx / dist_seg, dz / dist_seg), dist_seg)
                }
            };

            // Required minimum outward velocity component from the wall/corner:
            // allow approaching up to `radius`, gently push back if closer than `radius`.
            let min_inward_v = (radius - clearance_d) * inv_tau;
            // Half-plane `det2(dir, v - pt) >= 0` has inward normal `(-dir.y, dir.x) = n_in`,
            // so `dir = (n_in.y, -n_in.x)`.
            let dir = DVec2::new(n_in.y, -n_in.x);
            out.push(OrcaLine { point: n_in * min_inward_v, direction: dir });
        }
    }
}

/// Moves a point across connected navmesh polygons starting from `start_poly`, clamping strictly to
/// walkable polygon surfaces whenever an impassable wall or deck edge is encountered.
///
/// Returns `(final_poly, snapped_local_pos, hit_boundary)`.
fn move_along_navmesh(mesh: &NavMesh, start_poly: usize, target: DVec3) -> (usize, DVec3, bool) {
    let start = &mesh.polygons[start_poly];
    if start.contains_xz(target, GEOM_EPS) {
        return (start_poly, DVec3::new(target.x, start.height_at_xz(target.x, target.z), target.z), false);
    }

    // Small fixed-capacity BFS up to 4 hops over adjacent polygons (zero heap allocation!).
    let mut queue = [(usize::MAX, 0u8); 32];
    let mut q_head = 0usize;
    let mut q_tail = 0usize;
    queue[q_tail] = (start_poly, 0);
    q_tail += 1;

    let mut visited = [usize::MAX; 32];
    let mut v_len = 0usize;
    visited[v_len] = start_poly;
    v_len += 1;

    while q_head < q_tail {
        let (pi, depth) = queue[q_head];
        q_head += 1;
        if depth >= 4 {
            continue;
        }
        for &nb in mesh.polygons[pi].neighbors.iter().flatten() {
            if visited[..v_len].contains(&nb) {
                continue;
            }
            let nb_poly = &mesh.polygons[nb];
            if nb_poly.contains_xz(target, GEOM_EPS) {
                return (nb, DVec3::new(target.x, nb_poly.height_at_xz(target.x, target.z), target.z), false);
            }
            if v_len < visited.len() && q_tail < queue.len() {
                visited[v_len] = nb;
                v_len += 1;
                queue[q_tail] = (nb, depth + 1);
                q_tail += 1;
            }
        }
    }

    // Target crossed a boundary wall/deck edge: clamp strictly onto the nearest visited polygon.
    let mut best_poly = start_poly;
    let mut best_pt = start.clamp_point_xz(target);
    let mut best_dist_sq = (target.x - best_pt.x).powi(2) + (target.z - best_pt.z).powi(2);

    for &pi in &visited[1..v_len] {
        let q = mesh.polygons[pi].clamp_point_xz(target);
        let d_sq = (target.x - q.x).powi(2) + (target.z - q.z).powi(2);
        if d_sq + 1e-12 < best_dist_sq {
            best_dist_sq = d_sq;
            best_poly = pi;
            best_pt = q;
        }
    }

    (best_poly, best_pt, true)
}

/// 1D ORCA linear program solving along line `line_no` within speed disk `radius`.
fn linear_program1(
    lines: &[OrcaLine],
    line_no: usize,
    radius: f64,
    opt_vel: DVec2,
    direction_opt: bool,
    result: &mut DVec2,
) -> bool {
    let line = lines[line_no];
    let dot_product = line.point.dot(line.direction);
    let discriminant = dot_product * dot_product + radius * radius - line.point.length_squared();
    if discriminant < 0.0 {
        return false;
    }
    let sqrt_discriminant = libm::sqrt(discriminant);
    let mut t_left = -dot_product - sqrt_discriminant;
    let mut t_right = -dot_product + sqrt_discriminant;

    for prev in &lines[..line_no] {
        let denominator = det2(line.direction, prev.direction);
        let numerator = det2(prev.direction, line.point - prev.point);
        if libm::fabs(denominator) <= 1e-12 {
            if numerator < 0.0 {
                return false;
            }
            continue;
        }
        let t = numerator / denominator;
        if denominator >= 0.0 {
            t_right = t_right.min(t);
        } else {
            t_left = t_left.max(t);
        }
        if t_left > t_right {
            return false;
        }
    }

    let t = if direction_opt {
        if opt_vel.dot(line.direction) > 0.0 { t_right } else { t_left }
    } else {
        line.direction.dot(opt_vel - line.point).clamp(t_left, t_right)
    };
    *result = line.point + t * line.direction;
    true
}

/// 2D ORCA linear program solving all half-plane constraints within speed disk `radius`.
///
/// Returns `lines.len()` on success, or the index of the first infeasible line.
fn linear_program2(lines: &[OrcaLine], radius: f64, opt_vel: DVec2, direction_opt: bool, result: &mut DVec2) -> usize {
    if direction_opt {
        *result = opt_vel * radius;
    } else if opt_vel.length_squared() > radius * radius {
        *result = norm2_or_zero(opt_vel) * radius;
    } else {
        *result = opt_vel;
    }

    for i in 0..lines.len() {
        if det2(lines[i].direction, lines[i].point - *result) > 0.0 {
            let temp = *result;
            if !linear_program1(lines, i, radius, opt_vel, direction_opt, result) {
                *result = temp;
                return i;
            }
        }
    }
    lines.len()
}

/// 3D-lifted fallback ORCA solver when agent constraints are mutually infeasible: minimizes the
/// maximum penetration into agent ORCA half-planes while still obeying boundary lines.
fn linear_program3(lines: &[OrcaLine], num_obst_lines: usize, begin_line: usize, radius: f64, result: &mut DVec2) {
    let mut distance = 0.0;
    let mut proj_lines = Vec::with_capacity(lines.len());

    for i in begin_line..lines.len() {
        if det2(lines[i].direction, lines[i].point - *result) > distance {
            proj_lines.clear();
            proj_lines.extend_from_slice(&lines[..num_obst_lines]);

            for j in num_obst_lines..i {
                let determinant = det2(lines[i].direction, lines[j].direction);
                let point = if libm::fabs(determinant) <= 1e-12 {
                    if lines[i].direction.dot(lines[j].direction) > 0.0 {
                        continue;
                    }
                    0.5 * (lines[i].point + lines[j].point)
                } else {
                    lines[i].point
                        + (det2(lines[j].direction, lines[i].point - lines[j].point) / determinant) * lines[i].direction
                };
                let dir = norm2_or_zero(lines[j].direction - lines[i].direction);
                if dir.length_squared() > 1e-12 {
                    proj_lines.push(OrcaLine { point, direction: dir });
                }
            }

            let temp = *result;
            let opt_dir = DVec2::new(-lines[i].direction.y, lines[i].direction.x);
            if linear_program2(&proj_lines, radius, opt_dir, true, result) < proj_lines.len() {
                *result = temp;
            }
            distance = det2(lines[i].direction, lines[i].point - *result);
        }
    }
}
