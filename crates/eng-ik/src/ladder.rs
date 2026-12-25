//! Procedural 50..=90 deg ladder climbing 4-limb IK on static or moving/rolling platforms.

use crate::error::{
    IkError, check_finite, check_non_negative, check_positive, check_range, check_vec3_finite, check_vec3_nonzero,
};
use crate::foot_lock::MovingFrame;
use crate::math::{clamp, quat_from_basis, smoothstep_quintic, swing_bell_c1, try_normalize};
use crate::two_bone::{DEFAULT_SOFT_LIMIT_RATIO, TwoBoneChain, TwoBoneSolution, solve_two_bone_ik};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

pub const MIN_LADDER_PITCH_RAD: f64 = 50.0 * std::f64::consts::PI / 180.0;
pub const MAX_LADDER_PITCH_RAD: f64 = std::f64::consts::FRAC_PI_2;
const RUNG_GRIP_DWELL_FRAC: f64 = 0.12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LadderSpec {
    pub base_local: DVec3,
    pub facing_local: DVec3,
    pub pitch_rad: f64,
    pub rung_spacing_m: f64,
    pub rung_count: usize,
    pub rail_width_m: f64,
    pub hand_grip_half_width_m: f64,
    pub foot_stance_half_width_m: f64,
    pub torso_clearance_m: f64,
    pub rung_radius_m: f64,
    pub limb_swing_clearance_m: f64,
}

impl Default for LadderSpec {
    fn default() -> Self {
        Self {
            base_local: DVec3::ZERO,
            facing_local: DVec3::Z,
            pitch_rad: 75.0_f64.to_radians(),
            rung_spacing_m: 0.30,
            rung_count: 14,
            rail_width_m: 0.44,
            hand_grip_half_width_m: 0.18,
            foot_stance_half_width_m: 0.13,
            torso_clearance_m: 0.30,
            rung_radius_m: 0.018,
            limb_swing_clearance_m: 0.08,
        }
    }
}

impl LadderSpec {
    pub fn from_ron(src: &str) -> Result<Self, IkError> {
        let spec: Self = ron::from_str(src).map_err(|e| IkError::RonParse(e.to_string()))?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), IkError> {
        check_vec3_finite("base_local", self.base_local)?;
        check_vec3_nonzero("facing_local", self.facing_local)?;
        check_vec3_nonzero("facing_local (horiz)", DVec3::new(self.facing_local.x, 0.0, self.facing_local.z))?;
        if self.rung_count < 2 {
            return Err(IkError::TooFewRungs { count: self.rung_count });
        }
        let half_rail = 0.5 * self.rail_width_m;
        for (name, val, lo, hi) in [
            ("pitch_rad", self.pitch_rad, MIN_LADDER_PITCH_RAD - 1e-9, MAX_LADDER_PITCH_RAD + 1e-9),
            ("rung_spacing_m", self.rung_spacing_m, 0.15, 0.55),
            ("rail_width_m", self.rail_width_m, 0.25, 1.2),
            ("hand_grip_half_width_m", self.hand_grip_half_width_m, 0.04, half_rail),
            ("foot_stance_half_width_m", self.foot_stance_half_width_m, 0.04, half_rail),
            ("torso_clearance_m", self.torso_clearance_m, 0.15, 0.65),
            ("rung_radius_m", self.rung_radius_m, 0.0, 0.08),
            ("limb_swing_clearance_m", self.limb_swing_clearance_m, 0.0, 0.30),
        ] {
            check_range(name, val, lo, hi)?;
        }
        Ok(())
    }

    /// Orthonormal platform-local basis `(rung_right, rail_up, ladder_normal)`.
    pub fn local_basis(&self) -> (DVec3, DVec3, DVec3) {
        let facing = try_normalize(DVec3::new(self.facing_local.x, 0.0, self.facing_local.z)).unwrap_or(DVec3::Z);
        let pitch = clamp(self.pitch_rad, MIN_LADDER_PITCH_RAD, MAX_LADDER_PITCH_RAD);
        let (s, c) = (libm::sin(pitch), libm::cos(pitch));
        let rail_up = try_normalize(DVec3::Y * s - facing * c).unwrap_or(DVec3::Y);
        let normal = try_normalize(DVec3::Y * c + facing * s).unwrap_or(facing);
        (try_normalize(rail_up.cross(normal)).unwrap_or(DVec3::X), rail_up, normal)
    }

