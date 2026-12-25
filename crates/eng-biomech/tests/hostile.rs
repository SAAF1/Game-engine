//! Hostile breaker tests for `eng-biomech`.
//!
//! Exercises published biomechanics/control equations, extreme/invalid inputs, step-size
//! convergence, odd-angle rotations, 100 km translations, long runs, and API hygiene.

use eng_biomech::{
    ActiveRagdollController, BalanceController, BalanceState, BoneId, ExertionState, ExternalForce, FallReason,
    FootSide, FootSupport, GripMode, HandSide, HeldObject, MuscleRig, Pose, SkeletonSpec, StanceMode, SurfaceFriction,
    SurfaceSupport, analyze_static_load, compute_fk, simulate_lift, simulate_swing, static_lever_torque_nm,
    whole_body_com, whole_body_momentum,
};
use eng_core::GRAVITY;
use glam::{DQuat, DVec3};

fn quat_angle_between(a: DQuat, b: DQuat) -> f64 {
    let dot = a.dot(b).abs().clamp(0.0, 1.0);
    2.0 * libm::acos(dot)
}

fn quat_from_axis_angle(axis: DVec3, angle: f64) -> DQuat {
    let u = axis / libm::sqrt(axis.length_squared());
    let (s, c) = libm::sincos(0.5 * angle);
    DQuat::from_xyzw(u.x * s, u.y * s, u.z * s, c)
}

fn finite_vec3(v: DVec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

fn finite_quat(q: DQuat) -> bool {
    q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite()
}

fn rotate_surface(s: &SurfaceSupport, q: DQuat, shift: DVec3) -> SurfaceSupport {
    SurfaceSupport::moving_deck(
        q * s.plane_point + shift,
        q * s.normal,
        q * s.surface_velocity,
        q * s.surface_acceleration,
        s.friction_mu,
    )
}

// 1. Joint-limit quaternion clamping near large Euler angles must stay close instead of snapping
//    to an opposite ROM corner via atan2/asin branch aliasing.
#[test]
fn joint_limit_clamp_quat_near_pi_half_y_and_nan_safety() {
    let spec = SkeletonSpec::adult_default();
    let arm_limit = spec.segment(BoneId::LeftUpperArm).joint_limit; // y in [-1.40, 1.40]

    // Pure +Y twist of 1.60 rad is only 0.20 rad past the 1.40 rad limit.
    let (s, c) = libm::sincos(0.5 * 1.60);
    let q_past_y = DQuat::from_xyzw(0.0, s, 0.0, c);
    let clamped = arm_limit.clamp_quat(q_past_y);
    assert!(finite_quat(clamped), "clamped quat must be finite");
    let (se, ce) = libm::sincos(0.5 * arm_limit.max_rad.y);
    let q_expected = DQuat::from_xyzw(0.0, se, 0.0, ce);
    let err = quat_angle_between(clamped, q_expected);
    assert!(
        err < 0.35,
        "clamping pure y=1.60 rad onto y<=1.40 must move ~0.20 rad, snapped by {err:.3} rad ({clamped:?})"
    );

    // Valid interior rotation stays unchanged.
    let q_valid = quat_from_axis_angle(DVec3::new(1.0, 0.2, -0.3), 1.1);
    assert!(quat_angle_between(arm_limit.clamp_quat(q_valid), q_valid) < 1e-6);

    // Non-finite quaternion must sanitize to a finite unit quaternion, never NaN.
    let q_nan = DQuat::from_xyzw(f64::NAN, 0.0, 0.0, 1.0);
    let q_clamped_nan = arm_limit.clamp_quat(q_nan);
    assert!(finite_quat(q_clamped_nan), "NaN quat leaked through clamp_quat: {q_clamped_nan:?}");
    assert!((q_clamped_nan.length() - 1.0).abs() < 1e-9);
}

// 2. PD motor torque limits, gain_scale bounds/NaN safety, and damping passivity.
#[test]
fn pd_motor_torque_limits_gain_scale_and_passivity() {
    let spec = SkeletonSpec::adult_default();
    let rig = MuscleRig::adult_default();
    let mut cur = Pose::standing(&spec);
    let mut tgt = Pose::standing(&spec);
    cur.set_joint_euler(BoneId::RightUpperArm, DVec3::new(0.2, 0.0, 0.0));
    tgt.set_joint_euler(BoneId::RightUpperArm, DVec3::new(2.2, 0.5, 0.8));
    let ex = ExertionState::fresh();

    // gain_scale > 1.0 must never exceed physiological Hill/eccentric peak torque.
    let over = rig.solve_pose_drive(&spec, &cur, &tgt, &ex, &[], DVec3::new(0.0, -GRAVITY, 0.0), 2.0);
    for bone in BoneId::ALL {
        let idx = bone.index();
        let act = rig.get(bone);
        let ceiling = act.max_torque_nm * act.eccentric_multiplier;
        let cmd = &over[idx];
        assert!(
            cmd.max_motor_torque_nm <= ceiling + 1e-12,
            "{bone:?}: max_motor_torque_nm {} exceeded physiological ceiling {}",
            cmd.max_motor_torque_nm,
            ceiling
        );
        assert!(
            cmd.torque_nm.length() <= cmd.max_motor_torque_nm + 1e-12,
            "{bone:?}: torque mag {} exceeded max_motor_torque_nm {}",
            cmd.torque_nm.length(),
            cmd.max_motor_torque_nm
        );
    }

    // NaN / Inf / negative gain_scale must never emit NaN/Inf commands.
    for bad_scale in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        let cmds = rig.solve_pose_drive(&spec, &cur, &tgt, &ex, &[], DVec3::new(0.0, -GRAVITY, 0.0), bad_scale);
        for cmd in &cmds {
            assert!(
                finite_vec3(cmd.torque_nm)
                    && cmd.max_motor_torque_nm.is_finite()
                    && cmd.activation.is_finite()
                    && finite_vec3(cmd.achievable_alpha_rad_s2),
                "bad gain_scale={bad_scale} poisoned {:?}: {cmd:?}",
                cmd.bone
            );
        }
    }

    // Pure damping passivity: zero gravity, zero pose error, zero target velocity -> tau . omega <= 0.
    for w_scale in [0.1, 2.0, 15.0, 40.0] {
        let mut moving = Pose::standing(&spec);
        for bone in BoneId::ALL {
            if bone != BoneId::Pelvis {
                moving.joint_angular_velocities[bone.index()] = DVec3::new(w_scale, -0.5 * w_scale, 0.3 * w_scale);
            }
        }
        let cmds = rig.solve_pose_drive(&spec, &moving, &moving, &ex, &[], DVec3::ZERO, 1.0);
        for bone in BoneId::ALL {
            let idx = bone.index();
            let p_mech = cmds[idx].torque_nm.dot(moving.joint_angular_velocities[idx]);
            assert!(p_mech <= 1e-12, "{bone:?} at w={w_scale} injected positive power {p_mech} W");
        }
    }
}

