//! Convex-polygon local-frame navigation meshes, off-mesh links, and dynamic frame bridges.
//!
//! Every [`NavMesh`] is authored and stored in its own local right-handed Y-up reference frame
//! (`+Y` up, `-Z` forward/north, metres). Moving, pitching, and rolling bodies such as ships
//! update only their [`FramePose`] each step — the navmesh itself is never re-baked or mutated.
//!
//! # Winding Convention
//! Polygon vertices are ordered **counter-clockwise when viewed from `+Y` looking down**, so
//! `(v1 - v0).cross(v2 - v0)` points toward `+Y`. For any directed polygon edge `v_a -> v_b`:
//! - The polygon interior lies to the **left** (`tri_area2_xz(v_a, v_b, p) >= 0`).
//! - When crossing a shared portal edge `v_a -> v_b` from this polygon into its neighbor, `v_b`
//!   is the **left** portal endpoint and `v_a` is the **right** portal endpoint.

use crate::error::NavError;
use eng_core::{DQuat, DVec3, Motion, Pose};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Tolerance for geometric containment and edge matching (metres).
pub const GEOM_EPS: f64 = 1e-9;

/// Minimum polygon area allowed by validation (m²).
const MIN_POLY_AREA: f64 = 1e-6;

/// Minimum edge length allowed by validation (m).
const MIN_EDGE_LEN: f64 = 1e-5;

/// Maximum allowed out-of-plane deviation for a polygon's vertices (m).
const MAX_NON_PLANARITY: f64 = 5e-3;

/// Minimum `+Y` normal component required for a walkable local polygon.
const MIN_LOCAL_NORMAL_Y: f64 = 0.05;

/// Y-component of the 3D cross product `(b - a) × (c - a)` projected onto the XZ plane.
///
/// Positive when `a -> b -> c` turns counter-clockwise as viewed from `+Y` looking down
/// (equivalently, `c` lies strictly to the left of directed segment `a -> b`).
#[inline]
pub fn tri_area2_xz(a: DVec3, b: DVec3, c: DVec3) -> f64 {
    let abx = b.x - a.x;
    let abz = b.z - a.z;
    let acx = c.x - a.x;
    let acz = c.z - a.z;
    abz * acx - abx * acz
}

/// Deterministic Euclidean norm of a 3D vector using `libm::sqrt`.
#[inline]
pub fn vec3_len(v: DVec3) -> f64 {
    libm::sqrt(v.x * v.x + v.y * v.y + v.z * v.z)
}

/// Deterministic XZ distance between two 3D points.
#[inline]
pub fn dist_xz(a: DVec3, b: DVec3) -> f64 {
    let dx = b.x - a.x;
    let dz = b.z - a.z;
    libm::sqrt(dx * dx + dz * dz)
}

/// Deterministic normalization of a 3D vector, returning `None` if zero-length.
#[inline]
pub fn try_normalize(v: DVec3) -> Option<DVec3> {
    let len = vec3_len(v);
    if len > 1e-15 && len.is_finite() { Some(v / len) } else { None }
}

/// Deterministic unit quaternion from axis-angle `(axis, angle_rad)` using `libm::sincos`.
pub fn quat_from_axis_angle(axis: DVec3, angle_rad: f64) -> DQuat {
    let Some(u) = try_normalize(axis) else {
        return DQuat::IDENTITY;
    };
    let (s, c) = libm::sincos(0.5 * angle_rad);
    DQuat::from_xyzw(u.x * s, u.y * s, u.z * s, c)
}

/// Deterministic unit quaternion from intrinsic Y-X-Z (yaw, pitch, roll) Euler angles in radians.
///
/// - `yaw_rad`: rotation about `+Y` (CCW viewed from above)
/// - `pitch_rad`: rotation about `+X` (nose up for `-Z` forward)
/// - `roll_rad`: rotation about `+Z` (starboard/port heel)
pub fn quat_from_yaw_pitch_roll(yaw_rad: f64, pitch_rad: f64, roll_rad: f64) -> DQuat {
    let qy = quat_from_axis_angle(DVec3::Y, yaw_rad);
    let qx = quat_from_axis_angle(DVec3::X, pitch_rad);
    let qz = quat_from_axis_angle(DVec3::Z, roll_rad);
    let q = qy * qx * qz;
    let n = libm::sqrt(q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w);
    if n > 1e-15 { DQuat::from_xyzw(q.x / n, q.y / n, q.z / n, q.w / n) } else { DQuat::IDENTITY }
}

/// Closest point on 3D segment `a -> b` to point `p`.
#[inline]
pub fn closest_point_on_segment_3d(p: DVec3, a: DVec3, b: DVec3) -> DVec3 {
    let ab = b - a;
    let ab_sq = ab.length_squared();
    if ab_sq <= 1e-18 {
        return a;
    }
    let t = ((p - a).dot(ab) / ab_sq).clamp(0.0, 1.0);
    a + ab * t
}

/// Closest point on XZ-projected segment `a -> b` to point `p` (returning `(x, z)` and segment parameter `t`).
#[inline]
pub fn closest_point_on_segment_xz(p: DVec3, a: DVec3, b: DVec3) -> (f64, f64, f64) {
    let abx = b.x - a.x;
    let abz = b.z - a.z;
    let ab_sq = abx * abx + abz * abz;
    if ab_sq <= 1e-18 {
        return (a.x, a.z, 0.0);
    }
    let t = (((p.x - a.x) * abx + (p.z - a.z) * abz) / ab_sq).clamp(0.0, 1.0);
    (a.x + abx * t, a.z + abz * t, t)
}

