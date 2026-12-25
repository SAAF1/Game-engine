//! Zero-Moment Point (ZMP), Linear Inverted Pendulum Capture Point, and non-inertial
//! moving/tilting/wet surface balance controller.
//!
//! Generalizes **Vukobratović & Borovac (2004)** ZMP and **Pratt et al. (2006)** Capture Point
//! to accelerating, rolling, pitching, and heaving support frames (e.g. ships at sea) as well as
//! static sloped and low-friction terrain on land.

use crate::error::{BiomechError, check_non_negative, check_positive, check_range, check_vec3_finite};
use crate::math::{vec2_len, vec3_len, vec3_normalize_or_zero};
use crate::skeleton::{BoneId, SkeletonSpec, WorldTransforms};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

/// Reference Coulomb static friction coefficients (`mu`) for maritime and terrestrial surfaces.
pub struct SurfaceFriction;

impl SurfaceFriction {
    pub const DRY_OAK: f64 = 0.62;
    pub const WET_OAK: f64 = 0.32;
    pub const ICY_DECK: f64 = 0.09;
    pub const DRY_STONE: f64 = 0.70;
    pub const WET_STONE: f64 = 0.40;
    pub const MUD: f64 = 0.25;
}

/// Which foot is selected for a dynamic balance recovery step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FootSide {
    Left,
    Right,
}

/// Reason a character transitioned into active-ragdoll fall mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FallReason {
    /// Apparent normal acceleration dropped to or below zero (airborne / negative-G wave drop).
    Airborne,
    /// Capture Point exceeded maximum anatomical stepping reach.
    UnrecoverableCapturePoint,
    /// Apparent slope exceeded maximum recoverable stance angle.
    ExtremeSlope,
    /// Neither foot is in contact with the support surface.
    NoFootContact,
}

/// Instantaneous kinematic and frictional description of the supporting ground or ship deck.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceSupport {
    /// A world-space reference point lying on the support plane under the character (m).
    pub plane_point: DVec3,
    /// Unit outward normal of the support plane in world space (`+Y` for level ground).
    pub normal: DVec3,
    /// World-space linear velocity of the surface at the feet (m/s).
    pub surface_velocity: DVec3,
    /// World-space linear acceleration of the surface at the feet (m/s²; includes heave/sway/surge).
    pub surface_acceleration: DVec3,
    /// Static Coulomb friction coefficient `mu` (`>= 0`).
    pub friction_mu: f64,
}

impl SurfaceSupport {
    /// Calm, level, stationary ground at `y = 0` with friction `friction_mu`.
    pub fn flat_ground(friction_mu: f64) -> Self {
        Self {
            plane_point: DVec3::ZERO,
            normal: DVec3::Y,
            surface_velocity: DVec3::ZERO,
            surface_acceleration: DVec3::ZERO,
            friction_mu,
        }
    }

    /// Stationary sloped plane passing through the origin.
    ///
    /// - `roll_rad > 0` tilts the surface down toward `+X` (right is downhill).
    /// - `pitch_rad > 0` tilts the surface down toward `-Z` (forward is downhill).
    pub fn sloped(pitch_rad: f64, roll_rad: f64, friction_mu: f64) -> Self {
        let (sr, cr) = libm::sincos(roll_rad);
        let (sp, cp) = libm::sincos(pitch_rad);
        // Start with +Y, tilt by roll around -Z -> (sin(r), cos(r), 0), then pitch around -X.
        let nx = sr;
        let ny = cr * cp;
        let nz = -cr * sp;
        let normal = vec3_normalize_or_zero(DVec3::new(nx, ny, nz));
        Self {
            plane_point: DVec3::ZERO,
            normal,
            surface_velocity: DVec3::ZERO,
            surface_acceleration: DVec3::ZERO,
            friction_mu,
        }
    }

    /// Moving, tilting, and accelerating deck or platform support state.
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

