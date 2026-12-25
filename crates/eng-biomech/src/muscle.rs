//! Torque-limited Hill-type joint actuators, PD + gravity compensation, and metabolic fatigue.

use crate::error::{BiomechError, check_non_negative, check_positive, check_range};
use crate::math::{quat_normalize, quat_to_scaled_axis, vec3_len};
use crate::skeleton::{BoneId, Pose, SkeletonSpec, WorldTransforms, compute_fk};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

/// External world-space force applied to an anatomical segment.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalForce {
    pub bone: BoneId,
    pub force_world_n: DVec3,
    pub application_point_world: DVec3,
}

/// Parameters of a single torque-limited Hill-type joint actuator.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MuscleActuator {
    pub bone: BoneId,
    pub max_torque_nm: f64,
    pub max_omega_rad_s: f64,
    pub hill_shape: f64,
    pub eccentric_multiplier: f64,
    pub kp: f64,
    pub kd: f64,
    pub fatigue_rate: f64,
    pub recovery_rate: f64,
    pub fatigue_torque_floor: f64,
}

impl MuscleActuator {
    pub fn validate(&self) -> Result<(), BiomechError> {
        check_non_negative("actuator.max_torque_nm", self.max_torque_nm)?;
        check_positive("actuator.max_omega_rad_s", self.max_omega_rad_s)?;
        check_range("actuator.hill_shape", self.hill_shape, 0.05, 2.0)?;
        check_range("actuator.eccentric_multiplier", self.eccentric_multiplier, 1.0, 2.0)?;
        check_non_negative("actuator.kp", self.kp)?;
        check_non_negative("actuator.kd", self.kd)?;
        check_non_negative("actuator.fatigue_rate", self.fatigue_rate)?;
        check_non_negative("actuator.recovery_rate", self.recovery_rate)?;
        check_range("actuator.fatigue_torque_floor", self.fatigue_torque_floor, 0.05, 1.0)
    }

    /// Hill (1938) force-velocity multiplier with `C^1`-continuous eccentric asymptote (Zajac 1989).
    #[inline]
    pub fn velocity_factor(&self, omega_along_torque: f64) -> f64 {
        if !omega_along_torque.is_finite() {
            return if omega_along_torque.is_infinite() && omega_along_torque.is_sign_negative() {
                self.eccentric_multiplier
            } else {
                0.0
            };
        }
        let v_rel = omega_along_torque / self.max_omega_rad_s;
        if v_rel >= 1.0 {
            0.0
        } else if v_rel >= 0.0 {
            (1.0 - v_rel) / (1.0 + v_rel / self.hill_shape)
        } else {
            let ecc_excess = self.eccentric_multiplier - 1.0;
            if ecc_excess <= 1e-12 {
                return 1.0;
            }
            let ku = ((1.0 + 1.0 / self.hill_shape) / ecc_excess) * (-v_rel);
            if ku.is_finite() { 1.0 + ecc_excess * ku / (1.0 + ku) } else { self.eccentric_multiplier }
        }
    }

    /// Fatigue multiplier in `[fatigue_torque_floor, 1.0]` (`NaN` falls back to floor).
    #[inline]
    pub fn fatigue_factor(&self, fatigue: f64) -> f64 {
        if !fatigue.is_finite() {
            return self.fatigue_torque_floor;
        }
        1.0 - (1.0 - self.fatigue_torque_floor) * fatigue.clamp(0.0, 1.0)
    }

    #[inline]
    pub fn available_torque_nm(&self, omega_along_torque: f64, fatigue: f64) -> f64 {
        self.max_torque_nm * self.velocity_factor(omega_along_torque) * self.fatigue_factor(fatigue)
    }
}

/// Complete 17-joint actuator rig for an articulated humanoid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MuscleRig {
    pub actuators: [MuscleActuator; BoneId::COUNT],
}

impl MuscleRig {
    pub fn adult_default() -> Self {
        Self::scaled(1.75, 75.0).expect("default adult muscle rig is valid")
    }