// 3. Hill curve C1 continuity at zero, monotonicity, and extreme/NaN/Inf safety.
#[test]
fn muscle_velocity_and_fatigue_extreme_inputs_and_c1_continuity() {
    let rig = MuscleRig::adult_default();
    let act = rig.get(BoneId::RightUpperArm);

    assert_eq!(act.velocity_factor(f64::INFINITY), 0.0);
    let neg_inf = act.velocity_factor(f64::NEG_INFINITY);
    assert!(
        (neg_inf - act.eccentric_multiplier).abs() < 1e-12,
        "velocity_factor(-inf) should equal eccentric_multiplier {}, got {neg_inf}",
        act.eccentric_multiplier
    );
    let nan_v = act.velocity_factor(f64::NAN);
    assert!(nan_v.is_finite() && nan_v >= 0.0 && nan_v <= act.eccentric_multiplier, "velocity_factor(NaN) = {nan_v}");
    let nan_f = act.fatigue_factor(f64::NAN);
    assert!(nan_f.is_finite() && nan_f >= act.fatigue_torque_floor && nan_f <= 1.0, "fatigue_factor(NaN) = {nan_f}");

    // C1 slope match across omega = 0.
    let eps = 1e-7;
    let slope_pos = (act.velocity_factor(eps) - act.velocity_factor(0.0)) / eps;
    let slope_neg = (act.velocity_factor(0.0) - act.velocity_factor(-eps)) / eps;
    let expected_slope = -(1.0 + 1.0 / act.hill_shape) / act.max_omega_rad_s;
    assert!((slope_pos - expected_slope).abs() < 1e-4, "pos slope {slope_pos} != {expected_slope}");
    assert!((slope_neg - expected_slope).abs() < 1e-4, "neg slope {slope_neg} != {expected_slope}");

    // Monotonicity in both omega and fatigue.
    for f in [0.0, 0.3, 0.7, 1.0] {
        let mut prev = act.available_torque_nm(-100.0, f);
        for w in [-20.0, -5.0, -1.0, 0.0, 1.0, 5.0, 12.5, 30.0] {
            let cur = act.available_torque_nm(w, f);
            assert!(cur <= prev + 1e-12, "torque increased with omega at f={f}, w={w}: {cur} > {prev}");
            prev = cur;
        }
    }
    for w in [-5.0, 0.0, 5.0] {
        let mut prev = act.available_torque_nm(w, 0.0);
        for f in [0.1, 0.3, 0.6, 1.0] {
            let cur = act.available_torque_nm(w, f);
            assert!(cur <= prev + 1e-12, "torque increased with fatigue at w={w}, f={f}: {cur} > {prev}");
            prev = cur;
        }
    }
}

