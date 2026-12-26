//! Fixed 18-joint humanoid pose representation, procedural movement evaluation,
//! movement blending, and validated sub-step interpolation.

use crate::error::{AnimError, check_quat_valid, check_range, check_vec3_finite};
use crate::foot_lock::{FootLockConfig, LowerBodySolution, Stance};
use crate::math::{
    canonical_unit_quat, canonical_vec3, canonical_zero, clamp, quat_angle_between, quat_from_axis_angle,
    quat_normalize, quat_slerp, rotate_vec, swing_bell_c1, try_normalize, vec_len,
};
use crate::movement::{Movement, MovementDesc, MovementSet};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Joint {
    Pelvis = 0,
    Spine = 1,
    Chest = 2,
    Head = 3,
    LeftShoulder = 4,
    LeftElbow = 5,
    LeftHand = 6,
    RightShoulder = 7,
    RightElbow = 8,
    RightHand = 9,
    LeftHip = 10,
    LeftKnee = 11,
    LeftAnkle = 12,
    LeftFoot = 13,
    RightHip = 14,
    RightKnee = 15,
    RightAnkle = 16,
    RightFoot = 17,
}

impl Joint {
    pub const COUNT: usize = 18;

    pub const ALL: [Joint; Self::COUNT] = [
        Self::Pelvis,
        Self::Spine,
        Self::Chest,
        Self::Head,
        Self::LeftShoulder,
        Self::LeftElbow,
        Self::LeftHand,
        Self::RightShoulder,
        Self::RightElbow,
        Self::RightHand,
        Self::LeftHip,
        Self::LeftKnee,
        Self::LeftAnkle,
        Self::LeftFoot,
        Self::RightHip,
        Self::RightKnee,
        Self::RightAnkle,
        Self::RightFoot,
    ];

    pub const UPPER_BODY: [Joint; 10] = [
        Self::Pelvis,
        Self::Spine,
        Self::Chest,
        Self::Head,
        Self::LeftShoulder,
        Self::LeftElbow,
        Self::LeftHand,
        Self::RightShoulder,
        Self::RightElbow,
        Self::RightHand,
    ];

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pelvis => "pelvis",
            Self::Spine => "spine",
            Self::Chest => "chest",
            Self::Head => "head",
            Self::LeftShoulder => "left_shoulder",
            Self::LeftElbow => "left_elbow",
            Self::LeftHand => "left_hand",
            Self::RightShoulder => "right_shoulder",
            Self::RightElbow => "right_elbow",
            Self::RightHand => "right_hand",
            Self::LeftHip => "left_hip",
            Self::LeftKnee => "left_knee",
            Self::LeftAnkle => "left_ankle",
            Self::LeftFoot => "left_foot",
            Self::RightHip => "right_hip",
            Self::RightKnee => "right_knee",
            Self::RightAnkle => "right_ankle",
            Self::RightFoot => "right_foot",
        }
    }
}

/// Transform of one skeleton joint in SI metres and unit quaternion rotation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointTransform {
    pub position: DVec3,
    pub rotation: DQuat,
}

impl JointTransform {
    pub const IDENTITY: Self = Self { position: DVec3::ZERO, rotation: DQuat::IDENTITY };

    pub fn validate(&self, field: &'static str) -> Result<(), AnimError> {
        check_vec3_finite(field, self.position)?;
        check_quat_valid(field, self.rotation)
    }

    #[inline]
    pub fn canonicalize(self) -> Self {
        Self { position: canonical_vec3(self.position), rotation: canonical_unit_quat(self.rotation) }
    }
}

impl Default for JointTransform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// Complete fixed-size evaluated pose for one body (allocation-free).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyPose {
    pub joints: [JointTransform; Joint::COUNT],
    pub pelvis_offset_y: f64,
    pub left_stance: Stance,
    pub right_stance: Stance,
}

impl BodyPose {
    pub fn identity() -> Self {
        Self {
            joints: [JointTransform::IDENTITY; Joint::COUNT],
            pelvis_offset_y: 0.0,
            left_stance: Stance::Airborne,
            right_stance: Stance::Airborne,
        }
    }