    /// Scales torques allometrically (`(M/75)^(2/3) * (H/1.75)`) and speeds by `(1.75/H)^(1/2)`.
    pub fn scaled(height_m: f64, mass_kg: f64) -> Result<Self, BiomechError> {
        check_positive("height_m", height_m)?;
        check_positive("mass_kg", mass_kg)?;
        let torque_scale = libm::pow(mass_kg / 75.0, 2.0 / 3.0) * (height_m / 1.75);
        let omega_scale = libm::sqrt(1.75 / height_m);
        let mk = |bone, max_t, max_w, kp, kd, fatigue_rate| MuscleActuator {
            bone,
            max_torque_nm: max_t * torque_scale,
            max_omega_rad_s: max_w * omega_scale,
            hill_shape: 0.25,
            eccentric_multiplier: 1.25,
            kp: kp * torque_scale,
            kd: kd * torque_scale,
            fatigue_rate,
            recovery_rate: 0.14,
            fatigue_torque_floor: 0.45,
        };
        use BoneId::*;
        let actuators = [
            mk(Pelvis, 0.0, 10.0, 0.0, 0.0, 0.0),
            mk(Lumbar, 200.0, 6.5, 420.0, 42.0, 0.06),
            mk(Thorax, 140.0, 7.5, 300.0, 30.0, 0.06),
            mk(Neck, 35.0, 11.0, 75.0, 7.5, 0.07),
            mk(Head, 22.0, 12.0, 45.0, 4.5, 0.07),
            mk(LeftUpperArm, 65.0, 12.5, 130.0, 12.0, 0.09),
            mk(LeftForearm, 55.0, 14.5, 95.0, 8.5, 0.09),
            mk(LeftHand, 18.0, 18.0, 32.0, 2.8, 0.11),
            mk(RightUpperArm, 65.0, 12.5, 130.0, 12.0, 0.09),
            mk(RightForearm, 55.0, 14.5, 95.0, 8.5, 0.09),
            mk(RightHand, 18.0, 18.0, 32.0, 2.8, 0.11),
            mk(LeftThigh, 180.0, 10.5, 360.0, 34.0, 0.06),
            mk(LeftShin, 150.0, 12.5, 290.0, 26.0, 0.07),
            mk(LeftFoot, 120.0, 11.0, 220.0, 20.0, 0.07),
            mk(RightThigh, 180.0, 10.5, 360.0, 34.0, 0.06),
            mk(RightShin, 150.0, 12.5, 290.0, 26.0, 0.07),
            mk(RightFoot, 120.0, 11.0, 220.0, 20.0, 0.07),
        ];
        let rig = Self { actuators };
        rig.validate()?;
        Ok(rig)
    }

    pub fn from_ron(source: &str) -> Result<Self, BiomechError> {
        let rig: Self = ron::from_str(source)?;
        rig.validate()?;
        Ok(rig)
    }
    pub fn to_ron(&self) -> Result<String, BiomechError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
    pub fn validate(&self) -> Result<(), BiomechError> {
        for (idx, expected) in BoneId::ALL.iter().enumerate() {
            if self.actuators[idx].bone != *expected {
                return Err(BiomechError::MissingSegment(*expected));
            }
            self.actuators[idx].validate()?;
        }
        Ok(())
    }
    #[inline]
    pub fn get(&self, bone: BoneId) -> &MuscleActuator {
        &self.actuators[bone.index()]
    }

