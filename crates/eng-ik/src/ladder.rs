//! Procedural ladder climbing hand & foot IK target generator.
//!
//! Supports arbitrary ladder pitches from `50 deg` to `90 deg` (matching M3 Gate 5) mounted on
//! either static structures (`MovingFrame::WORLD`) or moving/rolling platforms (`+/-15 deg` roll
//! and arbitrary translation). Generates exact alternating contralateral rung-grip targets,
//! outward knee/elbow clearance pole vectors, torso placement, and full 4-limb 2-bone IK
//! solutions.

use crate::error::{
    IkError, check_finite, check_non_negative, check_positive, check_range, check_vec3_finite, check_vec3_nonzero,
};
use crate::foot_lock::MovingFrame;
use crate::math::{clamp, quat_from_basis, smoothstep_quintic, swing_bell_c1, try_normalize};
use crate::two_bone::{DEFAULT_SOFT_LIMIT_RATIO, TwoBoneChain, TwoBoneSolution, solve_two_bone_ik};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

/// Minimum allowed ladder inclination angle from horizontal (`50 deg`, M3 Gate 5).
pub const MIN_LADDER_PITCH_RAD: f64 = 50.0 * std::f64::consts::PI / 180.0;

/// Maximum allowed ladder inclination angle from horizontal (`90 deg`, vertical).
pub const MAX_LADDER_PITCH_RAD: f64 = std::f64::consts::FRAC_PI_2;

/// Dwell fraction at the start and end of each half-cycle where all 4 limbs grip rungs simultaneously.
const RUNG_GRIP_DWELL_FRAC: f64 = 0.12;

