//! Exact analytical 3D 2-bone limb IK solver with C^1 soft-extension anti-pop damping.
//!
//! References:
//! - Aristidou, Lasenby, Chrysanthou & Shamir (2018), *Inverse Kinematics Techniques in Computer
//!   Graphics: A Survey*, Computer Graphics Forum 37(6).
//! - Kenwright (2012), *Inverse Kinematics — Cyclic Coordinate Descent and Analytical Methods*.
//! - Soft-extension asymptotic damping: standard $C^1$ exponential reach compression preventing
//!   knee/elbow hyperextension pops near $L_1 + L_2$.
//!
//! All transcendentals use pure-Rust `libm` (`libm::acos`, `libm::sqrt`, `libm::atan2`,
//! `libm::exp`) for bit-exact cross-platform determinism.

use crate::error::{IkError, check_finite, check_positive, check_range, check_vec3_finite, check_vec3_nonzero};
use crate::math::{canonical_perpendicular, clamp, quat_align_frames, try_normalize, vec_len};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

/// Default fraction of `upper_len + lower_len` where soft-extension damping begins.
pub const DEFAULT_SOFT_LIMIT_RATIO: f64 = 0.985;

/// Minimum allowable interior reach margin above `|upper_len - lower_len|`.
const MIN_REACH_EPS_RATIO: f64 = 1e-4;

/// Fraction of the soft zone asymptotically reachable as target distance approaches infinity.
/// Strictly `< 1.0` so the joint never hits exact collinearity (`bend_angle == 0`) or NaN.
const SOFT_ASYMPTOTE_FRACTION: f64 = 0.99;

/// Input specification for an analytical 3D 2-bone limb IK solve.
///
/// Right-handed Y-up (`+Y` up, `-Z` forward, `+X` right), SI units (metres, radians).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TwoBoneChain {
    /// World-space root joint position (hip or shoulder), metres.
    pub root: DVec3,
    /// Current/reference world-space mid joint position (knee or elbow), metres.
    /// Used as a fallback bend plane if `pole_hint` is collinear with `target - root`.
    pub mid: DVec3,
    /// Current/reference world-space end joint position (ankle or wrist), metres.
    pub end: DVec3,
    /// Desired world-space end-effector target position, metres.
    pub target: DVec3,
    /// World-space direction vector pointing toward the desired mid-joint bend direction
    /// (e.g. `-DVec3::Z` for forward-bending knees).
    pub pole_hint: DVec3,
    /// Upper segment length (`root -> mid`), metres (`> 0`).
    pub upper_len: f64,
    /// Lower segment length (`mid -> end`), metres (`> 0`).
    pub lower_len: f64,
    /// Soft-extension reach threshold as a ratio of `upper_len + lower_len`, in `(0.5, 1.0]`.
    ///
    /// Targets with distance `<= soft_limit_ratio * (upper_len + lower_len)` are solved with
    /// exact analytical reach (`< 1e-9 m` error). Targets beyond `soft_limit_ratio` smoothly
    /// compress with $C^1$-continuous exponential damping so knees and elbows never snap straight.
    /// Set to `1.0` to disable soft compression.
    #[serde(default = "default_soft_limit_ratio")]
    pub soft_limit_ratio: f64,
    /// Local bone forward axis in bind pose (default `-Y`, hanging downward).
    #[serde(default = "default_local_bone_axis")]
    pub local_bone_axis: DVec3,
    /// Local bend/pole direction in bind pose (default `-Z`, knee facing forward).
    #[serde(default = "default_local_pole_axis")]
    pub local_pole_axis: DVec3,
}

fn default_soft_limit_ratio() -> f64 {
    DEFAULT_SOFT_LIMIT_RATIO
}

fn default_local_bone_axis() -> DVec3 {
    DVec3::NEG_Y
}

fn default_local_pole_axis() -> DVec3 {
    DVec3::NEG_Z
}

impl TwoBoneChain {
    /// Constructs a chain directly from joint positions, deriving segment lengths from
    /// `root -> mid` and `mid -> end`.
    pub fn from_joints(root: DVec3, mid: DVec3, end: DVec3, target: DVec3, pole_hint: DVec3) -> Self {
        let upper_len = vec_len(mid - root);
        let lower_len = vec_len(end - mid);
        Self {
            root,
            mid,
            end,
            target,
            pole_hint,
            upper_len,
            lower_len,
            soft_limit_ratio: DEFAULT_SOFT_LIMIT_RATIO,
            local_bone_axis: DVec3::NEG_Y,
            local_pole_axis: DVec3::NEG_Z,
        }
    }

    /// Sets `pole_hint` from a world-space pole target point (`pole_point - root`).
    #[must_use]
    pub fn with_pole_point(mut self, pole_point: DVec3) -> Self {
        self.pole_hint = pole_point - self.root;
        self
    }

    /// Sets the soft-extension threshold ratio in `(0.5, 1.0]`.
    #[must_use]
    pub fn with_soft_limit_ratio(mut self, ratio: f64) -> Self {
        self.soft_limit_ratio = ratio;
        self
    }