// 4. Exertion/fatigue ODE must converge consistently across dt halving and huge dt, and resist NaN.
#[test]
fn exertion_step_size_invariance_and_nan_safety() {
    let rig = MuscleRig::adult_default();
    let idx = BoneId::RightUpperArm.index();
    let zero_w = [DVec3::ZERO; BoneId::COUNT];

    let mut work_cmds = [eng_biomech::JointDriveCommand::zero(BoneId::Pelvis); BoneId::COUNT];
    work_cmds[idx].activation = 1.0;
    work_cmds[idx].torque_nm = DVec3::new(40.0, 0.0, 0.0);

    let run = |dt: f64, steps: usize, init_fatigue: f64, cmds| {
        let mut ex = ExertionState::fresh();
        ex.fatigue[idx] = init_fatigue;
        for _ in 0..steps {
            ex.step(&rig, cmds, &zero_w, dt);
        }
        ex.fatigue[idx]
    };

    let f_60 = run(1.0 / 60.0, 480, 0.0, &work_cmds);
    let f_240 = run(1.0 / 240.0, 1920, 0.0, &work_cmds);
    let f_one_shot = run(8.0, 1, 0.0, &work_cmds);
    let f_exact = 1.0 - libm::exp(-rig.get(BoneId::RightUpperArm).fatigue_rate * 8.0);
    assert!((f_60 - f_exact).abs() < 1e-9, "fatigue at dt=1/60 ({f_60}) drifted from exact ({f_exact})");
    assert!((f_240 - f_exact).abs() < 1e-9, "fatigue at dt=1/240 ({f_240}) drifted from exact ({f_exact})");
    assert!((f_one_shot - f_exact).abs() < 1e-9, "fatigue at dt=8.0 ({f_one_shot}) drifted from exact ({f_exact})");

    let rest_cmds = [eng_biomech::JointDriveCommand::zero(BoneId::Pelvis); BoneId::COUNT];
    let r_60 = run(1.0 / 60.0, 480, 0.8, &rest_cmds);
    let r_one_shot = run(8.0, 1, 0.8, &rest_cmds);
    let r_exact = 0.8 * libm::exp(-rig.get(BoneId::RightUpperArm).recovery_rate * 8.0);
    assert!((r_60 - r_exact).abs() < 1e-9, "recovery at dt=1/60 ({r_60}) drifted from exact ({r_exact})");
    assert!((r_one_shot - r_exact).abs() < 1e-9, "recovery at dt=8.0 ({r_one_shot}) drifted from exact ({r_exact})");

    // NaN activation or torque must not poison fatigue or metabolic power.
    let mut bad_cmds = rest_cmds;
    bad_cmds[idx].activation = f64::NAN;
    bad_cmds[idx].torque_nm = DVec3::new(f64::NAN, 0.0, 0.0);
    let mut ex = ExertionState::fresh();
    ex.fatigue[idx] = 0.4;
    ex.step(&rig, &bad_cmds, &zero_w, 1.0 / 60.0);
    assert!(ex.fatigue[idx].is_finite() && (0.0..=1.0).contains(&ex.fatigue[idx]));
    assert!(ex.activation[idx].is_finite() && (0.0..=1.0).contains(&ex.activation[idx]));
    assert!(ex.metabolic_power_w.is_finite() && ex.metabolic_power_w >= 0.0);
}