    /// Parses and validates a `SurfaceSupport` from RON text.
    pub fn from_ron(source: &str) -> Result<Self, BiomechError> {
        let mut s: Self = ron::from_str(source)?;
        s.validate()?;
        s.normal = vec3_normalize_or_zero(s.normal);
        Ok(s)
    }

    /// Serializes this `SurfaceSupport` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, BiomechError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates all parameters of the support surface.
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
        check_non_negative("surface.friction_mu", self.friction_mu)?;
        Ok(())
    }
}

/// Foot contact geometry defining the character's support polygon.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FootSupport {
    pub left_foot_world: DVec3,
    pub right_foot_world: DVec3,
    pub left_grounded: bool,
    pub right_grounded: bool,
    /// Half foot sole length along forward axis (m, default `0.133` m for 1.75 m adult).
    pub foot_half_length_m: f64,
    /// Half foot sole width along lateral axis (m, default `0.050` m).
    pub foot_half_width_m: f64,
    /// Character horizontal forward facing unit direction (default `-Z`).
    pub facing_world: DVec3,
}

impl FootSupport {
    /// Extracts foot sole positions and facing direction directly from skeleton FK transforms.
    pub fn from_transforms(
        spec: &SkeletonSpec,
        transforms: &WorldTransforms,
        left_grounded: bool,
        right_grounded: bool,
    ) -> Self {
        let lf = transforms.get(BoneId::LeftFoot);
        let rf = transforms.get(BoneId::RightFoot);
        let pelvis = transforms.get(BoneId::Pelvis);
        let ankle_h = 0.039 * spec.height_m;
        let foot_len = spec.segment(BoneId::LeftFoot).length_m;

        // Sole geometric center sits at `-ankle_h` vertically and `-0.25 * foot_len` forward
        // (anatomical 25% heel behind ankle malleolus, 75% forefoot/toes ahead).
        let sole_local = DVec3::new(0.0, -ankle_h, -0.25 * foot_len);
        let left_foot_world = lf.joint_pos + lf.rotation * sole_local;
        let right_foot_world = rf.joint_pos + rf.rotation * sole_local;
        let facing_world = vec3_normalize_or_zero(pelvis.rotation * (-DVec3::Z));

        Self {
            left_foot_world,
            right_foot_world,
            left_grounded,
            right_grounded,
            foot_half_length_m: 0.5 * foot_len,
            foot_half_width_m: 0.0285 * spec.height_m,
            facing_world: if facing_world.length_squared() > 0.5 { facing_world } else { -DVec3::Z },
        }
    }

    /// Midpoint of grounded feet (or midpoint of both feet if airborne).
    pub fn stance_center(&self) -> DVec3 {
        match (self.left_grounded, self.right_grounded) {
            (true, true) => 0.5 * (self.left_foot_world + self.right_foot_world),
            (true, false) => self.left_foot_world,
            (false, true) => self.right_foot_world,
            (false, false) => 0.5 * (self.left_foot_world + self.right_foot_world),
        }
    }
}

/// Instantaneous kinematic state evaluated by [`BalanceController`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BalanceState {
    pub com_world: DVec3,
    pub com_velocity_world: DVec3,
    /// Relative CoM linear acceleration with respect to the surface frame (m/s²; usually zero in quiet stance).
    pub com_accel_rel: DVec3,
    pub feet: FootSupport,
}

impl BalanceState {
    /// Builds a `BalanceState` directly from skeleton FK transforms.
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

/// High-level biomechanical stance classification emitted each step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StanceMode {
    /// Capture Point sits comfortably within support polygon and traction is well below `mu`.
    Stable,
    /// Near the support polygon edge or nearing friction limits (`traction >= brace_traction_fraction * mu`).
    Bracing { traction_utilization: f64 },
    /// Capture Point exited the support polygon; step the indicated foot to `target_world_pos` to arrest fall.
    RecoveryStep { foot: FootSide, target_world_pos: DVec3, urgency: f64 },
    /// Required tangential traction exceeded Coulomb `mu`; feet lose static grip and accelerate downhill.
    Slipping { slip_accel: DVec3, traction_ratio: f64 },
    /// Unrecoverable perturbation or airborne state; scale down active-ragdoll PD gains for physical fall.
    FallingRagdoll { motor_gain_scale: f64, reason: FallReason },
}