/// Unique identifier for a navigation reference frame (e.g., static world vs. moving ship hull).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FrameId(pub u64);

impl FrameId {
    /// Conventional ID for the static world/land reference frame.
    pub const WORLD: Self = Self(0);
}

/// World-space kinematic pose of a navigation frame (metres, radians, m/s, rad/s).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FramePose {
    pub position: DVec3,
    pub rotation: DQuat,
    pub linear_velocity: DVec3,
    pub angular_velocity: DVec3,
}

impl Default for FramePose {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl FramePose {
    pub const IDENTITY: Self = Self {
        position: DVec3::ZERO,
        rotation: DQuat::IDENTITY,
        linear_velocity: DVec3::ZERO,
        angular_velocity: DVec3::ZERO,
    };

    /// Constructs a `FramePose` from `eng-core` `Pose` and `Motion`.
    pub fn from_core(pose: Pose, motion: Motion) -> Self {
        Self {
            position: pose.position,
            rotation: pose.rotation,
            linear_velocity: motion.linear,
            angular_velocity: motion.angular,
        }
    }

    /// Converts translation and rotation into `eng_core::Pose`.
    pub fn to_core_pose(&self) -> Pose {
        Pose { position: self.position, rotation: self.rotation }
    }

    /// Converts linear and angular velocity into `eng_core::Motion`.
    pub fn to_core_motion(&self) -> Motion {
        Motion { linear: self.linear_velocity, angular: self.angular_velocity }
    }

    /// Deterministically constructs a stationary or moving frame from position and Euler angles.
    pub fn from_position_euler(position: DVec3, yaw_rad: f64, pitch_rad: f64, roll_rad: f64) -> Self {
        Self {
            position,
            rotation: quat_from_yaw_pitch_roll(yaw_rad, pitch_rad, roll_rad),
            linear_velocity: DVec3::ZERO,
            angular_velocity: DVec3::ZERO,
        }
    }

    /// Transforms a local-frame point into world coordinates.
    #[inline]
    pub fn point_to_world(&self, local: DVec3) -> DVec3 {
        self.position + self.rotation * local
    }

    /// Transforms a world-space point into this frame's local coordinates.
    #[inline]
    pub fn point_to_local(&self, world: DVec3) -> DVec3 {
        self.rotation.conjugate() * (world - self.position)
    }

    /// Transforms a local-frame direction/velocity vector into world coordinates (rotation only).
    #[inline]
    pub fn vector_to_world(&self, local: DVec3) -> DVec3 {
        self.rotation * local
    }

    /// Transforms a world-space direction vector into this frame's local coordinates (rotation only).
    #[inline]
    pub fn vector_to_local(&self, world: DVec3) -> DVec3 {
        self.rotation.conjugate() * world
    }

    /// World-space velocity of a point located at `local_point` moving at `local_velocity` relative
    /// to this frame:
    ///
    /// `v_world = v_frame + omega_frame × (R * p_local) + R * v_local`.
    #[inline]
    pub fn world_velocity_at_local(&self, local_point: DVec3, local_velocity: DVec3) -> DVec3 {
        let r_world = self.rotation * local_point;
        self.linear_velocity + self.angular_velocity.cross(r_world) + self.rotation * local_velocity
    }

    /// World-space unit vector corresponding to this frame's local `+Y`.
    #[inline]
    pub fn local_up_in_world(&self) -> DVec3 {
        self.rotation * DVec3::Y
    }

    /// Validates that position, rotation, and velocities are finite and rotation is unit-length.
    pub fn validate(&self) -> Result<(), NavError> {
        if !self.position.is_finite() {
            return Err(NavError::invalid_config("FramePose.position", "must be finite"));
        }
        if !self.linear_velocity.is_finite() {
            return Err(NavError::invalid_config("FramePose.linear_velocity", "must be finite"));
        }
        if !self.angular_velocity.is_finite() {
            return Err(NavError::invalid_config("FramePose.angular_velocity", "must be finite"));
        }
        let q = self.rotation;
        if !(q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite()) {
            return Err(NavError::invalid_config("FramePose.rotation", "must be finite"));
        }
        let norm_sq = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
        if libm::fabs(norm_sq - 1.0) > 1e-3 {
            return Err(NavError::invalid_config(
                "FramePose.rotation",
                format!("quaternion must be unit-length (norm^2 = {norm_sq})"),
            ));
        }
        Ok(())
    }
}

/// Physical surface material category for friction and path-cost coupling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SurfaceKind {
    #[default]
    DeckWood,
    StoneStreet,
    Cobble,
    Dirt,
    MetalGrate,
    Stairs,
    Gangplank,
}

impl SurfaceKind {
    /// Static friction coefficient `(dry, wet, icy)` for foot-to-surface traction.
    pub const fn friction_coefficients(self) -> (f64, f64, f64) {
        match self {
            Self::DeckWood => (0.75, 0.42, 0.15),
            Self::StoneStreet => (0.85, 0.55, 0.18),
            Self::Cobble => (0.80, 0.48, 0.16),
            Self::Dirt => (0.72, 0.44, 0.18),
            Self::MetalGrate => (0.78, 0.50, 0.22),
            Self::Stairs => (0.80, 0.48, 0.18),
            Self::Gangplank => (0.72, 0.40, 0.14),
        }
    }
}