    pub fn rung_point_local(&self, rung_index: usize, lateral_m: f64, outward_m: f64) -> DVec3 {
        let (right, up, normal) = self.local_basis();
        self.base_local
            + up * ((rung_index.min(self.rung_count - 1) as f64) * self.rung_spacing_m)
            + right * lateral_m
            + normal * outward_m
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClimbPhase {
    pub climb_distance_m: f64,
    pub climb_velocity_mps: f64,
    pub hand_reach_offset_m: f64,
    pub pelvis_offset_along_rail_m: f64,
}

impl Default for ClimbPhase {
    fn default() -> Self {
        Self {
            climb_distance_m: 0.30,
            climb_velocity_mps: 0.60,
            hand_reach_offset_m: 1.08,
            pelvis_offset_along_rail_m: 0.56,
        }
    }
}

impl ClimbPhase {
    pub fn validate(&self) -> Result<(), IkError> {
        check_finite("climb_distance_m", self.climb_distance_m)?;
        check_finite("climb_velocity_mps", self.climb_velocity_mps)?;
        check_positive("hand_reach_offset_m", self.hand_reach_offset_m)?;
        check_positive("pelvis_offset_along_rail_m", self.pelvis_offset_along_rail_m)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClimberRig {
    pub upper_arm_len_m: f64,
    pub lower_arm_len_m: f64,
    pub upper_leg_len_m: f64,
    pub lower_leg_len_m: f64,
    pub shoulder_half_width_m: f64,
    pub hip_half_width_m: f64,
    pub pelvis_to_shoulder_m: f64,
    pub soft_limit_ratio: f64,
}

impl Default for ClimberRig {
    fn default() -> Self {
        Self {
            upper_arm_len_m: 0.32,
            lower_arm_len_m: 0.28,
            upper_leg_len_m: 0.44,
            lower_leg_len_m: 0.44,
            shoulder_half_width_m: 0.19,
            hip_half_width_m: 0.105,
            pelvis_to_shoulder_m: 0.50,
            soft_limit_ratio: DEFAULT_SOFT_LIMIT_RATIO,
        }
    }
}

impl ClimberRig {
    pub fn validate(&self) -> Result<(), IkError> {
        for (name, val) in [
            ("upper_arm_len_m", self.upper_arm_len_m),
            ("lower_arm_len_m", self.lower_arm_len_m),
            ("upper_leg_len_m", self.upper_leg_len_m),
            ("lower_leg_len_m", self.lower_leg_len_m),
            ("pelvis_to_shoulder_m", self.pelvis_to_shoulder_m),
        ] {
            check_positive(name, val)?;
        }
        check_non_negative("shoulder_half_width_m", self.shoulder_half_width_m)?;
        check_non_negative("hip_half_width_m", self.hip_half_width_m)?;
        check_range("soft_limit_ratio", self.soft_limit_ratio, 0.500_001, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LadderLimbTarget {
    pub target_world: DVec3,
    pub pole_hint_world: DVec3,
    pub is_gripping: bool,
    pub rung_index: usize,
    pub ik: TwoBoneSolution,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LadderTargets {
    pub pelvis_world: DVec3,
    pub torso_rotation: DQuat,
    pub ladder_normal_world: DVec3,
    pub left_hand: LadderLimbTarget,
    pub right_hand: LadderLimbTarget,
    pub left_foot: LadderLimbTarget,
    pub right_foot: LadderLimbTarget,
}

/// Generates world-space torso pose, alternating contralateral rung targets, and 4-limb 2-bone IK.
pub fn solve_ladder_ik(
    spec: &LadderSpec,
    frame: &MovingFrame,
    phase: &ClimbPhase,
    rig: &ClimberRig,
) -> Result<LadderTargets, IkError> {
    spec.validate()?;
    frame.validate()?;
    phase.validate()?;
    rig.validate()?;

    let (right_l, up_l, normal_l) = spec.local_basis();
    let max_rung = spec.rung_count - 1;
    let total_len = (max_rung as f64) * spec.rung_spacing_m;
    let foot_prog = clamp(phase.climb_distance_m, 0.0, total_len);
    let pelvis_l = spec.base_local
        + up_l * clamp(foot_prog + phase.pelvis_offset_along_rail_m, 0.5 * spec.rung_spacing_m, total_len)
        + normal_l * spec.torso_clearance_m;
    let shoulders_l = pelvis_l + up_l * rig.pelvis_to_shoulder_m;
    let normal_w = try_normalize(frame.dir_to_world(normal_l)).unwrap_or(DVec3::Z);

    let foot_p = foot_prog / spec.rung_spacing_m;
    let hand_shift = libm::floor(phase.hand_reach_offset_m / spec.rung_spacing_m + 0.5);

    let solve = |root_l: DVec3, shift: f64, pair_a: bool, lat: f64, pole_l: DVec3, l1: f64, l2: f64| {
        let (rail_m, lift_m, is_gripping, rung_index) = eval_rung_limb(foot_p, shift, pair_a, spec, max_rung);
        let target_world = frame
            .point_to_world(spec.base_local + up_l * rail_m + right_l * lat + normal_l * (spec.rung_radius_m + lift_m));
        let root = frame.point_to_world(root_l);
        let pole_hint_world = try_normalize(frame.dir_to_world(pole_l)).unwrap_or(normal_w);
        let rest_dir = try_normalize(target_world - root).unwrap_or(DVec3::NEG_Y);
        let ik = solve_two_bone_ik(&TwoBoneChain::for_limb(
            root,
            rest_dir,
            target_world,
            pole_hint_world,
            l1,
            l2,
            rig.soft_limit_ratio,
        ))?;
        Ok(LadderLimbTarget { target_world, pole_hint_world, is_gripping, rung_index, ik })
    };

    Ok(LadderTargets {
        pelvis_world: frame.point_to_world(pelvis_l),
        torso_rotation: frame.quat_to_world(quat_from_basis(right_l, up_l, normal_l)),
        ladder_normal_world: normal_w,
        left_foot: solve(
            pelvis_l - right_l * rig.hip_half_width_m,
            0.0,
            true,
            -spec.foot_stance_half_width_m,
            normal_l * 0.90 - right_l * 0.44,
            rig.upper_leg_len_m,
            rig.lower_leg_len_m,
        )?,
        right_foot: solve(
            pelvis_l + right_l * rig.hip_half_width_m,
            0.0,
            false,
            spec.foot_stance_half_width_m,
            normal_l * 0.90 + right_l * 0.44,
            rig.upper_leg_len_m,
            rig.lower_leg_len_m,
        )?,
        left_hand: solve(
            shoulders_l - right_l * rig.shoulder_half_width_m,
            hand_shift,
            false,
            -spec.hand_grip_half_width_m,
            normal_l * 0.70 - right_l * 0.65 - up_l * 0.30,
            rig.upper_arm_len_m,
            rig.lower_arm_len_m,
        )?,
        right_hand: solve(
            shoulders_l + right_l * rig.shoulder_half_width_m,
            hand_shift,
            true,
            spec.hand_grip_half_width_m,
            normal_l * 0.70 + right_l * 0.65 - up_l * 0.30,
            rig.upper_arm_len_m,
            rig.lower_arm_len_m,
        )?,
    })
}

fn eval_rung_limb(
    p_rungs: f64,
    shift: f64,
    pair_a: bool,
    spec: &LadderSpec,
    max_rung: usize,
) -> (f64, f64, bool, usize) {
    let cycle = libm::floor(p_rungs * 0.5);
    let frac = p_rungs * 0.5 - cycle;
    let base = 2.0 * cycle + shift;
    let cr = |r: f64| clamp(r, 0.0, max_rung as f64);

    let (start_r, end_r, half_u, active) = match (pair_a, frac < 0.5) {
        (true, true) => (cr(base), cr(base + 2.0), frac * 2.0, true),
        (true, false) => (cr(base + 2.0), cr(base + 2.0), 1.0, false),
        (false, true) => (cr(base + 1.0), cr(base + 1.0), 0.0, false),
        (false, false) => (cr(base + 1.0), cr(base + 3.0), (frac - 0.5) * 2.0, true),
    };
    let to_idx = |r: f64| (libm::floor(r + 0.5) as usize).min(max_rung);
    if !active || libm::fabs(end_r - start_r) < 1e-9 || half_u <= RUNG_GRIP_DWELL_FRAC {
        return (start_r * spec.rung_spacing_m, 0.0, true, to_idx(start_r));
    }
    if half_u >= 1.0 - RUNG_GRIP_DWELL_FRAC {
        return (end_r * spec.rung_spacing_m, 0.0, true, to_idx(end_r));
    }
    let w = (half_u - RUNG_GRIP_DWELL_FRAC) / (1.0 - 2.0 * RUNG_GRIP_DWELL_FRAC);
    let r = start_r + (end_r - start_r) * smoothstep_quintic(w);
    (r * spec.rung_spacing_m, spec.limb_swing_clearance_m * swing_bell_c1(w), false, to_idx(end_r))
}