// 5. Balance controller must reject NaN gravity/friction/feet, clamp negative friction, and keep
//    zero-friction quiet stance finite.
#[test]
fn balance_nan_negative_friction_and_zero_mu_handling() {
    let spec = SkeletonSpec::adult_default();
    let tf = compute_fk(&spec, &Pose::standing(&spec));
    let state = BalanceState::from_transforms(&spec, &tf, true, true);
    let ctrl = BalanceController::default();

    let cmd_nan_g = ctrl.evaluate(&state, &SurfaceSupport::flat_ground(SurfaceFriction::DRY_OAK), f64::NAN);
    assert!(
        matches!(cmd_nan_g.mode, StanceMode::FallingRagdoll { .. }),
        "NaN gravity must fall safely, got {:?}",
        cmd_nan_g.mode
    );

    let cmd_neg_g = ctrl.evaluate(&state, &SurfaceSupport::flat_ground(SurfaceFriction::DRY_OAK), -GRAVITY);
    assert!(matches!(cmd_neg_g.mode, StanceMode::FallingRagdoll { reason: FallReason::Airborne, .. }));

    let cmd_nan_mu = ctrl.evaluate(&state, &SurfaceSupport::flat_ground(f64::NAN), GRAVITY);
    assert!(!matches!(cmd_nan_mu.mode, StanceMode::Stable), "NaN friction_mu must not report Stable");

    let slope = 15.0_f64.to_radians();
    let cmd_neg_mu = ctrl.evaluate(&state, &SurfaceSupport::sloped(0.0, slope, -0.5), GRAVITY);
    match cmd_neg_mu.mode {
        StanceMode::Slipping { slip_accel, .. } => {
            let free_downhill = GRAVITY * libm::sin(slope);
            assert!(
                slip_accel.length() <= free_downhill + 1e-9,
                "negative friction injected energy: slip_accel {} > free downhill {free_downhill}",
                slip_accel.length()
            );
        }
        other => panic!("expected Slipping on negative friction slope, got {other:?}"),
    }

    let cmd_zero_mu = ctrl.evaluate(&state, &SurfaceSupport::flat_ground(0.0), GRAVITY);
    if let StanceMode::Bracing { traction_utilization } = cmd_zero_mu.mode {
        assert!(traction_utilization.is_finite(), "zero-mu quiet stance emitted infinite utilization");
    }

    let mut bad_feet = state;
    bad_feet.feet.left_foot_world = DVec3::NAN;
    let cmd_nan_foot = ctrl.evaluate(&bad_feet, &SurfaceSupport::flat_ground(SurfaceFriction::DRY_OAK), GRAVITY);
    assert!(!matches!(cmd_nan_foot.mode, StanceMode::Stable), "NaN foot position must not report Stable");
}

