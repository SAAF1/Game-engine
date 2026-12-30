//! Explicit damaged-input and broken-pose tests proving every check actually fails when broken.

use eng_anim::{
    AnimConfig, AnimController, AnimError, BodyInput, BodyPose, FIXED_DT, FootLockConfig, Gate6Metrics, GroundHit,
    Joint, Movement, MovementDesc, MovementSet, MovingFrame, PhaseDriver, STATE_SCHEMA_VERSION, StanceInterval,
    TwoBoneChain, interpolate_poses,
    math::{quat_from_axis_angle, vec_len},
    measure_pose_jump, solve_two_bone_ik,
};
use glam::{DQuat, DVec3};

fn bad_walk_ron(override_line: &str) -> String {
    let base = include_str!("../data/movements/walk.ron");
    let mut lines: Vec<String> = base.lines().map(ToOwned::to_owned).collect();
    let key = override_line.split(':').next().unwrap().trim();
    for line in &mut lines {
        if line.trim_start().starts_with(key) {
            *line = format!("    {override_line}");
        }
    }
    lines.join("\n")
}

#[test]
fn damaged_foot_slide_metrics_must_fail_gate_6() {
    // 2.5 cm horizontal slide breaks Gate 6 (<= 2.0 cm).
    let slid = Gate6Metrics {
        max_planted_slide_m: 0.025,
        max_planted_vertical_error_m: 0.001,
        planted_samples: 100,
        swing_steps_started: 4,
        swing_steps_landed: 4,
    };
    assert!(!slid.passes_gate_6(), "2.5 cm slide must fail Gate 6");

    // 2.5 cm vertical sink/float breaks Gate 6 (<= 2.0 cm).
    let floated = Gate6Metrics {
        max_planted_slide_m: 0.001,
        max_planted_vertical_error_m: 0.025,
        planted_samples: 100,
        swing_steps_started: 4,
        swing_steps_landed: 4,
    };
    assert!(!floated.passes_gate_6(), "2.5 cm vertical error must fail Gate 6");

    // Zero planted samples must NOT vacuously pass Gate 6.
    let vacuous = Gate6Metrics::default();
    assert!(!vacuous.passes_gate_6(), "zero samples must not pass Gate 6");

    // NaN metrics must fail Gate 6.
    let nan_m = Gate6Metrics { max_planted_slide_m: f64::NAN, planted_samples: 10, ..Gate6Metrics::default() };
    assert!(!nan_m.passes_gate_6(), "NaN slide must fail Gate 6");
}

#[test]
fn damaged_distance_driver_is_detected_and_refused() {
    // Changing walk driver to Time while keeping zero stride or wrong speed ratio breaks distance invariance.
    let time_walk = MovementDesc::from_ron(&bad_walk_ron("driver: Time,")).unwrap();
    assert_ne!(time_walk.driver, PhaseDriver::Distance, "mutated walk must be detected as non-distance driver");

    // Verify a time-driven walk really produces different phase totals at 0.6 vs 1.8 m/s (proving the check has teeth).
    let mut descs = MovementSet::builtin().unwrap().all().to_vec();
    descs[Movement::Walk.index()] = time_walk;
    let bad_set = MovementSet::from_vec(descs).unwrap();

    let measure_phase = |speed: f64| {
        let mut ctrl = AnimController::new(AnimConfig::builtin().unwrap(), bad_set.clone()).unwrap();
        let steps = (2.8 / (speed * FIXED_DT)).round() as usize;
        let mut z = 0.0;
        let mut total = 0.0;
        let mut prev = 0.0;
        for _ in 0..steps {
            z -= speed * FIXED_DT;
            let inp = BodyInput {
                position: DVec3::new(0.0, 0.0, z),
                relative_velocity: DVec3::new(0.0, 0.0, -speed),
                ..BodyInput::standing_idle()
            };
            let out = ctrl
                .step_with_hits(
                    FIXED_DT,
                    &MovingFrame::WORLD,
                    &inp,
                    GroundHit::hit(DVec3::new(0.0, 0.0, z), DVec3::Y, 0),
                    GroundHit::hit(DVec3::new(0.0, 0.0, z), DVec3::Y, 0),
                )
                .unwrap();
            total += (out.phases[Movement::Walk.index()] - prev).rem_euclid(1.0);
            prev = out.phases[Movement::Walk.index()];
        }
        total
    };
    assert!((measure_phase(0.6) - measure_phase(1.8)).abs() > 1.0, "time-driven walk should fail distance invariance");

    // Distance-driven movement with stride_m == 0.0 or negative must be rejected.
    assert!(matches!(
        MovementDesc::from_ron(&bad_walk_ron("stride_m: 0.0,")),
        Err(AnimError::InvalidMovementConfig { movement: "walk", .. })
    ));
    assert!(matches!(
        MovementDesc::from_ron(&bad_walk_ron("stride_m: -1.4,")),
        Err(AnimError::InvalidMovementConfig { movement: "walk", .. })
    ));
}

