//! Non-inertial Zero-Moment Point (ZMP), Capture Point (Pratt et al. 2006), and Coulomb slip balance.

use crate::error::{BiomechError, check_non_negative, check_positive, check_range, check_vec3_finite};
use crate::math::{vec2_len, vec3_len, vec3_normalize_or_zero};
use crate::skeleton::{BoneId, SkeletonSpec, WorldTransforms};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

/// Reference Coulomb static friction coefficients (`mu`).
pub struct SurfaceFriction;
impl SurfaceFriction {
    pub const DRY_OAK: f64 = 0.62;
    pub const WET_OAK: f64 = 0.32;
    pub const ICY_DECK: f64 = 0.09;
    pub const DRY_STONE: f64 = 0.70;
    pub const WET_STONE: f64 = 0.40;
    pub const MUD: f64 = 0.25;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FootSide {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FallReason {
    Airborne,
    UnrecoverableCapturePoint,
    ExtremeSlope,
    NoFootContact,
}

/// Instantaneous kinematic and frictional description of the supporting surface.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceSupport {
    pub plane_point: DVec3,
    pub normal: DVec3,
    pub surface_velocity: DVec3,
    pub surface_acceleration: DVec3,
    pub friction_mu: f64,
}

impl SurfaceSupport {
    pub fn flat_ground(friction_mu: f64) -> Self {
        Self::moving_deck(DVec3::ZERO, DVec3::Y, DVec3::ZERO, DVec3::ZERO, friction_mu)
    }
    /// Stationary sloped plane: `roll_rad > 0` tilts down toward `+X`; `pitch_rad > 0` toward `-Z`.
    pub fn sloped(pitch_rad: f64, roll_rad: f64, friction_mu: f64) -> Self {
        let ((sr, cr), (sp, cp)) = (libm::sincos(roll_rad), libm::sincos(pitch_rad));
        Self::moving_deck(DVec3::ZERO, DVec3::new(sr, cr * cp, -cr * sp), DVec3::ZERO, DVec3::ZERO, friction_mu)
    }
    pub fn moving_deck(
        plane_point: DVec3,
        normal: DVec3,
        surface_velocity: DVec3,
        surface_acceleration: DVec3,
        friction_mu: f64,
    ) -> Self {
        Self {
            plane_point,
            normal: vec3_normalize_or_zero(normal),
            surface_velocity,
            surface_acceleration,
            friction_mu,
        }
    }
    pub fn from_ron(source: &str) -> Result<Self, BiomechError> {
        let mut s: Self = ron::from_str(source)?;
        s.validate()?;
        s.normal = vec3_normalize_or_zero(s.normal);
        Ok(s)
    }
    pub fn to_ron(&self) -> Result<String, BiomechError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
    pub fn validate(&self) -> Result<(), BiomechError> {
        check_vec3_finite("surface.plane_point", self.plane_point)?;
        check_vec3_finite("surface.normal", self.normal)?;
        if vec3_len(self.normal) < 1e-6 {
            return Err(BiomechError::InvalidParameter {
                field: "surface.normal",
                reason: "normal vector must be non-zero".into(),
            });
        }
        check_vec3_finite("surface.surface_velocity", self.surface_velocity)?;
        check_vec3_finite("surface.surface_acceleration", self.surface_acceleration)?;
        check_non_negative("surface.friction_mu", self.friction_mu)
    }
}

/// Foot contact geometry defining the character's support polygon.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FootSupport {
    pub left_foot_world: DVec3,
    pub right_foot_world: DVec3,
    pub left_grounded: bool,
    pub right_grounded: bool,
    pub foot_half_length_m: f64,
    pub foot_half_width_m: f64,
    pub facing_world: DVec3,
}