// 6. Published ZMP (Vukobratovic & Borovac 2004), Capture Point (Pratt et al. 2006),
//    Galilean invariance, and vertical heave Coulomb scaling.
#[test]
fn balance_published_zmp_capture_point_galilean_and_heave() {
    let ctrl = BalanceController::default();
    let h = 1.0_f64;
    let feet = FootSupport {
        left_foot_world: DVec3::new(-0.1, 0.0, 0.0),
        right_foot_world: DVec3::new(0.1, 0.0, 0.0),
        left_grounded: true,
        right_grounded: true,
        foot_half_length_m: 0.13,
        foot_half_width_m: 0.05,
        facing_world: -DVec3::Z,
    };

    // Published ZMP formula: p_zmp = x_com - (z_com / g) * x_ddot
    let a_x = 2.0_f64;
    let zmp_state = BalanceState {
        com_world: DVec3::new(0.0, h, 0.0),
        com_velocity_world: DVec3::ZERO,
        com_accel_rel: DVec3::new(a_x, 0.0, 0.0),
        feet,
    };
    let zmp_cmd = ctrl.evaluate(&zmp_state, &SurfaceSupport::flat_ground(SurfaceFriction::DRY_OAK), GRAVITY);
    let expected_zmp_x = -(h / GRAVITY) * a_x;
    assert!((zmp_cmd.zmp_world.x - expected_zmp_x).abs() < 1e-10);

    // Published Capture Point formula: x_cp = x_com + v_x / sqrt(g / z_com)
    let v_x = 1.0_f64;
    let cp_state = BalanceState {
        com_world: DVec3::new(0.0, h, 0.0),
        com_velocity_world: DVec3::new(v_x, 0.0, 0.0),
        com_accel_rel: DVec3::ZERO,
        feet,
    };
    let cp_cmd = ctrl.evaluate(&cp_state, &SurfaceSupport::flat_ground(SurfaceFriction::DRY_OAK), GRAVITY);
    let expected_cp_x = v_x / libm::sqrt(GRAVITY / h);
    assert!((cp_cmd.capture_point_world.x - expected_cp_x).abs() < 1e-10);
    assert!(matches!(cp_cmd.mode, StanceMode::RecoveryStep { foot: FootSide::Right, .. }));

    // Galilean invariance: co-moving deck and character match stationary reference.
    let v_deck = DVec3::new(12.3, -4.5, 6.7);
    let mut moving_state = cp_state;
    moving_state.com_velocity_world += v_deck;
    let moving_deck = SurfaceSupport::moving_deck(DVec3::ZERO, DVec3::Y, v_deck, DVec3::ZERO, SurfaceFriction::DRY_OAK);
    let moving_cmd = ctrl.evaluate(&moving_state, &moving_deck, GRAVITY);
    assert!((moving_cmd.capture_point_world - cp_cmd.capture_point_world).length() < 1e-10);
    assert!((moving_cmd.support_margin_m - cp_cmd.support_margin_m).abs() < 1e-10);

    // Vertical heave changes normal force linearly while keeping traction ratio equal to tan(slope).
    let slope = 15.0_f64.to_radians();
    let base_surf = SurfaceSupport::sloped(0.0, slope, SurfaceFriction::ICY_DECK);
    let st = BalanceState {
        com_world: DVec3::new(0.0, h, 0.0),
        com_velocity_world: DVec3::ZERO,
        com_accel_rel: DVec3::ZERO,
        feet: FootSupport {
            left_foot_world: DVec3::new(-0.1 * libm::cos(slope), 0.1 * libm::sin(slope), 0.0),
            right_foot_world: DVec3::new(0.1 * libm::cos(slope), -0.1 * libm::sin(slope), 0.0),
            ..feet
        },
    };
    let heave_up = SurfaceSupport::moving_deck(
        DVec3::ZERO,
        base_surf.normal,
        DVec3::ZERO,
        DVec3::new(0.0, 5.0, 0.0),
        SurfaceFriction::ICY_DECK,
    );
    let c_base = ctrl.evaluate(&st, &base_surf, GRAVITY);
    let c_up = ctrl.evaluate(&st, &heave_up, GRAVITY);
    assert!((c_up.traction_ratio - libm::tan(slope)).abs() < 1e-10);
    let (StanceMode::Slipping { slip_accel: a0, .. }, StanceMode::Slipping { slip_accel: a1, .. }) =
        (c_base.mode, c_up.mode)
    else {
        panic!("expected Slipping on icy 15 deg slope");
    };
    let expected_ratio = (GRAVITY + 5.0) / GRAVITY;
    assert!((a1.length() / a0.length() - expected_ratio).abs() < 1e-10);
}