    pub fn validate(&self) -> Result<(), AnimError> {
        for j in Joint::ALL {
            self.joints[j.index()].validate(j.name())?;
        }
        if !self.pelvis_offset_y.is_finite() {
            return Err(AnimError::NonFinite { field: "pelvis_offset_y", value: self.pelvis_offset_y });
        }
        Ok(())
    }

    #[inline]
    pub fn joint(&self, joint: Joint) -> JointTransform {
        self.joints[joint.index()]
    }

    pub fn to_local(&self, root_pos: DVec3, root_rot: DQuat) -> Self {
        let inv = quat_normalize(root_rot).conjugate();
        let mut joints = [JointTransform::IDENTITY; Joint::COUNT];
        for (dst, &j) in joints.iter_mut().zip(&self.joints) {
            *dst = JointTransform {
                position: canonical_vec3(rotate_vec(inv, j.position - root_pos)),
                rotation: canonical_unit_quat(inv * j.rotation),
            };
        }
        Self { joints, ..*self }
    }

    pub fn to_world(&self, root_pos: DVec3, root_rot: DQuat) -> Self {
        self.world_count(root_pos, root_rot, Joint::COUNT)
    }

    pub(crate) fn world_upper(&self, root_pos: DVec3, root_rot: DQuat) -> Self {
        self.world_count(root_pos, root_rot, Joint::UPPER_BODY.len())
    }

    #[inline]
    fn world_count(&self, root_pos: DVec3, root_rot: DQuat, count: usize) -> Self {
        let mut joints = [JointTransform::IDENTITY; Joint::COUNT];
        for (dst, &j) in joints.iter_mut().zip(self.joints.iter()).take(count) {
            *dst = JointTransform {
                position: canonical_vec3(root_pos + rotate_vec(root_rot, j.position)),
                rotation: canonical_unit_quat(root_rot * j.rotation),
            };
        }
        Self { joints, ..*self }
    }
}

/// Largest single-step difference between two poses, for transition jump measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoseJump {
    pub max_translation_m: f64,
    pub max_translation_joint: Joint,
    pub max_rotation_rad: f64,
    pub max_rotation_joint: Joint,
}

/// Measures the maximum per-joint position and rotation jump from `prev` to `next`.
pub fn measure_pose_jump(prev: &BodyPose, next: &BodyPose) -> PoseJump {
    let mut max_translation_m = 0.0;
    let mut max_translation_joint = Joint::Pelvis;
    let mut max_rotation_rad = 0.0;
    let mut max_rotation_joint = Joint::Pelvis;

    for j in Joint::ALL {
        let a = prev.joints[j.index()];
        let b = next.joints[j.index()];
        let dt = vec_len(b.position - a.position);
        if dt > max_translation_m {
            max_translation_m = dt;
            max_translation_joint = j;
        }
        let dr = quat_angle_between(a.rotation, b.rotation);
        if dr > max_rotation_rad {
            max_rotation_rad = dr;
            max_rotation_joint = j;
        }
    }

    PoseJump { max_translation_m, max_translation_joint, max_rotation_rad, max_rotation_joint }
}

/// Smoothly interpolates between step `N` (`a`) and step `N+1` (`b`) with `alpha` in `[0.0, 1.0]`.
pub fn interpolate_poses(a: &BodyPose, b: &BodyPose, alpha: f64) -> Result<BodyPose, AnimError> {
    check_range("alpha", alpha, 0.0, 1.0)?;
    a.validate()?;
    b.validate()?;
    Ok(interpolate_poses_validated(a, b, alpha))
}

#[inline]
pub(crate) fn interpolate_poses_validated(a: &BodyPose, b: &BodyPose, alpha: f64) -> BodyPose {
    if alpha == 0.0 {
        return *a;
    }
    if alpha == 1.0 {
        return *b;
    }

    let inv = 1.0 - alpha;
    let mut joints = [JointTransform::IDENTITY; Joint::COUNT];
    for (dst, (&ja, &jb)) in joints.iter_mut().zip(a.joints.iter().zip(&b.joints)) {
        *dst = JointTransform {
            position: canonical_vec3(ja.position * inv + jb.position * alpha),
            rotation: canonical_unit_quat(quat_slerp(ja.rotation, jb.rotation, alpha)),
        };
    }

    BodyPose {
        joints,
        pelvis_offset_y: canonical_zero(a.pelvis_offset_y * inv + b.pelvis_offset_y * alpha),
        left_stance: if alpha < 0.5 { a.left_stance } else { b.left_stance },
        right_stance: if alpha < 0.5 { a.right_stance } else { b.right_stance },
    }
}

