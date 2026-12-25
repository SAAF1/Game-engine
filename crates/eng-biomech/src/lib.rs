//! Pure-Rust, Bevy-free, bit-exact deterministic humanoid biomechanics and hybrid active-ragdoll
//! controller.
//!
//! # Modules
//! - [`skeleton`]: 17-segment Winter (2009) anthropometric humanoid, forward kinematics, CoM, and momentum.
//! - [`muscle`]: Hill-type force-velocity torque-limited joint actuators, PD + gravity-compensation solver, and fatigue.
//! - [`load`]: Held-object leverage, 1-hand vs. 2-hand grip physics, dynamic lift simulator, and tool swing energy solver.
//! - [`balance`]: Zero-Moment Point (ZMP), Linear Inverted Pendulum Capture Point, non-inertial ship-deck balance, and Coulomb slip detection.
//! - [`error`]: Validated configuration and RON parsing error types.
//!
//! # Units & Coordinate System
//! - All quantities use SI units (`m`, `kg`, `s`, `N`, `N·m`, `J`, `W`, `rad`).
//! - Right-handed Y-up coordinates (`+X` right, `+Y` up, `-Z` forward/north).
//! - All transcendental math routes through pure-Rust `libm` for bit-exact cross-platform determinism.

pub mod balance;
pub mod error;
pub mod load;
mod math;
pub mod muscle;
pub mod skeleton;

pub use balance::{
    BalanceCommand, BalanceController, BalanceState, FallReason, FootSide, FootSupport, StanceMode, SurfaceFriction,
    SurfaceSupport,
};
pub use error::BiomechError;
pub use load::{
    GripMode, HandSide, HeldObject, LiftAnalysis, LiftSimulationResult, SwingSimulation, analyze_static_load,
    simulate_lift, simulate_swing, static_lever_torque_nm,
};
pub use muscle::{ExertionState, ExternalForce, JointDriveCommand, MuscleActuator, MuscleRig};
pub use skeleton::{
    BoneId, JointLimit, Pose, SegmentSpec, SegmentWorldState, SkeletonSpec, WholeBodyCoM, WholeBodyMomentum,
    WorldTransforms, compute_fk, whole_body_com, whole_body_momentum,
};

use glam::DVec3;
use math::{quat_from_euler_xyz, quat_normalize};

/// End-to-end output of one deterministic active-ragdoll biomechanics control step.
#[derive(Clone, Debug)]
pub struct ActiveRagdollOutput {
    pub transforms: WorldTransforms,
    pub com: WholeBodyCoM,
    pub momentum: WholeBodyMomentum,
    pub balance: BalanceCommand,
    /// Per-joint torque-clamped commands ready to feed into `oxijolt` swing-twist joint motors.
    pub drives: [JointDriveCommand; BoneId::COUNT],
}

/// Complete, stateful per-character active-ragdoll biomechanics controller combining skeleton,
/// Hill-type muscle rig, Capture Point balance controller, and metabolic exertion state.
#[derive(Clone, Debug)]
pub struct ActiveRagdollController {
    pub skeleton: SkeletonSpec,
    pub muscles: MuscleRig,
    pub balance: BalanceController,
    pub exertion: ExertionState,
}

impl ActiveRagdollController {
    /// Constructs a default 1.75 m, 75 kg Winter adult active-ragdoll controller.
    pub fn adult_default() -> Self {
        Self {
            skeleton: SkeletonSpec::adult_default(),
            muscles: MuscleRig::adult_default(),
            balance: BalanceController::default(),
            exertion: ExertionState::fresh(),
        }
    }

    /// Constructs a scaled active-ragdoll controller for arbitrary stature and body mass.
    pub fn scaled(height_m: f64, mass_kg: f64) -> Result<Self, BiomechError> {
        Ok(Self {
            skeleton: SkeletonSpec::scaled(height_m, mass_kg)?,
            muscles: MuscleRig::scaled(height_m, mass_kg)?,
            balance: BalanceController::default(),
            exertion: ExertionState::fresh(),
        })
    }