/// Complete per-step biomechanical balance output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BalanceCommand {
    pub mode: StanceMode,
    pub com_world: DVec3,
    /// Static/dynamic Zero-Moment Point projected onto the support plane (world m).
    pub zmp_world: DVec3,
    /// Instantaneous Linear Inverted Pendulum Capture Point on the support plane (world m).
    pub capture_point_world: DVec3,
    /// Apparent gravity vector in the non-inertial support frame (`g - a_deck`), m/s².
    pub effective_gravity: DVec3,
    /// Effective angle between surface normal and apparent vertical (`atan2(|g_t|, g_n)`), rad.
    pub effective_slope_rad: f64,
    /// Required tangential-to-normal traction ratio `|F_t| / F_n`.
    pub traction_ratio: f64,
    /// Signed distance from Capture Point to the 2D support polygon (`> 0` inside, `< 0` outside), m.
    pub support_margin_m: f64,
    /// Recommended knee flexion angle to lower CoM and widen stability margin (rad, `>= 0`).
    pub recommended_knee_bend_rad: f64,
    /// Recommended lumbar/torso counter-lean Euler angles `(pitch_x, 0, roll_z)` to align with `effective_gravity` (rad).
    pub recommended_torso_counter_lean: DVec3,
    /// Recommended active-ragdoll PD motor gain scale (`1.0` nominal, lowered during `FallingRagdoll`).
    pub motor_gain_scale: f64,
}

/// Configurable, deterministic Capture Point + Coulomb slip balance controller.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BalanceController {
    /// Support polygon interior margin below which the character enters `Bracing` (m).
    pub brace_margin_m: f64,
    /// Fraction of Coulomb `mu` (`0..1`) above which the character enters `Bracing` (e.g. `0.70`).
    pub brace_traction_fraction: f64,
    /// Maximum distance from stance center to Capture Point recoverable by a single step (m).
    pub max_step_reach_m: f64,
    /// Extra distance past the Capture Point to place the recovery foot to arrest momentum (m).
    pub step_overshoot_m: f64,
    /// Effective slope angle above which upright recovery is impossible (rad).
    pub max_recoverable_slope_rad: f64,
    /// PD motor gain multiplier emitted during `FallingRagdoll` (`0..1`).
    pub ragdoll_motor_gain_scale: f64,
}

impl Default for BalanceController {
    fn default() -> Self {
        Self {
            brace_margin_m: 0.045,
            brace_traction_fraction: 0.70,
            max_step_reach_m: 0.85,
            step_overshoot_m: 0.08,
            max_recoverable_slope_rad: 0.72, // ~41.3 deg
            ragdoll_motor_gain_scale: 0.15,
        }
    }
}

impl BalanceController {
    /// Parses and validates a `BalanceController` from RON text.
    pub fn from_ron(source: &str) -> Result<Self, BiomechError> {
        let ctrl: Self = ron::from_str(source)?;
        ctrl.validate()?;
        Ok(ctrl)
    }

    /// Serializes this `BalanceController` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, BiomechError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates controller thresholds.
    pub fn validate(&self) -> Result<(), BiomechError> {
        check_non_negative("balance.brace_margin_m", self.brace_margin_m)?;
        check_range("balance.brace_traction_fraction", self.brace_traction_fraction, 0.05, 0.99)?;
        check_positive("balance.max_step_reach_m", self.max_step_reach_m)?;
        check_non_negative("balance.step_overshoot_m", self.step_overshoot_m)?;
        check_range("balance.max_recoverable_slope_rad", self.max_recoverable_slope_rad, 0.05, FRAC_PI_2)?;
        check_range("balance.ragdoll_motor_gain_scale", self.ragdoll_motor_gain_scale, 0.0, 1.0)?;
        Ok(())
    }