/// Dynamic moisture and icing state of a walkable surface.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceCondition {
    /// Normalized surface wetness in `[0.0, 1.0]` (`0.0` = dry, `1.0` = drenched/pooling water).
    pub wetness: f64,
    /// Whether freezing temperatures have turned surface moisture into an ice glaze.
    pub icy: bool,
}

impl Default for SurfaceCondition {
    fn default() -> Self {
        Self::DRY
    }
}

impl SurfaceCondition {
    pub const DRY: Self = Self { wetness: 0.0, icy: false };
    pub const DAMP: Self = Self { wetness: 0.35, icy: false };
    pub const WET: Self = Self { wetness: 0.75, icy: false };
    pub const SOAKED: Self = Self { wetness: 1.0, icy: false };
    pub const ICY: Self = Self { wetness: 0.85, icy: true };

    /// Validates that wetness is finite and in `[0.0, 1.0]`.
    pub fn validate(&self) -> Result<(), NavError> {
        if !self.wetness.is_finite() || !(0.0..=1.0).contains(&self.wetness) {
            return Err(NavError::invalid_config(
                "SurfaceCondition.wetness",
                format!("must be finite in [0.0, 1.0], got {}", self.wetness),
            ));
        }
        Ok(())
    }

    /// Computes effective static friction coefficient `mu` for a given surface material.
    pub fn effective_friction(&self, kind: SurfaceKind) -> f64 {
        let (mu_dry, mu_wet, mu_icy) = kind.friction_coefficients();
        let w = self.wetness.clamp(0.0, 1.0);
        let mu_liquid = mu_dry + (mu_wet - mu_dry) * w;
        if self.icy { mu_dry + (mu_icy - mu_dry) * w.max(0.5) } else { mu_liquid }
    }
}

/// A single convex 3D navigation polygon in its owning frame's local coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavPoly {
    /// Convex polygon vertices in local frame, ordered counter-clockwise when viewed from `+Y`.
    pub vertices: Vec<DVec3>,
    /// Optional neighbor polygon index across edge `vertices[i] -> vertices[(i + 1) % n]`.
    /// `None` indicates an impassable wall, railing, or deck edge.
    pub neighbors: Vec<Option<usize>>,
    pub surface: SurfaceKind,
    /// Relative traversal cost multiplier (must be `> 0.0`, default `1.0`).
    pub cost_multiplier: f64,
    /// Vertical headroom above the polygon surface in metres (e.g. `2.4` m open, `1.3` m crouch).
    pub clearance_height: f64,
    /// Logical deck/floor layer index (informational; geometric disambiguation uses 3D Y height).
    pub deck_layer: i32,
}

impl NavPoly {
    /// Creates a new polygon with all edges initially marked as boundary walls (`None`).
    pub fn new(vertices: Vec<DVec3>, surface: SurfaceKind, clearance_height: f64, deck_layer: i32) -> Self {
        let n = vertices.len();
        Self { vertices, neighbors: vec![None; n], surface, cost_multiplier: 1.0, clearance_height, deck_layer }
    }

    /// Arithmetic centroid of the polygon's vertices in local coordinates.
    pub fn centroid(&self) -> DVec3 {
        if self.vertices.is_empty() {
            return DVec3::ZERO;
        }
        let sum = self.vertices.iter().copied().fold(DVec3::ZERO, |acc, v| acc + v);
        sum / (self.vertices.len() as f64)
    }

    /// Computes the polygon's unit surface normal (using Newell's method for numerical stability).
    pub fn normal(&self) -> DVec3 {
        let n = self.vertices.len();
        if n < 3 {
            return DVec3::Y;
        }
        let mut nx = 0.0;
        let mut ny = 0.0;
        let mut nz = 0.0;
        for i in 0..n {
            let cur = self.vertices[i];
            let next = self.vertices[(i + 1) % n];
            nx += (cur.y - next.y) * (cur.z + next.z);
            ny += (cur.z - next.z) * (cur.x + next.x);
            nz += (cur.x - next.x) * (cur.y + next.y);
        }
        try_normalize(DVec3::new(nx, ny, nz)).unwrap_or(DVec3::Y)
    }

    /// 3D surface area of the convex polygon (m²).
    pub fn area(&self) -> f64 {
        if self.vertices.len() < 3 {
            return 0.0;
        }
        let v0 = self.vertices[0];
        let mut total = 0.0;
        for i in 1..(self.vertices.len() - 1) {
            let e1 = self.vertices[i] - v0;
            let e2 = self.vertices[i + 1] - v0;
            total += 0.5 * vec3_len(e1.cross(e2));
        }
        total
    }

    /// Effective ground slope angle in radians relative to world `+Y`, accounting for frame tilt.
    pub fn slope_rad(&self, frame_pose: &FramePose) -> f64 {
        let world_n = frame_pose.vector_to_world(self.normal());
        let cos_theta = world_n.y.clamp(-1.0, 1.0);
        libm::acos(cos_theta)
    }

    /// Evaluates the polygon's plane height `y` at local coordinates `(x, z)`.
    pub fn height_at_xz(&self, x: f64, z: f64) -> f64 {
        if self.vertices.is_empty() {
            return 0.0;
        }
        let n = self.normal();
        let v0 = self.vertices[0];
        if libm::fabs(n.y) < 1e-9 {
            return v0.y;
        }
        v0.y - (n.x * (x - v0.x) + n.z * (z - v0.z)) / n.y
    }