/// Body proportions used for procedural upper/lower body evaluation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SkeletonDims {
    pub standing_pelvis_y: f64,
    pub spine_len: f64,
    pub chest_len: f64,
    pub head_offset: f64,
    pub shoulder_half_w: f64,
    pub upper_arm_len: f64,
    pub lower_arm_len: f64,
    pub hip_half_w: f64,
    pub upper_leg_len: f64,
    pub lower_leg_len: f64,
    pub ankle_height: f64,
}

impl SkeletonDims {
    pub fn from_foot_lock(cfg: &FootLockConfig) -> Self {
        Self {
            standing_pelvis_y: cfg.upper_leg_len_m + cfg.lower_leg_len_m,
            spine_len: 0.22,
            chest_len: 0.24,
            head_offset: 0.26,
            shoulder_half_w: 0.20,
            upper_arm_len: 0.29,
            lower_arm_len: 0.26,
            hip_half_w: cfg.hip_half_width_m,
            upper_leg_len: cfg.upper_leg_len_m,
            lower_leg_len: cfg.lower_leg_len_m,
            ankle_height: cfg.ankle_height_m,
        }
    }
}

/// Evaluates one movement descriptor at normalized `phase` in body-local space (`-Z` forward, `+Y` up).
pub(crate) fn eval_movement_local(
    desc: &MovementDesc,
    phase: f64,
    turn_rate_rad_s: f64,
    crouch_scale: f64,
    dims: &SkeletonDims,
    skip_legs: bool,
) -> BodyPose {
    let angle = 2.0 * PI * phase;
    let s = libm::sin(angle);
    let s2 = 2.0 * s * libm::cos(angle);
    let envelope = if desc.id == Movement::Land { swing_bell_c1(phase) } else { 1.0 };

    let pelvis_drop = match desc.id {
        Movement::Crouch | Movement::CrouchWalk => desc.pelvis_height_offset_m * crouch_scale,
        _ => desc.pelvis_height_offset_m * envelope,
    };
    let pelvis_y = dims.standing_pelvis_y + pelvis_drop + desc.pelvis_bob_m * s2;
    let torso_lean = desc.torso_lean_rad * envelope;
    let torso_twist = 0.16 * desc.arm_swing_rad * s;
    let turn_bank = clamp(turn_rate_rad_s * 0.06, -0.18, 0.18);

    // Right-handed Y-up facing -Z: negative X rotation pitches +Y toward -Z (forward).
    let pelvis_pos = DVec3::new(0.0, pelvis_y, 0.0);
    let pelvis_rot =
        quat_normalize(quat_from_axis_angle(DVec3::Z, -turn_bank) * quat_from_axis_angle(DVec3::X, -torso_lean * 0.30));
    let spine_rot = pelvis_rot
        * quat_from_axis_angle(DVec3::Y, torso_twist * 0.45)
        * quat_from_axis_angle(DVec3::X, -torso_lean * 0.35);
    let chest_rot = quat_normalize(
        spine_rot
            * quat_from_axis_angle(DVec3::Y, torso_twist * 0.55)
            * quat_from_axis_angle(DVec3::X, -torso_lean * 0.35),
    );
    // Keep head counter-pitched to look forward along the horizon.
    let head_rot =
        quat_from_axis_angle(DVec3::Y, -torso_twist * 0.35) * quat_from_axis_angle(DVec3::X, torso_lean * 0.25);

    let spine_pos = pelvis_pos + rotate_vec(pelvis_rot, DVec3::new(0.0, dims.spine_len, 0.0));
    let chest_pos = spine_pos + rotate_vec(spine_rot, DVec3::new(0.0, dims.chest_len, 0.0));
    let head_pos = chest_pos + rotate_vec(chest_rot, DVec3::new(0.0, dims.head_offset, 0.0));

    let mut joints = [JointTransform::IDENTITY; Joint::COUNT];
    joints[Joint::Pelvis.index()] = JointTransform { position: pelvis_pos, rotation: pelvis_rot };
    joints[Joint::Spine.index()] = JointTransform { position: spine_pos, rotation: spine_rot };
    joints[Joint::Chest.index()] = JointTransform { position: chest_pos, rotation: chest_rot };
    joints[Joint::Head.index()] = JointTransform { position: head_pos, rotation: head_rot };

    // Arms swing opposite the legs; climb alternates upward reaches; fall lifts arms slightly for balance.
    for (side_idx, sign, wave) in [(0usize, -1.0_f64, s), (1usize, 1.0_f64, -s)] {
        let shoulder_pos = chest_pos + rotate_vec(chest_rot, DVec3::new(sign * dims.shoulder_half_w, 0.04, 0.0));
        let (upper_pitch, elbow_bend, flare) = match desc.id {
            Movement::Climb => (1.85 + 0.45 * wave, desc.elbow_bend_rad + 0.25 * (1.0 - wave), 0.12),
            Movement::Fall => (0.65 + 0.12 * wave, desc.elbow_bend_rad, 0.32),
            Movement::Land => (0.35 * envelope, desc.elbow_bend_rad + 0.25 * envelope, 0.16 * envelope),
            _ => (desc.arm_swing_rad * wave, desc.elbow_bend_rad + 0.15 * desc.arm_swing_rad * (1.0 + wave), 0.06),
        };
        let shoulder_rot =
            chest_rot * quat_from_axis_angle(DVec3::Z, sign * flare) * quat_from_axis_angle(DVec3::X, upper_pitch);
        let elbow_pos = shoulder_pos + rotate_vec(shoulder_rot, DVec3::new(0.0, -dims.upper_arm_len, 0.0));
        let elbow_rot = shoulder_rot * quat_from_axis_angle(DVec3::X, elbow_bend);
        let hand_pos = elbow_pos + rotate_vec(elbow_rot, DVec3::new(0.0, -dims.lower_arm_len, 0.0));

        let base = if side_idx == 0 { Joint::LeftShoulder.index() } else { Joint::RightShoulder.index() };
        joints[base] = JointTransform { position: shoulder_pos, rotation: shoulder_rot };
        joints[base + 1] = JointTransform { position: elbow_pos, rotation: elbow_rot };
        joints[base + 2] = JointTransform { position: hand_pos, rotation: elbow_rot };
    }

    if !skip_legs {
        // Procedural legs (used directly when airborne/climbing).
        for (side_idx, sign, wave) in [(0usize, -1.0_f64, -s), (1usize, 1.0_f64, s)] {
            let hip_pos = pelvis_pos + rotate_vec(pelvis_rot, DVec3::new(sign * dims.hip_half_w, 0.0, 0.0));
            let (thigh_pitch, knee_bend) = match desc.id {
                Movement::Climb => (0.75 + 0.35 * wave, desc.knee_bend_rad + 0.30 * (0.5 + 0.5 * wave)),
                Movement::Fall => (0.28 + 0.10 * wave, desc.knee_bend_rad + 0.12 * (0.5 + 0.5 * wave)),
                Movement::Crouch | Movement::CrouchWalk => (
                    0.45 * crouch_scale + desc.leg_swing_rad * wave,
                    desc.knee_bend_rad * crouch_scale + 0.35 * desc.foot_lift_m.min(0.4) * (0.5 + 0.5 * wave),
                ),
                Movement::Land => (0.35 * envelope, desc.knee_bend_rad + 0.55 * envelope),
                _ => (desc.leg_swing_rad * wave, desc.knee_bend_rad + desc.foot_lift_m * 1.4 * (0.5 + 0.5 * wave)),
            };
            let hip_rot = quat_from_axis_angle(DVec3::X, thigh_pitch);
            let knee_pos = hip_pos + rotate_vec(hip_rot, DVec3::new(0.0, -dims.upper_leg_len, 0.0));
            let knee_rot = hip_rot * quat_from_axis_angle(DVec3::X, -knee_bend);
            let ankle_pos = knee_pos + rotate_vec(knee_rot, DVec3::new(0.0, -dims.lower_leg_len, 0.0));
            let foot_rot = DQuat::IDENTITY;
            let foot_pos = ankle_pos + DVec3::new(0.0, -dims.ankle_height, 0.0);

            let base = if side_idx == 0 { Joint::LeftHip.index() } else { Joint::RightHip.index() };
            joints[base] = JointTransform { position: hip_pos, rotation: hip_rot };
            joints[base + 1] = JointTransform { position: knee_pos, rotation: knee_rot };
            joints[base + 2] = JointTransform { position: ankle_pos, rotation: foot_rot };
            joints[base + 3] = JointTransform { position: foot_pos, rotation: foot_rot };
        }
    }

    BodyPose { joints, pelvis_offset_y: pelvis_drop, left_stance: Stance::Airborne, right_stance: Stance::Airborne }
}