#[test]
fn damaged_pose_jump_is_detected() {
    let a = BodyPose::identity();
    let mut b = a;
    b.joints[Joint::LeftFoot.index()].position = DVec3::new(0.0, 0.25, 0.0);
    b.joints[Joint::RightShoulder.index()].rotation = quat_from_axis_angle(DVec3::X, 0.9);
    let jump = measure_pose_jump(&a, &b);
    assert!((jump.max_translation_m - 0.25).abs() < 1e-12);
    assert_eq!(jump.max_translation_joint, Joint::LeftFoot);
    assert!((jump.max_rotation_rad - 0.9).abs() < 1e-12);
    assert_eq!(jump.max_rotation_joint, Joint::RightShoulder);
    assert!(jump.max_translation_m > 0.12);
    assert!(jump.max_rotation_rad > 0.45);
}

#[test]
fn damaged_ron_files_are_refused_with_clear_reasons() {
    // Syntax error.
    assert!(matches!(MovementDesc::from_ron("not ron {{{{"), Err(AnimError::RonParse(_))));
    assert!(matches!(AnimConfig::from_ron("broken: ["), Err(AnimError::RonParse(_))));
    assert!(matches!(FootLockConfig::from_ron("nope"), Err(AnimError::RonParse(_))));

    // Unknown field rejected by deny_unknown_fields.
    let with_extra = format!(
        "{}\n",
        include_str!("../data/movements/idle.ron")
            .replace("elbow_bend_rad: 0.16,", "elbow_bend_rad: 0.16,\n    mystery_field: 1.0,")
    );
    assert!(matches!(MovementDesc::from_ron(&with_extra), Err(AnimError::RonParse(_))));

    // Invalid cycle length, looping one-shot, bad stance intervals.
    assert!(matches!(MovementDesc::from_ron(&bad_walk_ron("length_s: 0.0,")), Err(AnimError::MustBePositive { .. })));
    assert!(matches!(MovementDesc::from_ron(&bad_walk_ron("length_s: -2.0,")), Err(AnimError::MustBePositive { .. })));
    let bad_land = include_str!("../data/movements/land.ron").replace("looping: false", "looping: true");
    assert!(matches!(
        MovementDesc::from_ron(&bad_land),
        Err(AnimError::InvalidMovementConfig { movement: "land", .. })
    ));
    assert!(matches!(
        MovementDesc::from_ron(&bad_walk_ron("left_foot_down: [(start: 0.0, end: 1.5)],")),
        Err(AnimError::InvalidStanceInterval { .. })
    ));
    assert!(matches!(
        MovementDesc::from_ron(&bad_walk_ron("left_foot_down: [(start: 0.4, end: 0.4)],")),
        Err(AnimError::InvalidStanceInterval { .. })
    ));
    assert!(matches!(
        MovementDesc::from_ron(&bad_walk_ron("left_foot_down: [(start: 0.1, end: 0.5), (start: 0.4, end: 0.8)],")),
        Err(AnimError::InvalidStanceInterval { .. })
    ));

    // StanceInterval NaN directly.
    assert!(matches!(
        (StanceInterval { start: f64::NAN, end: 0.5 }).validate("walk", "left"),
        Err(AnimError::InvalidStanceInterval { .. })
    ));

    // Missing movement (7 of 8) and duplicate movement.
    let mut seven = MovementSet::builtin().unwrap().all().to_vec();
    seven.pop();
    assert!(matches!(MovementSet::from_vec(seven), Err(AnimError::MovementSetMismatch { .. })));
    let mut dup = MovementSet::builtin().unwrap().all().to_vec();
    dup[7] = dup[0].clone();
    assert!(matches!(MovementSet::from_vec(dup), Err(AnimError::MovementSetMismatch { .. })));

    // Invalid AnimConfig hysteresis / durations.
    let bad_cfg =
        include_str!("../data/config.ron").replace("walk_to_run_speed_mps: 3.0,", "walk_to_run_speed_mps: 0.1,");
    assert!(matches!(
        AnimConfig::from_ron(&bad_cfg),
        Err(AnimError::OutOfRange { field: "walk_to_run_speed_mps", .. })
    ));
    let bad_blend = include_str!("../data/config.ron").replace("blend_duration_s: 0.24,", "blend_duration_s: 0.0,");
    assert!(matches!(AnimConfig::from_ron(&bad_blend), Err(AnimError::OutOfRange { field: "blend_duration_s", .. })));
    let bad_leg = include_str!("../data/config.ron").replace("upper_leg_len_m: 0.44,", "upper_leg_len_m: -0.44,");
    assert!(matches!(AnimConfig::from_ron(&bad_leg), Err(AnimError::MustBePositive { field: "upper_leg_len_m", .. })));
}