// 7. Turning the whole scene by an odd yaw angle and shifting 100 km away preserves physical invariants.
#[test]
fn odd_angle_rotation_and_100km_translation_invariance() {
    let spec = SkeletonSpec::adult_default();
    let rig = MuscleRig::adult_default();
    let bal = BalanceController::default();

    let mut cur = Pose::standing(&spec);
    cur.set_joint_euler(BoneId::RightUpperArm, DVec3::new(0.9, 0.2, -0.1));
    cur.set_joint_euler(BoneId::LeftThigh, DVec3::new(0.3, -0.1, 0.05));
    cur.root_linear_velocity = DVec3::new(1.2, -0.3, -0.8);
    cur.root_angular_velocity = DVec3::new(0.1, 0.6, -0.2);

    let mut tgt = cur.clone();
    tgt.set_joint_euler(BoneId::RightUpperArm, DVec3::new(1.5, 0.1, 0.2));

    let surf = SurfaceSupport::moving_deck(
        DVec3::ZERO,
        DVec3::new(0.15, 0.98, -0.12),
        DVec3::new(0.3, 0.0, -0.2),
        DVec3::new(-1.1, 0.4, 0.3),
        SurfaceFriction::WET_OAK,
    );
    let ex = ExertionState::fresh();
    let grav = DVec3::new(0.0, -GRAVITY, 0.0);

    let tf0 = compute_fk(&spec, &cur);
    let ext0 = [ExternalForce {
        bone: BoneId::RightHand,
        force_world_n: DVec3::new(3.0, -45.0, -6.0),
        application_point_world: tf0.get(BoneId::RightHand).end_pos,
    }];
    let com0 = whole_body_com(&spec, &tf0);
    let mom0 = whole_body_momentum(&spec, &tf0);
    let b0 = bal.evaluate(&BalanceState::from_transforms(&spec, &tf0, true, true), &surf, GRAVITY);
    let d0 = rig.solve_pose_drive_with_transforms(&spec, &cur, &tf0, &tgt, &ex, &ext0, grav, 1.0);

    let q_yaw = quat_from_axis_angle(DVec3::Y, 37.3_f64.to_radians());
    let shift = DVec3::new(100_000.0, -40_000.0, 120_000.0);

    let mut cur2 = cur.clone();
    cur2.root_position = q_yaw * cur.root_position + shift;
    cur2.root_rotation = q_yaw * cur.root_rotation;
    cur2.root_linear_velocity = q_yaw * cur.root_linear_velocity;
    cur2.root_angular_velocity = q_yaw * cur.root_angular_velocity;
    let surf2 = rotate_surface(&surf, q_yaw, shift);

    let tf1 = compute_fk(&spec, &cur2);
    let ext1 = [ExternalForce {
        bone: BoneId::RightHand,
        force_world_n: q_yaw * ext0[0].force_world_n,
        application_point_world: tf1.get(BoneId::RightHand).end_pos,
    }];
    let com1 = whole_body_com(&spec, &tf1);
    let mom1 = whole_body_momentum(&spec, &tf1);
    let b1 = bal.evaluate(&BalanceState::from_transforms(&spec, &tf1, true, true), &surf2, GRAVITY);
    let d1 = rig.solve_pose_drive_with_transforms(&spec, &cur2, &tf1, &tgt, &ex, &ext1, grav, 1.0);

    assert!(((com1.position - shift) - q_yaw * com0.position).length() < 1e-8);
    assert!((mom1.kinetic_energy_j - mom0.kinetic_energy_j).abs() < 1e-8);
    assert!((mom1.linear_kg_m_s.length() - mom0.linear_kg_m_s.length()).abs() < 1e-8);
    assert!((mom1.angular_about_com_kg_m2_s.length() - mom0.angular_about_com_kg_m2_s.length()).abs() < 1e-8);
    assert!((b1.support_margin_m - b0.support_margin_m).abs() < 1e-8);
    assert!((b1.traction_ratio - b0.traction_ratio).abs() < 1e-8);
    assert!((b1.effective_slope_rad - b0.effective_slope_rad).abs() < 1e-8);
    assert_eq!(std::mem::discriminant(&b1.mode), std::mem::discriminant(&b0.mode));
    for i in 0..BoneId::COUNT {
        assert!((d1[i].torque_nm - d0[i].torque_nm).length() < 1e-6, "bone {i} torque drifted under rot+100km shift");
    }
}

// 8. Held-object leverage consistency (1H vs 2H), symmetry, and invalid/extreme parameter safety.
#[test]
fn load_symmetry_grip_consistency_and_invalid_inputs() {
    let spec = SkeletonSpec::adult_default();
    let rig = MuscleRig::adult_default();
    let bar = HeldObject::iron_bar_15kg();

    // 1H Left and 1H Right must be bit-identical on a symmetric skeleton.
    let l_1h = simulate_lift(&spec, &rig, &bar, GripMode::OneHand { side: HandSide::Left }, 1.8, GRAVITY);
    let r_1h = simulate_lift(&spec, &rig, &bar, GripMode::OneHand { side: HandSide::Right }, 1.8, GRAVITY);
    assert_eq!(l_1h.max_hand_height_m.to_bits(), r_1h.max_hand_height_m.to_bits());
    let sl = simulate_swing(&spec, &rig, &bar, GripMode::OneHand { side: HandSide::Left }, GRAVITY);
    let sr = simulate_swing(&spec, &rig, &bar, GripMode::OneHand { side: HandSide::Right }, GRAVITY);
    assert_eq!(sl.delivered_kinetic_energy_j.to_bits(), sr.delivered_kinetic_energy_j.to_bits());

    // Exact 2H vs 1H held-object shoulder torque halving.
    let a1 = analyze_static_load(&spec, &rig, &bar, GripMode::OneHand { side: HandSide::Right }, 0.2, 0.4, GRAVITY);
    let a2 = analyze_static_load(&spec, &rig, &bar, GripMode::TwoHand, 0.2, 0.4, GRAVITY);
    assert!((a2.object_shoulder_torque_nm - 0.5 * a1.object_shoulder_torque_nm).abs() < 1e-12);
    assert!(a2.wrist_torque_nm < a1.wrist_torque_nm);
    assert!((static_lever_torque_nm(10.0, 0.5, 0.0, GRAVITY) - 5.0 * GRAVITY).abs() < 1e-12);

    // Invalid grip_span_m = -0.08 previously caused division by zero (Inf/NaN).
    let bad_span = HeldObject { grip_span_m: -0.08, ..bar.clone() };
    let bad_static = analyze_static_load(&spec, &rig, &bad_span, GripMode::TwoHand, 0.0, 0.0, GRAVITY);
    assert!(bad_static.wrist_torque_nm.is_finite() && bad_static.wrist_load_ratio.is_finite());

    // Invalid mass/gravity/duration must remain finite and non-negative, never NaN or hanging.
    let bad_obj = HeldObject { mass_kg: f64::NAN, ..bar.clone() };
    let bad_lift = simulate_lift(&spec, &rig, &bad_obj, GripMode::TwoHand, f64::NAN, f64::NAN);
    assert!(bad_lift.max_hand_height_m.is_finite() && bad_lift.final_shoulder_fatigue.is_finite());
    let neg_lift =
        simulate_lift(&spec, &rig, &HeldObject { mass_kg: -10.0, ..bar.clone() }, GripMode::TwoHand, -2.0, -GRAVITY);
    assert!(neg_lift.max_hand_height_m.is_finite() && neg_lift.peak_lumbar_torque_nm >= 0.0);
    let bad_swing = simulate_swing(&spec, &rig, &bad_obj, GripMode::TwoHand, f64::NAN);
    assert!(bad_swing.delivered_kinetic_energy_j.is_finite() && bad_swing.delivered_kinetic_energy_j >= 0.0);

    // Zero-gravity swing energy consistency (with final omega vs impact speed).
    let z_swing = simulate_swing(&spec, &rig, &HeldObject::hatchet(), GripMode::OneHand { side: HandSide::Right }, 0.0);
    assert!(z_swing.delivered_kinetic_energy_j > 0.0);
    assert!(z_swing.delivered_kinetic_energy_j.is_finite());
}