/// Blends all active movements with positive weight in body-local space (zero heap allocations).
pub(crate) fn blend_movements_local(
    movements: &MovementSet,
    phases: &[f64; Movement::COUNT],
    weights: &[f64; Movement::COUNT],
    turn_rate_rad_s: f64,
    crouch_scale: f64,
    dims: &SkeletonDims,
    skip_legs: bool,
) -> BodyPose {
    let joint_count = if skip_legs { Joint::UPPER_BODY.len() } else { Joint::COUNT };
    let mut accum_w = 0.0;
    let mut out = BodyPose::identity();

    for m in Movement::ALL {
        let w = weights[m.index()];
        if w <= 1e-12 {
            continue;
        }
        let pose =
            eval_movement_local(movements.get(m), phases[m.index()], turn_rate_rad_s, crouch_scale, dims, skip_legs);
        if accum_w == 0.0 {
            out = pose;
            accum_w = w;
        } else {
            let new_w = accum_w + w;
            let t = w / new_w;
            let s = 1.0 - t;
            for i in 0..joint_count {
                out.joints[i].position = out.joints[i].position * s + pose.joints[i].position * t;
                out.joints[i].rotation = quat_slerp(out.joints[i].rotation, pose.joints[i].rotation, t);
            }
            out.pelvis_offset_y = out.pelvis_offset_y * s + pose.pelvis_offset_y * t;
            accum_w = new_w;
        }
    }

    for i in 0..joint_count {
        out.joints[i] = out.joints[i].canonicalize();
    }
    out.pelvis_offset_y = canonical_zero(out.pelvis_offset_y);
    out
}

