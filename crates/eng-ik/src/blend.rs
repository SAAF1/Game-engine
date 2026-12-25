//! Motion-driven locomotion weight blending and deterministic skeletal pose blending.
//!
//! Derives smooth, normalized locomotion weights (`idle`, `walk`, `run`, `crouch`, `climb`,
//! `airborne`) from simulated motion using closed-form critically-damped springs (`libm::exp`),
//! and blends multi-clip skeletal poses using shortest-path deterministic SLERP/NLERP plus
//! per-joint additive upper-body layer masking.

use crate::error::{
    IkError, check_finite, check_non_negative, check_positive, check_quat_valid, check_range, check_vec3_finite,
};
use crate::math::{clamp, critically_damped_step, quat_normalize, quat_slerp, smoothstep_quintic};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

/// Validated configuration for motion-driven locomotion weight derivation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocomotionConfig {
    /// Ground-relative speed below which locomotion weight settles to `idle`, m/s (default `0.10`).
    pub idle_speed_mps: f64,
    /// Nominal walking speed where `walk` peaks before blending toward `run`, m/s (default `1.45`).
    pub walk_speed_mps: f64,
    /// Nominal running speed where `run` reaches full weight, m/s (default `4.20`).
    pub run_speed_mps: f64,
    /// Critically-damped smoothing time constant for grounded locomotion transitions, seconds.
    pub blend_tau_s: f64,
    /// Critically-damped smoothing time constant for airborne transitions, seconds.
    pub airborne_tau_s: f64,
    /// Critically-damped smoothing time constant for ladder climbing transitions, seconds.
    pub climb_tau_s: f64,
}

impl Default for LocomotionConfig {
    fn default() -> Self {
        Self {
            idle_speed_mps: 0.10,
            walk_speed_mps: 1.45,
            run_speed_mps: 4.20,
            blend_tau_s: 0.12,
            airborne_tau_s: 0.06,
            climb_tau_s: 0.08,
        }
    }
}

impl LocomotionConfig {
    /// Parses and validates a `LocomotionConfig` from a RON text string.
    pub fn from_ron(src: &str) -> Result<Self, IkError> {
        let cfg: Self = ron::from_str(src).map_err(|e| IkError::RonParse(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Validates speed thresholds (`0 <= idle < walk < run`) and positive time constants.
    pub fn validate(&self) -> Result<(), IkError> {
        check_non_negative("idle_speed_mps", self.idle_speed_mps)?;
        check_positive("walk_speed_mps", self.walk_speed_mps)?;
        check_positive("run_speed_mps", self.run_speed_mps)?;
        if self.walk_speed_mps <= self.idle_speed_mps {
            return Err(IkError::OutOfRange {
                field: "walk_speed_mps",
                value: self.walk_speed_mps,
                min: self.idle_speed_mps + 1e-6,
                max: self.run_speed_mps,
            });
        }
        if self.run_speed_mps <= self.walk_speed_mps {
            return Err(IkError::OutOfRange {
                field: "run_speed_mps",
                value: self.run_speed_mps,
                min: self.walk_speed_mps + 1e-6,
                max: 50.0,
            });
        }
        check_positive("blend_tau_s", self.blend_tau_s)?;
        check_positive("airborne_tau_s", self.airborne_tau_s)?;
        check_positive("climb_tau_s", self.climb_tau_s)?;
        Ok(())
    }
}

/// Simulated character motion inputs for one step of locomotion blending.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocomotionInput {
    /// Horizontal speed relative to the supporting floor/platform, m/s (`>= 0`).
    pub ground_speed_mps: f64,
    /// Normalized crouch posture factor in `[0.0, 1.0]` (`0` = upright, `1` = full crouch).
    pub crouch_ratio: f64,
    /// Whether the character is actively climbing a ladder.
    pub climbing: bool,
    /// Whether the character is supported by walkable ground.
    pub grounded: bool,
}

impl Default for LocomotionInput {
    fn default() -> Self {
        Self { ground_speed_mps: 0.0, crouch_ratio: 0.0, climbing: false, grounded: true }
    }
}

impl LocomotionInput {
    /// Validates all input values.
    pub fn validate(&self) -> Result<(), IkError> {
        check_non_negative("ground_speed_mps", self.ground_speed_mps)?;
        check_range("crouch_ratio", self.crouch_ratio, 0.0, 1.0)?;
        Ok(())
    }
}

/// Normalized locomotion blend weights summing to `1.0`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocomotionWeights {
    pub idle: f64,
    pub walk: f64,
    pub run: f64,
    pub crouch: f64,
    pub climb: f64,
    pub airborne: f64,
}

impl Default for LocomotionWeights {
    fn default() -> Self {
        Self { idle: 1.0, walk: 0.0, run: 0.0, crouch: 0.0, climb: 0.0, airborne: 0.0 }
    }
}

impl LocomotionWeights {
    /// Sum of all six locomotion weights.
    #[inline]
    pub fn sum(&self) -> f64 {
        self.idle + self.walk + self.run + self.crouch + self.climb + self.airborne
    }

