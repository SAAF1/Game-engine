//! Motion-driven locomotion weight blending and deterministic SLERP/NLERP skeletal pose blending.

use crate::error::{
    IkError, check_finite, check_non_negative, check_positive, check_quat_valid, check_range, check_vec3_finite,
};
use crate::math::{clamp, critically_damped_step, quat_normalize, quat_slerp, smoothstep_quintic};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocomotionConfig {
    pub idle_speed_mps: f64,
    pub walk_speed_mps: f64,
    pub run_speed_mps: f64,
    pub blend_tau_s: f64,
    pub airborne_tau_s: f64,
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
    pub fn from_ron(src: &str) -> Result<Self, IkError> {
        let cfg: Self = ron::from_str(src).map_err(|e| IkError::RonParse(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), IkError> {
        check_non_negative("idle_speed_mps", self.idle_speed_mps)?;
        for (name, val) in [
            ("walk_speed_mps", self.walk_speed_mps),
            ("run_speed_mps", self.run_speed_mps),
            ("blend_tau_s", self.blend_tau_s),
            ("airborne_tau_s", self.airborne_tau_s),
            ("climb_tau_s", self.climb_tau_s),
        ] {
            check_positive(name, val)?;
        }
        check_range("walk_speed_mps", self.walk_speed_mps, self.idle_speed_mps + 1e-6, self.run_speed_mps)?;
        check_range("run_speed_mps", self.run_speed_mps, self.walk_speed_mps + 1e-6, 50.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocomotionInput {
    pub ground_speed_mps: f64,
    pub crouch_ratio: f64,
    pub climbing: bool,
    pub grounded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocomotionWeights {
    pub idle: f64,
    pub walk: f64,
    pub run: f64,
    pub crouch: f64,
    pub climb: f64,
    pub airborne: f64,
}

impl LocomotionWeights {
    #[inline]
    pub fn sum(&self) -> f64 {
        self.idle + self.walk + self.run + self.crouch + self.climb + self.airborne
    }
    #[inline]
    pub fn as_array(&self) -> [f64; 6] {
        [self.idle, self.walk, self.run, self.crouch, self.climb, self.airborne]
    }
    #[inline]
    pub fn from_array(a: [f64; 6]) -> Self {
        Self { idle: a[0], walk: a[1], run: a[2], crouch: a[3], climb: a[4], airborne: a[5] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocomotionBlender {
    config: LocomotionConfig,
    weights: LocomotionWeights,
    velocities: [f64; 6],
}

impl LocomotionBlender {
    pub fn new(config: LocomotionConfig) -> Result<Self, IkError> {
        config.validate()?;
        Ok(Self {
            config,
            weights: LocomotionWeights::from_array([1.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
            velocities: [0.0; 6],
        })
    }

    pub fn weights(&self) -> LocomotionWeights {
        self.weights
    }

    pub fn target_weights(&self, input: &LocomotionInput) -> Result<LocomotionWeights, IkError> {
        check_non_negative("ground_speed_mps", input.ground_speed_mps)?;
        check_range("crouch_ratio", input.crouch_ratio, 0.0, 1.0)?;
        if input.climbing {
            return Ok(LocomotionWeights::from_array([0.0, 0.0, 0.0, 0.0, 1.0, 0.0]));
        }
        if !input.grounded {
            return Ok(LocomotionWeights::from_array([0.0, 0.0, 0.0, 0.0, 0.0, 1.0]));
        }
        let crouch = clamp(input.crouch_ratio, 0.0, 1.0);
        let u = 1.0 - crouch;
        let v = input.ground_speed_mps;
        let (ri, rw, rr) = if v <= self.config.idle_speed_mps {
            (1.0, 0.0, 0.0)
        } else if v <= self.config.walk_speed_mps {
            let s = smoothstep_quintic(
                (v - self.config.idle_speed_mps) / (self.config.walk_speed_mps - self.config.idle_speed_mps),
            );
            (1.0 - s, s, 0.0)
        } else if v <= self.config.run_speed_mps {
            let s = smoothstep_quintic(
                (v - self.config.walk_speed_mps) / (self.config.run_speed_mps - self.config.walk_speed_mps),
            );
            (0.0, 1.0 - s, s)
        } else {
            (0.0, 0.0, 1.0)
        };
        Ok(LocomotionWeights::from_array([ri * u, rw * u, rr * u, crouch, 0.0, 0.0]))
    }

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
        let (cur, tgt) = (self.weights.as_array(), target.as_array());
        let (mut next, mut sum) = ([0.0; 6], 0.0);
        for i in 0..6 {
            let (val, vel) = critically_damped_step(cur[i], self.velocities[i], tgt[i], dt, tau);
            self.velocities[i] = if val < 0.0 { 0.0 } else { vel };
            next[i] = val.max(0.0);
            sum += next[i];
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
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct JointTransform {
    pub translation: DVec3,
    pub rotation: DQuat,
    pub scale: DVec3,
}

impl JointTransform {
    pub const IDENTITY: Self = Self { translation: DVec3::ZERO, rotation: DQuat::IDENTITY, scale: DVec3::ONE };

    pub fn validate(&self) -> Result<(), IkError> {
        check_vec3_finite("joint.translation", self.translation)?;
        check_quat_valid("joint.rotation", self.rotation)?;
        check_vec3_finite("joint.scale", self.scale)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoseClip {
    pub name: String,
    pub joints: Vec<JointTransform>,
}

impl PoseClip {
    pub fn new(name: impl Into<String>, joints: Vec<JointTransform>) -> Self {
        Self { name: name.into(), joints }
    }

    pub fn from_ron(src: &str) -> Result<Self, IkError> {
        let clip: Self = ron::from_str(src).map_err(|e| IkError::RonParse(e.to_string()))?;
        clip.validate()?;
        Ok(clip)
    }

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

pub fn blend_poses(clips: &[(&PoseClip, f64)]) -> Result<PoseClip, IkError> {
    let mut out = Vec::new();
    blend_poses_into(clips, &mut out)?;
    Ok(PoseClip::new("blended", out))
}

pub fn blend_poses_into(clips: &[(&PoseClip, f64)], out_joints: &mut Vec<JointTransform>) -> Result<(), IkError> {
    if clips.is_empty() || clips[0].0.joints.is_empty() {
        return Err(IkError::EmptyPose);
    }
    let n = clips[0].0.joints.len();
    let (mut wsum, mut active, mut first, mut second, mut dom, mut dom_w) = (0.0, 0usize, 0, 0, 0, -1.0);
    for (idx, (clip, w)) in clips.iter().enumerate() {
        if clip.joints.len() != n {
            return Err(IkError::JointCountMismatch { expected: n, got: clip.joints.len() });
        }
        clip.validate()?;
        if !w.is_finite() || *w < 0.0 {
            return Err(IkError::InvalidWeights { sum: *w });
        }
        wsum += *w;
        if *w > 0.0 {
            if active == 0 {
                first = idx;
            } else if active == 1 {
                second = idx;
            }
            active += 1;
            if *w > dom_w {
                dom_w = *w;
                dom = idx;
            }
        }
    }
    if wsum <= 1e-15 || active == 0 {
        return Err(IkError::InvalidWeights { sum: wsum });
    }
    let inv = 1.0 / wsum;
    out_joints.clear();
    out_joints.reserve(n);
    if active == 2 {
        let ((ca, wa), (cb, wb)) = (clips[first], clips[second]);
        let (s, t) = (clamp(wa * inv, 0.0, 1.0), clamp(wb * inv, 0.0, 1.0));
        for (&ja, &jb) in ca.joints.iter().zip(&cb.joints) {
            out_joints.push(JointTransform {
                translation: ja.translation * s + jb.translation * t,
                rotation: quat_slerp(ja.rotation, jb.rotation, t),
                scale: ja.scale * s + jb.scale * t,
            });
        }
        return Ok(());
    }
    for j in 0..n {
        let ref_q = quat_normalize(clips[dom].0.joints[j].rotation);
        let (mut tr, mut sc, mut acc) = (DVec3::ZERO, DVec3::ZERO, [0.0; 4]);
        for &(clip, raw_w) in clips {
            if raw_w <= 0.0 {
                continue;
            }
            let w = raw_w * inv;
            let jt = clip.joints[j];
            tr += jt.translation * w;
            sc += jt.scale * w;
            let q = quat_normalize(jt.rotation);
            let sign = if q.x * ref_q.x + q.y * ref_q.y + q.z * ref_q.z + q.w * ref_q.w < 0.0 { -w } else { w };
            acc[0] += q.x * sign;
            acc[1] += q.y * sign;
            acc[2] += q.z * sign;
            acc[3] += q.w * sign;
        }
        out_joints.push(JointTransform {
            translation: tr,
            rotation: quat_normalize(DQuat::from_xyzw(acc[0], acc[1], acc[2], acc[3])),
            scale: sc,
        });
    }
    Ok(())
}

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
        let br = quat_normalize(b.rotation);
        let jt = if alpha <= 0.0 {
            JointTransform { translation: b.translation, rotation: br, scale: b.scale }
        } else {
            JointTransform {
                translation: b.translation + a.translation * alpha,
                rotation: quat_normalize(br * quat_slerp(DQuat::IDENTITY, a.rotation, alpha)),
                scale: b.scale * (DVec3::ONE + (a.scale - DVec3::ONE) * alpha),
            }
        };
        out_joints.push(jt);
    }
    Ok(())
}