    /// Evaluates ZMP, Capture Point, slip onset, and recovery commands for one simulation step.
    pub fn evaluate(&self, state: &BalanceState, support: &SurfaceSupport, gravity_mag: f64) -> BalanceCommand {
        let n = vec3_normalize_or_zero(support.normal);
        let n = if n.length_squared() > 0.5 { n } else { DVec3::Y };

        let gravity_world = DVec3::new(0.0, -gravity_mag, 0.0);
        // Non-inertial effective gravity in the accelerating deck/surface frame.
        let g_eff = gravity_world - support.surface_acceleration;

        // Normal component pressing feet INTO the surface (`g_n > 0` when pressed onto deck).
        let g_n = -g_eff.dot(n);
        // Tangential apparent gravitational pull along the surface plane (points downhill / opposite accel).
        let g_t = g_eff + n * g_n;
        let g_t_mag = vec3_len(g_t);

        let stance_center = state.feet.stance_center();
        let stance_on_plane = project_point_onto_plane(stance_center, support.plane_point, n);

        // Check airborne / no-foot-contact / negative-G wave drop first.
        if !state.feet.left_grounded && !state.feet.right_grounded {
            return self.falling_command(
                state.com_world,
                stance_on_plane,
                stance_on_plane,
                g_eff,
                0.0,
                0.0,
                -1.0,
                FallReason::NoFootContact,
            );
        }
        if g_n <= 0.1 {
            return self.falling_command(
                state.com_world,
                stance_on_plane,
                stance_on_plane,
                g_eff,
                FRAC_PI_2,
                f64::INFINITY,
                -1.0,
                FallReason::Airborne,
            );
        }

        let effective_slope_rad = libm::atan2(g_t_mag, g_n);

        // CoM height perpendicular to the support plane.
        let h_com = (state.com_world - support.plane_point).dot(n).max(0.08);
        let com_proj = state.com_world - n * h_com;

        // Tangential relative CoM acceleration and velocity along the surface plane.
        let a_rel_t = state.com_accel_rel - n * state.com_accel_rel.dot(n);
        let v_rel = state.com_velocity_world - support.surface_velocity;
        let v_t = v_rel - n * v_rel.dot(n);

        // Exact Zero-Moment Point (ZMP) on the support plane:
        // Static gravitational/inertial line intersection + dynamic inertia shift.
        let zmp_static = com_proj + g_t * (h_com / g_n);
        let zmp_world = zmp_static - a_rel_t * (h_com / g_n);

        // Exact Linear Inverted Pendulum Capture Point (Pratt et al. 2006) in the support frame:
        // omega_0 = sqrt(g_n / h_com), x_cp = x_zmp_static + v_t / omega_0.
        let omega_0 = libm::sqrt(g_n / h_com);
        let capture_point_world = zmp_static + v_t / omega_0;

        // Exact Coulomb traction ratio required to prevent slipping: |g_t - a_rel_t| / g_n.
        let tangential_demand = g_t - a_rel_t;
        let demand_mag = vec3_len(tangential_demand);
        let traction_ratio = demand_mag / g_n;

        // Orthonormal tangent frame on the support plane aligned with character facing.
        let (e_right, e_fwd) = surface_basis(n, state.feet.facing_world);

        // Build 2D convex support polygon from grounded foot corners and measure Capture Point margin.
        let (hull, hull_len) = build_support_polygon(&state.feet, stance_on_plane, n, e_right, e_fwd);
        let cp_rel = capture_point_world - stance_on_plane;
        let cp_2d = DVec2::new(cp_rel.dot(e_right), cp_rel.dot(e_fwd));
        let support_margin_m = signed_distance_to_convex_polygon(cp_2d, &hull[..hull_len]);

        // Recommended torso counter-lean aligns trunk with apparent vertical `-g_eff`.
        let u_eff = vec3_normalize_or_zero(-g_eff);
        let lean_right = libm::atan2(u_eff.dot(e_right), u_eff.dot(n)).clamp(-0.48, 0.48);
        let lean_fwd = libm::atan2(u_eff.dot(e_fwd), u_eff.dot(n)).clamp(-0.48, 0.48);
        // Right-handed Y-up: negative X rotation leans spine forward (-Z), negative Z rotation leans right (+X).
        let recommended_torso_counter_lean = DVec3::new(-lean_fwd, 0.0, -lean_right);

        let traction_util =
            if support.friction_mu > 1e-9 { traction_ratio / support.friction_mu } else { f64::INFINITY };

        // Recommended knee bend lowers CoM on slopes, low-friction wet decks, or tight support margins.
        let slope_crouch = (effective_slope_rad / 0.45).clamp(0.0, 1.0) * 0.30;
        let traction_crouch = ((traction_util - 0.50).max(0.0) / 0.50).clamp(0.0, 1.0) * 0.25;
        let margin_crouch = if support_margin_m < self.brace_margin_m {
            ((self.brace_margin_m - support_margin_m) / 0.15).clamp(0.0, 1.0) * 0.25
        } else {
            0.0
        };
        let recommended_knee_bend_rad = (slope_crouch + traction_crouch + margin_crouch).clamp(0.0, 0.65);

        let cp_dist_from_stance = vec2_len(cp_2d);

        // 1. Check exact Coulomb slip onset first (`traction_ratio > mu`).
        if traction_ratio > support.friction_mu {
            let slip_dir = if demand_mag > 1e-12 { tangential_demand / demand_mag } else { DVec3::ZERO };
            let slip_accel_mag = (demand_mag - support.friction_mu * g_n).max(0.0);
            let slip_accel = slip_dir * slip_accel_mag;
            // If slope is also catastrophically steep or CP is wildly out of reach, fall into ragdoll.
            if effective_slope_rad > self.max_recoverable_slope_rad
                || cp_dist_from_stance > self.max_step_reach_m * 1.35
            {
                return self.falling_command(
                    state.com_world,
                    zmp_world,
                    capture_point_world,
                    g_eff,
                    effective_slope_rad,
                    traction_ratio,
                    support_margin_m,
                    FallReason::ExtremeSlope,
                );
            }
            return BalanceCommand {
                mode: StanceMode::Slipping { slip_accel, traction_ratio },
                com_world: state.com_world,
                zmp_world,
                capture_point_world,
                effective_gravity: g_eff,
                effective_slope_rad,
                traction_ratio,
                support_margin_m,
                recommended_knee_bend_rad: recommended_knee_bend_rad.max(0.35),
                recommended_torso_counter_lean,
                motor_gain_scale: 0.70,
            };
        }

        // 2. Check extreme slope beyond upright recoverability.
        if effective_slope_rad > self.max_recoverable_slope_rad {
            return self.falling_command(
                state.com_world,
                zmp_world,
                capture_point_world,
                g_eff,
                effective_slope_rad,
                traction_ratio,
                support_margin_m,
                FallReason::ExtremeSlope,
            );
        }

        // 3. Capture Point outside support polygon -> RecoveryStep or FallingRagdoll.
        if support_margin_m < 0.0 {
            if cp_dist_from_stance > self.max_step_reach_m {
                return self.falling_command(
                    state.com_world,
                    zmp_world,
                    capture_point_world,
                    g_eff,
                    effective_slope_rad,
                    traction_ratio,
                    support_margin_m,
                    FallReason::UnrecoverableCapturePoint,
                );
            }

            // Step slightly beyond the Capture Point along the destabilizing direction to arrest momentum.
            let step_dir_world = vec3_normalize_or_zero(cp_rel);
            let raw_target = capture_point_world + step_dir_world * self.step_overshoot_m;
            // Clamp target within anatomical max step reach around stance center.
            let target_offset = raw_target - stance_on_plane;
            let target_dist = vec3_len(target_offset);
            let target_world_pos = if target_dist > self.max_step_reach_m {
                stance_on_plane + target_offset * (self.max_step_reach_m / target_dist)
            } else {
                raw_target
            };

            // Choose the foot closer to the step direction (right foot steps right/downhill-right, left steps left).
            let foot = if cp_2d.x >= 0.0 { FootSide::Right } else { FootSide::Left };
            let urgency = ((-support_margin_m) / (self.max_step_reach_m * 0.5)).clamp(0.0, 1.0);

            return BalanceCommand {
                mode: StanceMode::RecoveryStep { foot, target_world_pos, urgency },
                com_world: state.com_world,
                zmp_world,
                capture_point_world,
                effective_gravity: g_eff,
                effective_slope_rad,
                traction_ratio,
                support_margin_m,
                recommended_knee_bend_rad: recommended_knee_bend_rad.max(0.22),
                recommended_torso_counter_lean,
                motor_gain_scale: 0.95,
            };
        }

        // 4. Inside support polygon: check whether near edge or near friction ceiling -> Bracing vs Stable.
        let mode = if support_margin_m < self.brace_margin_m || traction_util >= self.brace_traction_fraction {
            StanceMode::Bracing { traction_utilization: traction_util }
        } else {
            StanceMode::Stable
        };

        BalanceCommand {
            mode,
            com_world: state.com_world,
            zmp_world,
            capture_point_world,
            effective_gravity: g_eff,
            effective_slope_rad,
            traction_ratio,
            support_margin_m,
            recommended_knee_bend_rad,
            recommended_torso_counter_lean,
            motor_gain_scale: 1.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn falling_command(
        &self,
        com_world: DVec3,
        zmp_world: DVec3,
        capture_point_world: DVec3,
        effective_gravity: DVec3,
        effective_slope_rad: f64,
        traction_ratio: f64,
        support_margin_m: f64,
        reason: FallReason,
    ) -> BalanceCommand {
        BalanceCommand {
            mode: StanceMode::FallingRagdoll { motor_gain_scale: self.ragdoll_motor_gain_scale, reason },
            com_world,
            zmp_world,
            capture_point_world,
            effective_gravity,
            effective_slope_rad,
            traction_ratio,
            support_margin_m,
            recommended_knee_bend_rad: 0.35,
            recommended_torso_counter_lean: DVec3::ZERO,
            motor_gain_scale: self.ragdoll_motor_gain_scale,
        }
    }
}

/// Projects `point` orthogonally onto the plane `(plane_point, unit_normal)`.
#[inline]
fn project_point_onto_plane(point: DVec3, plane_point: DVec3, unit_normal: DVec3) -> DVec3 {
    point - unit_normal * (point - plane_point).dot(unit_normal)
}

/// Computes orthonormal `(right, forward)` basis vectors on the support plane with normal `n`.
fn surface_basis(n: DVec3, facing_hint: DVec3) -> (DVec3, DVec3) {
    let mut fwd = facing_hint - n * facing_hint.dot(n);
    if fwd.length_squared() < 1e-8 {
        fwd = (-DVec3::Z) - n * (-DVec3::Z).dot(n);
    }
    if fwd.length_squared() < 1e-8 {
        fwd = DVec3::X - n * DVec3::X.dot(n);
    }
    let e_fwd = vec3_normalize_or_zero(fwd);
    // Right-handed Y-up: forward (-Z) x up (+Y) = right (+X).
    let e_right = vec3_normalize_or_zero(e_fwd.cross(n));
    (e_right, e_fwd)
}

/// Builds the 2D convex hull (CCW, up to 8 vertices) of the grounded feet in deck tangent coordinates.
fn build_support_polygon(
    feet: &FootSupport,
    origin_on_plane: DVec3,
    n: DVec3,
    e_right: DVec3,
    e_fwd: DVec3,
) -> ([DVec2; 8], usize) {
    let mut pts = [DVec2::ZERO; 8];
    let mut count = 0usize;

    let mut add_foot = |foot_world: DVec3| {
        let p = project_point_onto_plane(foot_world, origin_on_plane, n) - origin_on_plane;
        let center = DVec2::new(p.dot(e_right), p.dot(e_fwd));
        let hw = feet.foot_half_width_m.max(0.01);
        let hl = feet.foot_half_length_m.max(0.01);
        let corners = [
            DVec2::new(center.x - hw, center.y - hl),
            DVec2::new(center.x + hw, center.y - hl),
            DVec2::new(center.x + hw, center.y + hl),
            DVec2::new(center.x - hw, center.y + hl),
        ];
        for c in corners {
            pts[count] = c;
            count += 1;
        }
    };

    if feet.left_grounded {
        add_foot(feet.left_foot_world);
    }
    if feet.right_grounded {
        add_foot(feet.right_foot_world);
    }

    convex_hull_ccw(&mut pts[..count])
}

/// Deterministic Andrew's monotone chain 2D convex hull on <= 8 points (zero heap allocations).
fn convex_hull_ccw(pts: &mut [DVec2]) -> ([DVec2; 8], usize) {
    let n = pts.len();
    if n <= 2 {
        let mut out = [DVec2::ZERO; 8];
        out[..n].copy_from_slice(pts);
        return (out, n);
    }

    // Lexicographical sort by (x, y) using total_cmp for determinism.
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));