    /// Returns the weights in canonical order `[idle, walk, run, crouch, climb, airborne]`.
    #[inline]
    pub fn as_array(&self) -> [f64; 6] {
        [self.idle, self.walk, self.run, self.crouch, self.climb, self.airborne]
    }

    /// Constructs weights from canonical array `[idle, walk, run, crouch, climb, airborne]`.
    #[inline]
    pub fn from_array(a: [f64; 6]) -> Self {
        Self { idle: a[0], walk: a[1], run: a[2], crouch: a[3], climb: a[4], airborne: a[5] }
    }

    /// Returns a normalized copy summing to `1.0`, or an error if any weight is negative/non-finite
    /// or total weight is zero.
    pub fn normalized(&self) -> Result<Self, IkError> {
        let arr = self.as_array();
        let mut sum = 0.0;
        for w in arr {
            if !w.is_finite() || w < 0.0 {
                return Err(IkError::InvalidWeights { sum: w });
            }
            sum += w;
        }
        if sum <= 1e-15 {
            return Err(IkError::InvalidWeights { sum });
        }
        let inv = 1.0 / sum;
        Ok(Self::from_array([arr[0] * inv, arr[1] * inv, arr[2] * inv, arr[3] * inv, arr[4] * inv, arr[5] * inv]))
    }
}

/// Stateful critically-damped locomotion weight blender.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocomotionBlender {
    config: LocomotionConfig,
    weights: LocomotionWeights,
    velocities: [f64; 6],
}

impl LocomotionBlender {
    /// Creates a new `LocomotionBlender` initialized to `idle = 1.0`.
    pub fn new(config: LocomotionConfig) -> Result<Self, IkError> {
        config.validate()?;
        Ok(Self { config, weights: LocomotionWeights::default(), velocities: [0.0; 6] })
    }

    /// Returns the active configuration.
    pub fn config(&self) -> &LocomotionConfig {
        &self.config
    }

    /// Returns the current smoothed normalized weights.
    pub fn weights(&self) -> LocomotionWeights {
        self.weights
    }