impl FootSupport {
    pub fn from_transforms(
        spec: &SkeletonSpec,
        transforms: &WorldTransforms,
        left_grounded: bool,
        right_grounded: bool,
    ) -> Self {
        let (lf, rf, pelvis) =
            (transforms.get(BoneId::LeftFoot), transforms.get(BoneId::RightFoot), transforms.get(BoneId::Pelvis));
        let foot_len = spec.segment(BoneId::LeftFoot).length_m;
        let sole_local = DVec3::new(0.0, -0.039 * spec.height_m, -0.25 * foot_len);
        let fwd = vec3_normalize_or_zero(pelvis.rotation * (-DVec3::Z));
        Self {
            left_foot_world: lf.joint_pos + lf.rotation * sole_local,
            right_foot_world: rf.joint_pos + rf.rotation * sole_local,
            left_grounded,
            right_grounded,
            foot_half_length_m: 0.5 * foot_len,
            foot_half_width_m: 0.0285 * spec.height_m,
            facing_world: if fwd.length_squared() > 0.5 { fwd } else { -DVec3::Z },
        }
    }
    pub fn stance_center(&self) -> DVec3 {
        match (self.left_grounded, self.right_grounded) {
            (true, false) => self.left_foot_world,
            (false, true) => self.right_foot_world,
            _ => 0.5 * (self.left_foot_world + self.right_foot_world),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BalanceState {
    pub com_world: DVec3,
    pub com_velocity_world: DVec3,
    pub com_accel_rel: DVec3,
    pub feet: FootSupport,
}

impl BalanceState {
    pub fn from_transforms(
        spec: &SkeletonSpec,
        transforms: &WorldTransforms,
        left_grounded: bool,
        right_grounded: bool,
    ) -> Self {
        let com = crate::skeleton::whole_body_com(spec, transforms);
        let feet = FootSupport::from_transforms(spec, transforms, left_grounded, right_grounded);
        Self { com_world: com.position, com_velocity_world: com.velocity, com_accel_rel: DVec3::ZERO, feet }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StanceMode {
    Stable,
    Bracing { traction_utilization: f64 },
    RecoveryStep { foot: FootSide, target_world_pos: DVec3, urgency: f64 },
    Slipping { slip_accel: DVec3, traction_ratio: f64 },
    FallingRagdoll { motor_gain_scale: f64, reason: FallReason },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BalanceCommand {
    pub mode: StanceMode,
    pub com_world: DVec3,
    pub zmp_world: DVec3,
    pub capture_point_world: DVec3,
    pub effective_gravity: DVec3,
    pub effective_slope_rad: f64,
    pub traction_ratio: f64,
    pub support_margin_m: f64,
    pub recommended_knee_bend_rad: f64,
    pub recommended_torso_counter_lean: DVec3,
    pub motor_gain_scale: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BalanceController {
    pub brace_margin_m: f64,
    pub brace_traction_fraction: f64,
    pub max_step_reach_m: f64,
    pub step_overshoot_m: f64,
    pub max_recoverable_slope_rad: f64,
    pub ragdoll_motor_gain_scale: f64,
}

impl Default for BalanceController {
    fn default() -> Self {
        Self {
            brace_margin_m: 0.045,
            brace_traction_fraction: 0.70,
            max_step_reach_m: 0.85,
            step_overshoot_m: 0.08,
            max_recoverable_slope_rad: 0.72,
            ragdoll_motor_gain_scale: 0.15,
        }
    }
}

impl BalanceController {
    pub fn from_ron(source: &str) -> Result<Self, BiomechError> {
        let ctrl: Self = ron::from_str(source)?;
        ctrl.validate()?;
        Ok(ctrl)
    }
    pub fn to_ron(&self) -> Result<String, BiomechError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
    pub fn validate(&self) -> Result<(), BiomechError> {
        check_non_negative("balance.brace_margin_m", self.brace_margin_m)?;
        check_range("balance.brace_traction_fraction", self.brace_traction_fraction, 0.05, 0.99)?;
        check_positive("balance.max_step_reach_m", self.max_step_reach_m)?;
        check_non_negative("balance.step_overshoot_m", self.step_overshoot_m)?;
        check_range("balance.max_recoverable_slope_rad", self.max_recoverable_slope_rad, 0.05, FRAC_PI_2)?;
        check_range("balance.ragdoll_motor_gain_scale", self.ragdoll_motor_gain_scale, 0.0, 1.0)
    }

    pub fn evaluate(&self, state: &BalanceState, support: &SurfaceSupport, gravity_mag: f64) -> BalanceCommand {
        let n = vec3_normalize_or_zero(support.normal);
        let n = if n.length_squared() > 0.5 { n } else { DVec3::Y };
        let g_eff = DVec3::new(0.0, -gravity_mag, 0.0) - support.surface_acceleration;
        let fall = |zmp, cp, slope, tr, margin, reason| BalanceCommand {
            mode: StanceMode::FallingRagdoll { motor_gain_scale: self.ragdoll_motor_gain_scale, reason },
            com_world: if state.com_world.is_finite() { state.com_world } else { DVec3::ZERO },
            zmp_world: zmp,
            capture_point_world: cp,
            effective_gravity: if g_eff.is_finite() { g_eff } else { DVec3::ZERO },
            effective_slope_rad: slope,
            traction_ratio: tr,
            support_margin_m: margin,
            recommended_knee_bend_rad: 0.35,
            recommended_torso_counter_lean: DVec3::ZERO,
            motor_gain_scale: self.ragdoll_motor_gain_scale,
        };

        let feet_finite = (!state.feet.left_grounded || state.feet.left_foot_world.is_finite())
            && (!state.feet.right_grounded || state.feet.right_foot_world.is_finite());
        if !state.feet.left_grounded && !state.feet.right_grounded || !feet_finite {
            return fall(DVec3::ZERO, DVec3::ZERO, 0.0, 0.0, -1.0, FallReason::NoFootContact);
        }
        if !gravity_mag.is_finite()
            || !support.surface_acceleration.is_finite()
            || !support.plane_point.is_finite()
            || !state.com_world.is_finite()
            || !state.com_velocity_world.is_finite()
            || !support.surface_velocity.is_finite()
            || !state.com_accel_rel.is_finite()
        {
            return fall(DVec3::ZERO, DVec3::ZERO, FRAC_PI_2, f64::INFINITY, -1.0, FallReason::Airborne);
        }
        let g_n = -g_eff.dot(n);
        let stance_on_plane = project_onto_plane(state.feet.stance_center(), support.plane_point, n);
        if !g_n.is_finite() || g_n <= 0.1 {
            return fall(stance_on_plane, stance_on_plane, FRAC_PI_2, f64::INFINITY, -1.0, FallReason::Airborne);
        }
        if !support.friction_mu.is_finite() {
            return fall(stance_on_plane, stance_on_plane, FRAC_PI_2, f64::INFINITY, -1.0, FallReason::ExtremeSlope);
        }
        let mu = support.friction_mu.max(0.0);
        let g_t = g_eff + n * g_n;
        let slope = libm::atan2(vec3_len(g_t), g_n);
        let h_com = (state.com_world - support.plane_point).dot(n).max(0.08);
        let com_proj = state.com_world - n * h_com;
        let a_rel_t = state.com_accel_rel - n * state.com_accel_rel.dot(n);
        let v_rel = state.com_velocity_world - support.surface_velocity;
        let v_t = v_rel - n * v_rel.dot(n);

        let zmp_static = com_proj + g_t * (h_com / g_n);
        let zmp = zmp_static - a_rel_t * (h_com / g_n);
        let cp = zmp_static + v_t / libm::sqrt(g_n / h_com);
        let demand = g_t - a_rel_t;
        let demand_mag = vec3_len(demand);
        let tr = demand_mag / g_n;

        let (e_right, e_fwd) = surface_basis(n, state.feet.facing_world);
        let (hull, hull_len) = build_support_polygon(&state.feet, stance_on_plane, n, e_right, e_fwd);
        let cp_rel = cp - stance_on_plane;
        let cp_2d = DVec2::new(cp_rel.dot(e_right), cp_rel.dot(e_fwd));
        let margin = signed_distance_to_convex_polygon(cp_2d, &hull[..hull_len]);
        let cp_dist = vec2_len(cp_2d);
        if !margin.is_finite() || !cp_dist.is_finite() {
            return fall(zmp, cp, slope, tr, -1.0, FallReason::UnrecoverableCapturePoint);
        }

        let u_eff = vec3_normalize_or_zero(-g_eff);
        let lean_r = libm::atan2(u_eff.dot(e_right), u_eff.dot(n)).clamp(-0.48, 0.48);
        let lean_f = libm::atan2(u_eff.dot(e_fwd), u_eff.dot(n)).clamp(-0.48, 0.48);
        let counter_lean = DVec3::new(-lean_f, 0.0, -lean_r);

        let util = if mu > 1e-9 {
            tr / mu
        } else if demand_mag <= 1e-12 {
            0.0
        } else {
            f64::INFINITY
        };
        let base_knee = ((slope / 0.45).clamp(0.0, 1.0) * 0.30
            + ((util - 0.50).max(0.0) / 0.50).clamp(0.0, 1.0) * 0.25
            + ((self.brace_margin_m - margin).max(0.0) / 0.15).clamp(0.0, 1.0) * 0.25)
            .clamp(0.0, 0.65);

        let (mode, knee, motor_gain_scale) = if tr > mu {
            if slope > self.max_recoverable_slope_rad || cp_dist > self.max_step_reach_m * 1.35 {
                return fall(zmp, cp, slope, tr, margin, FallReason::ExtremeSlope);
            }
            let dir = if demand_mag > 1e-12 { demand / demand_mag } else { DVec3::ZERO };
            let slip_accel = dir * (demand_mag - mu * g_n).max(0.0);
            (StanceMode::Slipping { slip_accel, traction_ratio: tr }, base_knee.max(0.35), 0.70)
        } else if slope > self.max_recoverable_slope_rad {
            return fall(zmp, cp, slope, tr, margin, FallReason::ExtremeSlope);
        } else if margin < 0.0 {
            if cp_dist > self.max_step_reach_m {
                return fall(zmp, cp, slope, tr, margin, FallReason::UnrecoverableCapturePoint);
            }
            let offset = cp + vec3_normalize_or_zero(cp_rel) * self.step_overshoot_m - stance_on_plane;
            let dist = vec3_len(offset);
            let target_world_pos = stance_on_plane
                + if dist > self.max_step_reach_m { offset * (self.max_step_reach_m / dist) } else { offset };
            let foot = if cp_2d.x >= 0.0 { FootSide::Right } else { FootSide::Left };
            let urgency = ((-margin) / (self.max_step_reach_m * 0.5)).clamp(0.0, 1.0);
            (StanceMode::RecoveryStep { foot, target_world_pos, urgency }, base_knee.max(0.22), 0.95)
        } else if margin < self.brace_margin_m || util >= self.brace_traction_fraction {
            (StanceMode::Bracing { traction_utilization: util }, base_knee, 1.0)
        } else {
            (StanceMode::Stable, base_knee, 1.0)
        };

        BalanceCommand {
            mode,
            com_world: state.com_world,
            zmp_world: zmp,
            capture_point_world: cp,
            effective_gravity: g_eff,
            effective_slope_rad: slope,
            traction_ratio: tr,
            support_margin_m: margin,
            recommended_knee_bend_rad: knee,
            recommended_torso_counter_lean: counter_lean,
            motor_gain_scale,
        }
    }
}

#[inline]
fn project_onto_plane(point: DVec3, plane_point: DVec3, unit_normal: DVec3) -> DVec3 {
    point - unit_normal * (point - plane_point).dot(unit_normal)
}

fn surface_basis(n: DVec3, facing_hint: DVec3) -> (DVec3, DVec3) {
    let proj = |v: DVec3| v - n * v.dot(n);
    let mut fwd = proj(facing_hint);
    if fwd.length_squared() < 1e-8 {
        fwd = proj(-DVec3::Z);
    }
    if fwd.length_squared() < 1e-8 {
        fwd = proj(DVec3::X);
    }
    let e_fwd = vec3_normalize_or_zero(fwd);
    (vec3_normalize_or_zero(e_fwd.cross(n)), e_fwd)
}

fn build_support_polygon(
    feet: &FootSupport,
    origin: DVec3,
    n: DVec3,
    e_right: DVec3,
    e_fwd: DVec3,
) -> ([DVec2; 8], usize) {
    let (mut pts, mut count) = ([DVec2::ZERO; 8], 0usize);
    let (hw, hl) = (feet.foot_half_width_m.max(0.01), feet.foot_half_length_m.max(0.01));
    let mut add = |foot: DVec3| {
        let p = project_onto_plane(foot, origin, n) - origin;
        let c = DVec2::new(p.dot(e_right), p.dot(e_fwd));
        for corner in [
            DVec2::new(c.x - hw, c.y - hl),
            DVec2::new(c.x + hw, c.y - hl),
            DVec2::new(c.x + hw, c.y + hl),
            DVec2::new(c.x - hw, c.y + hl),
        ] {
            pts[count] = corner;
            count += 1;
        }
    };
    if feet.left_grounded {
        add(feet.left_foot_world);
    }
    if feet.right_grounded {
        add(feet.right_foot_world);
    }
    convex_hull_ccw(&mut pts[..count])
}

fn convex_hull_ccw(pts: &mut [DVec2]) -> ([DVec2; 8], usize) {
    let n = pts.len();
    if n <= 2 {
        let mut out = [DVec2::ZERO; 8];
        out[..n].copy_from_slice(pts);
        return (out, n);
    }
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    let cross = |o: DVec2, a: DVec2, b: DVec2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let (mut lower, mut l, mut upper, mut u) = ([DVec2::ZERO; 8], 0usize, [DVec2::ZERO; 8], 0usize);
    for &p in pts.iter() {
        while l >= 2 && cross(lower[l - 2], lower[l - 1], p) <= 1e-12 {
            l -= 1;
        }
        lower[l] = p;
        l += 1;
    }
    for &p in pts.iter().rev() {
        while u >= 2 && cross(upper[u - 2], upper[u - 1], p) <= 1e-12 {
            u -= 1;
        }
        upper[u] = p;
        u += 1;
    }
    let (mut hull, mut k) = ([DVec2::ZERO; 8], 0usize);
    for &p in lower[..l.saturating_sub(1)].iter().chain(&upper[..u.saturating_sub(1)]) {
        if k < 8 {
            hull[k] = p;
            k += 1;
        }
    }
    (hull, k)
}

fn signed_distance_to_convex_polygon(p: DVec2, poly: &[DVec2]) -> f64 {
    let m = poly.len();
    if m < 3 {
        return if m == 0 { -1.0 } else { -vec2_len(p - poly[0]) };
    }
    let (mut inside, mut min_in, mut min_out) = (true, f64::INFINITY, f64::INFINITY);
    for i in 0..m {
        let (a, ab, ap) = (poly[i], poly[(i + 1) % m] - poly[i], p - poly[i]);
        let len_sq = ab.length_squared();
        if len_sq <= 1e-18 {
            continue;
        }
        let perp = (ab.x * ap.y - ab.y * ap.x) / libm::sqrt(len_sq);
        inside &= perp >= 0.0;
        min_in = min_in.min(perp);
        min_out = min_out.min(vec2_len(p - (a + ab * (ap.dot(ab) / len_sq).clamp(0.0, 1.0))));
    }
    if inside { min_in } else { -min_out }
}