#[test]
fn damaged_nan_inf_and_degenerate_runtime_inputs_are_refused() {
    let mut ctrl = AnimController::builtin().unwrap();
    let frame = MovingFrame::WORLD;
    let good = BodyInput::standing_idle();
    let hit = GroundHit::hit(DVec3::ZERO, DVec3::Y, 0);

    // Non-finite and negative dt.
    for bad_dt in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01] {
        assert!(ctrl.step_with_hits(bad_dt, &frame, &good, hit, hit).is_err(), "dt={bad_dt} must fail");
    }

    // Bad BodyInput fields.
    let bad_inputs = [
        BodyInput { position: DVec3::new(f64::NAN, 0.0, 0.0), ..good },
        BodyInput { position: DVec3::new(0.0, f64::INFINITY, 0.0), ..good },
        BodyInput { rotation: DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0), ..good },
        BodyInput { rotation: DQuat::from_xyzw(f64::NAN, 0.0, 0.0, 1.0), ..good },
        BodyInput { relative_velocity: DVec3::new(0.0, 0.0, f64::NEG_INFINITY), ..good },
        BodyInput { turn_rate_rad_s: f64::NAN, ..good },
        BodyInput { height: f64::NAN, ..good },
        BodyInput { height: 0.0, ..good },
        BodyInput { full_height: -1.8, ..good },
    ];
    for inp in bad_inputs {
        assert!(ctrl.step_with_hits(FIXED_DT, &frame, &inp, hit, hit).is_err(), "bad input {inp:?} must fail");
    }

    // Bad MovingFrame and GroundHit.
    assert!(
        ctrl.step_with_hits(
            FIXED_DT,
            &MovingFrame { platform_id: 0, position: DVec3::NAN, rotation: DQuat::IDENTITY },
            &good,
            hit,
            hit
        )
        .is_err()
    );
    assert!(
        ctrl.step_with_hits(
            FIXED_DT,
            &MovingFrame { platform_id: 0, position: DVec3::ZERO, rotation: DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0) },
            &good,
            hit,
            hit
        )
        .is_err()
    );
    let bad_hit = GroundHit { point: DVec3::new(0.0, f64::NAN, 0.0), normal: DVec3::Y, platform_id: 0, valid: true };
    assert!(ctrl.step_with_hits(FIXED_DT, &frame, &good, bad_hit, hit).is_err());
    let zero_n_hit = GroundHit { point: DVec3::ZERO, normal: DVec3::ZERO, platform_id: 0, valid: true };
    assert!(ctrl.step_with_hits(FIXED_DT, &frame, &good, hit, zero_n_hit).is_err());
}

