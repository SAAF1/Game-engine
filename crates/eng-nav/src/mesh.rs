//! Convex-polygon local-frame navigation meshes, off-mesh links, and dynamic frame bridges.
//!
//! Each [`NavMesh`] lives in a local right-handed Y-up frame (`+Y` up, `-Z` forward, metres).
//! Polygon vertices are CCW viewed from `+Y`: interior lies left of `v_a -> v_b` (`tri_area2_xz >= 0`),
//! so exiting a shared portal `v_a -> v_b` places `v_b` on the left and `v_a` on the right.

use crate::error::NavError;
use eng_core::{DQuat, DVec3, Motion, Pose};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Tolerance for geometric containment and edge matching (metres).
pub const GEOM_EPS: f64 = 1e-9;

const MIN_POLY_AREA: f64 = 1e-6;
const MIN_EDGE_LEN: f64 = 1e-5;
const MAX_NON_PLANARITY: f64 = 5e-3;
const MIN_LOCAL_NORMAL_Y: f64 = 0.05;
const MAX_LINK_DETACH_M: f64 = 0.5;

/// Y-component of `(b - a) x (c - a)` in XZ; positive iff `c` lies strictly left of `a -> b`.
#[inline]
pub fn tri_area2_xz(a: DVec3, b: DVec3, c: DVec3) -> f64 {
    (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z)
}

/// Deterministic Euclidean norm of a 3D vector using `libm::sqrt`.
#[inline]
pub fn vec3_len(v: DVec3) -> f64 {
    libm::sqrt(v.x * v.x + v.y * v.y + v.z * v.z)
}

/// Deterministic XZ distance between two 3D points.
#[inline]
pub fn dist_xz(a: DVec3, b: DVec3) -> f64 {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    libm::sqrt(dx * dx + dz * dz)
}

/// Deterministic normalization of a 3D vector, returning `None` if zero-length or non-finite.
#[inline]
pub fn try_normalize(v: DVec3) -> Option<DVec3> {
    let len = vec3_len(v);
    (len > 1e-15 && len.is_finite()).then(|| v / len)
}

/// Deterministic unit quaternion from axis-angle `(axis, angle_rad)` using `libm::sincos`.
pub fn quat_from_axis_angle(axis: DVec3, angle_rad: f64) -> DQuat {
    let Some(u) = try_normalize(axis) else { return DQuat::IDENTITY };
    let (s, c) = libm::sincos(0.5 * angle_rad);
    DQuat::from_xyzw(u.x * s, u.y * s, u.z * s, c)
}

/// Deterministic unit quaternion from intrinsic Y-X-Z (yaw, pitch, roll) Euler angles in radians.
pub fn quat_from_yaw_pitch_roll(yaw_rad: f64, pitch_rad: f64, roll_rad: f64) -> DQuat {
    let q = quat_from_axis_angle(DVec3::Y, yaw_rad)
        * quat_from_axis_angle(DVec3::X, pitch_rad)
        * quat_from_axis_angle(DVec3::Z, roll_rad);
    let n = libm::sqrt(q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w);
    if n > 1e-15 { DQuat::from_xyzw(q.x / n, q.y / n, q.z / n, q.w / n) } else { DQuat::IDENTITY }
}

/// Closest point on 3D segment `a -> b` to point `p`.
#[inline]
pub fn closest_point_on_segment_3d(p: DVec3, a: DVec3, b: DVec3) -> DVec3 {
    let ab = b - a;
    let ab_sq = ab.length_squared();
    if ab_sq <= 1e-18 { a } else { a + ab * ((p - a).dot(ab) / ab_sq).clamp(0.0, 1.0) }
}

/// Closest point on XZ-projected segment `a -> b` to point `p`, returning `(x, z, t)`.
#[inline]
pub fn closest_point_on_segment_xz(p: DVec3, a: DVec3, b: DVec3) -> (f64, f64, f64) {
    let (abx, abz) = (b.x - a.x, b.z - a.z);
    let ab_sq = abx * abx + abz * abz;
    if ab_sq <= 1e-18 {
        return (a.x, a.z, 0.0);
    }
    let t = (((p.x - a.x) * abx + (p.z - a.z) * abz) / ab_sq).clamp(0.0, 1.0);
    (a.x + abx * t, a.z + abz * t, t)
}