/// Geometry of a ladder defined in its supporting [`MovingFrame`]'s local coordinates.
///
/// Right-handed Y-up (`+Y` up, `-Z` forward), SI units (metres, radians).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LadderSpec {
    /// Platform-local position of the bottom-center of rung `0`, metres.
    pub base_local: DVec3,
    /// Horizontal platform-local outward unit direction from the ladder rails toward the climber
    /// (e.g. `+Z` when the climber faces `-Z` into the ladder).
    pub facing_local: DVec3,
    /// Inclination angle of the ladder rails above the platform's horizontal plane, radians.
    /// Must lie in `[50 deg, 90 deg]` (`[0.872665, pi/2]`).
    pub pitch_rad: f64,
    /// Spacing between consecutive rungs measured along the ladder rails, metres (typical `0.30 m`).
    pub rung_spacing_m: f64,
    /// Total number of rungs (`>= 2`).
    pub rung_count: usize,
    /// Distance between left and right side rails, metres (typical `0.42 m`).
    pub rail_width_m: f64,
    /// Lateral distance from ladder centerline to each hand grip, metres.
    pub hand_grip_half_width_m: f64,
    /// Lateral distance from ladder centerline to each foot placement, metres.
    pub foot_stance_half_width_m: f64,
    /// Perpendicular clearance from ladder rail plane to climber's pelvis/torso center, metres.
    pub torso_clearance_m: f64,
    /// Rung tube radius (hands and feet contact the outward surface at `+rung_radius_m`), metres.
    pub rung_radius_m: f64,
    /// Outward arc clearance when moving a hand or foot between rungs, metres.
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
    /// Parses and validates a `LadderSpec` from a RON string.
    pub fn from_ron(src: &str) -> Result<Self, IkError> {
        let spec: Self = ron::from_str(src).map_err(|e| IkError::RonParse(e.to_string()))?;
        spec.validate()?;
        Ok(spec)
    }

    /// Validates all ladder dimensions and pitch bounds (`50 deg ..= 90 deg`).
    pub fn validate(&self) -> Result<(), IkError> {
        check_vec3_finite("base_local", self.base_local)?;
        check_vec3_nonzero("facing_local", self.facing_local)?;
        let horiz = DVec3::new(self.facing_local.x, 0.0, self.facing_local.z);
        check_vec3_nonzero("facing_local (horizontal projection)", horiz)?;
        // Allow 1e-9 rad tolerance at 50 deg and 90 deg endpoints for degree-to-radian conversions.
        check_range("pitch_rad", self.pitch_rad, MIN_LADDER_PITCH_RAD - 1e-9, MAX_LADDER_PITCH_RAD + 1e-9)?;
        check_range("rung_spacing_m", self.rung_spacing_m, 0.15, 0.55)?;
        if self.rung_count < 2 {
            return Err(IkError::TooFewRungs { count: self.rung_count });
        }
        check_range("rail_width_m", self.rail_width_m, 0.25, 1.2)?;
        check_range("hand_grip_half_width_m", self.hand_grip_half_width_m, 0.04, 0.5 * self.rail_width_m)?;
        check_range("foot_stance_half_width_m", self.foot_stance_half_width_m, 0.04, 0.5 * self.rail_width_m)?;
        check_range("torso_clearance_m", self.torso_clearance_m, 0.15, 0.65)?;
        check_range("rung_radius_m", self.rung_radius_m, 0.0, 0.08)?;
        check_range("limb_swing_clearance_m", self.limb_swing_clearance_m, 0.0, 0.30)?;
        Ok(())
    }

    /// Computes the orthonormal platform-local ladder basis `(rung_right, rail_up, ladder_normal)`:
    /// - `rail_up`: unit vector along the rails from bottom to top,
    /// - `ladder_normal`: unit outward normal perpendicular to the ladder plane toward the climber,
    /// - `rung_right`: climber's right-hand axis along the rungs (`rail_up x ladder_normal`).
    pub fn local_basis(&self) -> (DVec3, DVec3, DVec3) {
        let facing = try_normalize(DVec3::new(self.facing_local.x, 0.0, self.facing_local.z)).unwrap_or(DVec3::Z);
        let pitch = clamp(self.pitch_rad, MIN_LADDER_PITCH_RAD, MAX_LADDER_PITCH_RAD);
        let sin_p = libm::sin(pitch);
        let cos_p = libm::cos(pitch);

        // As pitch decreases from 90 deg toward 50 deg, the top of the ladder leans away from the climber (-facing).
        let rail_up = try_normalize(DVec3::Y * sin_p - facing * cos_p).unwrap_or(DVec3::Y);
        let ladder_normal = try_normalize(DVec3::Y * cos_p + facing * sin_p).unwrap_or(facing);
        let rung_right = try_normalize(rail_up.cross(ladder_normal)).unwrap_or(DVec3::X);
        (rung_right, rail_up, ladder_normal)
    }

    /// Total length of the ladder along the rails from rung `0` to the top rung, metres.
    #[inline]
    pub fn total_rail_length_m(&self) -> f64 {
        (self.rung_count.saturating_sub(1) as f64) * self.rung_spacing_m
    }

    /// Platform-local position on rung `rung_index` at lateral offset `lateral_m` (`< 0` left, `> 0` right)
    /// and outward normal offset `outward_m` (`0` = rung centerline, `rung_radius_m` = outward rung surface).
    pub fn rung_point_local(&self, rung_index: usize, lateral_m: f64, outward_m: f64) -> DVec3 {
        let clamped_idx = rung_index.min(self.rung_count - 1);
        let (rung_right, rail_up, ladder_normal) = self.local_basis();
        self.base_local
            + rail_up * ((clamped_idx as f64) * self.rung_spacing_m)
            + rung_right * lateral_m
            + ladder_normal * outward_m
    }
}

/// Instantaneous climbing progress along a ladder.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClimbPhase {
    /// Continuous foot progress along the ladder rails from rung `0`, metres.
    pub climb_distance_m: f64,
    /// Instantaneous climbing velocity along the rails (`> 0` ascending, `< 0` descending), m/s.
    pub climb_velocity_mps: f64,
    /// Nominal rail distance from the climber's feet center to the hands center, metres (typical `1.10 m`).
    pub hand_reach_offset_m: f64,
    /// Nominal rail distance from the climber's feet center to the pelvis center, metres (typical `0.56 m`).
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
    /// Validates climb phase parameters.
    pub fn validate(&self) -> Result<(), IkError> {
        check_finite("climb_distance_m", self.climb_distance_m)?;
        check_finite("climb_velocity_mps", self.climb_velocity_mps)?;
        check_positive("hand_reach_offset_m", self.hand_reach_offset_m)?;
        check_positive("pelvis_offset_along_rail_m", self.pelvis_offset_along_rail_m)?;
        Ok(())
    }
}