    /// Returns `true` if the XZ projection of `p` lies inside or on the boundary of this polygon.
    pub fn contains_xz(&self, p: DVec3, eps: f64) -> bool {
        let n = self.vertices.len();
        if n < 3 {
            return false;
        }
        for i in 0..n {
            let a = self.vertices[i];
            let b = self.vertices[(i + 1) % n];
            if tri_area2_xz(a, b, p) < -eps {
                return false;
            }
        }
        true
    }

    /// Returns `true` if `p` is within the polygon's XZ footprint and within `vertical_tol` of its surface.
    pub fn contains_point(&self, p: DVec3, vertical_tol: f64, eps: f64) -> bool {
        if !self.contains_xz(p, eps) {
            return false;
        }
        let y_surface = self.height_at_xz(p.x, p.z);
        libm::fabs(p.y - y_surface) <= vertical_tol
    }

    /// Returns the exact closest point on the 3D convex polygon surface to `p`.
    pub fn closest_point_3d(&self, p: DVec3) -> DVec3 {
        let n = self.vertices.len();
        if n == 0 {
            return p;
        }
        if n < 3 {
            return self.vertices[0];
        }
        let normal = self.normal();
        let v0 = self.vertices[0];
        let signed_dist = (p - v0).dot(normal);
        let projected = p - normal * signed_dist;

        // Check if orthogonal projection lies inside all edge half-planes in the polygon's plane.
        let mut inside = true;
        for i in 0..n {
            let a = self.vertices[i];
            let b = self.vertices[(i + 1) % n];
            let edge = b - a;
            // For CCW vertices with normal +Y, inward edge normal is `normal × edge`.
            let inward = normal.cross(edge);
            if (projected - a).dot(inward) < -GEOM_EPS {
                inside = false;
                break;
            }
        }
        if inside {
            return projected;
        }

        // Otherwise, closest point lies on one of the 3D boundary edges.
        let mut best = self.vertices[0];
        let mut best_dist_sq = f64::INFINITY;
        for i in 0..n {
            let a = self.vertices[i];
            let b = self.vertices[(i + 1) % n];
            let q = closest_point_on_segment_3d(p, a, b);
            let d_sq = (p - q).length_squared();
            if d_sq < best_dist_sq {
                best_dist_sq = d_sq;
                best = q;
            }
        }
        best
    }

    /// Clamps `p` into this polygon's XZ footprint and snaps `y` onto the polygon's plane.
    pub fn clamp_point_xz(&self, p: DVec3) -> DVec3 {
        if self.contains_xz(p, GEOM_EPS) {
            return DVec3::new(p.x, self.height_at_xz(p.x, p.z), p.z);
        }
        let n = self.vertices.len();
        let mut best_x = self.vertices[0].x;
        let mut best_z = self.vertices[0].z;
        let mut best_dist_sq = f64::INFINITY;
        for i in 0..n {
            let a = self.vertices[i];
            let b = self.vertices[(i + 1) % n];
            let (qx, qz, _) = closest_point_on_segment_xz(p, a, b);
            let dx = p.x - qx;
            let dz = p.z - qz;
            let d_sq = dx * dx + dz * dz;
            if d_sq < best_dist_sq {
                best_dist_sq = d_sq;
                best_x = qx;
                best_z = qz;
            }
        }
        DVec3::new(best_x, self.height_at_xz(best_x, best_z), best_z)
    }

    /// Finds the shared portal edge leading to `neighbor_poly`, returning `(portal_left, portal_right)`
    /// as seen when exiting this polygon into `neighbor_poly`.
    pub fn portal_to(&self, neighbor_poly: usize) -> Option<(DVec3, DVec3)> {
        let n = self.vertices.len();
        for (i, nb) in self.neighbors.iter().enumerate() {
            if *nb == Some(neighbor_poly) {
                let v_a = self.vertices[i];
                let v_b = self.vertices[(i + 1) % n];
                // As verified by our CCW winding convention, exiting across `v_a -> v_b` puts
                // `v_b` on the left and `v_a` on the right.
                return Some((v_b, v_a));
            }
        }
        None
    }

    /// Returns the midpoint of the shared portal edge leading to `neighbor_poly`.
    pub fn portal_midpoint_to(&self, neighbor_poly: usize) -> Option<DVec3> {
        self.portal_to(neighbor_poly).map(|(l, r)| 0.5 * (l + r))
    }

    /// Returns the XZ inward unit normal `(nx, nz)` for edge `edge_idx` (`v_a -> v_b`).
    pub fn edge_inward_normal_xz(&self, edge_idx: usize) -> Option<(f64, f64)> {
        let n = self.vertices.len();
        if edge_idx >= n {
            return None;
        }
        let a = self.vertices[edge_idx];
        let b = self.vertices[(edge_idx + 1) % n];
        let ex = b.x - a.x;
        let ez = b.z - a.z;
        let len = libm::sqrt(ex * ex + ez * ez);
        if len <= 1e-12 {
            return None;
        }
        // Interior satisfies `ez * (px - ax) - ex * (pz - az) > 0`, so inward normal is `(ez, -ex)`.
        Some((ez / len, -ex / len))
    }
}

/// Semantic category for off-mesh transitions and inter-frame bridges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LinkKind {
    Ladder,
    Stairs,
    Doorway,
    DropDown,
    Gangplank,
}