pub(crate) fn check_pos(name: &str, val: f64) -> Result<(), NavError> {
    if val.is_finite() && val > 0.0 {
        Ok(())
    } else {
        Err(NavError::invalid_config(name, format!("must be finite and > 0, got {val}")))
    }
}

/// Unique identifier for a navigation reference frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FrameId(pub u64);

impl FrameId {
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

    pub fn from_core(pose: Pose, motion: Motion) -> Self {
        Self {
            position: pose.position,
            rotation: pose.rotation,
            linear_velocity: motion.linear,
            angular_velocity: motion.angular,
        }
    }

    pub fn to_core_pose(&self) -> Pose {
        Pose { position: self.position, rotation: self.rotation }
    }

    pub fn to_core_motion(&self) -> Motion {
        Motion { linear: self.linear_velocity, angular: self.angular_velocity }
    }

    pub fn from_position_euler(position: DVec3, yaw_rad: f64, pitch_rad: f64, roll_rad: f64) -> Self {
        Self { position, rotation: quat_from_yaw_pitch_roll(yaw_rad, pitch_rad, roll_rad), ..Self::IDENTITY }
    }

    #[inline]
    pub fn point_to_world(&self, local: DVec3) -> DVec3 {
        self.position + self.rotation * local
    }

    #[inline]
    pub fn point_to_local(&self, world: DVec3) -> DVec3 {
        self.rotation.conjugate() * (world - self.position)
    }

    #[inline]
    pub fn vector_to_world(&self, local: DVec3) -> DVec3 {
        self.rotation * local
    }

    #[inline]
    pub fn vector_to_local(&self, world: DVec3) -> DVec3 {
        self.rotation.conjugate() * world
    }

    #[inline]
    pub fn world_velocity_at_local(&self, local_point: DVec3, local_velocity: DVec3) -> DVec3 {
        self.linear_velocity + self.angular_velocity.cross(self.rotation * local_point) + self.rotation * local_velocity
    }

    #[inline]
    pub fn local_up_in_world(&self) -> DVec3 {
        self.rotation * DVec3::Y
    }

    pub fn validate(&self) -> Result<(), NavError> {
        for (name, v) in [
            ("FramePose.position", self.position),
            ("FramePose.linear_velocity", self.linear_velocity),
            ("FramePose.angular_velocity", self.angular_velocity),
        ] {
            if !v.is_finite() {
                return Err(NavError::invalid_config(name, "must be finite"));
            }
        }
        let q = self.rotation;
        if !(q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite()) {
            return Err(NavError::invalid_config("FramePose.rotation", "must be finite"));
        }
        let n2 = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
        if libm::fabs(n2 - 1.0) > 1e-3 {
            return Err(NavError::invalid_config("FramePose.rotation", format!("not unit-length (norm^2 = {n2})")));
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
    pub wetness: f64,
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

    pub fn validate(&self) -> Result<(), NavError> {
        if self.wetness.is_finite() && (0.0..=1.0).contains(&self.wetness) {
            Ok(())
        } else {
            Err(NavError::invalid_config(
                "SurfaceCondition.wetness",
                format!("must be in [0, 1], got {}", self.wetness),
            ))
        }
    }

    pub fn effective_friction(&self, kind: SurfaceKind) -> f64 {
        let (dry, wet, icy) = kind.friction_coefficients();
        let w = self.wetness.clamp(0.0, 1.0);
        if self.icy { dry + (icy - dry) * w.max(0.5) } else { dry + (wet - dry) * w }
    }
}

/// A single convex 3D navigation polygon in its owning frame's local coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavPoly {
    pub vertices: Vec<DVec3>,
    pub neighbors: Vec<Option<usize>>,
    pub surface: SurfaceKind,
    pub cost_multiplier: f64,
    pub clearance_height: f64,
    pub deck_layer: i32,
}

impl NavPoly {
    pub fn new(vertices: Vec<DVec3>, surface: SurfaceKind, clearance_height: f64, deck_layer: i32) -> Self {
        let n = vertices.len();
        Self { vertices, neighbors: vec![None; n], surface, cost_multiplier: 1.0, clearance_height, deck_layer }
    }