/// Humanoid limb proportions used to solve all 4 limbs on a ladder.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClimberRig {
    /// Upper arm (humerus) length, metres (default `0.32 m`).
    pub upper_arm_len_m: f64,
    /// Lower arm (forearm) length, metres (default `0.28 m`).
    pub lower_arm_len_m: f64,
    /// Upper leg (femur) length, metres (default `0.44 m`).
    pub upper_leg_len_m: f64,
    /// Lower leg (tibia) length, metres (default `0.44 m`).
    pub lower_leg_len_m: f64,
    /// Lateral distance from torso centerline to each shoulder joint, metres (default `0.19 m`).
    pub shoulder_half_width_m: f64,
    /// Lateral distance from pelvis centerline to each hip joint, metres (default `0.105 m`).
    pub hip_half_width_m: f64,
    /// Vertical distance along the torso spine from pelvis to shoulder line, metres (default `0.50 m`).
    pub pelvis_to_shoulder_m: f64,
    /// Soft-extension threshold ratio passed to 2-bone IK (default `0.985`).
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
    /// Validates all limb rig dimensions.
    pub fn validate(&self) -> Result<(), IkError> {
        check_positive("upper_arm_len_m", self.upper_arm_len_m)?;
        check_positive("lower_arm_len_m", self.lower_arm_len_m)?;
        check_positive("upper_leg_len_m", self.upper_leg_len_m)?;
        check_positive("lower_leg_len_m", self.lower_leg_len_m)?;
        check_non_negative("shoulder_half_width_m", self.shoulder_half_width_m)?;
        check_non_negative("hip_half_width_m", self.hip_half_width_m)?;
        check_positive("pelvis_to_shoulder_m", self.pelvis_to_shoulder_m)?;
        check_range("soft_limit_ratio", self.soft_limit_ratio, 0.500_001, 1.0)?;
        Ok(())
    }
}

/// World-space ladder IK target and solved 2-bone chain for one limb (hand or foot).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LadderLimbTarget {
    /// World-space rung grip or swing-arc target position, metres.
    pub target_world: DVec3,
    /// Outward world-space knee/elbow bend pole direction vector.
    pub pole_hint_world: DVec3,
    /// `true` when this limb is firmly planted/gripping its rung (`false` during inter-rung transfer).
    pub is_gripping: bool,
    /// Active (or destination) rung index clamped to `[0, rung_count - 1]`.
    pub rung_index: usize,
    /// Exact solved 2-bone limb IK from shoulder/hip to `target_world`.
    pub ik: TwoBoneSolution,
}

/// Complete 4-limb procedural ladder climbing solution in world space.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LadderTargets {
    /// World-space climber pelvis position offset clear of the ladder plane, metres.
    pub pelvis_world: DVec3,
    /// World-space climber torso orientation (facing into the ladder, aligned with rails).
    pub torso_rotation: DQuat,
    /// World-space outward ladder normal pointing toward the climber.
    pub ladder_normal_world: DVec3,
    /// Left hand rung grip target and arm IK.
    pub left_hand: LadderLimbTarget,
    /// Right hand rung grip target and arm IK.
    pub right_hand: LadderLimbTarget,
    /// Left foot rung placement target and leg IK.
    pub left_foot: LadderLimbTarget,
    /// Right foot rung placement target and leg IK.
    pub right_foot: LadderLimbTarget,
}