/// Directed or bidirectional off-mesh transition within a single [`NavMesh`] frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OffMeshLink {
    pub id: u64,
    pub kind: LinkKind,
    pub start_poly: usize,
    pub start_pos: DVec3,
    pub end_poly: usize,
    pub end_pos: DVec3,
    /// Clear navigable width in metres (governs concurrent crowd capacity).
    pub width: f64,
    /// Traversal speed relative to agent base walking speed (e.g., `0.45` for ladders).
    pub speed_multiplier: f64,
    /// Headroom clearance in metres (values below standing height require crouching).
    pub clearance_height: f64,
    /// Whether traversal is allowed from `end -> start` as well as `start -> end`.
    pub bidirectional: bool,
    /// Pathfinding preference multiplier (higher values discourage use unless needed).
    pub cost_multiplier: f64,
}

impl OffMeshLink {
    /// Euclidean span of the link in local coordinates (m).
    pub fn span_length(&self) -> f64 {
        vec3_len(self.end_pos - self.start_pos)
    }
}

/// Dynamic portal connecting two separate [`NavMesh`] frames (e.g., ship gangplank to dock,
/// or ship-to-ship boarding bridge) whenever both endpoints come within safe reach.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DynamicBridge {
    pub id: u64,
    pub kind: LinkKind,
    pub frame_a: FrameId,
    pub poly_a: usize,
    pub local_pos_a: DVec3,
    pub frame_b: FrameId,
    pub poly_b: usize,
    pub local_pos_b: DVec3,
    /// Maximum world-space horizontal/3D distance between endpoints for the bridge to be active (m).
    pub max_span_m: f64,
    /// Maximum world-space elevation difference `|y_a - y_b|` allowed for safe crossing (m).
    pub max_vertical_diff_m: f64,
    /// Maximum relative linear speed between endpoints allowed for safe crossing (m/s).
    pub max_relative_speed_mps: f64,
    /// Clear navigable width in metres.
    pub width: f64,
    /// Traversal speed multiplier relative to base walking speed.
    pub speed_multiplier: f64,
    /// Headroom clearance in metres.
    pub clearance_height: f64,
    /// Whether agents may traverse `B -> A` in addition to `A -> B`.
    pub bidirectional: bool,
    /// Pathfinding cost multiplier.
    pub cost_multiplier: f64,
}

impl DynamicBridge {
    /// Validates parameters of this bridge independently of world lookup.
    pub fn validate(&self) -> Result<(), NavError> {
        if self.frame_a == self.frame_b {
            return Err(NavError::InvalidDynamicBridge {
                bridge: self.id,
                reason: "frame_a and frame_b must be distinct (use OffMeshLink for same-frame links)".into(),
            });
        }
        if !self.local_pos_a.is_finite() || !self.local_pos_b.is_finite() {
            return Err(NavError::InvalidDynamicBridge {
                bridge: self.id,
                reason: "endpoint positions must be finite".into(),
            });
        }
        for (name, val) in [
            ("max_span_m", self.max_span_m),
            ("max_vertical_diff_m", self.max_vertical_diff_m),
            ("max_relative_speed_mps", self.max_relative_speed_mps),
            ("width", self.width),
            ("speed_multiplier", self.speed_multiplier),
            ("clearance_height", self.clearance_height),
            ("cost_multiplier", self.cost_multiplier),
        ] {
            if !val.is_finite() || val <= 0.0 {
                return Err(NavError::InvalidDynamicBridge {
                    bridge: self.id,
                    reason: format!("{name} must be finite and > 0, got {val}"),
                });
            }
        }
        Ok(())
    }

    /// Returns `true` if the two connected frames are currently within span, height, and relative
    /// speed limits for safe crossing.
    pub fn is_active(&self, pose_a: &FramePose, pose_b: &FramePose) -> bool {
        let wa = pose_a.point_to_world(self.local_pos_a);
        let wb = pose_b.point_to_world(self.local_pos_b);
        let span = vec3_len(wb - wa);
        if span > self.max_span_m {
            return false;
        }
        if libm::fabs(wb.y - wa.y) > self.max_vertical_diff_m {
            return false;
        }
        let va = pose_a.world_velocity_at_local(self.local_pos_a, DVec3::ZERO);
        let vb = pose_b.world_velocity_at_local(self.local_pos_b, DVec3::ZERO);
        let rel_speed = vec3_len(vb - va);
        rel_speed <= self.max_relative_speed_mps
    }

    /// World-space distance between the two bridge endpoints at the given frame poses.
    pub fn world_span(&self, pose_a: &FramePose, pose_b: &FramePose) -> f64 {
        let wa = pose_a.point_to_world(self.local_pos_a);
        let wb = pose_b.point_to_world(self.local_pos_b);
        vec3_len(wb - wa)
    }

    /// Deserializes and validates a `DynamicBridge` from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, NavError> {
        let bridge: Self = ron::from_str(ron_str)?;
        bridge.validate()?;
        Ok(bridge)
    }

    /// Serializes this `DynamicBridge` into pretty-printed RON text.
    pub fn to_ron(&self) -> Result<String, NavError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
}

/// Complete convex-polygon navigation mesh living in a single local reference frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavMesh {
    pub frame_id: FrameId,
    pub name: String,
    pub polygons: Vec<NavPoly>,
    pub off_mesh_links: Vec<OffMeshLink>,
    pub default_surface_condition: SurfaceCondition,
}

