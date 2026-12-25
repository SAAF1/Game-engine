//! Torque-limited Hill-type joint actuators, PD + gravity-compensation solver, and fatigue model.
//!
//! Implements the classic **A. V. Hill (1938)** hyperbolic concentric force-velocity relationship
//! with a smooth $C^1$-continuous eccentric braking plateau (~1.25× isometric, **Zajac 1989**),
//! per-joint anatomical isometric torque ceilings, recursive distal-to-proximal gravity & load
//! compensation, and continuous metabolic exertion/fatigue tracking.

use crate::error::{BiomechError, check_non_negative, check_positive, check_range};
use crate::math::{quat_normalize, quat_to_scaled_axis, vec3_len};
use crate::skeleton::{BoneId, Pose, SkeletonSpec, WorldTransforms, compute_fk};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};

/// External world-space force applied to a specific anatomical segment (e.g., held tool, rope, gust).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalForce {
    pub bone: BoneId,
    /// World-space force vector in Newtons.
    pub force_world_n: DVec3,
    /// World-space point of application in metres.
    pub application_point_world: DVec3,
}

/// Parameters of a single torque-limited Hill-type joint actuator.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MuscleActuator {
    pub bone: BoneId,
    /// Peak isometric joint torque capacity (N·m). Zero for the unactuated root `Pelvis`.
    pub max_torque_nm: f64,
    /// Maximum unloaded concentric angular velocity (rad/s).
    pub max_omega_rad_s: f64,
    /// Dimensionless Hill hyperbolic curvature constant `a / F_0` (typically `0.25` for human skeletal muscle).
    pub hill_shape: f64,
    /// Eccentric braking asymptote multiplier relative to isometric peak (typically `1.25`).
    pub eccentric_multiplier: f64,
    /// Proportional PD stiffness gain (N·m/rad).
    pub kp: f64,
    /// Derivative PD damping gain (N·m·s/rad).
    pub kd: f64,
    /// Fatigue accumulation rate at 100% activation (s⁻¹).
    pub fatigue_rate: f64,
    /// Aerobic fatigue recovery rate at rest (s⁻¹).
    pub recovery_rate: f64,
    /// Minimum residual strength fraction retained at maximum fatigue (`fatigue = 1.0`).
    pub fatigue_torque_floor: f64,
}

impl MuscleActuator {
    /// Validates physical invariants of this actuator.
    pub fn validate(&self) -> Result<(), BiomechError> {
        check_non_negative("actuator.max_torque_nm", self.max_torque_nm)?;
        check_positive("actuator.max_omega_rad_s", self.max_omega_rad_s)?;
        check_range("actuator.hill_shape", self.hill_shape, 0.05, 2.0)?;
        check_range("actuator.eccentric_multiplier", self.eccentric_multiplier, 1.0, 2.0)?;
        check_non_negative("actuator.kp", self.kp)?;
        check_non_negative("actuator.kd", self.kd)?;
        check_non_negative("actuator.fatigue_rate", self.fatigue_rate)?;
        check_non_negative("actuator.recovery_rate", self.recovery_rate)?;
        check_range("actuator.fatigue_torque_floor", self.fatigue_torque_floor, 0.05, 1.0)?;
        Ok(())
    }

    /// Evaluates the dimensionless Hill force-velocity multiplier `f_v(omega_along_torque)`.
    ///
    /// - `omega_along_torque > 0`: **concentric** (shortening in the direction of applied torque);
    ///   strictly monotonically decreases from `1.0` at `0` to `0.0` at `max_omega_rad_s`.
    /// - `omega_along_torque == 0`: **isometric** (`1.0`).
    /// - `omega_along_torque < 0`: **eccentric** (lengthening/braking against an external load);
    ///   $C^1$-continuous at `0` and strictly increases toward `eccentric_multiplier` (~`1.25`).
    #[inline]
    pub fn velocity_factor(&self, omega_along_torque: f64) -> f64 {
        let v_rel = omega_along_torque / self.max_omega_rad_s;
        if v_rel >= 1.0 {
            0.0
        } else if v_rel >= 0.0 {
            // Exact Hill (1938) hyperbolic concentric branch: (1 - v) / (1 + v / c)
            (1.0 - v_rel) / (1.0 + v_rel / self.hill_shape)
        } else {
            // Smooth C1-continuous hyperbolic eccentric branch matching slope -(1 + 1/c) at v = 0
            let u = -v_rel;
            let ecc_excess = self.eccentric_multiplier - 1.0;
            if ecc_excess <= 1e-12 {
                return 1.0;
            }
            let slope_at_zero = 1.0 + 1.0 / self.hill_shape;
            let k_e = slope_at_zero / ecc_excess;
            1.0 + ecc_excess * (k_e * u) / (1.0 + k_e * u)
        }
    }