/// Generates world-space torso placement, alternating rung targets, outward elbow/knee pole hints,
/// and exact 2-bone IK solutions for all 4 limbs on a static or rolling ladder.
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

    let (rung_right_l, rail_up_l, normal_l) = spec.local_basis();
    let max_rung = spec.rung_count - 1;
    let total_len = spec.total_rail_length_m();

    // Clamp continuous foot climb progress so hands remain on the ladder while feet ascend.
    let foot_progress_m = clamp(phase.climb_distance_m, 0.0, total_len);

    // Climber pelvis & shoulders sit at `torso_clearance_m` along the ladder outward normal.
    let pelvis_rail_m = clamp(foot_progress_m + phase.pelvis_offset_along_rail_m, 0.5 * spec.rung_spacing_m, total_len);
    let pelvis_local = spec.base_local + rail_up_l * pelvis_rail_m + normal_l * spec.torso_clearance_m;
    let shoulders_center_local = pelvis_local + rail_up_l * rig.pelvis_to_shoulder_m;

    // Torso local basis: +X = rung_right, +Y = rail_up, +Z = ladder_normal (so -Z faces into the ladder!).
    let torso_rot_local = quat_from_basis(rung_right_l, rail_up_l, normal_l);
    let torso_rotation = frame.quat_to_world(torso_rot_local);
    let pelvis_world = frame.point_to_world(pelvis_local);
    let ladder_normal_world = try_normalize(frame.dir_to_world(normal_l)).unwrap_or(DVec3::Z);

    // Contralateral alternating gait:
    //   Pair A (moves in [0.0, 0.5)): Left Foot + Right Hand
    //   Pair B (moves in [0.5, 1.0)): Right Foot + Left Hand
    let foot_p = foot_progress_m / spec.rung_spacing_m;
    let hand_rung_offset = libm::floor(phase.hand_reach_offset_m / spec.rung_spacing_m + 0.5);

    let (lf_rail_m, lf_lift, lf_grip, lf_rung) = eval_alternating_limb(foot_p, true, spec, max_rung);
    let (rf_rail_m, rf_lift, rf_grip, rf_rung) = eval_alternating_limb(foot_p, false, spec, max_rung);
    let (rh_rail_m, rh_lift, rh_grip, rh_rung) =
        eval_alternating_limb_shifted(foot_p, hand_rung_offset, true, spec, max_rung);
    let (lh_rail_m, lh_lift, lh_grip, lh_rung) =
        eval_alternating_limb_shifted(foot_p, hand_rung_offset, false, spec, max_rung);

    let build_local_target = |rail_m: f64, lateral_m: f64, lift_m: f64| -> DVec3 {
        spec.base_local + rail_up_l * rail_m + rung_right_l * lateral_m + normal_l * (spec.rung_radius_m + lift_m)
    };

    let lf_target_w = frame.point_to_world(build_local_target(lf_rail_m, -spec.foot_stance_half_width_m, lf_lift));
    let rf_target_w = frame.point_to_world(build_local_target(rf_rail_m, spec.foot_stance_half_width_m, rf_lift));
    let lh_target_w = frame.point_to_world(build_local_target(lh_rail_m, -spec.hand_grip_half_width_m, lh_lift));
    let rh_target_w = frame.point_to_world(build_local_target(rh_rail_m, spec.hand_grip_half_width_m, rh_lift));

    let l_hip_w = frame.point_to_world(pelvis_local - rung_right_l * rig.hip_half_width_m);
    let r_hip_w = frame.point_to_world(pelvis_local + rung_right_l * rig.hip_half_width_m);
    let l_sh_w = frame.point_to_world(shoulders_center_local - rung_right_l * rig.shoulder_half_width_m);
    let r_sh_w = frame.point_to_world(shoulders_center_local + rung_right_l * rig.shoulder_half_width_m);

    // Outward pole vectors flare knees and elbows cleanly away from the ladder rails and rungs.
    let l_knee_pole_w =
        try_normalize(frame.dir_to_world(normal_l * 0.90 - rung_right_l * 0.44)).unwrap_or(ladder_normal_world);
    let r_knee_pole_w =
        try_normalize(frame.dir_to_world(normal_l * 0.90 + rung_right_l * 0.44)).unwrap_or(ladder_normal_world);
    let l_elbow_pole_w = try_normalize(frame.dir_to_world(normal_l * 0.70 - rung_right_l * 0.65 - rail_up_l * 0.30))
        .unwrap_or(ladder_normal_world);
    let r_elbow_pole_w = try_normalize(frame.dir_to_world(normal_l * 0.70 + rung_right_l * 0.65 - rail_up_l * 0.30))
        .unwrap_or(ladder_normal_world);

    let left_foot = solve_limb(
        l_hip_w,
        lf_target_w,
        l_knee_pole_w,
        rig.upper_leg_len_m,
        rig.lower_leg_len_m,
        rig.soft_limit_ratio,
        lf_grip,
        lf_rung,
    )?;
    let right_foot = solve_limb(
        r_hip_w,
        rf_target_w,
        r_knee_pole_w,
        rig.upper_leg_len_m,
        rig.lower_leg_len_m,
        rig.soft_limit_ratio,
        rf_grip,
        rf_rung,
    )?;
    let left_hand = solve_limb(
        l_sh_w,
        lh_target_w,
        l_elbow_pole_w,
        rig.upper_arm_len_m,
        rig.lower_arm_len_m,
        rig.soft_limit_ratio,
        lh_grip,
        lh_rung,
    )?;
    let right_hand = solve_limb(
        r_sh_w,
        rh_target_w,
        r_elbow_pole_w,
        rig.upper_arm_len_m,
        rig.lower_arm_len_m,
        rig.soft_limit_ratio,
        rh_grip,
        rh_rung,
    )?;

    Ok(LadderTargets {
        pelvis_world,
        torso_rotation,
        ladder_normal_world,
        left_hand,
        right_hand,
        left_foot,
        right_foot,
    })
}