/// Overwrites pelvis vertical offset and both lower-body chains from a solved `FootSolver` result.
pub(crate) fn apply_foot_lock(pose: &mut BodyPose, sol: &LowerBodySolution, root_rot: DQuat) {
    let up_w = try_normalize(rotate_vec(root_rot, DVec3::Y)).unwrap_or(DVec3::Y);
    let drop = up_w * sol.pelvis_offset_y;
    for j in Joint::UPPER_BODY {
        pose.joints[j.index()].position = canonical_vec3(pose.joints[j.index()].position + drop);
    }

    for (base, foot) in [(Joint::LeftHip.index(), sol.left), (Joint::RightHip.index(), sol.right)] {
        pose.joints[base] = JointTransform {
            position: canonical_vec3(foot.leg_ik.root_pos),
            rotation: canonical_unit_quat(foot.leg_ik.upper_rotation),
        };
        pose.joints[base + 1] = JointTransform {
            position: canonical_vec3(foot.leg_ik.mid_pos),
            rotation: canonical_unit_quat(foot.leg_ik.lower_rotation),
        };
        pose.joints[base + 2] = JointTransform {
            position: canonical_vec3(foot.leg_ik.end_pos),
            rotation: canonical_unit_quat(foot.foot_rotation),
        };
        pose.joints[base + 3] = JointTransform {
            position: canonical_vec3(foot.solved_sole_world),
            rotation: canonical_unit_quat(foot.foot_rotation),
        };
    }

    pose.pelvis_offset_y = canonical_zero(sol.pelvis_offset_y);
    pose.left_stance = sol.left.stance;
    pose.right_stance = sol.right.stance;
}