    /// Parses and validates a `TwoBoneChain` from a RON text string.
    pub fn from_ron(src: &str) -> Result<Self, IkError> {
        let chain: Self = ron::from_str(src).map_err(|e| IkError::RonParse(e.to_string()))?;
        chain.validate()?;
        Ok(chain)
    }

    /// Validates all parameters for finiteness and valid physical ranges.
    pub fn validate(&self) -> Result<(), IkError> {
        check_vec3_finite("root", self.root)?;
        check_vec3_finite("mid", self.mid)?;
        check_vec3_finite("end", self.end)?;
        check_vec3_finite("target", self.target)?;
        check_vec3_finite("pole_hint", self.pole_hint)?;
        check_positive("upper_len", self.upper_len)?;
        check_positive("lower_len", self.lower_len)?;
        check_range("soft_limit_ratio", self.soft_limit_ratio, 0.500_001, 1.0)?;
        check_vec3_nonzero("local_bone_axis", self.local_bone_axis)?;
        check_vec3_nonzero("local_pole_axis", self.local_pole_axis)?;

        // Ensure local bind axes are not collinear.
        let ba = try_normalize(self.local_bone_axis).ok_or(IkError::DegenerateVector { field: "local_bone_axis" })?;
        let bp = try_normalize(self.local_pole_axis).ok_or(IkError::DegenerateVector { field: "local_pole_axis" })?;
        if ba.cross(bp).length_squared() <= 1e-12 {
            return Err(IkError::DegenerateVector { field: "local_pole_axis" });
        }
        Ok(())
    }

    /// Maximum rigid reach `upper_len + lower_len`, metres.
    #[inline]
    pub fn max_reach_m(&self) -> f64 {
        self.upper_len + self.lower_len
    }

    /// Distance where soft-extension damping begins, metres.
    #[inline]
    pub fn soft_reach_m(&self) -> f64 {
        self.soft_limit_ratio * (self.upper_len + self.lower_len)
    }
}

/// Output of an analytical 3D 2-bone IK solve.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TwoBoneSolution {
    /// World-space root joint position (unchanged from input), metres.
    pub root_pos: DVec3,
    /// Solved world-space mid joint position (knee or elbow), metres.
    pub mid_pos: DVec3,
    /// Solved world-space end joint position (ankle or wrist), metres.
    pub end_pos: DVec3,
    /// Solved world rotation of the upper bone (`root -> mid`).
    pub upper_rotation: DQuat,
    /// Solved world rotation of the lower bone (`mid -> end`).
    pub lower_rotation: DQuat,
    /// Knee/elbow flexion angle from straight (`0.0` = fully extended, `pi` = fully folded), rad.
    pub bend_angle_rad: f64,
    /// Interior angle at the root between `target - root` and `mid_pos - root`, rad.
    pub upper_angle_rad: f64,
    /// Effective solved distance `|end_pos - root_pos|`, metres.
    pub effective_reach_m: f64,
    /// Raw Euclidean distance `|target - root|`, metres.
    pub raw_target_distance_m: f64,
    /// Distance `|end_pos - target|`, metres (`< 1e-9 m` for every reachable target inside the soft limit).
    pub end_error_m: f64,
    /// `true` when soft-extension anti-pop compression was applied (`raw > soft_reach`).
    pub soft_clamped: bool,
    /// `true` when raw target lay outside `[|upper_len - lower_len|, upper_len + lower_len]`.
    pub unreachable: bool,
}

/// Computes the $C^1$-smooth effective reach distance with asymptotic soft-extension compression.
///
/// For `raw_distance_m <= d_soft`, returns `clamp(raw_distance_m, d_min, d_soft)` (exact reach).
/// For `raw_distance_m > d_soft` and `soft_limit_ratio < 1.0`, applies:
///
/// ```text
/// d_eff(d) = d_soft + delta_a * (1 - exp(-(d - d_soft) / delta_a))
/// ```
///
/// where `delta_a = 0.99 * (L_max - d_soft)`. Both value and first derivative (`d_eff'(d_soft) = 1`)
/// are continuous at `d_soft`, while `d_eff(d) < L_max` strictly for all finite `d`.
pub fn soft_effective_reach(raw_distance_m: f64, upper_len: f64, lower_len: f64, soft_limit_ratio: f64) -> f64 {
    let max_reach = upper_len + lower_len;
    let min_reach = libm::fabs(upper_len - lower_len) + MIN_REACH_EPS_RATIO * max_reach;
    let min_reach = if min_reach < max_reach { min_reach } else { 0.5 * max_reach };

    if soft_limit_ratio >= 1.0 - 1e-12 {
        return clamp(raw_distance_m, min_reach, max_reach);
    }

    let d_soft = soft_limit_ratio * max_reach;
    if raw_distance_m <= d_soft {
        return if raw_distance_m < min_reach { min_reach } else { raw_distance_m };
    }

    let delta = max_reach - d_soft;
    let delta_asym = SOFT_ASYMPTOTE_FRACTION * delta;
    let excess = raw_distance_m - d_soft;
    let compressed = d_soft + delta_asym * (1.0 - libm::exp(-excess / delta_asym));
    // Guard against floating-point rounding ever reaching or exceeding max_reach.
    let hard_cap = d_soft + delta_asym;
    if compressed > hard_cap { hard_cap } else { compressed }
}