    pub fn centroid(&self) -> DVec3 {
        if self.vertices.is_empty() {
            DVec3::ZERO
        } else {
            self.vertices.iter().copied().fold(DVec3::ZERO, |a, v| a + v) / (self.vertices.len() as f64)
        }
    }

    pub fn normal(&self) -> DVec3 {
        let n = self.vertices.len();
        if n < 3 {
            return DVec3::Y;
        }
        let (mut nx, mut ny, mut nz) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let (c, nx_v) = (self.vertices[i], self.vertices[(i + 1) % n]);
            nx += (c.y - nx_v.y) * (c.z + nx_v.z);
            ny += (c.z - nx_v.z) * (c.x + nx_v.x);
            nz += (c.x - nx_v.x) * (c.y + nx_v.y);
        }
        try_normalize(DVec3::new(nx, ny, nz)).unwrap_or(DVec3::Y)
    }

    pub fn area(&self) -> f64 {
        if self.vertices.len() < 3 {
            return 0.0;
        }
        let v0 = self.vertices[0];
        (1..self.vertices.len() - 1)
            .map(|i| 0.5 * vec3_len((self.vertices[i] - v0).cross(self.vertices[i + 1] - v0)))
            .sum()
    }

    pub fn slope_rad(&self, frame_pose: &FramePose) -> f64 {
        libm::acos(frame_pose.vector_to_world(self.normal()).y.clamp(-1.0, 1.0))
    }

    pub fn height_at_xz(&self, x: f64, z: f64) -> f64 {
        let Some(&v0) = self.vertices.first() else { return 0.0 };
        let n = self.normal();
        if libm::fabs(n.y) < 1e-9 { v0.y } else { v0.y - (n.x * (x - v0.x) + n.z * (z - v0.z)) / n.y }
    }

    pub fn contains_xz(&self, p: DVec3, eps: f64) -> bool {
        let n = self.vertices.len();
        if n < 3 || !p.is_finite() || !eps.is_finite() || eps < 0.0 {
            return false;
        }
        (0..n).all(|i| {
            let a = tri_area2_xz(self.vertices[i], self.vertices[(i + 1) % n], p);
            a.is_finite() && a >= -eps
        })
    }

    pub fn contains_point(&self, p: DVec3, vertical_tol: f64, eps: f64) -> bool {
        vertical_tol.is_finite()
            && vertical_tol >= 0.0
            && self.contains_xz(p, eps)
            && libm::fabs(p.y - self.height_at_xz(p.x, p.z)) <= vertical_tol
    }

    pub fn closest_point_3d(&self, p: DVec3) -> DVec3 {
        let n = self.vertices.len();
        if n == 0 {
            return p;
        }
        if n < 3 {
            return self.vertices[0];
        }
        let normal = self.normal();
        let proj = p - normal * (p - self.vertices[0]).dot(normal);
        if (0..n).all(|i| {
            (proj - self.vertices[i]).dot(normal.cross(self.vertices[(i + 1) % n] - self.vertices[i])) >= -GEOM_EPS
        }) {
            return proj;
        }
        let (mut best, mut best_sq) = (self.vertices[0], f64::INFINITY);
        for i in 0..n {
            let q = closest_point_on_segment_3d(p, self.vertices[i], self.vertices[(i + 1) % n]);
            let d_sq = (p - q).length_squared();
            if d_sq < best_sq {
                (best, best_sq) = (q, d_sq);
            }
        }
        best
    }

    pub fn clamp_point_xz(&self, p: DVec3) -> DVec3 {
        if self.vertices.is_empty() {
            return p;
        }
        if self.contains_xz(p, GEOM_EPS) {
            return DVec3::new(p.x, self.height_at_xz(p.x, p.z), p.z);
        }
        let n = self.vertices.len();
        let (mut bx, mut bz, mut bsq) = (self.vertices[0].x, self.vertices[0].z, f64::INFINITY);
        for i in 0..n {
            let (qx, qz, _) = closest_point_on_segment_xz(p, self.vertices[i], self.vertices[(i + 1) % n]);
            let d_sq = (p.x - qx) * (p.x - qx) + (p.z - qz) * (p.z - qz);
            if d_sq < bsq {
                (bx, bz, bsq) = (qx, qz, d_sq);
            }
        }
        DVec3::new(bx, self.height_at_xz(bx, bz), bz)
    }