    /// Computes instantaneous unsmoothed target weights directly from simulated motion.
    pub fn target_weights(&self, input: &LocomotionInput) -> Result<LocomotionWeights, IkError> {
        input.validate()?;
        if input.climbing {
            return Ok(LocomotionWeights { idle: 0.0, walk: 0.0, run: 0.0, crouch: 0.0, climb: 1.0, airborne: 0.0 });
        }
        if !input.grounded {
            return Ok(LocomotionWeights { idle: 0.0, walk: 0.0, run: 0.0, crouch: 0.0, climb: 0.0, airborne: 1.0 });
        }

        let crouch = clamp(input.crouch_ratio, 0.0, 1.0);
        let upright = 1.0 - crouch;

        let v = input.ground_speed_mps;
        let (raw_idle, raw_walk, raw_run) = if v <= self.config.idle_speed_mps {
            (1.0, 0.0, 0.0)
        } else if v <= self.config.walk_speed_mps {
            let t = (v - self.config.idle_speed_mps) / (self.config.walk_speed_mps - self.config.idle_speed_mps);
            let s = smoothstep_quintic(t);
            (1.0 - s, s, 0.0)
        } else if v <= self.config.run_speed_mps {
            let t = (v - self.config.walk_speed_mps) / (self.config.run_speed_mps - self.config.walk_speed_mps);
            let s = smoothstep_quintic(t);
            (0.0, 1.0 - s, s)
        } else {
            (0.0, 0.0, 1.0)
        };

        Ok(LocomotionWeights {
            idle: raw_idle * upright,
            walk: raw_walk * upright,
            run: raw_run * upright,
            crouch,
            climb: 0.0,
            airborne: 0.0,
        })
    }

    /// Advances all six locomotion weights toward `input` by `dt` seconds using closed-form
    /// critically-damped smoothing, guaranteeing `sum(weights) == 1.0` (`< 1e-12`).
    pub fn step(&mut self, dt: f64, input: &LocomotionInput) -> Result<LocomotionWeights, IkError> {
        check_non_negative("dt", dt)?;
        let target = self.target_weights(input)?;
        if dt == 0.0 {
            return Ok(self.weights);
        }

        let tau = if input.climbing || self.weights.climb > 0.05 {
            self.config.climb_tau_s
        } else if !input.grounded || self.weights.airborne > 0.05 {
            self.config.airborne_tau_s
        } else {
            self.config.blend_tau_s
        };

        let cur = self.weights.as_array();
        let tgt = target.as_array();
        let mut next = [0.0; 6];
        let mut sum = 0.0;
        for i in 0..6 {
            let (val, vel) = critically_damped_step(cur[i], self.velocities[i], tgt[i], dt, tau);
            self.velocities[i] = vel;
            let clamped = if val < 0.0 {
                self.velocities[i] = 0.0;
                0.0
            } else {
                val
            };
            next[i] = clamped;
            sum += clamped;
        }

        if sum <= 1e-15 {
            self.weights = target;
            self.velocities = [0.0; 6];
        } else {
            let inv = 1.0 / sum;
            for w in &mut next {
                *w *= inv;
            }
            self.weights = LocomotionWeights::from_array(next);
        }

        Ok(self.weights)
    }

    /// Snaps the blender immediately to the target weights of `input` (useful on spawn/reset).
    pub fn snap(&mut self, input: &LocomotionInput) -> Result<LocomotionWeights, IkError> {
        self.weights = self.target_weights(input)?;
        self.velocities = [0.0; 6];
        Ok(self.weights)
    }
}

/// Local transform of a single skeleton joint (SI metres, unit quaternion, dimensionless scale).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct JointTransform {
    pub translation: DVec3,
    pub rotation: DQuat,
    pub scale: DVec3,
}

impl JointTransform {
    /// Identity joint transform (`translation = 0`, `rotation = IDENTITY`, `scale = 1`).
    pub const IDENTITY: Self = Self { translation: DVec3::ZERO, rotation: DQuat::IDENTITY, scale: DVec3::ONE };

    /// Validates all fields are finite and rotation is non-degenerate.
    pub fn validate(&self) -> Result<(), IkError> {
        check_vec3_finite("joint.translation", self.translation)?;
        check_quat_valid("joint.rotation", self.rotation)?;
        check_vec3_finite("joint.scale", self.scale)?;
        Ok(())
    }
}

impl Default for JointTransform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// Sampled skeletal pose clip (ordered array of local joint transforms).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoseClip {
    pub name: String,
    pub joints: Vec<JointTransform>,
}