impl NavMesh {
    /// Creates an empty navmesh container for the given frame.
    pub fn new(frame_id: FrameId, name: impl Into<String>) -> Self {
        Self {
            frame_id,
            name: name.into(),
            polygons: Vec::new(),
            off_mesh_links: Vec::new(),
            default_surface_condition: SurfaceCondition::DRY,
        }
    }

    /// Parses a `NavMesh` from RON text and strictly validates all polygons, adjacency, and links.
    pub fn from_ron(ron_str: &str) -> Result<Self, NavError> {
        let mesh: Self = ron::from_str(ron_str)?;
        mesh.validate()?;
        Ok(mesh)
    }

    /// Serializes this `NavMesh` to pretty-printed RON text.
    pub fn to_ron(&self) -> Result<String, NavError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Automatically links all polygons sharing an opposite-oriented 3D edge within `tolerance` m.
    ///
    /// Two polygons `A` and `B` are linked across edges `(a0 -> a1)` and `(b0 -> b1)` when
    /// `|a0 - b1| <= tolerance` and `|a1 - b0| <= tolerance`.
    pub fn auto_link_neighbors(&mut self, tolerance: f64) {
        let n_polys = self.polygons.len();
        for poly in &mut self.polygons {
            poly.neighbors.resize(poly.vertices.len(), None);
            for slot in &mut poly.neighbors {
                *slot = None;
            }
        }
        let tol_sq = tolerance * tolerance;
        for i in 0..n_polys {
            let ni = self.polygons[i].vertices.len();
            for j in (i + 1)..n_polys {
                let nj = self.polygons[j].vertices.len();
                'edge_search: for ei in 0..ni {
                    let a0 = self.polygons[i].vertices[ei];
                    let a1 = self.polygons[i].vertices[(ei + 1) % ni];
                    for ej in 0..nj {
                        let b0 = self.polygons[j].vertices[ej];
                        let b1 = self.polygons[j].vertices[(ej + 1) % nj];
                        if (a0 - b1).length_squared() <= tol_sq && (a1 - b0).length_squared() <= tol_sq {
                            self.polygons[i].neighbors[ei] = Some(j);
                            self.polygons[j].neighbors[ej] = Some(i);
                            break 'edge_search;
                        }
                    }
                }
            }
        }
    }

    /// Strictly validates geometry, convexity, winding, planarity, adjacency reciprocity, and links.
    pub fn validate(&self) -> Result<(), NavError> {
        self.default_surface_condition.validate()?;
        if self.polygons.is_empty() {
            return Err(NavError::invalid_config("NavMesh.polygons", "navmesh must contain at least one polygon"));
        }

        let n_polys = self.polygons.len();
        for (pi, poly) in self.polygons.iter().enumerate() {
            let nv = poly.vertices.len();
            if nv < 3 {
                return Err(NavError::DegeneratePolygon { poly: pi, reason: format!("has only {nv} vertices (< 3)") });
            }
            if poly.neighbors.len() != nv {
                return Err(NavError::DegeneratePolygon {
                    poly: pi,
                    reason: format!("neighbors length ({}) != vertices length ({nv})", poly.neighbors.len()),
                });
            }
            if !poly.cost_multiplier.is_finite() || poly.cost_multiplier <= 0.0 {
                return Err(NavError::invalid_config(
                    format!("polygons[{pi}].cost_multiplier"),
                    format!("must be finite and > 0, got {}", poly.cost_multiplier),
                ));
            }
            if !poly.clearance_height.is_finite() || poly.clearance_height <= 0.0 {
                return Err(NavError::invalid_config(
                    format!("polygons[{pi}].clearance_height"),
                    format!("must be finite and > 0, got {}", poly.clearance_height),
                ));
            }

            for (vi, v) in poly.vertices.iter().enumerate() {
                if !v.is_finite() {
                    return Err(NavError::NonFiniteVertex { poly: pi, vertex: vi });
                }
            }

            // Check non-zero edges and strict CCW convexity in XZ.
            for vi in 0..nv {
                let prev = poly.vertices[(vi + nv - 1) % nv];
                let curr = poly.vertices[vi];
                let next = poly.vertices[(vi + 1) % nv];
                let edge_len = vec3_len(next - curr);
                if edge_len < MIN_EDGE_LEN {
                    return Err(NavError::DegeneratePolygon {
                        poly: pi,
                        reason: format!("edge {vi} length {edge_len} < {MIN_EDGE_LEN}"),
                    });
                }
                let turn = tri_area2_xz(prev, curr, next);
                if turn <= 1e-8 {
                    return Err(NavError::NonConvexPolygon { poly: pi, vertex: vi });
                }
            }

            let area = poly.area();
            if !area.is_finite() || area < MIN_POLY_AREA {
                return Err(NavError::DegeneratePolygon { poly: pi, reason: format!("area {area} < {MIN_POLY_AREA}") });
            }

            let normal = poly.normal();
            if !normal.is_finite() || normal.y < MIN_LOCAL_NORMAL_Y {
                return Err(NavError::DegeneratePolygon {
                    poly: pi,
                    reason: format!("normal.y = {} < {MIN_LOCAL_NORMAL_Y} (inverted or vertical)", normal.y),
                });
            }

            // Planarity check against centroid plane.
            let c = poly.centroid();
            for (vi, &v) in poly.vertices.iter().enumerate() {
                let dev = libm::fabs((v - c).dot(normal));
                if dev > MAX_NON_PLANARITY {
                    return Err(NavError::DegeneratePolygon {
                        poly: pi,
                        reason: format!("vertex {vi} deviates from polygon plane by {dev:.5} m"),
                    });
                }
            }
        }

        // Validate neighbor index bounds and reciprocity.
        for (pi, poly) in self.polygons.iter().enumerate() {
            let nv = poly.vertices.len();
            for (ei, nb_opt) in poly.neighbors.iter().enumerate() {
                let Some(nb) = *nb_opt else {
                    continue;
                };
                if nb >= n_polys {
                    return Err(NavError::InvalidNeighbor {
                        poly: pi,
                        edge: ei,
                        neighbor: nb,
                        reason: format!("index out of bounds (polygons.len() = {n_polys})"),
                    });
                }
                if nb == pi {
                    return Err(NavError::InvalidNeighbor {
                        poly: pi,
                        edge: ei,
                        neighbor: nb,
                        reason: "polygon cannot neighbor itself".into(),
                    });
                }
                let a0 = poly.vertices[ei];
                let a1 = poly.vertices[(ei + 1) % nv];
                let nb_poly = &self.polygons[nb];
                let mut found_reciprocal = false;
                let nb_nv = nb_poly.vertices.len();
                for (nb_ei, rev) in nb_poly.neighbors.iter().enumerate() {
                    if *rev == Some(pi) {
                        let b0 = nb_poly.vertices[nb_ei];
                        let b1 = nb_poly.vertices[(nb_ei + 1) % nb_nv];
                        if vec3_len(a0 - b1) <= 1e-2 && vec3_len(a1 - b0) <= 1e-2 {
                            found_reciprocal = true;
                            break;
                        }
                    }
                }
                if !found_reciprocal {
                    return Err(NavError::InvalidNeighbor {
                        poly: pi,
                        edge: ei,
                        neighbor: nb,
                        reason: "neighbor link is not reciprocal on matching shared portal edge".into(),
                    });
                }
            }
        }

        // Validate off-mesh links.
        for (li, link) in self.off_mesh_links.iter().enumerate() {
            if link.start_poly >= n_polys || link.end_poly >= n_polys {
                return Err(NavError::InvalidOffMeshLink {
                    link: li,
                    reason: format!("start_poly ({}) or end_poly ({}) out of bounds", link.start_poly, link.end_poly),
                });
            }
            if !link.start_pos.is_finite() || !link.end_pos.is_finite() {
                return Err(NavError::InvalidOffMeshLink { link: li, reason: "endpoints must be finite".into() });
            }
            for (name, val) in [
                ("width", link.width),
                ("speed_multiplier", link.speed_multiplier),
                ("clearance_height", link.clearance_height),
                ("cost_multiplier", link.cost_multiplier),
            ] {
                if !val.is_finite() || val <= 0.0 {
                    return Err(NavError::InvalidOffMeshLink {
                        link: li,
                        reason: format!("{name} must be finite and > 0, got {val}"),
                    });
                }
            }
        }

        Ok(())
    }

    /// Finds the polygon directly containing `local_pos` within `vertical_tol` metres in Y,
    /// choosing the vertically closest deck layer when multiple decks overlap in XZ.
    pub fn locate_point_local(&self, local_pos: DVec3, vertical_tol: f64) -> Option<(usize, DVec3)> {
        let mut best: Option<(usize, f64, DVec3)> = None;
        for (pi, poly) in self.polygons.iter().enumerate() {
            if !poly.contains_xz(local_pos, 1e-6) {
                continue;
            }
            let y = poly.height_at_xz(local_pos.x, local_pos.z);
            let dy = libm::fabs(local_pos.y - y);
            if dy <= vertical_tol && best.is_none_or(|(_, best_dy, _)| dy < best_dy) {
                best = Some((pi, dy, DVec3::new(local_pos.x, y, local_pos.z)));
            }
        }
        best.map(|(pi, _, snapped)| (pi, snapped))
    }

    /// Finds the nearest polygon surface point in 3D within `max_dist` metres.
    pub fn nearest_poly_local(&self, local_pos: DVec3, max_dist: f64) -> Option<(usize, DVec3)> {
        let max_sq = max_dist * max_dist;
        let mut best: Option<(usize, f64, DVec3)> = None;
        for (pi, poly) in self.polygons.iter().enumerate() {
            let q = poly.closest_point_3d(local_pos);
            let d_sq = (local_pos - q).length_squared();
            if d_sq <= max_sq && best.is_none_or(|(_, best_sq, _)| d_sq < best_sq) {
                best = Some((pi, d_sq, q));
            }
        }
        best.map(|(pi, _, q)| (pi, q))
    }
}