    pub fn portal_to(&self, neighbor_poly: usize) -> Option<(DVec3, DVec3)> {
        let n = self.vertices.len();
        self.neighbors
            .iter()
            .position(|&nb| nb == Some(neighbor_poly))
            .map(|i| (self.vertices[(i + 1) % n], self.vertices[i]))
    }

    pub fn portal_midpoint_to(&self, neighbor_poly: usize) -> Option<DVec3> {
        self.portal_to(neighbor_poly).map(|(l, r)| 0.5 * (l + r))
    }

    pub fn edge_inward_normal_xz(&self, edge_idx: usize) -> Option<(f64, f64)> {
        let n = self.vertices.len();
        let (a, b) = (self.vertices.get(edge_idx)?, self.vertices.get((edge_idx + 1) % n)?);
        let (ex, ez) = (b.x - a.x, b.z - a.z);
        let len = libm::sqrt(ex * ex + ez * ez);
        (len > 1e-12).then(|| (ez / len, -ex / len))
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
    pub width: f64,
    pub speed_multiplier: f64,
    pub clearance_height: f64,
    pub bidirectional: bool,
    pub cost_multiplier: f64,
}

impl OffMeshLink {
    pub fn span_length(&self) -> f64 {
        vec3_len(self.end_pos - self.start_pos)
    }
}

/// Dynamic portal connecting two separate [`NavMesh`] frames when within span, vertical, and speed limits.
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
    pub max_span_m: f64,
    pub max_vertical_diff_m: f64,
    pub max_relative_speed_mps: f64,
    pub width: f64,
    pub speed_multiplier: f64,
    pub clearance_height: f64,
    pub bidirectional: bool,
    pub cost_multiplier: f64,
}