    /// Fatigue multiplier in `[fatigue_torque_floor, 1.0]` for `fatigue` in `[0, 1]`.
    #[inline]
    pub fn fatigue_factor(&self, fatigue: f64) -> f64 {
        let f = fatigue.clamp(0.0, 1.0);
        1.0 - (1.0 - self.fatigue_torque_floor) * f
    }

    /// Effective instantaneous torque ceiling (N·m) given joint angular velocity along the commanded
    /// torque direction and current fatigue level `fatigue` in `[0, 1]`.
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
    /// Default adult (1.75 m, 75 kg) anatomical torque limits and PD/Hill parameters.
    pub fn adult_default() -> Self {
        Self::scaled(1.75, 75.0).expect("default adult muscle rig is valid")
    }

    /// Scales anatomical peak torques allometrically (`(M / 75)^(2/3) * (H / 1.75)`) and adjusts
    /// unloaded angular speeds inversely with stature (`(1.75 / H)^(1/2)`).
    pub fn scaled(height_m: f64, mass_kg: f64) -> Result<Self, BiomechError> {
        check_positive("height_m", height_m)?;
        check_positive("mass_kg", mass_kg)?;

        let torque_scale = libm::pow(mass_kg / 75.0, 2.0 / 3.0) * (height_m / 1.75);
        let omega_scale = libm::sqrt(1.75 / height_m);

        let mk = |bone: BoneId, max_t: f64, max_w: f64, kp: f64, kd: f64, fat_r: f64| MuscleActuator {
            bone,
            max_torque_nm: max_t * torque_scale,
            max_omega_rad_s: max_w * omega_scale,
            hill_shape: 0.25,
            eccentric_multiplier: 1.25,
            kp: kp * torque_scale,
            kd: kd * torque_scale,
            fatigue_rate: fat_r,
            recovery_rate: 0.14,
            fatigue_torque_floor: 0.45,
        };

        let actuators = [
            mk(BoneId::Pelvis, 0.0, 10.0, 0.0, 0.0, 0.0),
            mk(BoneId::Lumbar, 200.0, 6.5, 420.0, 42.0, 0.06),
            mk(BoneId::Thorax, 140.0, 7.5, 300.0, 30.0, 0.06),
            mk(BoneId::Neck, 35.0, 11.0, 75.0, 7.5, 0.07),
            mk(BoneId::Head, 22.0, 12.0, 45.0, 4.5, 0.07),
            mk(BoneId::LeftUpperArm, 65.0, 12.5, 130.0, 12.0, 0.09),
            mk(BoneId::LeftForearm, 55.0, 14.5, 95.0, 8.5, 0.09),
            mk(BoneId::LeftHand, 18.0, 18.0, 32.0, 2.8, 0.11),
            mk(BoneId::RightUpperArm, 65.0, 12.5, 130.0, 12.0, 0.09),
            mk(BoneId::RightForearm, 55.0, 14.5, 95.0, 8.5, 0.09),
            mk(BoneId::RightHand, 18.0, 18.0, 32.0, 2.8, 0.11),
            mk(BoneId::LeftThigh, 180.0, 10.5, 360.0, 34.0, 0.06),
            mk(BoneId::LeftShin, 150.0, 12.5, 290.0, 26.0, 0.07),
            mk(BoneId::LeftFoot, 120.0, 11.0, 220.0, 20.0, 0.07),
            mk(BoneId::RightThigh, 180.0, 10.5, 360.0, 34.0, 0.06),
            mk(BoneId::RightShin, 150.0, 12.5, 290.0, 26.0, 0.07),
            mk(BoneId::RightFoot, 120.0, 11.0, 220.0, 20.0, 0.07),
        ];

        let rig = Self { actuators };
        rig.validate()?;
        Ok(rig)
    }