/// A validated navigation mesh together with its dynamic world-space pose and surface wetness.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavFrame {
    pub mesh: NavMesh,
    pub pose: FramePose,
    pub surface_condition: SurfaceCondition,
}

/// A resolved point on a specific polygon within a specific navigation frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavLocation {
    pub frame_id: FrameId,
    pub poly: usize,
    pub local_pos: DVec3,
    pub world_pos: DVec3,
}

/// Multi-frame navigation world containing static and moving frames plus dynamic bridges.
///
/// Uses [`BTreeMap`] for all storage so iteration order is strictly deterministic.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NavWorld {
    frames: BTreeMap<FrameId, NavFrame>,
    bridges: BTreeMap<u64, DynamicBridge>,
}

impl NavWorld {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a validated `NavMesh` frame at the specified world-space `FramePose`.
    pub fn add_frame(&mut self, mesh: NavMesh, pose: FramePose) -> Result<(), NavError> {
        mesh.validate()?;
        pose.validate()?;
        if self.frames.contains_key(&mesh.frame_id) {
            return Err(NavError::DuplicateFrameId(mesh.frame_id.0));
        }
        let surface_condition = mesh.default_surface_condition;
        self.frames.insert(mesh.frame_id, NavFrame { mesh, pose, surface_condition });
        Ok(())
    }