    let cross = |o: DVec2, a: DVec2, b: DVec2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);

    let mut lower = [DVec2::ZERO; 8];
    let mut l = 0usize;
    for &p in pts.iter() {
        while l >= 2 && cross(lower[l - 2], lower[l - 1], p) <= 1e-12 {
            l -= 1;
        }
        lower[l] = p;
        l += 1;
    }

    let mut upper = [DVec2::ZERO; 8];
    let mut u = 0usize;
    for &p in pts.iter().rev() {
        while u >= 2 && cross(upper[u - 2], upper[u - 1], p) <= 1e-12 {
            u -= 1;
        }
        upper[u] = p;
        u += 1;
    }

    let mut hull = [DVec2::ZERO; 8];
    let mut k = 0usize;
    for &p in &lower[..l.saturating_sub(1)] {
        if k < 8 {
            hull[k] = p;
            k += 1;
        }
    }
    for &p in &upper[..u.saturating_sub(1)] {
        if k < 8 {
            hull[k] = p;
            k += 1;
        }
    }
    (hull, k)
}

/// Exact signed distance from point `p` to a CCW convex polygon (`> 0` inside, `< 0` outside).
fn signed_distance_to_convex_polygon(p: DVec2, poly: &[DVec2]) -> f64 {
    let m = poly.len();
    if m < 3 {
        return if m == 0 { -1.0 } else { -vec2_len(p - poly[0]) };
    }

    let mut inside = true;
    let mut min_inside_edge_dist = f64::INFINITY;
    let mut min_outside_dist = f64::INFINITY;

    for i in 0..m {
        let a = poly[i];
        let b = poly[(i + 1) % m];
        let ab = b - a;
        let len_sq = ab.length_squared();
        if len_sq <= 1e-18 {
            continue;
        }
        let len = libm::sqrt(len_sq);
        let ap = p - a;
        // For CCW polygon, `ab x ap > 0` means `p` is strictly to the left (interior side) of edge `ab`.
        let signed_perp = (ab.x * ap.y - ab.y * ap.x) / len;
        if signed_perp < 0.0 {
            inside = false;
        }
        min_inside_edge_dist = min_inside_edge_dist.min(signed_perp);

        // Closest point on segment `ab` for exact Euclidean outside distance.
        let t = (ap.dot(ab) / len_sq).clamp(0.0, 1.0);
        let closest = a + ab * t;
        min_outside_dist = min_outside_dist.min(vec2_len(p - closest));
    }

    if inside { min_inside_edge_dist } else { -min_outside_dist }
}