impl PoseClip {
    /// Creates a new pose clip.
    pub fn new(name: impl Into<String>, joints: Vec<JointTransform>) -> Self {
        Self { name: name.into(), joints }
    }

    /// Parses and validates a `PoseClip` from RON.
    pub fn from_ron(src: &str) -> Result<Self, IkError> {
        let clip: Self = ron::from_str(src).map_err(|e| IkError::RonParse(e.to_string()))?;
        clip.validate()?;
        Ok(clip)
    }

    /// Validates non-empty joints and finite/valid transforms.
    pub fn validate(&self) -> Result<(), IkError> {
        if self.joints.is_empty() {
            return Err(IkError::EmptyPose);
        }
        for j in &self.joints {
            j.validate()?;
        }
        Ok(())
    }
}

/// Blends an arbitrary list of `(clip, weight)` pairs into a single deterministic `PoseClip`.
///
/// - Rejects empty lists, mismatched joint counts, negative/non-finite weights, or zero total weight.
/// - For 2 active clips, uses exact `libm` shortest-path **SLERP** on rotations.
/// - For 3+ active clips, uses dominant-hemisphere-aligned **NLERP** on rotations (sign-consistent
///   and order-independent across all clips).
/// - Translations and scales are blended linearly with normalized weights.
pub fn blend_poses(clips: &[(&PoseClip, f64)]) -> Result<PoseClip, IkError> {
    let mut out_joints = Vec::new();
    blend_poses_into(clips, &mut out_joints)?;
    Ok(PoseClip::new("blended", out_joints))
}

/// Zero-allocation variant of [`blend_poses`] that reuses `out_joints` across steps.
pub fn blend_poses_into(clips: &[(&PoseClip, f64)], out_joints: &mut Vec<JointTransform>) -> Result<(), IkError> {
    if clips.is_empty() {
        return Err(IkError::EmptyPose);
    }

    let joint_count = clips[0].0.joints.len();
    if joint_count == 0 {
        return Err(IkError::EmptyPose);
    }

    let mut weight_sum = 0.0;
    let mut active_count = 0usize;
    let mut first_active = 0usize;
    let mut second_active = 0usize;
    let mut dominant_idx = 0usize;
    let mut dominant_weight = -1.0_f64;

    for (idx, (clip, w)) in clips.iter().enumerate() {
        if clip.joints.len() != joint_count {
            return Err(IkError::JointCountMismatch { expected: joint_count, got: clip.joints.len() });
        }
        clip.validate()?;
        if !w.is_finite() || *w < 0.0 {
            return Err(IkError::InvalidWeights { sum: *w });
        }
        weight_sum += *w;
        if *w > 0.0 {
            if active_count == 0 {
                first_active = idx;
            } else if active_count == 1 {
                second_active = idx;
            }
            active_count += 1;
            if *w > dominant_weight {
                dominant_weight = *w;
                dominant_idx = idx;
            }
        }
    }

    if weight_sum <= 1e-15 || active_count == 0 {
        return Err(IkError::InvalidWeights { sum: weight_sum });
    }

    let inv_sum = 1.0 / weight_sum;
    out_joints.clear();
    out_joints.reserve(joint_count);

    if active_count == 1 {
        let only = clips[first_active].0;
        for j in &only.joints {
            out_joints.push(JointTransform {
                translation: j.translation,
                rotation: quat_normalize(j.rotation),
                scale: j.scale,
            });
        }
        return Ok(());
    }

    if active_count == 2 {
        let (clip_a, wa) = clips[first_active];
        let (clip_b, wb) = clips[second_active];
        let t = clamp(wb * inv_sum, 0.0, 1.0);
        let s = clamp(wa * inv_sum, 0.0, 1.0);
        for (&ja, &jb) in clip_a.joints.iter().zip(&clip_b.joints) {
            out_joints.push(JointTransform {
                translation: ja.translation * s + jb.translation * t,
                rotation: quat_slerp(ja.rotation, jb.rotation, t),
                scale: ja.scale * s + jb.scale * t,
            });
        }
        return Ok(());
    }

    // 3+ active clips: hemisphere-align every quaternion to the dominant clip's joint rotation.
    for j in 0..joint_count {
        let ref_q = quat_normalize(clips[dominant_idx].0.joints[j].rotation);
        let mut trans = DVec3::ZERO;
        let mut scale = DVec3::ZERO;
        let mut qx = 0.0;
        let mut qy = 0.0;
        let mut qz = 0.0;
        let mut qw = 0.0;

        for &(clip, raw_w) in clips {
            if raw_w <= 0.0 {
                continue;
            }
            let w = raw_w * inv_sum;
            let jt = clip.joints[j];
            trans += jt.translation * w;
            scale += jt.scale * w;
            let mut q = quat_normalize(jt.rotation);
            let dot = q.x * ref_q.x + q.y * ref_q.y + q.z * ref_q.z + q.w * ref_q.w;
            if dot < 0.0 {
                q = DQuat::from_xyzw(-q.x, -q.y, -q.z, -q.w);
            }
            qx += q.x * w;
            qy += q.y * w;
            qz += q.z * w;
            qw += q.w * w;
        }

        out_joints.push(JointTransform {
            translation: trans,
            rotation: quat_normalize(DQuat::from_xyzw(qx, qy, qz, qw)),
            scale,
        });
    }

    Ok(())
}