    /// Runs one complete deterministic biomechanics step (FK -> CoM & momentum -> Capture Point
    /// balance -> postural modulation of style target pose -> recursive gravity-comp + Hill PD
    /// motor commands -> exertion/fatigue update).
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        current_pose: &Pose,
        style_target_pose: &Pose,
        support: &SurfaceSupport,
        left_grounded: bool,
        right_grounded: bool,
        external_loads: &[ExternalForce],
        gravity_mag: f64,
        dt: f64,
    ) -> ActiveRagdollOutput {
        let transforms = compute_fk(&self.skeleton, current_pose);
        let com = whole_body_com(&self.skeleton, &transforms);
        let momentum = whole_body_momentum(&self.skeleton, &transforms);

        let feet = FootSupport::from_transforms(&self.skeleton, &transforms, left_grounded, right_grounded);
        let balance_state = BalanceState {
            com_world: com.position,
            com_velocity_world: com.velocity,
            com_accel_rel: DVec3::ZERO,
            feet,
        };
        let balance = self.balance.evaluate(&balance_state, support, gravity_mag);

        // Modulate the animation/style target pose with recommended counter-lean & athletic knee bend.
        let mut modulated_target = style_target_pose.clone();
        let lean = balance.recommended_torso_counter_lean;
        let q_lumbar_lean = quat_from_euler_xyz(lean * 0.65);
        let q_thorax_lean = quat_from_euler_xyz(lean * 0.35);
        modulated_target.local_rotations[BoneId::Lumbar.index()] =
            quat_normalize(modulated_target.local_rotations[BoneId::Lumbar.index()] * q_lumbar_lean);
        modulated_target.local_rotations[BoneId::Thorax.index()] =
            quat_normalize(modulated_target.local_rotations[BoneId::Thorax.index()] * q_thorax_lean);

        let bend = balance.recommended_knee_bend_rad;
        if bend > 1e-6 {
            let q_hip = quat_from_euler_xyz(DVec3::new(0.5 * bend, 0.0, 0.0));
            let q_knee = quat_from_euler_xyz(DVec3::new(-bend, 0.0, 0.0));
            let q_ankle = quat_from_euler_xyz(DVec3::new(0.5 * bend, 0.0, 0.0));
            for (hip, knee, ankle) in [
                (BoneId::LeftThigh, BoneId::LeftShin, BoneId::LeftFoot),
                (BoneId::RightThigh, BoneId::RightShin, BoneId::RightFoot),
            ] {
                modulated_target.local_rotations[hip.index()] =
                    quat_normalize(modulated_target.local_rotations[hip.index()] * q_hip);
                modulated_target.local_rotations[knee.index()] =
                    quat_normalize(modulated_target.local_rotations[knee.index()] * q_knee);
                modulated_target.local_rotations[ankle.index()] =
                    quat_normalize(modulated_target.local_rotations[ankle.index()] * q_ankle);
            }
        }

        // Use non-inertial effective gravity for feedforward gravity compensation on moving/heaving decks.
        let drives = self.muscles.solve_pose_drive_with_transforms(
            &self.skeleton,
            current_pose,
            &transforms,
            &modulated_target,
            &self.exertion,
            external_loads,
            balance.effective_gravity,
            balance.motor_gain_scale,
        );

        self.exertion.step(&self.muscles, &drives, &current_pose.joint_angular_velocities, dt);

        ActiveRagdollOutput { transforms, com, momentum, balance, drives }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::GRAVITY;
    use std::f64::consts::{FRAC_PI_2, PI};

    // 1. Winter anthropometric mass conservation (< 1e-6) across default & scaled builds.
    #[test]
    fn winter_anthropometric_mass_sum_exact() {
        for (h, m) in [(1.75, 75.0), (1.92, 95.0), (1.58, 54.0)] {
            let spec = SkeletonSpec::scaled(h, m).expect("valid scaled skeleton");
            let sum = spec.segment_mass_sum();
            assert!((sum - m).abs() < 1e-12, "mass sum {sum} != expected {m} for H={h}");

            // Verify Winter Table 4.1 group fractions: Head+Neck = 8.1%, Trunk = 49.7%, Arms = 10.0%, Legs = 32.2%.
            let head_neck = spec.segment(BoneId::Head).mass_fraction + spec.segment(BoneId::Neck).mass_fraction;
            let trunk = spec.segment(BoneId::Pelvis).mass_fraction
                + spec.segment(BoneId::Lumbar).mass_fraction
                + spec.segment(BoneId::Thorax).mass_fraction;
            let left_arm = spec.segment(BoneId::LeftUpperArm).mass_fraction
                + spec.segment(BoneId::LeftForearm).mass_fraction
                + spec.segment(BoneId::LeftHand).mass_fraction;
            let left_leg = spec.segment(BoneId::LeftThigh).mass_fraction
                + spec.segment(BoneId::LeftShin).mass_fraction
                + spec.segment(BoneId::LeftFoot).mass_fraction;

            assert!((head_neck - 0.081).abs() < 1e-12);
            assert!((trunk - 0.497).abs() < 1e-12);
            assert!((left_arm - 0.050).abs() < 1e-12);
            assert!((left_leg - 0.161).abs() < 1e-12);
        }
    }

    // 2. Standing whole-body CoM height matches Winter textbook (~56% of stature) and soles touch y = 0.
    #[test]
    fn winter_standing_com_height_matches_textbook() {
        let spec = SkeletonSpec::adult_default();
        let pose = Pose::standing(&spec);
        let tf = compute_fk(&spec, &pose);
        let com = whole_body_com(&spec, &tf);

        let ratio = com.position.y / spec.height_m;
        assert!(
            (0.55..=0.58).contains(&ratio),
            "standing CoM height ratio {ratio:.4} outside Winter textbook ~56% band [0.55, 0.58]"
        );
        assert!(com.position.x.abs() < 1e-12, "standing CoM X should be symmetric: {}", com.position.x);
        assert!((com.total_mass_kg - 75.0).abs() < 1e-12);

        // Verify foot soles touch y = 0.0 and head crown reaches y = 1.75 m.
        let left_sole_y = tf.get(BoneId::LeftFoot).end_pos.y;
        let right_sole_y = tf.get(BoneId::RightFoot).end_pos.y;
        let head_top_y = tf.get(BoneId::Head).end_pos.y;
        assert!(left_sole_y.abs() < 1e-12, "left sole y = {left_sole_y}");
        assert!(right_sole_y.abs() < 1e-12, "right sole y = {right_sole_y}");
        assert!((head_top_y - spec.height_m).abs() < 1e-12, "head crown y = {head_top_y}");
    }

    // 3. Exact rigid-body linear/angular momentum & kinetic energy conservation in FK.
    #[test]
    fn fk_rigid_body_momentum_and_energy_exact() {
        let spec = SkeletonSpec::adult_default();
        let mut pose = Pose::standing(&spec);
        let v = DVec3::new(2.5, -0.75, -4.0);
        pose.root_linear_velocity = v;

        let tf = compute_fk(&spec, &pose);
        let com = whole_body_com(&spec, &tf);
        let mom = whole_body_momentum(&spec, &tf);

        assert!((com.velocity - v).length() < 1e-12);
        assert!((mom.linear_kg_m_s - v * spec.total_mass_kg).length() < 1e-10);
        assert!(mom.angular_about_com_kg_m2_s.length() < 1e-10);
        let expected_ke = 0.5 * spec.total_mass_kg * v.length_squared();
        assert!((mom.kinetic_energy_j - expected_ke).abs() < 1e-10);

        // Pure vertical-axis spin around whole-body CoM: check angular momentum & rotational KE match parallel-axis sum.
        let mut spin_pose = Pose::standing(&spec);
        let omega = DVec3::new(0.0, 3.0, 0.0);
        // Set pelvis linear velocity so whole-body CoM stays stationary while rotating at omega:
        let r_pelvis_from_com = spin_pose.root_position - com.position;
        spin_pose.root_angular_velocity = omega;
        spin_pose.root_linear_velocity = omega.cross(r_pelvis_from_com);

        let spin_tf = compute_fk(&spec, &spin_pose);
        let spin_mom = whole_body_momentum(&spec, &spin_tf);
        assert!(spin_mom.linear_kg_m_s.length() < 1e-10, "pure spin about CoM must have zero linear momentum");
        let expected_rot_ke = 0.5 * omega.dot(spin_mom.angular_about_com_kg_m2_s);
        assert!((spin_mom.kinetic_energy_j - expected_rot_ke).abs() < 1e-10);
    }

    // 4. Exact static lever-arm torque equilibrium: tau = m * g * L * cos(theta) within 1e-6.
    #[test]
    fn static_lever_arm_torque_equilibrium_exact() {
        let spec = SkeletonSpec::adult_default();
        let rig = MuscleRig::adult_default();
        let mass = 10.0;
        let obj = HeldObject {
            name: "test_weight".into(),
            mass_kg: mass,
            com_offset_m: 0.20,
            inertia_com_kg_m2: 0.05,
            grip_span_m: 0.30,
            impact_radius_m: 0.25,
        };

        let l_total = spec.segment(BoneId::RightUpperArm).length_m
            + spec.segment(BoneId::RightForearm).length_m
            + 0.5 * spec.segment(BoneId::RightHand).length_m
            + obj.com_offset_m;

        for deg in [0.0_f64, 30.0, 45.0, 60.0, 90.0] {
            let theta = deg.to_radians();
            let analytical = static_lever_torque_nm(mass, l_total, theta, GRAVITY);
            let analysis = analyze_static_load(
                &spec,
                &rig,
                &obj,
                GripMode::OneHand { side: HandSide::Right },
                theta,
                0.0,
                GRAVITY,
            );
            assert!(
                (analysis.object_shoulder_torque_nm - analytical.abs()).abs() < 1e-9,
                "deg={deg}: got {} vs analytical {}",
                analysis.object_shoulder_torque_nm,
                analytical
            );
        }

        // Also verify recursive 3D FK gravity-compensation solver matches exact `m * g * L * cos(theta)`!
        let mut pose = Pose::standing(&spec);
        // Raise right arm straight forward horizontal (pitch +PI/2 around +X).
        pose.set_joint_euler(BoneId::RightUpperArm, DVec3::new(FRAC_PI_2, 0.0, 0.0));
        let tf = compute_fk(&spec, &pose);
        let hand_end = tf.get(BoneId::RightHand).end_pos;
        let shoulder_pos = tf.get(BoneId::RightUpperArm).joint_pos;
        let lever_arm = (hand_end - shoulder_pos).length();
        let ext = ExternalForce {
            bone: BoneId::RightHand,
            force_world_n: DVec3::new(0.0, -mass * GRAVITY, 0.0),
            application_point_world: hand_end,
        };
        let (grav_without, _) =
            MuscleRig::compute_gravity_compensation(&spec, &tf, &[], DVec3::new(0.0, -GRAVITY, 0.0));
        let (grav_with, _) =
            MuscleRig::compute_gravity_compensation(&spec, &tf, &[ext], DVec3::new(0.0, -GRAVITY, 0.0));

        let delta_shoulder_tau = grav_with[BoneId::RightUpperArm.index()] - grav_without[BoneId::RightUpperArm.index()];
        let expected_tau = mass * GRAVITY * lever_arm;
        assert!(
            (delta_shoulder_tau.x - expected_tau).abs() < 1e-6,
            "3D recursive grav-comp delta {:.9} != exact m*g*L {:.9}",
            delta_shoulder_tau.x,
            expected_tau
        );
    }

    // 5. Hill force-velocity curve: isometric = 1, concentric monotonically decreases to 0, eccentric > 1 up to 1.25.
    #[test]
    fn hill_force_velocity_curve_properties() {
        let rig = MuscleRig::adult_default();
        let shoulder = rig.get(BoneId::RightUpperArm);

        assert!((shoulder.velocity_factor(0.0) - 1.0).abs() < 1e-12);
        assert_eq!(shoulder.velocity_factor(shoulder.max_omega_rad_s), 0.0);
        assert_eq!(shoulder.velocity_factor(shoulder.max_omega_rad_s * 2.0), 0.0);

        // Strict monotonic decrease across concentric range.
        let mut prev = shoulder.velocity_factor(0.0);
        for i in 1..=20 {
            let w = shoulder.max_omega_rad_s * (i as f64 / 20.0);
            let cur = shoulder.velocity_factor(w);
            assert!(cur < prev, "concentric factor must strictly decrease: w={w}, cur={cur}, prev={prev}");
            prev = cur;
        }

        // Eccentric braking strictly exceeds isometric (1.0) and smoothly approaches eccentric_multiplier (1.25).
        let ecc_slow = shoulder.velocity_factor(-1.0);
        let ecc_fast = shoulder.velocity_factor(-10.0);
        let ecc_very_fast = shoulder.velocity_factor(-200.0);
        assert!(ecc_slow > 1.0 && ecc_slow < shoulder.eccentric_multiplier);
        assert!(ecc_fast > ecc_slow && ecc_fast < shoulder.eccentric_multiplier);
        assert!((ecc_very_fast - shoulder.eccentric_multiplier).abs() < 0.01);
    }

    // 6. Sustained heavy load accumulates fatigue and lowers available torque; rest recovers fatigue.
    #[test]
    fn fatigue_accumulates_under_load_and_recovers_at_rest() {
        let spec = SkeletonSpec::adult_default();
        let rig = MuscleRig::adult_default();
        let mut pose = Pose::standing(&spec);
        pose.set_joint_euler(BoneId::RightUpperArm, DVec3::new(FRAC_PI_2, 0.0, 0.0));
        let tf = compute_fk(&spec, &pose);
        let hand_pos = tf.get(BoneId::RightHand).end_pos;
        let heavy_load = [ExternalForce {
            bone: BoneId::RightHand,
            force_world_n: DVec3::new(0.0, -12.0 * GRAVITY, 0.0),
            application_point_world: hand_pos,
        }];

        let mut exertion = ExertionState::fresh();
        let initial_cap = rig.get(BoneId::RightUpperArm).available_torque_nm(0.0, 0.0);

        // Hold heavy weight for 8 seconds at 60 Hz.
        for _ in 0..480 {
            let cmds = rig.solve_pose_drive_with_transforms(
                &spec,
                &pose,
                &tf,
                &pose,
                &exertion,
                &heavy_load,
                DVec3::new(0.0, -GRAVITY, 0.0),
                1.0,
            );
            exertion.step(&rig, &cmds, &pose.joint_angular_velocities, 1.0 / 60.0);
        }

        let fatigued = exertion.fatigue[BoneId::RightUpperArm.index()];
        assert!(fatigued > 0.25, "expected noticeable shoulder fatigue under 12 kg horizontal hold, got {fatigued}");
        let fatigued_cap = rig.get(BoneId::RightUpperArm).available_torque_nm(0.0, fatigued);
        assert!(fatigued_cap < initial_cap * 0.90, "fatigue must reduce available peak torque");

        // Rest with arms hanging unloaded for 8 seconds -> fatigue recovers cleanly.
        let rest_pose = Pose::standing(&spec);
        let rest_tf = compute_fk(&spec, &rest_pose);
        for _ in 0..480 {
            let cmds = rig.solve_pose_drive_with_transforms(
                &spec,
                &rest_pose,
                &rest_tf,
                &rest_pose,
                &exertion,
                &[],
                DVec3::new(0.0, -GRAVITY, 0.0),
                1.0,
            );
            exertion.step(&rig, &cmds, &rest_pose.joint_angular_velocities, 1.0 / 60.0);
        }
        let recovered = exertion.fatigue[BoneId::RightUpperArm.index()];
        assert!(recovered < fatigued * 0.5, "fatigue should recover during unloaded rest: {recovered} vs {fatigued}");
    }

    // 7. PR #44 Question 5 gate: 15 kg iron bar lifts measurably higher with 2 hands than 1 hand,
    //    with lower shoulder exertion!
    #[test]
    fn one_hand_vs_two_hand_lift_15kg_iron_bar() {
        let spec = SkeletonSpec::adult_default();
        let rig = MuscleRig::adult_default();
        let bar = HeldObject::iron_bar_15kg();

        let one_hand_static =
            analyze_static_load(&spec, &rig, &bar, GripMode::OneHand { side: HandSide::Right }, 0.0, 0.45, GRAVITY);
        let two_hand_static = analyze_static_load(&spec, &rig, &bar, GripMode::TwoHand, 0.0, 0.45, GRAVITY);
        assert!(
            two_hand_static.shoulder_load_ratio < one_hand_static.shoulder_load_ratio * 0.65,
            "2-hand grip must substantially cut per-shoulder load ratio: 2H={:.3}, 1H={:.3}",
            two_hand_static.shoulder_load_ratio,
            one_hand_static.shoulder_load_ratio
        );

        let lift_1h = simulate_lift(&spec, &rig, &bar, GripMode::OneHand { side: HandSide::Right }, 1.8, GRAVITY);
        let lift_2h = simulate_lift(&spec, &rig, &bar, GripMode::TwoHand, 1.8, GRAVITY);

        assert!(
            lift_2h.max_hand_height_m > lift_1h.max_hand_height_m + 0.30,
            "2-hand lift of 15 kg bar ({:.3} m) must beat 1-hand lift ({:.3} m) by > 0.30 m",
            lift_2h.max_hand_height_m,
            lift_1h.max_hand_height_m
        );
        assert!(lift_2h.reached_overhead, "2-hand grip should lift 15 kg bar overhead");
        assert!(!lift_1h.reached_overhead, "1-hand grip must NOT lift 15 kg bar overhead");
        assert!(
            lift_2h.max_elevation_rad > lift_1h.max_elevation_rad + 0.5,
            "2-hand elevation {:.3} rad should far exceed 1-hand {:.3} rad",
            lift_2h.max_elevation_rad,
            lift_1h.max_elevation_rad
        );
        assert!(
            lift_2h.mean_shoulder_exertion < lift_1h.mean_shoulder_exertion - 0.10,
            "2-hand mean shoulder exertion ({:.3}) should be >10 pp lower than saturated 1-hand ({:.3})",
            lift_2h.mean_shoulder_exertion,
            lift_1h.mean_shoulder_exertion
        );
        assert!(
            lift_2h.final_shoulder_fatigue < lift_1h.final_shoulder_fatigue,
            "2-hand accumulated fatigue ({:.4}) should be lower than 1-hand ({:.4})",
            lift_2h.final_shoulder_fatigue,
            lift_1h.final_shoulder_fatigue
        );
    }

    // 8. 40 kg crate sags torso forward and cannot be lifted overhead with 1 hand.
    #[test]
    fn heavy_40kg_crate_sags_spine_and_cannot_lift_overhead_one_hand() {
        let spec = SkeletonSpec::adult_default();
        let rig = MuscleRig::adult_default();
        let hatchet = HeldObject::hatchet();
        let crate_40 = HeldObject::heavy_crate_40kg();

        let lift_light =
            simulate_lift(&spec, &rig, &hatchet, GripMode::OneHand { side: HandSide::Right }, 1.5, GRAVITY);
        let lift_crate_1h =
            simulate_lift(&spec, &rig, &crate_40, GripMode::OneHand { side: HandSide::Right }, 1.5, GRAVITY);
        let lift_crate_2h = simulate_lift(&spec, &rig, &crate_40, GripMode::TwoHand, 1.5, GRAVITY);

        assert!(lift_light.reached_overhead);
        assert!(!lift_crate_1h.reached_overhead, "40 kg crate must not lift overhead with 1 hand");
        assert!(!lift_crate_2h.reached_overhead, "40 kg crate must not lift overhead even with 2 hands");
        assert!(
            lift_crate_2h.final_spine_lean_rad > lift_light.final_spine_lean_rad + 0.12,
            "40 kg crate should visibly sag spine forward: {:.3} rad vs hatchet {:.3} rad",
            lift_crate_2h.final_spine_lean_rad,
            lift_light.final_spine_lean_rad
        );
    }

    // 9. 2-hand axe swing beats 1-hand kinetic energy, and light hatchet swings faster than heavy sledgehammer.
    #[test]
    fn tool_swing_energy_and_hill_speed_scaling() {
        let spec = SkeletonSpec::adult_default();
        let rig = MuscleRig::adult_default();

        let hatchet = HeldObject::hatchet();
        let axe = HeldObject::felling_axe();
        let sledge = HeldObject::sledgehammer();

        let hatchet_1h = simulate_swing(&spec, &rig, &hatchet, GripMode::OneHand { side: HandSide::Right }, GRAVITY);
        let axe_1h = simulate_swing(&spec, &rig, &axe, GripMode::OneHand { side: HandSide::Right }, GRAVITY);
        let axe_2h = simulate_swing(&spec, &rig, &axe, GripMode::TwoHand, GRAVITY);
        let sledge_2h = simulate_swing(&spec, &rig, &sledge, GripMode::TwoHand, GRAVITY);

        // Consistency check: E_k == 0.5 * m_eff * v^2 to floating-point precision.
        for sim in [hatchet_1h, axe_1h, axe_2h, sledge_2h] {
            let ek_check = 0.5 * sim.effective_mass_kg * sim.peak_toolhead_speed_m_s * sim.peak_toolhead_speed_m_s;
            assert!((sim.delivered_kinetic_energy_j - ek_check).abs() < 1e-9);
        }

        // 2-hand felling axe delivers dramatically more kinetic energy and higher speed than 1-hand!
        assert!(
            axe_2h.delivered_kinetic_energy_j > axe_1h.delivered_kinetic_energy_j * 1.5,
            "2-hand axe E_k ({:.1} J) should far exceed 1-hand ({:.1} J)",
            axe_2h.delivered_kinetic_energy_j,
            axe_1h.delivered_kinetic_energy_j
        );
        assert!(axe_2h.peak_toolhead_speed_m_s > axe_1h.peak_toolhead_speed_m_s);

        // Hill force-velocity + inertia: light hatchet swings at higher angular velocity than heavy sledgehammer.
        assert!(
            hatchet_1h.peak_angular_velocity_rad_s > sledge_2h.peak_angular_velocity_rad_s,
            "hatchet omega ({:.2} rad/s) should exceed sledgehammer omega ({:.2} rad/s)",
            hatchet_1h.peak_angular_velocity_rad_s,
            sledge_2h.peak_angular_velocity_rad_s
        );
        // Yet heavy 2-hand sledgehammer delivers far more kinetic energy than light 1-hand hatchet!
        assert!(
            sledge_2h.delivered_kinetic_energy_j > hatchet_1h.delivered_kinetic_energy_j * 2.0,
            "sledgehammer E_k ({:.1} J) should far exceed hatchet ({:.1} J)",
            sledge_2h.delivered_kinetic_energy_j,
            hatchet_1h.delivered_kinetic_energy_j
        );
    }

    // 10. Calm level deck stays Stable with positive support margin.
    #[test]
    fn balance_calm_level_deck_is_stable() {
        let spec = SkeletonSpec::adult_default();
        let pose = Pose::standing(&spec);
        let tf = compute_fk(&spec, &pose);
        let state = BalanceState::from_transforms(&spec, &tf, true, true);
        let support = SurfaceSupport::flat_ground(SurfaceFriction::DRY_OAK);
        let ctrl = BalanceController::default();

        let cmd = ctrl.evaluate(&state, &support, GRAVITY);
        assert_eq!(cmd.mode, StanceMode::Stable);
        // Anatomical heel extends 0.25 * 0.266 m = 0.0665 m behind the ankle plumbline.
        assert!(
            cmd.support_margin_m > 0.06,
            "standing heel support margin should be > 6 cm, got {}",
            cmd.support_margin_m
        );
        assert!(cmd.traction_ratio < 1e-12);
        assert!((cmd.motor_gain_scale - 1.0).abs() < 1e-12);
    }

    // 11. 18 deg rolling deck OR lateral wave acceleration pushes Capture Point outside support
    //     polygon and emits an exact downhill RecoveryStep target!
    #[test]
    fn balance_tilted_or_accelerating_deck_triggers_downhill_recovery_step() {
        let spec = SkeletonSpec::adult_default();
        let ctrl = BalanceController::default();

        // Case A: Ship deck rolls 18 deg to the right (+X downhill), carrying standing character along deck normal.
        let roll = 18.0_f64.to_radians();
        let support_roll = SurfaceSupport::sloped(0.0, roll, SurfaceFriction::DRY_OAK);
        let n = support_roll.normal;
        let stance_center = DVec3::ZERO;
        // Build feet along deck right tangent `t_right = (cos roll, -sin roll, 0)`.
        let t_right = DVec3::new(libm::cos(roll), -libm::sin(roll), 0.0);
        let hip_half_w = 0.0955 * spec.height_m;
        let com_h = 0.565 * spec.height_m;
        let state_roll = BalanceState {
            com_world: stance_center + n * com_h,
            com_velocity_world: DVec3::ZERO,
            com_accel_rel: DVec3::ZERO,
            feet: FootSupport {
                left_foot_world: -t_right * hip_half_w,
                right_foot_world: t_right * hip_half_w,
                left_grounded: true,
                right_grounded: true,
                foot_half_length_m: 0.133,
                foot_half_width_m: 0.050,
                facing_world: -DVec3::Z,
            },
        };

        let cmd_roll = ctrl.evaluate(&state_roll, &support_roll, GRAVITY);
        assert!(cmd_roll.support_margin_m < 0.0, "18 deg roll should push CP outside support polygon");
        match cmd_roll.mode {
            StanceMode::RecoveryStep { foot, target_world_pos, urgency } => {
                assert_eq!(foot, FootSide::Right, "downhill (+X) tilt should step right foot");
                assert!(
                    target_world_pos.dot(t_right) > 0.25,
                    "step target must be strictly downhill: {target_world_pos}"
                );
                assert!(urgency > 0.0);
            }
            other => panic!("expected RecoveryStep on 18 deg dry oak roll, got {other:?}"),
        }
        assert!(cmd_roll.recommended_knee_bend_rad > 0.15);
        assert!(cmd_roll.recommended_torso_counter_lean.length() > 0.10);

        // Case B: Level deck hit by sudden lateral wave sway acceleration `a_deck = (-3.5, 0, 0)` m/s².
        // Apparent inertial push is +3.5 m/s² to the right (+X).
        let pose = Pose::standing(&spec);
        let tf = compute_fk(&spec, &pose);
        let state_wave = BalanceState::from_transforms(&spec, &tf, true, true);
        let support_wave = SurfaceSupport::moving_deck(
            DVec3::ZERO,
            DVec3::Y,
            DVec3::ZERO,
            DVec3::new(-3.5, 0.0, 0.0),
            SurfaceFriction::DRY_OAK,
        );
        let cmd_wave = ctrl.evaluate(&state_wave, &support_wave, GRAVITY);
        match cmd_wave.mode {
            StanceMode::RecoveryStep { foot, target_world_pos, .. } => {
                assert_eq!(foot, FootSide::Right);
                assert!(
                    target_world_pos.x > 0.30,
                    "lateral wave acceleration should step right (+X): {target_world_pos}"
                );
            }
            other => panic!("expected RecoveryStep under 3.5 m/s² lateral deck accel, got {other:?}"),
        }
    }

    // 12. Wet vs. dry vs. icy 15-degree slope slip gate:
    //     dry oak (0.62) holds Stable; wet oak (0.32) holds/Bracing; icy deck (0.09) Slips immediately!
    #[test]
    fn balance_wet_dry_icy_15_deg_slope_slip_gate() {
        let spec = SkeletonSpec::adult_default();
        let ctrl = BalanceController::default();
        let slope = 15.0_f64.to_radians();
        let expected_tan = libm::tan(slope); // ~0.267949

        // Character stands upright vertically (CoM straight above stance center) on a 15-deg sloped deck.
        let t_right = DVec3::new(libm::cos(slope), -libm::sin(slope), 0.0);
        let hip_half_w = 0.0955 * spec.height_m;
        let state = BalanceState {
            com_world: DVec3::new(0.0, 0.565 * spec.height_m, 0.0),
            com_velocity_world: DVec3::ZERO,
            com_accel_rel: DVec3::ZERO,
            feet: FootSupport {
                left_foot_world: -t_right * hip_half_w,
                right_foot_world: t_right * hip_half_w,
                left_grounded: true,
                right_grounded: true,
                foot_half_length_m: 0.133,
                foot_half_width_m: 0.050,
                facing_world: -DVec3::Z,
            },
        };

        // Dry oak (mu = 0.62 > 0.268): holds stably!
        let cmd_dry = ctrl.evaluate(&state, &SurfaceSupport::sloped(0.0, slope, SurfaceFriction::DRY_OAK), GRAVITY);
        assert!((cmd_dry.traction_ratio - expected_tan).abs() < 1e-12);
        assert_eq!(cmd_dry.mode, StanceMode::Stable);

        // Wet oak (mu = 0.32 > 0.268, utilization = 83.7% >= 70%): holds without slipping, enters Bracing!
        let cmd_wet = ctrl.evaluate(&state, &SurfaceSupport::sloped(0.0, slope, SurfaceFriction::WET_OAK), GRAVITY);
        assert!((cmd_wet.traction_ratio - expected_tan).abs() < 1e-12);
        match cmd_wet.mode {
            StanceMode::Bracing { traction_utilization } => {
                assert!((traction_utilization - expected_tan / SurfaceFriction::WET_OAK).abs() < 1e-9);
            }
            other => panic!("expected Bracing on 15 deg wet oak, got {other:?}"),
        }

        // Icy deck (mu = 0.09 < 0.268): slips immediately with exact downhill acceleration!
        let cmd_ice = ctrl.evaluate(&state, &SurfaceSupport::sloped(0.0, slope, SurfaceFriction::ICY_DECK), GRAVITY);
        match cmd_ice.mode {
            StanceMode::Slipping { slip_accel, traction_ratio } => {
                assert!((traction_ratio - expected_tan).abs() < 1e-12);
                let expected_accel_mag = GRAVITY * libm::cos(slope) * (expected_tan - SurfaceFriction::ICY_DECK);
                assert!(
                    (slip_accel.length() - expected_accel_mag).abs() < 1e-9,
                    "slip accel {:.9} != analytical {:.9}",
                    slip_accel.length(),
                    expected_accel_mag
                );
                assert!(slip_accel.dot(t_right) > 0.0, "slip must accelerate downhill (+t_right)");
            }
            other => panic!("expected Slipping on 15 deg icy deck, got {other:?}"),
        }
    }

    // 13. Extreme push velocity or negative-G wave drop triggers FallingRagdoll with scaled motor gains.
    #[test]
    fn balance_extreme_perturbation_and_airborne_trigger_falling_ragdoll() {
        let spec = SkeletonSpec::adult_default();
        let pose = Pose::standing(&spec);
        let tf = compute_fk(&spec, &pose);
        let ctrl = BalanceController::default();

        // Huge lateral shove velocity (5 m/s) -> CP ~1.6 m away > max_step_reach_m (0.85 m).
        let mut shoved = BalanceState::from_transforms(&spec, &tf, true, true);
        shoved.com_velocity_world = DVec3::new(5.0, 0.0, 0.0);
        let cmd_shove = ctrl.evaluate(&shoved, &SurfaceSupport::flat_ground(SurfaceFriction::DRY_OAK), GRAVITY);
        match cmd_shove.mode {
            StanceMode::FallingRagdoll { motor_gain_scale, reason } => {
                assert_eq!(reason, FallReason::UnrecoverableCapturePoint);
                assert!(motor_gain_scale <= 0.25 && motor_gain_scale > 0.0);
            }
            other => panic!("expected FallingRagdoll on 5 m/s shove, got {other:?}"),
        }

        // Negative-G wave drop (`a_deck.y = -12.0 m/s²` downward -> deck drops faster than gravity!).
        let calm = BalanceState::from_transforms(&spec, &tf, true, true);
        let drop_deck = SurfaceSupport::moving_deck(
            DVec3::ZERO,
            DVec3::Y,
            DVec3::ZERO,
            DVec3::new(0.0, -12.0, 0.0),
            SurfaceFriction::DRY_OAK,
        );
        let cmd_drop = ctrl.evaluate(&calm, &drop_deck, GRAVITY);
        assert!(matches!(cmd_drop.mode, StanceMode::FallingRagdoll { reason: FallReason::Airborne, .. }));
    }

    // 14. RON serialization round-trip and strict validation rejection of bad/NaN/infinite configs.
    #[test]
    fn ron_round_trip_and_validation_rejects_bad_configs() {
        let spec = SkeletonSpec::adult_default();
        let spec_rt = SkeletonSpec::from_ron(&spec.to_ron().unwrap()).unwrap();
        assert_eq!(spec, spec_rt);

        let rig = MuscleRig::adult_default();
        let rig_rt = MuscleRig::from_ron(&rig.to_ron().unwrap()).unwrap();
        assert_eq!(rig, rig_rt);

        let axe = HeldObject::felling_axe();
        let axe_rt = HeldObject::from_ron(&axe.to_ron().unwrap()).unwrap();
        assert_eq!(axe, axe_rt);

        let surf = SurfaceSupport::sloped(0.1, 0.2, SurfaceFriction::WET_OAK);
        let surf_rt = SurfaceSupport::from_ron(&surf.to_ron().unwrap()).unwrap();
        assert_eq!(surf, surf_rt);

        let ctrl = BalanceController::default();
        let ctrl_rt = BalanceController::from_ron(&ctrl.to_ron().unwrap()).unwrap();
        assert_eq!(ctrl, ctrl_rt);

        // Reject NaN, infinity, negative mass/friction, inverted limits, mismatched mass sum.
        assert!(SkeletonSpec::scaled(f64::NAN, 75.0).is_err());
        assert!(SkeletonSpec::scaled(1.75, f64::INFINITY).is_err());
        assert!(SkeletonSpec::scaled(-1.75, 75.0).is_err());

        let mut bad_mass = spec.clone();
        bad_mass.segments[0].mass_kg += 5.0;
        assert!(matches!(bad_mass.validate(), Err(BiomechError::MassSumMismatch { .. })));

        let mut bad_limit = spec.clone();
        bad_limit.segments[BoneId::RightForearm.index()].joint_limit =
            JointLimit::new((1.0, -1.0), (0.0, 0.0), (0.0, 0.0));
        assert!(matches!(bad_limit.validate(), Err(BiomechError::InvalidJointLimit { .. })));

        let mut bad_rig = rig.clone();
        bad_rig.actuators[BoneId::RightUpperArm.index()].max_torque_nm = -10.0;
        assert!(bad_rig.validate().is_err());

        let mut bad_obj = axe.clone();
        bad_obj.mass_kg = 0.0;
        assert!(bad_obj.validate().is_err());

        let mut bad_surf = surf;
        bad_surf.friction_mu = -0.1;
        assert!(bad_surf.validate().is_err());
        bad_surf.friction_mu = 0.5;
        bad_surf.normal = DVec3::ZERO;
        assert!(bad_surf.validate().is_err());

        let mut bad_ctrl = ctrl;
        bad_ctrl.max_recoverable_slope_rad = PI;
        assert!(bad_ctrl.validate().is_err());
    }

    // 15. Bit-exact determinism across independent runs of active-ragdoll controller, lift, and swing.
    #[test]
    fn bit_exact_determinism_across_all_subsystems() {
        let run_once = || {
            let mut ctrl = ActiveRagdollController::adult_default();
            let mut cur = Pose::standing(&ctrl.skeleton);
            cur.set_joint_euler(BoneId::RightUpperArm, DVec3::new(0.8, 0.1, 0.2));
            cur.set_joint_euler(BoneId::LeftThigh, DVec3::new(0.25, 0.0, -0.05));
            cur.joint_angular_velocities[BoneId::RightUpperArm.index()] = DVec3::new(1.5, -0.2, 0.3);

            let mut tgt = Pose::standing(&ctrl.skeleton);
            tgt.set_joint_euler(BoneId::RightUpperArm, DVec3::new(1.4, -0.1, 0.3));
            tgt.set_joint_euler(BoneId::Lumbar, DVec3::new(-0.15, 0.1, 0.05));

            let deck = SurfaceSupport::moving_deck(
                DVec3::ZERO,
                DVec3::new(0.22, 0.96, -0.14),
                DVec3::new(0.4, 0.1, -0.2),
                DVec3::new(-1.8, 0.6, 0.5),
                SurfaceFriction::WET_OAK,
            );
            let ext = [ExternalForce {
                bone: BoneId::RightHand,
                force_world_n: DVec3::new(0.0, -3.0 * GRAVITY, 0.0),
                application_point_world: DVec3::new(0.3, 1.1, -0.5),
            }];

            let out = ctrl.step(&cur, &tgt, &deck, true, true, &ext, GRAVITY, 1.0 / 60.0);
            let lift = simulate_lift(
                &ctrl.skeleton,
                &ctrl.muscles,
                &HeldObject::iron_bar_15kg(),
                GripMode::TwoHand,
                1.2,
                GRAVITY,
            );
            let swing =
                simulate_swing(&ctrl.skeleton, &ctrl.muscles, &HeldObject::felling_axe(), GripMode::TwoHand, GRAVITY);
            (out, lift, swing, ctrl.exertion)
        };

        let (out1, lift1, swing1, ex1) = run_once();
        let (out2, lift2, swing2, ex2) = run_once();

        assert_eq!(out1.com.position.x.to_bits(), out2.com.position.x.to_bits());
        assert_eq!(out1.com.position.y.to_bits(), out2.com.position.y.to_bits());
        assert_eq!(out1.com.position.z.to_bits(), out2.com.position.z.to_bits());
        assert_eq!(out1.momentum.kinetic_energy_j.to_bits(), out2.momentum.kinetic_energy_j.to_bits());
        assert_eq!(out1.balance.capture_point_world.x.to_bits(), out2.balance.capture_point_world.x.to_bits());
        assert_eq!(out1.balance.capture_point_world.z.to_bits(), out2.balance.capture_point_world.z.to_bits());
        assert_eq!(out1.balance.traction_ratio.to_bits(), out2.balance.traction_ratio.to_bits());
        for i in 0..BoneId::COUNT {
            assert_eq!(out1.drives[i].torque_nm.x.to_bits(), out2.drives[i].torque_nm.x.to_bits());
            assert_eq!(out1.drives[i].torque_nm.y.to_bits(), out2.drives[i].torque_nm.y.to_bits());
            assert_eq!(out1.drives[i].torque_nm.z.to_bits(), out2.drives[i].torque_nm.z.to_bits());
            assert_eq!(out1.drives[i].max_motor_torque_nm.to_bits(), out2.drives[i].max_motor_torque_nm.to_bits());
            assert_eq!(ex1.fatigue[i].to_bits(), ex2.fatigue[i].to_bits());
        }
        assert_eq!(lift1.max_hand_height_m.to_bits(), lift2.max_hand_height_m.to_bits());
        assert_eq!(lift1.final_spine_lean_rad.to_bits(), lift2.final_spine_lean_rad.to_bits());
        assert_eq!(swing1.delivered_kinetic_energy_j.to_bits(), swing2.delivered_kinetic_energy_j.to_bits());
        assert_eq!(swing1.peak_toolhead_speed_m_s.to_bits(), swing2.peak_toolhead_speed_m_s.to_bits());
    }

    // 16. End-to-end ActiveRagdollController coupling: calm vs falling ragdoll motor torque scaling
    //     and external held-object weight feeding into shoulder gravity compensation.
    #[test]
    fn active_ragdoll_controller_end_to_end_coupling() {
        let mut ctrl = ActiveRagdollController::adult_default();
        let mut pose = Pose::standing(&ctrl.skeleton);
        pose.set_joint_euler(BoneId::RightUpperArm, DVec3::new(FRAC_PI_2, 0.0, 0.0));
        let calm_deck = SurfaceSupport::flat_ground(SurfaceFriction::DRY_OAK);

        let out_unloaded = ctrl.step(&pose, &pose, &calm_deck, true, true, &[], GRAVITY, 1.0 / 60.0);
        assert_eq!(out_unloaded.balance.mode, StanceMode::Stable);

        let hand_pos = out_unloaded.transforms.get(BoneId::RightHand).end_pos;
        let weight = [ExternalForce {
            bone: BoneId::RightHand,
            force_world_n: DVec3::new(0.0, -5.0 * GRAVITY, 0.0),
            application_point_world: hand_pos,
        }];
        let out_loaded = ctrl.step(&pose, &pose, &calm_deck, true, true, &weight, GRAVITY, 1.0 / 60.0);
        let shld_unloaded = out_unloaded.drives[BoneId::RightUpperArm.index()].gravity_comp_nm.x;
        let shld_loaded = out_loaded.drives[BoneId::RightUpperArm.index()].gravity_comp_nm.x;
        assert!(
            shld_loaded > shld_unloaded + 25.0,
            "5 kg weight at extended hand must raise shoulder grav-comp by >25 N*m: {shld_loaded} vs {shld_unloaded}"
        );

        // Transition to FallingRagdoll when airborne -> motor torque ceilings scale down by ragdoll_motor_gain_scale.
        ctrl.exertion = ExertionState::fresh();
        let out_air = ctrl.step(&pose, &pose, &calm_deck, false, false, &[], GRAVITY, 1.0 / 60.0);
        assert!(matches!(out_air.balance.mode, StanceMode::FallingRagdoll { reason: FallReason::NoFootContact, .. }));
        let normal_cap = out_unloaded.drives[BoneId::Lumbar.index()].max_motor_torque_nm;
        let ragdoll_cap = out_air.drives[BoneId::Lumbar.index()].max_motor_torque_nm;
        assert!(
            (ragdoll_cap - normal_cap * ctrl.balance.ragdoll_motor_gain_scale).abs() < 1e-12,
            "ragdoll lumbar motor cap {ragdoll_cap} should equal {normal_cap} * {}",
            ctrl.balance.ragdoll_motor_gain_scale
        );
    }
}