// 9. Skeleton validation catches inconsistent mass_fraction vs mass_kg; FK velocities match finite
//    differences; NaN rotations sanitize instead of poisoning CoM.
#[test]
fn skeleton_validation_fk_finite_difference_and_nan_pose() {
    let mut bad_frac = SkeletonSpec::adult_default();
    bad_frac.segments[BoneId::Pelvis.index()].mass_kg += 1.0;
    bad_frac.segments[BoneId::Thorax.index()].mass_kg -= 1.0;
    assert!(bad_frac.validate().is_err(), "validate() must reject mass_kg/mass_fraction mismatch");

    // Finite-difference velocity check on a complex moving 3D articulated pose.
    let spec = SkeletonSpec::adult_default();
    let mut pose = Pose::standing(&spec);
    pose.root_linear_velocity = DVec3::new(0.8, -0.2, 0.5);
    pose.root_angular_velocity = DVec3::new(0.3, -0.7, 0.2);
    pose.set_joint_euler(BoneId::Lumbar, DVec3::new(-0.15, 0.1, 0.05));
    pose.set_joint_euler(BoneId::RightUpperArm, DVec3::new(0.8, -0.2, 0.3));
    pose.set_joint_euler(BoneId::RightForearm, DVec3::new(0.6, 0.1, 0.0));
    pose.joint_angular_velocities[BoneId::Lumbar.index()] = DVec3::new(0.4, 0.2, -0.1);
    pose.joint_angular_velocities[BoneId::RightUpperArm.index()] = DVec3::new(-0.5, 0.9, 0.3);
    pose.joint_angular_velocities[BoneId::RightForearm.index()] = DVec3::new(1.2, -0.2, 0.0);

    let tf = compute_fk(&spec, &pose);
    let dt = 1e-6;
    let step_quat = |q: DQuat, w_parent: DVec3| {
        let angle = w_parent.length() * dt;
        if angle < 1e-18 { q } else { (quat_from_axis_angle(w_parent, angle) * q).normalize() }
    };
    let mut p_plus = pose.clone();
    p_plus.root_position += pose.root_linear_velocity * dt;
    p_plus.root_rotation = step_quat(pose.root_rotation, pose.root_angular_velocity);
    for bone in BoneId::ALL {
        let idx = bone.index();
        if bone != BoneId::Pelvis {
            p_plus.local_rotations[idx] = step_quat(pose.local_rotations[idx], pose.joint_angular_velocities[idx]);
        }
    }
    let tf_plus = compute_fk(&spec, &p_plus);
    for bone in BoneId::ALL {
        let fd_vel = (tf_plus.get(bone).com_pos - tf.get(bone).com_pos) / dt;
        let err = (fd_vel - tf.get(bone).com_velocity).length();
        assert!(err < 1e-4, "{bone:?} FK com_velocity disagrees with finite diff by {err:.6} m/s");
    }

    // NaN local rotation must not poison CoM or momentum.
    let mut nan_pose = Pose::standing(&spec);
    nan_pose.local_rotations[BoneId::RightUpperArm.index()] = DQuat::from_xyzw(f64::NAN, 0.0, 0.0, 1.0);
    let nan_tf = compute_fk(&spec, &nan_pose);
    assert!(finite_vec3(whole_body_com(&spec, &nan_tf).position), "NaN rotation poisoned CoM");
    assert!(whole_body_momentum(&spec, &nan_tf).kinetic_energy_j.is_finite(), "NaN rotation poisoned KE");
}