impl DynamicBridge {
    pub fn validate(&self) -> Result<(), NavError> {
        let err = |reason: String| NavError::InvalidDynamicBridge { bridge: self.id, reason };
        if self.frame_a == self.frame_b {
            return Err(err("frame_a and frame_b must be distinct".into()));
        }
        if !self.local_pos_a.is_finite() || !self.local_pos_b.is_finite() {
            return Err(err("endpoint positions must be finite".into()));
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
                return Err(err(format!("{name} must be finite and > 0, got {val}")));
            }
        }
        Ok(())
    }

    pub fn is_active(&self, pose_a: &FramePose, pose_b: &FramePose) -> bool {
        let (wa, wb) = (pose_a.point_to_world(self.local_pos_a), pose_b.point_to_world(self.local_pos_b));
        vec3_len(wb - wa) <= self.max_span_m
            && libm::fabs(wb.y - wa.y) <= self.max_vertical_diff_m
            && vec3_len(
                pose_b.world_velocity_at_local(self.local_pos_b, DVec3::ZERO)
                    - pose_a.world_velocity_at_local(self.local_pos_a, DVec3::ZERO),
            ) <= self.max_relative_speed_mps
    }

    pub fn world_span(&self, pose_a: &FramePose, pose_b: &FramePose) -> f64 {
        vec3_len(pose_b.point_to_world(self.local_pos_b) - pose_a.point_to_world(self.local_pos_a))
    }

    pub fn from_ron(ron_str: &str) -> Result<Self, NavError> {
        let b: Self = ron::from_str(ron_str)?;
        b.validate()?;
        Ok(b)
    }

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
    pub fn new(frame_id: FrameId, name: impl Into<String>) -> Self {
        Self {
            frame_id,
            name: name.into(),
            polygons: Vec::new(),
            off_mesh_links: Vec::new(),
            default_surface_condition: SurfaceCondition::DRY,
        }
    }

    pub fn from_ron(ron_str: &str) -> Result<Self, NavError> {
        let m: Self = ron::from_str(ron_str)?;
        m.validate()?;
        Ok(m)
    }

    pub fn to_ron(&self) -> Result<String, NavError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    pub fn auto_link_neighbors(&mut self, tolerance: f64) {
        for p in &mut self.polygons {
            p.neighbors.clear();
            p.neighbors.resize(p.vertices.len(), None);
        }
        if !tolerance.is_finite() || tolerance < 0.0 {
            return;
        }
        let (n, tol_sq) = (self.polygons.len(), tolerance * tolerance);
        for i in 0..n {
            let ni = self.polygons[i].vertices.len();
            for j in (i + 1)..n {
                let nj = self.polygons[j].vertices.len();
                'edge: for ei in 0..ni {
                    let (a0, a1) = (self.polygons[i].vertices[ei], self.polygons[i].vertices[(ei + 1) % ni]);
                    for ej in 0..nj {
                        let (b0, b1) = (self.polygons[j].vertices[ej], self.polygons[j].vertices[(ej + 1) % nj]);
                        if (a0 - b1).length_squared() <= tol_sq && (a1 - b0).length_squared() <= tol_sq {
                            (self.polygons[i].neighbors[ei], self.polygons[j].neighbors[ej]) = (Some(j), Some(i));
                            break 'edge;
                        }
                    }
                }
            }
        }
    }

    pub fn validate(&self) -> Result<(), NavError> {
        self.default_surface_condition.validate()?;
        if self.polygons.is_empty() {
            return Err(NavError::invalid_config("NavMesh.polygons", "must contain at least one polygon"));
        }
        let n_polys = self.polygons.len();
        let degen = |poly, reason: String| NavError::DegeneratePolygon { poly, reason };

        for (pi, p) in self.polygons.iter().enumerate() {
            let nv = p.vertices.len();
            if nv < 3 {
                return Err(degen(pi, format!("only {nv} vertices (< 3)")));
            }
            if p.neighbors.len() != nv {
                return Err(degen(pi, format!("neighbors ({}) != vertices ({nv})", p.neighbors.len())));
            }
            check_pos(&format!("polygons[{pi}].cost_multiplier"), p.cost_multiplier)?;
            check_pos(&format!("polygons[{pi}].clearance_height"), p.clearance_height)?;
            for (vi, v) in p.vertices.iter().enumerate() {
                if !v.is_finite() {
                    return Err(NavError::NonFiniteVertex { poly: pi, vertex: vi });
                }
            }
            for vi in 0..nv {
                let (prev, curr, next) = (p.vertices[(vi + nv - 1) % nv], p.vertices[vi], p.vertices[(vi + 1) % nv]);
                let elen = vec3_len(next - curr);
                if elen < MIN_EDGE_LEN {
                    return Err(degen(pi, format!("edge {vi} length {elen} < {MIN_EDGE_LEN}")));
                }
                let turn = tri_area2_xz(prev, curr, next);
                if !turn.is_finite() || turn <= 1e-8 {
                    return Err(NavError::NonConvexPolygon { poly: pi, vertex: vi });
                }
            }
            let (area, normal, c) = (p.area(), p.normal(), p.centroid());
            if !area.is_finite() || area < MIN_POLY_AREA {
                return Err(degen(pi, format!("area {area} < {MIN_POLY_AREA}")));
            }
            if !normal.is_finite() || normal.y < MIN_LOCAL_NORMAL_Y {
                return Err(degen(pi, format!("normal.y = {} < {MIN_LOCAL_NORMAL_Y}", normal.y)));
            }
            for (vi, &v) in p.vertices.iter().enumerate() {
                let dev = libm::fabs((v - c).dot(normal));
                if dev > MAX_NON_PLANARITY {
                    return Err(degen(pi, format!("vertex {vi} non-planar by {dev:.5} m")));
                }
            }
        }

        for (pi, p) in self.polygons.iter().enumerate() {
            let nv = p.vertices.len();
            for (ei, &nb_opt) in p.neighbors.iter().enumerate() {
                let Some(nb) = nb_opt else { continue };
                let bad_nb = |reason: String| NavError::InvalidNeighbor { poly: pi, edge: ei, neighbor: nb, reason };
                if nb >= n_polys || nb == pi {
                    return Err(bad_nb(if nb == pi {
                        "self-neighbor".into()
                    } else {
                        format!("out of bounds ({n_polys})")
                    }));
                }
                let (a0, a1) = (p.vertices[ei], p.vertices[(ei + 1) % nv]);
                let nb_p = &self.polygons[nb];
                let nb_nv = nb_p.vertices.len();
                let recip = nb_p.neighbors.iter().enumerate().any(|(j, &rev)| {
                    rev == Some(pi)
                        && vec3_len(a0 - nb_p.vertices[(j + 1) % nb_nv]) <= 1e-2
                        && vec3_len(a1 - nb_p.vertices[j]) <= 1e-2
                });
                if !recip {
                    return Err(bad_nb("non-reciprocal shared portal edge".into()));
                }
            }
        }

        let mut seen = BTreeSet::new();
        for (li, l) in self.off_mesh_links.iter().enumerate() {
            let err = |reason: String| NavError::InvalidOffMeshLink { link: li, reason };
            if !seen.insert(l.id) {
                return Err(err(format!("duplicate off-mesh link id {}", l.id)));
            }
            if l.start_poly >= n_polys || l.end_poly >= n_polys {
                return Err(err("poly out of bounds".into()));
            }
            if !l.start_pos.is_finite() || !l.end_pos.is_finite() {
                return Err(err("endpoints must be finite".into()));
            }
            for (name, val) in [
                ("width", l.width),
                ("speed_multiplier", l.speed_multiplier),
                ("clearance_height", l.clearance_height),
                ("cost_multiplier", l.cost_multiplier),
            ] {
                if !val.is_finite() || val <= 0.0 {
                    return Err(err(format!("{name} must be finite and > 0, got {val}")));
                }
            }
            for (lbl, pi, pos) in [("start_pos", l.start_poly, l.start_pos), ("end_pos", l.end_poly, l.end_pos)] {
                let d = vec3_len(pos - self.polygons[pi].closest_point_3d(pos));
                if d > MAX_LINK_DETACH_M {
                    return Err(err(format!("{lbl} detached by {d:.3} m")));
                }
            }
        }
        Ok(())
    }

    pub fn locate_point_local(&self, local_pos: DVec3, vertical_tol: f64) -> Option<(usize, DVec3)> {
        if !local_pos.is_finite() || !vertical_tol.is_finite() || vertical_tol < 0.0 {
            return None;
        }
        let mut best: Option<(usize, f64, DVec3)> = None;
        for (pi, poly) in self.polygons.iter().enumerate() {
            if !poly.contains_xz(local_pos, 1e-6) {
                continue;
            }
            let y = poly.height_at_xz(local_pos.x, local_pos.z);
            let dy = libm::fabs(local_pos.y - y);
            if dy <= vertical_tol && best.is_none_or(|(_, bdy, _)| dy < bdy) {
                best = Some((pi, dy, DVec3::new(local_pos.x, y, local_pos.z)));
            }
        }
        best.map(|(pi, _, s)| (pi, s))
    }

    pub fn nearest_poly_local(&self, local_pos: DVec3, max_dist: f64) -> Option<(usize, DVec3)> {
        if !local_pos.is_finite() || !max_dist.is_finite() || max_dist < 0.0 {
            return None;
        }
        let max_sq = max_dist * max_dist;
        let mut best: Option<(usize, f64, DVec3)> = None;
        for (pi, poly) in self.polygons.iter().enumerate() {
            let q = poly.closest_point_3d(local_pos);
            let d_sq = (local_pos - q).length_squared();
            if d_sq <= max_sq && best.is_none_or(|(_, bsq, _)| d_sq < bsq) {
                best = Some((pi, d_sq, q));
            }
        }
        best.map(|(pi, _, q)| (pi, q))
    }
}