    /// Updates a frame's world-space pose without touching or re-baking its local navmesh.
    pub fn set_frame_pose(&mut self, frame_id: FrameId, pose: FramePose) -> Result<(), NavError> {
        pose.validate()?;
        let frame = self.frames.get_mut(&frame_id).ok_or(NavError::UnknownFrame(frame_id.0))?;
        frame.pose = pose;
        Ok(())
    }

    /// Updates a frame's surface wetness/icing state (e.g., driven by `eng-env` rain/drying).
    pub fn set_frame_surface_condition(
        &mut self,
        frame_id: FrameId,
        condition: SurfaceCondition,
    ) -> Result<(), NavError> {
        condition.validate()?;
        let frame = self.frames.get_mut(&frame_id).ok_or(NavError::UnknownFrame(frame_id.0))?;
        frame.surface_condition = condition;
        Ok(())
    }

    /// Registers a dynamic bridge connecting two frames.
    pub fn add_dynamic_bridge(&mut self, bridge: DynamicBridge) -> Result<(), NavError> {
        bridge.validate()?;
        let fa = self.frames.get(&bridge.frame_a).ok_or(NavError::UnknownFrame(bridge.frame_a.0))?;
        let fb = self.frames.get(&bridge.frame_b).ok_or(NavError::UnknownFrame(bridge.frame_b.0))?;
        if bridge.poly_a >= fa.mesh.polygons.len() {
            return Err(NavError::InvalidDynamicBridge {
                bridge: bridge.id,
                reason: format!("poly_a ({}) out of bounds for frame {}", bridge.poly_a, bridge.frame_a.0),
            });
        }
        if bridge.poly_b >= fb.mesh.polygons.len() {
            return Err(NavError::InvalidDynamicBridge {
                bridge: bridge.id,
                reason: format!("poly_b ({}) out of bounds for frame {}", bridge.poly_b, bridge.frame_b.0),
            });
        }
        self.bridges.insert(bridge.id, bridge);
        Ok(())
    }

    /// Looks up a frame by ID.
    pub fn frame(&self, frame_id: FrameId) -> Option<&NavFrame> {
        self.frames.get(&frame_id)
    }

    /// Deterministic iterator over all registered frames.
    pub fn frames(&self) -> impl Iterator<Item = (&FrameId, &NavFrame)> {
        self.frames.iter()
    }

    /// Looks up a dynamic bridge by ID.
    pub fn bridge(&self, bridge_id: u64) -> Option<&DynamicBridge> {
        self.bridges.get(&bridge_id)
    }

    /// Deterministic iterator over all registered dynamic bridges.
    pub fn bridges(&self) -> impl Iterator<Item = (&u64, &DynamicBridge)> {
        self.bridges.iter()
    }

    /// Returns `true` if the specified dynamic bridge exists and is currently within reach.
    pub fn is_bridge_active(&self, bridge_id: u64) -> bool {
        let Some(bridge) = self.bridges.get(&bridge_id) else {
            return false;
        };
        let (Some(fa), Some(fb)) = (self.frames.get(&bridge.frame_a), self.frames.get(&bridge.frame_b)) else {
            return false;
        };
        bridge.is_active(&fa.pose, &fb.pose)
    }

    /// Resolves a local point within a known frame into a [`NavLocation`].
    pub fn locate_local(&self, frame_id: FrameId, local_pos: DVec3, max_dist: f64) -> Option<NavLocation> {
        let frame = self.frames.get(&frame_id)?;
        let (poly, snapped) = frame
            .mesh
            .locate_point_local(local_pos, max_dist)
            .or_else(|| frame.mesh.nearest_poly_local(local_pos, max_dist))?;
        Some(NavLocation { frame_id, poly, local_pos: snapped, world_pos: frame.pose.point_to_world(snapped) })
    }

    /// Finds the nearest walkable polygon across all frames to a world-space position.
    pub fn locate_world(&self, world_pos: DVec3, max_dist: f64) -> Option<NavLocation> {
        let mut best: Option<(f64, NavLocation)> = None;
        for (&frame_id, frame) in &self.frames {
            let local = frame.pose.point_to_local(world_pos);
            if let Some((poly, snapped_local)) = frame
                .mesh
                .locate_point_local(local, max_dist)
                .or_else(|| frame.mesh.nearest_poly_local(local, max_dist))
            {
                let snapped_world = frame.pose.point_to_world(snapped_local);
                let d_sq = (world_pos - snapped_world).length_squared();
                if d_sq <= max_dist * max_dist && best.is_none_or(|(best_sq, _)| d_sq < best_sq) {
                    best = Some((
                        d_sq,
                        NavLocation { frame_id, poly, local_pos: snapped_local, world_pos: snapped_world },
                    ));
                }
            }
        }
        best.map(|(_, loc)| loc)
    }

    /// Transforms a local point in `frame_id` to world coordinates.
    pub fn point_to_world(&self, frame_id: FrameId, local_pos: DVec3) -> Option<DVec3> {
        self.frames.get(&frame_id).map(|f| f.pose.point_to_world(local_pos))
    }
}