    /// Parses and validates a `MuscleRig` from RON text.
    pub fn from_ron(source: &str) -> Result<Self, BiomechError> {
        let rig: Self = ron::from_str(source)?;
        rig.validate()?;
        Ok(rig)
    }

    /// Serializes this `MuscleRig` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, BiomechError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates all 17 actuators and bone ordering.
    pub fn validate(&self) -> Result<(), BiomechError> {
        for (idx, expected) in BoneId::ALL.iter().enumerate() {
            let act = &self.actuators[idx];
            if act.bone != *expected {
                return Err(BiomechError::MissingSegment(*expected));
            }
            act.validate()?;
        }
        Ok(())
    }

    /// Returns the actuator for `bone`.
    #[inline]
    pub fn get(&self, bone: BoneId) -> &MuscleActuator {
        &self.actuators[bone.index()]
    }

    /// Computes exact recursive distal-to-proximal gravity + external-load compensation torques
    /// (in each joint's parent-local frame, N·m) and effective downstream scalar rotational inertias
    /// (kg·m²) for every segment.
    pub fn compute_gravity_compensation(
        spec: &SkeletonSpec,
        transforms: &WorldTransforms,
        external_loads: &[ExternalForce],
        gravity_world: DVec3,
    ) -> ([DVec3; BoneId::COUNT], [f64; BoneId::COUNT]) {
        let mut net_force = [DVec3::ZERO; BoneId::COUNT];
        let mut net_moment_about_joint = [DVec3::ZERO; BoneId::COUNT];
        let mut eff_inertia = [0.0_f64; BoneId::COUNT];
        let mut subtree_mass = [0.0_f64; BoneId::COUNT];
        let mut subtree_com_weighted = [DVec3::ZERO; BoneId::COUNT];

        // Initialize each segment with its own gravitational wrench and local inertia.
        for idx in 0..BoneId::COUNT {
            let seg = &spec.segments[idx];
            let s = &transforms.segments[idx];
            let fg = gravity_world * seg.mass_kg;
            net_force[idx] = fg;
            net_moment_about_joint[idx] = (s.com_pos - s.joint_pos).cross(fg);

            let r_com_sq = (s.com_pos - s.joint_pos).length_squared();
            let i_mean = (seg.inertia_principal.x + seg.inertia_principal.y + seg.inertia_principal.z) / 3.0;
            eff_inertia[idx] = i_mean + seg.mass_kg * r_com_sq;
            subtree_mass[idx] = seg.mass_kg;
            subtree_com_weighted[idx] = s.com_pos * seg.mass_kg;
        }

        // Add any external loads attached to segments.
        for ext in external_loads {
            let idx = ext.bone.index();
            let j_pos = transforms.segments[idx].joint_pos;
            net_force[idx] += ext.force_world_n;
            net_moment_about_joint[idx] += (ext.application_point_world - j_pos).cross(ext.force_world_n);
        }

        // Propagate wrenches and effective inertias strictly child-to-parent (reverse topological order).
        for idx in (1..BoneId::COUNT).rev() {
            if let Some(parent_id) = spec.segments[idx].parent {
                let p_idx = parent_id.index();
                let r_p_to_c = transforms.segments[idx].joint_pos - transforms.segments[p_idx].joint_pos;
                net_force[p_idx] += net_force[idx];
                net_moment_about_joint[p_idx] += net_moment_about_joint[idx] + r_p_to_c.cross(net_force[idx]);

                // Parallel-axis transfer of child subtree inertia to parent joint.
                let c_mass = subtree_mass[idx];
                if c_mass > 0.0 {
                    let c_com = subtree_com_weighted[idx] / c_mass;
                    let d_c = (c_com - transforms.segments[idx].joint_pos).length_squared();
                    let d_p = (c_com - transforms.segments[p_idx].joint_pos).length_squared();
                    let i_about_com = (eff_inertia[idx] - c_mass * d_c).max(0.0);
                    eff_inertia[p_idx] += i_about_com + c_mass * d_p;
                    subtree_mass[p_idx] += c_mass;
                    subtree_com_weighted[p_idx] += subtree_com_weighted[idx];
                }
            }
        }

        // Required actuator torque equals `-net_moment_about_joint`, expressed in parent-local frame.
        let mut grav_comp_local = [DVec3::ZERO; BoneId::COUNT];
        for idx in 1..BoneId::COUNT {
            if let Some(parent_id) = spec.segments[idx].parent {
                let p_rot = transforms.segments[parent_id.index()].rotation;
                grav_comp_local[idx] = p_rot.conjugate() * (-net_moment_about_joint[idx]);
            }
        }

        (grav_comp_local, eff_inertia)
    }