// 10. Long 10,000-step storm run stays finite, bounded, passive in torque limits, and bit-exact.
#[test]
fn long_run_storm_stability_and_determinism() {
    let run = || {
        let mut ctrl = ActiveRagdollController::adult_default();
        let base = Pose::standing(&ctrl.skeleton);
        let mut last_com = DVec3::ZERO;
        for step in 0..10_000u64 {
            let t = step as f64 / 60.0;
            let roll = 0.35 * libm::sin(t * 0.9);
            let pitch = 0.18 * libm::cos(t * 0.6);
            let heave = if (step / 250).is_multiple_of(13) { -12.0 } else { 2.5 * libm::sin(t * 1.3) };
            let mu = match (step / 300) % 3 {
                0 => SurfaceFriction::DRY_OAK,
                1 => SurfaceFriction::WET_OAK,
                _ => SurfaceFriction::ICY_DECK,
            };
            let s = SurfaceSupport::sloped(pitch, roll, mu);
            let deck = SurfaceSupport::moving_deck(
                DVec3::ZERO,
                s.normal,
                DVec3::new(0.8 * libm::cos(t), 0.0, 0.0),
                DVec3::new(-3.0 * libm::sin(t * 1.1), heave, 1.2 * libm::cos(t * 0.7)),
                mu,
            );
            let mut tgt = base.clone();
            tgt.set_joint_euler(BoneId::RightUpperArm, DVec3::new(0.5 + 0.6 * libm::sin(t * 2.0), 0.0, 0.1));
            let grounded = !(step % 97 < 3);
            let out = ctrl.step(&base, &tgt, &deck, grounded, grounded, &[], GRAVITY, 1.0 / 60.0);
            assert!(finite_vec3(out.com.position));
            assert!(
                out.balance.traction_ratio.is_finite() || matches!(out.balance.mode, StanceMode::FallingRagdoll { .. })
            );
            assert!(ctrl.exertion.metabolic_power_w.is_finite() && ctrl.exertion.metabolic_power_w >= 0.0);
            for d in &out.drives {
                assert!(finite_vec3(d.torque_nm));
                assert!(d.torque_nm.length() <= d.max_motor_torque_nm + 1e-12);
                assert!((0.0..=1.0).contains(&d.activation));
            }
            for &f in &ctrl.exertion.fatigue {
                assert!((0.0..=1.0).contains(&f));
            }
            last_com = out.com.position;
        }
        (last_com, ctrl.exertion)
    };
    let (c1, e1) = run();
    let (c2, e2) = run();
    assert_eq!(c1.x.to_bits(), c2.x.to_bits());
    assert_eq!(c1.y.to_bits(), c2.y.to_bits());
    assert_eq!(c1.z.to_bits(), c2.z.to_bits());
    for i in 0..BoneId::COUNT {
        assert_eq!(e1.fatigue[i].to_bits(), e2.fatigue[i].to_bits());
    }
}

// 11. Public API items must not contain game-specific or maritime-specific names.
#[test]
fn public_api_has_no_game_specific_words() {
    let banned = ["pirate", "cannon", "cutlass", "sailor", "brig", "ship", "sword", "musket", "mast", "yard"];
    let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for entry in std::fs::read_dir(src_dir).expect("read src dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read rs");
        for (ln, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("pub ") && !trimmed.starts_with("pub(crate)") {
                let lower = trimmed.to_ascii_lowercase();
                for word in banned {
                    assert!(
                        !lower.contains(word),
                        "{}:{}: public item contains game-specific word `{word}`: {trimmed}",
                        path.display(),
                        ln + 1
                    );
                }
            }
        }
    }
}