/// A validated navigation mesh together with its dynamic world-space pose and surface condition.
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
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NavWorld {
    frames: BTreeMap<FrameId, NavFrame>,
    bridges: BTreeMap<u64, DynamicBridge>,
}

impl NavWorld {
    pub fn new() -> Self {
        Self::default()
    }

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

    pub fn set_frame_pose(&mut self, frame_id: FrameId, pose: FramePose) -> Result<(), NavError> {
        pose.validate()?;
        self.frames.get_mut(&frame_id).ok_or(NavError::UnknownFrame(frame_id.0))?.pose = pose;
        Ok(())
    }

    pub fn set_frame_surface_condition(
        &mut self,
        frame_id: FrameId,
        condition: SurfaceCondition,
    ) -> Result<(), NavError> {
        condition.validate()?;
        self.frames.get_mut(&frame_id).ok_or(NavError::UnknownFrame(frame_id.0))?.surface_condition = condition;
        Ok(())
    }

    pub fn add_dynamic_bridge(&mut self, bridge: DynamicBridge) -> Result<(), NavError> {
        bridge.validate()?;
        let err = |reason: String| NavError::InvalidDynamicBridge { bridge: bridge.id, reason };
        if self.bridges.contains_key(&bridge.id) {
            return Err(err(format!("duplicate bridge id {}", bridge.id)));
        }
        for (lbl, fid, pi, pos) in [
            ("a", bridge.frame_a, bridge.poly_a, bridge.local_pos_a),
            ("b", bridge.frame_b, bridge.poly_b, bridge.local_pos_b),
        ] {
            let f = self.frames.get(&fid).ok_or(NavError::UnknownFrame(fid.0))?;
            let poly = f.mesh.polygons.get(pi).ok_or_else(|| err(format!("poly_{lbl} ({pi}) out of bounds")))?;
            let d = vec3_len(pos - poly.closest_point_3d(pos));
            if d > MAX_LINK_DETACH_M {
                return Err(err(format!("local_pos_{lbl} detached by {d:.3} m")));
            }
        }
        self.bridges.insert(bridge.id, bridge);
        Ok(())
    }