    /// Recursive distal-to-proximal gravity + external-load compensation torques (parent-local N·m)
    /// and effective downstream scalar rotational inertias (kg·m²).
    pub fn compute_gravity_compensation(
        spec: &SkeletonSpec,
        transforms: &WorldTransforms,
        external_loads: &[ExternalForce],
        gravity_world: DVec3,
    ) -> ([DVec3; BoneId::COUNT], [f64; BoneId::COUNT]) {
        let (mut net_f, mut net_m) = ([DVec3::ZERO; BoneId::COUNT], [DVec3::ZERO; BoneId::COUNT]);
        let (mut eff_i, mut sub_m, mut sub_com) =
            ([0.0; BoneId::COUNT], [0.0; BoneId::COUNT], [DVec3::ZERO; BoneId::COUNT]);
        for idx in 0..BoneId::COUNT {
            let (seg, s) = (&spec.segments[idx], &transforms.segments[idx]);
            let fg = gravity_world * seg.mass_kg;
            let r_com = s.com_pos - s.joint_pos;
            net_f[idx] = fg;
            net_m[idx] = r_com.cross(fg);
            let i_mean = (seg.inertia_principal.x + seg.inertia_principal.y + seg.inertia_principal.z) / 3.0;
            eff_i[idx] = i_mean + seg.mass_kg * r_com.length_squared();
            sub_m[idx] = seg.mass_kg;
            sub_com[idx] = s.com_pos * seg.mass_kg;
        }
        for ext in external_loads {
            let idx = ext.bone.index();
            net_f[idx] += ext.force_world_n;
            net_m[idx] += (ext.application_point_world - transforms.segments[idx].joint_pos).cross(ext.force_world_n);
        }
        for idx in (1..BoneId::COUNT).rev() {
            if let Some(pid) = spec.segments[idx].parent {
                let p = pid.index();
                let r_pc = transforms.segments[idx].joint_pos - transforms.segments[p].joint_pos;
                net_f[p] += net_f[idx];
                net_m[p] += net_m[idx] + r_pc.cross(net_f[idx]);
                if sub_m[idx] > 0.0 {
                    let c_com = sub_com[idx] / sub_m[idx];
                    let d_c = (c_com - transforms.segments[idx].joint_pos).length_squared();
                    let d_p = (c_com - transforms.segments[p].joint_pos).length_squared();
                    eff_i[p] += (eff_i[idx] - sub_m[idx] * d_c).max(0.0) + sub_m[idx] * d_p;
                    sub_m[p] += sub_m[idx];
                    sub_com[p] += sub_com[idx];
                }
            }
        }
        let mut out = [DVec3::ZERO; BoneId::COUNT];
        for idx in 1..BoneId::COUNT {
            if let Some(pid) = spec.segments[idx].parent {
                out[idx] = transforms.segments[pid.index()].rotation.conjugate() * (-net_m[idx]);
            }
        }
        (out, eff_i)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn solve_pose_drive(
        &self,
        spec: &SkeletonSpec,
        current_pose: &Pose,
        target_pose: &Pose,
        exertion: &ExertionState,
        external_loads: &[ExternalForce],
        gravity_world: DVec3,
        gain_scale: f64,
    ) -> [JointDriveCommand; BoneId::COUNT] {
        let transforms = compute_fk(spec, current_pose);
        self.solve_pose_drive_with_transforms(
            spec,
            current_pose,
            &transforms,
            target_pose,
            exertion,
            external_loads,
            gravity_world,
            gain_scale,
        )
    }

    /// Reuses precomputed `WorldTransforms`; `gain_scale` is sanitized and clamped to `[0, 1]`.
    #[allow(clippy::too_many_arguments)]
    pub fn solve_pose_drive_with_transforms(
        &self,
        spec: &SkeletonSpec,
        current_pose: &Pose,
        transforms: &WorldTransforms,
        target_pose: &Pose,
        exertion: &ExertionState,
        external_loads: &[ExternalForce],
        gravity_world: DVec3,
        gain_scale: f64,
    ) -> [JointDriveCommand; BoneId::COUNT] {
        let scale = if gain_scale.is_finite() { gain_scale.clamp(0.0, 1.0) } else { 0.0 };
        let (grav_comp_all, eff_i_all) =
            Self::compute_gravity_compensation(spec, transforms, external_loads, gravity_world);
        let mut cmds = [JointDriveCommand::zero(BoneId::Pelvis); BoneId::COUNT];
        for idx in 1..BoneId::COUNT {
            let (bone, act, seg) = (BoneId::ALL[idx], &self.actuators[idx], &spec.segments[idx]);
            let q_cur = quat_normalize(current_pose.local_rotations[idx]);
            let q_tgt = seg.joint_limit.clamp_quat(target_pose.local_rotations[idx]);
            let err = quat_to_scaled_axis(quat_normalize(q_tgt * q_cur.conjugate()));
            let (omega_cur, omega_tgt) =
                (current_pose.joint_angular_velocities[idx], target_pose.joint_angular_velocities[idx]);
            let pd_torque = act.kp * err + act.kd * (omega_tgt - omega_cur);
            let grav_comp = grav_comp_all[idx];
            let desired = (pd_torque + grav_comp) * scale;
            let desired_mag = vec3_len(desired);
            let omega_along = if desired_mag > 1e-12 { omega_cur.dot(desired / desired_mag) } else { 0.0 };
            let max_motor_torque = act.available_torque_nm(omega_along, exertion.fatigue[idx]) * scale;
            let (torque_nm, saturated) = if desired_mag > max_motor_torque && desired_mag > 1e-12 {
                (desired * (max_motor_torque / desired_mag), true)
            } else {
                (desired, false)
            };
            let activation =
                if max_motor_torque > 1e-12 { (vec3_len(torque_nm) / max_motor_torque).clamp(0.0, 1.0) } else { 0.0 };
            cmds[idx] = JointDriveCommand {
                bone,
                target_rotation: q_tgt,
                torque_nm,
                max_motor_torque_nm: max_motor_torque,
                gravity_comp_nm: grav_comp,
                pd_torque_nm: pd_torque,
                achievable_alpha_rad_s2: (torque_nm - grav_comp) / eff_i_all[idx].max(1e-5),
                activation,
                saturated,
            };
        }
        cmds
    }
}

/// Physics-engine-agnostic per-joint actuator output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointDriveCommand {
    pub bone: BoneId,
    pub target_rotation: DQuat,
    pub torque_nm: DVec3,
    pub max_motor_torque_nm: f64,
    pub gravity_comp_nm: DVec3,
    pub pd_torque_nm: DVec3,
    pub achievable_alpha_rad_s2: DVec3,
    pub activation: f64,
    pub saturated: bool,
}