/// Solves a 3D 2-bone limb chain analytically via the law of cosines.
///
/// Guarantees:
/// - `|mid_pos - root_pos| == upper_len` and `|end_pos - mid_pos| == lower_len` to `< 1e-12 m`.
/// - `end_error_m < 1e-9 m` for every target in `[|L1 - L2| + eps, soft_limit_ratio * (L1 + L2)]`.
/// - `mid_pos` lies in the half-plane defined by `(target - root)` and `pole_hint`.
/// - Zero `NaN` or sudden extension pop across the full reachable and unreachable domain.
pub fn solve_two_bone_ik(chain: &TwoBoneChain) -> Result<TwoBoneSolution, IkError> {
    chain.validate()?;

    let l1 = chain.upper_len;
    let l2 = chain.lower_len;
    let max_reach = l1 + l2;
    let abs_diff = libm::fabs(l1 - l2);

    let to_target = chain.target - chain.root;
    let raw_dist = vec_len(to_target);
    check_finite("raw_target_distance", raw_dist)?;

    // Normalized bind-pose orthonormal basis (bone axis, orthogonalized pole axis).
    let bind_along = try_normalize(chain.local_bone_axis).unwrap_or(DVec3::NEG_Y);
    let bind_pole_proj = chain.local_pole_axis - bind_along * chain.local_pole_axis.dot(bind_along);
    let bind_pole = try_normalize(bind_pole_proj).unwrap_or_else(|| canonical_perpendicular(bind_along));

    // Target direction with deterministic fallback if target coincides with root.
    let target_dir = try_normalize(to_target).or_else(|| try_normalize(chain.end - chain.root)).unwrap_or(bind_along);

    // Effective distance with C^1 soft-extension anti-pop compression.
    let d_soft = chain.soft_limit_ratio * max_reach;
    let soft_clamped = chain.soft_limit_ratio < 1.0 - 1e-12 && raw_dist > d_soft;
    let unreachable = raw_dist > max_reach || raw_dist < abs_diff;
    let d = soft_effective_reach(raw_dist, l1, l2, chain.soft_limit_ratio);

    // Law of cosines for root interior angle alpha:
    //   l2^2 = l1^2 + d^2 - 2 * l1 * d * cos(alpha)
    let cos_alpha = clamp((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d), -1.0, 1.0);
    let alpha = libm::acos(cos_alpha);
    let sin_alpha = libm::sqrt(clamp(1.0 - cos_alpha * cos_alpha, 0.0, 1.0));

    // Project pole_hint orthogonal to target_dir to establish the IK bend plane.
    // Falls back to current mid-joint offset, then canonical perpendicular, so NaN is impossible.
    let pole_perp = orthogonal_unit(chain.pole_hint, target_dir)
        .or_else(|| orthogonal_unit(chain.mid - chain.root, target_dir))
        .unwrap_or_else(|| canonical_perpendicular(target_dir));

    // Reconstruct exact solved joint positions in the IK plane.
    let mid_pos = chain.root + (target_dir * cos_alpha + pole_perp * sin_alpha) * l1;
    let end_pos = chain.root + target_dir * d;

    // Exact unit bone directions.
    let upper_dir = (mid_pos - chain.root) * (1.0 / l1);
    let lower_dir = (end_pos - mid_pos) * (1.0 / l2);

    // Exact flexion angle using atan2(|e1 x e2|, e1 . e2) for full 53-bit precision near 0 and pi.
    let bend_angle_rad = libm::atan2(vec_len(upper_dir.cross(lower_dir)), clamp(upper_dir.dot(lower_dir), -1.0, 1.0));

    // Constant IK hinge axis (normal to the bend plane) avoids rotation twist even near extension.
    let plane_normal =
        try_normalize(target_dir.cross(pole_perp)).unwrap_or_else(|| canonical_perpendicular(target_dir));
    let upper_pole = try_normalize(plane_normal.cross(upper_dir)).unwrap_or(pole_perp);
    let lower_pole = try_normalize(plane_normal.cross(lower_dir)).unwrap_or(pole_perp);

    let upper_rotation = quat_align_frames(bind_along, bind_pole, upper_dir, upper_pole);
    let lower_rotation = quat_align_frames(bind_along, bind_pole, lower_dir, lower_pole);

    let end_error_m = vec_len(end_pos - chain.target);

    Ok(TwoBoneSolution {
        root_pos: chain.root,
        mid_pos,
        end_pos,
        upper_rotation,
        lower_rotation,
        bend_angle_rad,
        upper_angle_rad: alpha,
        effective_reach_m: d,
        raw_target_distance_m: raw_dist,
        end_error_m,
        soft_clamped,
        unreachable,
    })
}

#[inline]
fn orthogonal_unit(v: DVec3, axis: DVec3) -> Option<DVec3> {
    let proj = v - axis * v.dot(axis);
    try_normalize(proj)
}