    pub fn frame(&self, frame_id: FrameId) -> Option<&NavFrame> {
        self.frames.get(&frame_id)
    }

    pub fn frames(&self) -> impl Iterator<Item = (&FrameId, &NavFrame)> {
        self.frames.iter()
    }

    pub fn bridge(&self, bridge_id: u64) -> Option<&DynamicBridge> {
        self.bridges.get(&bridge_id)
    }

    pub fn bridges(&self) -> impl Iterator<Item = (&u64, &DynamicBridge)> {
        self.bridges.iter()
    }

    pub fn is_bridge_active(&self, bridge_id: u64) -> bool {
        self.bridges.get(&bridge_id).is_some_and(|b| {
            self.frames
                .get(&b.frame_a)
                .zip(self.frames.get(&b.frame_b))
                .is_some_and(|(fa, fb)| b.is_active(&fa.pose, &fb.pose))
        })
    }

    pub fn locate_local(&self, frame_id: FrameId, local_pos: DVec3, max_dist: f64) -> Option<NavLocation> {
        if !local_pos.is_finite() || !max_dist.is_finite() || max_dist < 0.0 {
            return None;
        }
        let f = self.frames.get(&frame_id)?;
        let (poly, snapped) = f
            .mesh
            .locate_point_local(local_pos, max_dist)
            .or_else(|| f.mesh.nearest_poly_local(local_pos, max_dist))?;
        Some(NavLocation { frame_id, poly, local_pos: snapped, world_pos: f.pose.point_to_world(snapped) })
    }

    pub fn locate_world(&self, world_pos: DVec3, max_dist: f64) -> Option<NavLocation> {
        if !world_pos.is_finite() || !max_dist.is_finite() || max_dist < 0.0 {
            return None;
        }
        let max_sq = max_dist * max_dist;
        let mut best: Option<(f64, NavLocation)> = None;
        for (&frame_id, f) in &self.frames {
            let loc = f.pose.point_to_local(world_pos);
            if let Some((poly, sl)) =
                f.mesh.locate_point_local(loc, max_dist).or_else(|| f.mesh.nearest_poly_local(loc, max_dist))
            {
                let sw = f.pose.point_to_world(sl);
                let d_sq = (world_pos - sw).length_squared();
                if d_sq <= max_sq && best.is_none_or(|(bsq, _)| d_sq < bsq) {
                    best = Some((d_sq, NavLocation { frame_id, poly, local_pos: sl, world_pos: sw }));
                }
            }
        }
        best.map(|(_, loc)| loc)
    }

    pub fn point_to_world(&self, frame_id: FrameId, local_pos: DVec3) -> Option<DVec3> {
        self.frames.get(&frame_id).map(|f| f.pose.point_to_world(local_pos))
    }
}