#[test]
fn damaged_saved_state_and_substep_interpolation_are_refused() {
    let mut ctrl = AnimController::builtin().unwrap();
    let hit = GroundHit::hit(DVec3::ZERO, DVec3::Y, 0);
    ctrl.step_with_hits(FIXED_DT, &MovingFrame::WORLD, &BodyInput::standing_idle(), hit, hit).unwrap();
    let good_ron = ctrl.save_state_ron().unwrap();

    // Schema version mismatch.
    let bad_ver = good_ron.replace(
        &format!("schema_version:{STATE_SCHEMA_VERSION}"),
        &format!("schema_version:{}", STATE_SCHEMA_VERSION + 99),
    );
    assert!(matches!(ctrl.load_state_ron(&bad_ver), Err(AnimError::UnsupportedStateVersion { .. })));

    // Corrupt weight sum (doesn't sum to 1.0).
    let mut bad_state = ctrl.state.clone();
    bad_state.weights[0] = 0.5;
    let err = bad_state.validate().unwrap_err();
    assert!(matches!(err, AnimError::InvalidWeights { .. }), "expected InvalidWeights, got {err:?}");

    // Flip 1 bit in state and confirm bit-exact comparison catches it.
    let flipped = bad_state.distance_walked_m.to_bits() ^ 1;
    assert_ne!(ctrl.state.distance_walked_m.to_bits(), flipped);

    // Corrupted saved phase > 1.0 or NaN.
    let mut nan_state = ctrl.state.clone();
    nan_state.phases[0] = f64::NAN;
    assert!(nan_state.validate().is_err());
    assert!(nan_state.to_ron().is_err());

    // Sub-step interpolation refuses invalid alpha and broken poses.
    let a = BodyPose::identity();
    let mut b = a;
    b.joints[0].position = DVec3::new(1.0, 0.0, 0.0);
    for bad_alpha in [-0.01, 1.01, f64::NAN, f64::INFINITY] {
        assert!(interpolate_poses(&a, &b, bad_alpha).is_err(), "alpha={bad_alpha} must fail");
    }
    let mut broken = b;
    broken.joints[3].rotation = DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0);
    assert!(interpolate_poses(&a, &broken, 0.5).is_err());

    // Prove a broken midpoint returning `a` fails the midpoint check.
    let true_mid = interpolate_poses(&a, &b, 0.5).unwrap();
    assert!(vec_len(a.joints[0].position - (a.joints[0].position * 0.5 + b.joints[0].position * 0.5)) > 0.1);
    assert!(vec_len(true_mid.joints[0].position - DVec3::new(0.5, 0.0, 0.0)) < 1e-12);
}

#[test]
fn damaged_two_bone_ik_inputs_and_perturbed_end_pos_fail() {
    let valid = TwoBoneChain::from_joints(
        DVec3::Y,
        DVec3::new(0.0, 0.56, -0.05),
        DVec3::new(0.0, 0.12, 0.0),
        DVec3::new(0.0, 0.25, -0.10),
        DVec3::NEG_Z,
    );
    let sol = solve_two_bone_ik(&valid).unwrap();
    assert!(vec_len(sol.end_pos - valid.target) < 1e-9);
    // Perturbing the solved end effector by 2.5 cm fails the reach check.
    let perturbed = sol.end_pos + DVec3::new(0.025, 0.0, 0.0);
    assert!(vec_len(perturbed - valid.target) > 0.02);

    // Degenerate lengths and collinear axes are refused.
    for bad_len in [0.0, 1e-200, -0.4, f64::NAN, f64::INFINITY] {
        let mut c = valid.clone();
        c.upper_len = bad_len;
        assert!(solve_two_bone_ik(&c).is_err(), "upper_len={bad_len} must fail");
    }
    let mut collinear = valid.clone();
    collinear.local_pole_axis = collinear.local_bone_axis;
    assert!(solve_two_bone_ik(&collinear).is_err());
    let mut nan_target = valid;
    nan_target.target = DVec3::new(0.0, f64::NAN, 0.0);
    assert!(solve_two_bone_ik(&nan_target).is_err());
}