    /// Solves torque-limited PD + gravity-compensation joint motor commands to track `target_pose`
    /// from `current_pose`, suitable for feeding directly to `oxijolt` joint motors or headless simulation.
    ///
    /// `gain_scale` (in `[0, 1]`) modulates PD & feedforward strength (e.g. `1.0` when standing,
    /// `0.15` during `FallingRagdoll`).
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

    /// Same as [`MuscleRig::solve_pose_drive`], reusing precomputed `WorldTransforms` to avoid duplicate FK.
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
        let scale = gain_scale.clamp(0.0, 2.0);
        let (grav_comp_all, eff_inertia_all) =
            Self::compute_gravity_compensation(spec, transforms, external_loads, gravity_world);

        let mut commands = [JointDriveCommand::zero(BoneId::Pelvis); BoneId::COUNT];

        for bone in BoneId::ALL {
            let idx = bone.index();
            if bone == BoneId::Pelvis {
                commands[idx] = JointDriveCommand::zero(BoneId::Pelvis);
                continue;
            }

            let act = &self.actuators[idx];
            let seg = &spec.segments[idx];
            let q_cur = quat_normalize(current_pose.local_rotations[idx]);
            let q_tgt = seg.joint_limit.clamp_quat(target_pose.local_rotations[idx]);

            // Shortest-arc orientation error in parent-local frame: q_err = q_tgt * q_cur^-1
            let q_err = quat_normalize(q_tgt * q_cur.conjugate());
            let err_axis_angle = quat_to_scaled_axis(q_err);

            let omega_cur = current_pose.joint_angular_velocities[idx];
            let omega_tgt = target_pose.joint_angular_velocities[idx];
            let pd_torque = act.kp * err_axis_angle + act.kd * (omega_tgt - omega_cur);
            let grav_comp = grav_comp_all[idx];

            let desired = (pd_torque + grav_comp) * scale;
            let desired_mag = vec3_len(desired);

            // Evaluate Hill force-velocity ceiling along the desired torque direction.
            let omega_along = if desired_mag > 1e-12 { omega_cur.dot(desired / desired_mag) } else { 0.0 };
            let max_motor_torque = act.available_torque_nm(omega_along, exertion.fatigue[idx]) * scale;

            let (clamped_torque, saturated) = if desired_mag > max_motor_torque && desired_mag > 1e-12 {
                (desired * (max_motor_torque / desired_mag), true)
            } else {
                (desired, false)
            };

            let clamped_mag = vec3_len(clamped_torque);
            let activation =
                if max_motor_torque > 1e-12 { (clamped_mag / max_motor_torque).clamp(0.0, 1.0) } else { 0.0 };

            // Net accelerating torque (actuator torque minus gravitational load = clamped - grav_comp).
            let net_accel_torque = clamped_torque - grav_comp;
            let i_eff = eff_inertia_all[idx].max(1e-5);
            let achievable_alpha = net_accel_torque / i_eff;

            commands[idx] = JointDriveCommand {
                bone,
                target_rotation: q_tgt,
                torque_nm: clamped_torque,
                max_motor_torque_nm: max_motor_torque,
                gravity_comp_nm: grav_comp,
                pd_torque_nm: pd_torque,
                achievable_alpha_rad_s2: achievable_alpha,
                activation,
                saturated,
            };
        }

        commands
    }
}