#[allow(clippy::too_many_arguments)]
fn solve_limb(
    root: DVec3,
    target: DVec3,
    pole_hint: DVec3,
    upper_len: f64,
    lower_len: f64,
    soft_limit_ratio: f64,
    is_gripping: bool,
    rung_index: usize,
) -> Result<LadderLimbTarget, IkError> {
    let dir = try_normalize(target - root).unwrap_or(DVec3::NEG_Y);
    let chain = TwoBoneChain {
        root,
        mid: root + dir * upper_len + pole_hint * 0.05,
        end: root + dir * (upper_len + lower_len),
        target,
        pole_hint,
        upper_len,
        lower_len,
        soft_limit_ratio,
        local_bone_axis: DVec3::NEG_Y,
        local_pole_axis: DVec3::NEG_Z,
    };
    let ik = solve_two_bone_ik(&chain)?;
    Ok(LadderLimbTarget { target_world: target, pole_hint_world: pole_hint, is_gripping, rung_index, ik })
}

/// Evaluates an alternating 2-rung stride cycle for a limb (`pair_a = true` for even rungs,
/// `false` for odd rungs). Returns `(rail_position_m, outward_lift_m, is_gripping, rung_index)`.
fn eval_alternating_limb(p_rungs: f64, pair_a: bool, spec: &LadderSpec, max_rung: usize) -> (f64, f64, bool, usize) {
    eval_alternating_limb_shifted(p_rungs, 0.0, pair_a, spec, max_rung)
}

fn eval_alternating_limb_shifted(
    p_rungs: f64,
    rung_shift: f64,
    pair_a: bool,
    spec: &LadderSpec,
    max_rung: usize,
) -> (f64, f64, bool, usize) {
    let cycle = libm::floor(p_rungs * 0.5);
    let frac = p_rungs * 0.5 - cycle; // in [0, 1)
    let base_even = 2.0 * cycle + rung_shift;

    let clamp_rung = |r: f64| -> f64 { clamp(r, 0.0, max_rung as f64) };

    let (start_r, end_r, half_u, active) = if pair_a {
        // Pair A moves during first half-cycle [0.0, 0.5) from base_even -> base_even + 2,
        // and holds steady at base_even + 2 during [0.5, 1.0).
        if frac < 0.5 {
            (clamp_rung(base_even), clamp_rung(base_even + 2.0), frac * 2.0, true)
        } else {
            let hold = clamp_rung(base_even + 2.0);
            (hold, hold, 1.0, false)
        }
    } else {
        // Pair B holds steady at base_even + 1 during [0.0, 0.5),
        // and moves during [0.5, 1.0) from base_even + 1 -> base_even + 3.
        if frac < 0.5 {
            let hold = clamp_rung(base_even + 1.0);
            (hold, hold, 0.0, false)
        } else {
            (clamp_rung(base_even + 1.0), clamp_rung(base_even + 3.0), (frac - 0.5) * 2.0, true)
        }
    };

    if !active || libm::fabs(end_r - start_r) < 1e-9 {
        let idx = libm::floor(start_r + 0.5) as usize;
        return (start_r * spec.rung_spacing_m, 0.0, true, idx.min(max_rung));
    }

    if half_u <= RUNG_GRIP_DWELL_FRAC {
        let idx = libm::floor(start_r + 0.5) as usize;
        (start_r * spec.rung_spacing_m, 0.0, true, idx.min(max_rung))
    } else if half_u >= 1.0 - RUNG_GRIP_DWELL_FRAC {
        let idx = libm::floor(end_r + 0.5) as usize;
        (end_r * spec.rung_spacing_m, 0.0, true, idx.min(max_rung))
    } else {
        let w = (half_u - RUNG_GRIP_DWELL_FRAC) / (1.0 - 2.0 * RUNG_GRIP_DWELL_FRAC);
        let s = smoothstep_quintic(w);
        let lift = spec.limb_swing_clearance_m * swing_bell_c1(w);
        let r_interp = start_r + (end_r - start_r) * s;
        let idx = libm::floor(end_r + 0.5) as usize;
        (r_interp * spec.rung_spacing_m, lift, false, idx.min(max_rung))
    }
}