/// Applies an additive pose delta onto `base` with per-joint masks (e.g. `0.0` for legs/pelvis,
/// `1.0` for upper spine/arms/head) scaled by `layer_weight` in `[0.0, 1.0]`.
pub fn apply_additive_layer(
    base: &PoseClip,
    additive: &PoseClip,
    joint_masks: &[f64],
    layer_weight: f64,
) -> Result<PoseClip, IkError> {
    let mut out = Vec::new();
    apply_additive_layer_into(&base.joints, &additive.joints, joint_masks, layer_weight, &mut out)?;
    Ok(PoseClip::new(format!("{}+{}", base.name, additive.name), out))
}

/// Zero-allocation variant of [`apply_additive_layer`] operating directly on joint transform slices.
pub fn apply_additive_layer_into(
    base_joints: &[JointTransform],
    additive_joints: &[JointTransform],
    joint_masks: &[f64],
    layer_weight: f64,
    out_joints: &mut Vec<JointTransform>,
) -> Result<(), IkError> {
    if base_joints.is_empty() {
        return Err(IkError::EmptyPose);
    }
    check_range("layer_weight", layer_weight, 0.0, 1.0)?;

    let n = base_joints.len();
    if additive_joints.len() != n {
        return Err(IkError::JointCountMismatch { expected: n, got: additive_joints.len() });
    }
    if joint_masks.len() != n {
        return Err(IkError::JointCountMismatch { expected: n, got: joint_masks.len() });
    }

    out_joints.clear();
    out_joints.reserve(n);

    for ((&b, &a), &mask) in base_joints.iter().zip(additive_joints).zip(joint_masks) {
        b.validate()?;
        a.validate()?;
        check_finite("joint_masks", mask)?;
        let alpha = clamp(mask * layer_weight, 0.0, 1.0);
        if alpha <= 0.0 {
            out_joints.push(JointTransform {
                translation: b.translation,
                rotation: quat_normalize(b.rotation),
                scale: b.scale,
            });
        } else {
            let delta_rot = quat_slerp(DQuat::IDENTITY, a.rotation, alpha);
            out_joints.push(JointTransform {
                translation: b.translation + a.translation * alpha,
                rotation: quat_normalize(quat_normalize(b.rotation) * delta_rot),
                scale: b.scale * (DVec3::ONE + (a.scale - DVec3::ONE) * alpha),
            });
        }
    }

    Ok(())
}