/// Physics-engine-agnostic per-joint actuator output (maps directly to `oxijolt` swing-twist motors).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointDriveCommand {
    pub bone: BoneId,
    /// Clamped desired local orientation for position-mode joint motors.
    pub target_rotation: DQuat,
    /// Physically clamped 3D joint torque in parent-local coordinates (N·m).
    pub torque_nm: DVec3,
    /// Instantaneous Hill + fatigue motor torque ceiling (N·m) for `oxijolt` motor limits.
    pub max_motor_torque_nm: f64,
    /// Feedforward gravity & external-load compensation torque (N·m).
    pub gravity_comp_nm: DVec3,
    /// Raw desired PD feedback torque before clamping (N·m).
    pub pd_torque_nm: DVec3,
    /// Estimated achievable angular acceleration given downstream inertia (rad/s²).
    pub achievable_alpha_rad_s2: DVec3,
    /// Normalized muscle activation in `[0, 1]`.
    pub activation: f64,
    /// `true` if requested torque exceeded physiological Hill/fatigue capacity.
    pub saturated: bool,
}

impl JointDriveCommand {
    /// Zeroed command for an unactuated or disabled joint.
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
    /// Per-joint fatigue in `[0.0, 1.0]` (`0` = fresh, `1` = exhausted).
    pub fatigue: [f64; BoneId::COUNT],
    /// Per-joint instantaneous normalized activation in `[0.0, 1.0]`.
    pub activation: [f64; BoneId::COUNT],
    /// Estimated whole-body mechanical + isometric metabolic power expenditure (Watts).
    pub metabolic_power_w: f64,
}

impl Default for ExertionState {
    fn default() -> Self {
        Self::fresh()
    }
}

impl ExertionState {
    /// Creates a completely rested exertion state (`fatigue = 0`).
    pub const fn fresh() -> Self {
        Self { fatigue: [0.0; BoneId::COUNT], activation: [0.0; BoneId::COUNT], metabolic_power_w: 0.0 }
    }

    /// Mean fatigue across all 16 actuated joints (excluding unactuated `Pelvis`).
    pub fn mean_fatigue(&self) -> f64 {
        let sum: f64 = self.fatigue[1..].iter().sum();
        sum / (BoneId::COUNT - 1) as f64
    }

    /// Maximum fatigue among all 17 joints.
    pub fn max_fatigue(&self) -> f64 {
        self.fatigue.iter().copied().fold(0.0_f64, f64::max)
    }

    /// Advances metabolic fatigue/recovery for one step `dt` (seconds) given the active joint drive
    /// commands and current joint angular velocities.
    pub fn step(
        &mut self,
        rig: &MuscleRig,
        commands: &[JointDriveCommand; BoneId::COUNT],
        joint_angular_velocities: &[DVec3; BoneId::COUNT],
        dt: f64,
    ) {
        if dt <= 0.0 || !dt.is_finite() {
            return;
        }
        // Sustainable aerobic threshold (~18% of peak isometric torque can be held long-term).
        const AEROBIC_THRESHOLD: f64 = 0.18;
        // Muscle mechanical efficiency (~25% mechanical work -> 4x metabolic heat).
        const INV_EFFICIENCY: f64 = 4.0;

        let mut total_power = 0.0;
        for idx in 1..BoneId::COUNT {
            let act = &rig.actuators[idx];
            let cmd = &commands[idx];
            let a = cmd.activation.clamp(0.0, 1.0);
            self.activation[idx] = a;

            let f = self.fatigue[idx];
            let df = if a > AEROBIC_THRESHOLD {
                let excess = (a - AEROBIC_THRESHOLD) / (1.0 - AEROBIC_THRESHOLD);
                act.fatigue_rate * excess * excess * (1.0 - f) * dt
            } else {
                let rest_factor = 1.0 - (a / AEROBIC_THRESHOLD);
                -act.recovery_rate * rest_factor * f * dt
            };
            self.fatigue[idx] = (f + df).clamp(0.0, 1.0);

            let mech_power = libm::fabs(cmd.torque_nm.dot(joint_angular_velocities[idx]));
            let iso_heat = 0.15 * vec3_len(cmd.torque_nm);
            total_power += INV_EFFICIENCY * mech_power + iso_heat;
        }
        self.metabolic_power_w = total_power;
    }
}
