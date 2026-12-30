//! Analytical 3D 2-bone limb IK solver with C^1 soft-extension anti-pop damping.
//!
//! Copied from `origin/gemini/hold-eng-ik` commit `84c5b29628f7efac1c30921011753b67bf3eba90`
//! (`crates/eng-ik/src/two_bone.rs`) and adapted to `AnimError`.

use crate::error::{AnimError, check_finite, check_range, check_vec3_finite, check_vec3_nonzero};
use crate::math::{canonical_perpendicular, clamp, quat_align_frames, try_normalize, vec_len};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

pub const DEFAULT_SOFT_LIMIT_RATIO: f64 = 0.985;
const MIN_BONE_LEN_M: f64 = 1e-6;

/// Input specification for an analytical 3D 2-bone limb IK solve (SI metres, right-handed Y-up).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwoBoneChain {
    pub root: DVec3,
    pub mid: DVec3,
    pub end: DVec3,
    pub target: DVec3,
    pub pole_hint: DVec3,
    pub upper_len: f64,
    pub lower_len: f64,
    #[serde(default = "default_soft_limit_ratio")]
    pub soft_limit_ratio: f64,
    #[serde(default = "default_local_bone_axis")]
    pub local_bone_axis: DVec3,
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
    pub fn from_joints(root: DVec3, mid: DVec3, end: DVec3, target: DVec3, pole_hint: DVec3) -> Self {
        Self {
            root,
            mid,
            end,
            target,
            pole_hint,
            upper_len: vec_len(mid - root),
            lower_len: vec_len(end - mid),
            soft_limit_ratio: DEFAULT_SOFT_LIMIT_RATIO,
            local_bone_axis: DVec3::NEG_Y,
            local_pole_axis: DVec3::NEG_Z,
        }
    }

    pub(crate) fn for_limb(
        root: DVec3,
        rest_dir: DVec3,
        target: DVec3,
        pole_hint: DVec3,
        upper_len: f64,
        lower_len: f64,
        soft_limit_ratio: f64,
    ) -> Self {
        Self {
            root,
            mid: root + rest_dir * upper_len + pole_hint * 0.05,
            end: root + rest_dir * (upper_len + lower_len),
            target,
            pole_hint,
            upper_len,
            lower_len,
            soft_limit_ratio,
            local_bone_axis: DVec3::NEG_Y,
            local_pole_axis: DVec3::NEG_Z,
        }
    }

    pub fn from_ron(src: &str) -> Result<Self, AnimError> {
        let chain: Self = ron::from_str(src).map_err(|e| AnimError::RonParse(e.to_string()))?;
        chain.validate()?;
        Ok(chain)
    }

    pub fn validate(&self) -> Result<(), AnimError> {
        for (name, v) in [
            ("root", self.root),
            ("mid", self.mid),
            ("end", self.end),
            ("target", self.target),
            ("pole_hint", self.pole_hint),
        ] {
            check_vec3_finite(name, v)?;
        }
        check_finite("upper_len", self.upper_len)?;
        check_finite("lower_len", self.lower_len)?;
        if self.upper_len < MIN_BONE_LEN_M || self.lower_len < MIN_BONE_LEN_M {
            return Err(AnimError::DegenerateChain { upper_len: self.upper_len, lower_len: self.lower_len });
        }
        check_range("soft_limit_ratio", self.soft_limit_ratio, 0.500_001, 1.0)?;
        check_vec3_nonzero("local_bone_axis", self.local_bone_axis)?;
        check_vec3_nonzero("local_pole_axis", self.local_pole_axis)?;
        let ba = try_normalize(self.local_bone_axis).ok_or(AnimError::DegenerateVector { field: "local_bone_axis" })?;
        let bp = try_normalize(self.local_pole_axis).ok_or(AnimError::DegenerateVector { field: "local_pole_axis" })?;
        if ba.cross(bp).length_squared() <= 1e-12 {
            return Err(AnimError::DegenerateVector { field: "local_pole_axis" });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TwoBoneSolution {
    pub root_pos: DVec3,
    pub mid_pos: DVec3,
    pub end_pos: DVec3,
    pub upper_rotation: DQuat,
    pub lower_rotation: DQuat,
    pub bend_angle_rad: f64,
    pub upper_angle_rad: f64,
    pub effective_reach_m: f64,
    pub raw_target_distance_m: f64,
    pub end_error_m: f64,
    pub soft_clamped: bool,
    pub unreachable: bool,
}

/// Computes C^1-smooth effective reach distance with asymptotic soft-extension compression.
pub fn soft_effective_reach(raw_distance_m: f64, upper_len: f64, lower_len: f64, soft_limit_ratio: f64) -> f64 {
    let max_reach = upper_len + lower_len;
    let min_r = libm::fabs(upper_len - lower_len) + 1e-4 * max_reach;
    let min_reach = if min_r < max_reach { min_r } else { 0.5 * max_reach };
    if soft_limit_ratio >= 1.0 - 1e-12 {
        return clamp(raw_distance_m, min_reach, max_reach);
    }
    let d_soft = soft_limit_ratio * max_reach;
    if raw_distance_m <= d_soft {
        return raw_distance_m.max(min_reach);
    }
    let delta_asym = 0.99 * (max_reach - d_soft);
    (d_soft + delta_asym * (1.0 - libm::exp(-(raw_distance_m - d_soft) / delta_asym))).min(d_soft + delta_asym)
}

/// Solves a 3D 2-bone limb chain analytically via the law of cosines.
pub fn solve_two_bone_ik(chain: &TwoBoneChain) -> Result<TwoBoneSolution, AnimError> {
    chain.validate()?;
    let (l1, l2) = (chain.upper_len, chain.lower_len);
    let max_reach = l1 + l2;
    let to_target = chain.target - chain.root;
    let raw_dist = vec_len(to_target);
    check_finite("raw_target_distance", raw_dist)?;

    let bind_along = try_normalize(chain.local_bone_axis).unwrap_or(DVec3::NEG_Y);
    let bind_pole = try_normalize(chain.local_pole_axis - bind_along * chain.local_pole_axis.dot(bind_along))
        .unwrap_or_else(|| canonical_perpendicular(bind_along));
    let target_dir = try_normalize(to_target).or_else(|| try_normalize(chain.end - chain.root)).unwrap_or(bind_along);

    let d = soft_effective_reach(raw_dist, l1, l2, chain.soft_limit_ratio);
    let cos_alpha = clamp((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d), -1.0, 1.0);
    let alpha = libm::acos(cos_alpha);
    let sin_alpha = libm::sqrt(clamp(1.0 - cos_alpha * cos_alpha, 0.0, 1.0));

    let ortho = |v: DVec3| try_normalize(v - target_dir * v.dot(target_dir));
    let pole_perp = ortho(chain.pole_hint)
        .or_else(|| ortho(chain.mid - chain.root))
        .unwrap_or_else(|| canonical_perpendicular(target_dir));

    let upper_dir = target_dir * cos_alpha + pole_perp * sin_alpha;
    let lower_dir = (target_dir * d - upper_dir * l1) * (1.0 / l2);
    let mid_pos = chain.root + upper_dir * l1;
    let end_pos = chain.root + target_dir * d;

    let plane_normal =
        try_normalize(target_dir.cross(pole_perp)).unwrap_or_else(|| canonical_perpendicular(target_dir));
    Ok(TwoBoneSolution {
        root_pos: chain.root,
        mid_pos,
        end_pos,
        upper_rotation: quat_align_frames(
            bind_along,
            bind_pole,
            upper_dir,
            try_normalize(plane_normal.cross(upper_dir)).unwrap_or(pole_perp),
        ),
        lower_rotation: quat_align_frames(
            bind_along,
            bind_pole,
            lower_dir,
            try_normalize(plane_normal.cross(lower_dir)).unwrap_or(pole_perp),
        ),
        bend_angle_rad: libm::atan2(vec_len(upper_dir.cross(lower_dir)), clamp(upper_dir.dot(lower_dir), -1.0, 1.0)),
        upper_angle_rad: alpha,
        effective_reach_m: d,
        raw_target_distance_m: raw_dist,
        end_error_m: vec_len(end_pos - chain.target),
        soft_clamped: chain.soft_limit_ratio < 1.0 - 1e-12 && raw_dist > chain.soft_limit_ratio * max_reach,
        unreachable: raw_dist > max_reach || raw_dist < libm::fabs(l1 - l2),
    })
}