impl JointDriveCommand {
    pub const fn zero(bone: BoneId) -> Self {
        Self {
            bone,
            target_rotation: DQuat::IDENTITY,
            torque_nm: DVec3::ZERO,
            max_motor_torque_nm: 0.0,
            gravity_comp_nm: DVec3::ZERO,
            pd_torque_nm: DVec3::ZERO,
            achievable_alpha_rad_s2: DVec3::ZERO,
            activation: 0.0,
            saturated: false,
        }
    }
}

/// Continuous per-joint metabolic fatigue and activation state.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExertionState {
    pub fatigue: [f64; BoneId::COUNT],
    pub activation: [f64; BoneId::COUNT],
    pub metabolic_power_w: f64,
}

impl Default for ExertionState {
    fn default() -> Self {
        Self::fresh()
    }
}

impl ExertionState {
    pub const fn fresh() -> Self {
        Self { fatigue: [0.0; BoneId::COUNT], activation: [0.0; BoneId::COUNT], metabolic_power_w: 0.0 }
    }
    pub fn mean_fatigue(&self) -> f64 {
        self.fatigue[1..].iter().sum::<f64>() / (BoneId::COUNT - 1) as f64
    }
    pub fn max_fatigue(&self) -> f64 {
        self.fatigue.iter().copied().fold(0.0_f64, f64::max)
    }

    /// Advances fatigue/recovery using exact exponential integration (invariant to `dt` subdivision).
    pub fn step(
        &mut self,
        rig: &MuscleRig,
        commands: &[JointDriveCommand; BoneId::COUNT],
        joint_angular_velocities: &[DVec3; BoneId::COUNT],
        dt: f64,
    ) {
        if !(dt > 0.0 && dt.is_finite()) {
            return;
        }
        const AEROBIC_THRESHOLD: f64 = 0.18;
        const INV_EFFICIENCY: f64 = 4.0;
        let mut total_power = 0.0;
        for idx in 1..BoneId::COUNT {
            let (act, cmd) = (&rig.actuators[idx], &commands[idx]);
            let a = if cmd.activation.is_finite() { cmd.activation.clamp(0.0, 1.0) } else { 0.0 };
            let f = if self.fatigue[idx].is_finite() { self.fatigue[idx].clamp(0.0, 1.0) } else { 0.0 };
            self.activation[idx] = a;
            self.fatigue[idx] = if a > AEROBIC_THRESHOLD {
                let excess = (a - AEROBIC_THRESHOLD) / (1.0 - AEROBIC_THRESHOLD);
                1.0 - (1.0 - f) * libm::exp(-act.fatigue_rate * excess * excess * dt)
            } else {
                f * libm::exp(-act.recovery_rate * (1.0 - a / AEROBIC_THRESHOLD) * dt)
            }
            .clamp(0.0, 1.0);
            let p = INV_EFFICIENCY * libm::fabs(cmd.torque_nm.dot(joint_angular_velocities[idx]))
                + 0.15 * vec3_len(cmd.torque_nm);
            if p.is_finite() {
                total_power += p;
            }
        }
        self.metabolic_power_w = total_power;
    }
}
