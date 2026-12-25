//! Hostile adversarial external & terminal ballistics test suite for `eng-ballistics`.

use eng_ballistics::{
    BallisticWorld, BallisticsError, ISA_SEA_LEVEL_KINEMATIC_VISCOSITY_M2_S, ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S,
    MachDragCurve, MachPoint, PenetrationOutcome, PenetrationTarget, ProjectileSpec, ProjectileState, TrajectoryBranch,
    UniformWind, WaterImpactSurface, WaterSkipOutcome, WorldAtmosphere, critical_water_skip_angle_rad,
    evaluate_penetration, evaluate_water_skip, launch_direction, poncelet_penetration_depth_m, simulate_to_plane,
    solve_elevation_for_range, solve_firing_solution, step_rk4,
};
use eng_env::{Climate, Environment};
use glam::{DQuat, DVec3};

#[test]
fn mach_drag_continuity_across_low_speed_and_transonic_knots() {
    let a = ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S;
    let specs = [ProjectileSpec::round_shot_24lb(), ProjectileSpec::rifled_shell(), ProjectileSpec::longbow_arrow(), {
        let mut s = ProjectileSpec::rifled_shell();
        s.mach_drag_curve = MachDragCurve::Table(vec![
            MachPoint { mach: 0.0, cd_multiplier: 1.0 },
            MachPoint { mach: 0.8, cd_multiplier: 1.2 },
            MachPoint { mach: 1.1, cd_multiplier: 2.4 },
            MachPoint { mach: 2.5, cd_multiplier: 1.5 },
        ]);
        s
    }];

    for spec in &specs {
        // Continuity across v = 0 -> 1e-8 m/s (no step cliff at v = 1e-9!).
        let cd_0 = spec.drag_coeff(0.0, a);
        let cd_lo = spec.drag_coeff(0.99e-9, a);
        let cd_hi = spec.drag_coeff(1.01e-9, a);
        assert!(cd_0.is_finite() && cd_lo.is_finite() && cd_hi.is_finite());
        assert!(
            libm::fabs(cd_hi - cd_lo) < 1e-3,
            "{}: discontinuous C_d jump across v=1e-9 m/s: {cd_lo} -> {cd_hi}",
            spec.name
        );
        assert!(
            libm::fabs(cd_hi - cd_0) < 1e-3,
            "{}: discontinuous C_d jump from v=0 ({cd_0}) to v=1.01e-9 ({cd_hi})",
            spec.name
        );

        // Continuity across Mach 0..4.5 in fine 0.01 Ma increments.
        let mut prev_cd = spec.drag_coeff(1.0, a);
        for step in 1..=450 {
            let v = (f64::from(step) * 0.01) * a;
            let cd = spec.drag_coeff(v, a);
            assert!(cd.is_finite() && cd >= 0.0, "{}: invalid C_d={cd} at v={v}", spec.name);
            let jump = libm::fabs(cd - prev_cd);
            assert!(jump < 0.25, "{}: sharp C_d jump {prev_cd} -> {cd} at Ma={:.2}", spec.name, v / a);
            prev_cd = cd;
        }
    }
}

#[test]
fn mach_drag_nan_inf_and_unvalidated_table_safety() {
    let mut spec = ProjectileSpec::round_shot_24lb();
    let a = ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S;
    let nu = ISA_SEA_LEVEL_KINEMATIC_VISCOSITY_M2_S;

    for &(v, sos, visc) in &[
        (f64::NAN, a, nu),
        (f64::INFINITY, a, nu),
        (f64::NEG_INFINITY, a, nu),
        (200.0, f64::NAN, nu),
        (200.0, 0.0, nu),
        (200.0, -340.0, nu),
        (200.0, a, f64::NAN),
        (200.0, a, -1.0),
        (200.0, a, 0.0),
    ] {
        let cd = spec.drag_coeff_with_viscosity(v, sos, visc);
        assert!(
            cd.is_finite() && cd >= 0.0,
            "drag_coeff_with_viscosity({v}, {sos}, {visc}) returned non-finite/negative {cd}"
        );
    }

    // Unvalidated table with duplicate Mach knots must not divide by zero to NaN.
    spec.mach_drag_curve = MachDragCurve::Table(vec![
        MachPoint { mach: 0.0, cd_multiplier: 1.0 },
        MachPoint { mach: 1.0, cd_multiplier: 1.8 },
        MachPoint { mach: 1.0, cd_multiplier: 2.0 },
        MachPoint { mach: 2.0, cd_multiplier: 1.5 },
    ]);
    let mult = spec.mach_drag_curve.multiplier(0.5);
    assert!(mult.is_finite() && mult > 0.0, "duplicate Mach knot produced {mult}");
    let mult_nan = spec.mach_drag_curve.multiplier(f64::NAN);
    assert!(mult_nan.is_finite() && mult_nan > 0.0, "NaN Mach produced {mult_nan}");
}

#[test]
fn vacuum_conserves_angular_momentum_and_mechanical_energy() {
    let spec = ProjectileSpec::round_shot_24lb();
    let g = 9.81;
    let omega0 = DVec3::new(60.0, -40.0, 25.0);
    let init = ProjectileState::with_spin(
        DVec3::new(0.0, 50.0, 0.0),
        launch_direction(0.3, 35.0_f64.to_radians()) * 320.0,
        omega0,
    );
    let e0 = init.kinetic_energy_j(spec.mass_kg) + spec.mass_kg * g * init.position.y;

    for world in [BallisticWorld::vacuum(g), BallisticWorld::uniform(g, 0.0, 340.294, DVec3::new(20.0, 0.0, 0.0))] {
        let mut state = init;
        for _ in 0..300 {
            state = step_rk4(&state, &spec, &world, 1.0 / 60.0).unwrap().state;
        }
        let e1 = state.kinetic_energy_j(spec.mass_kg) + spec.mass_kg * g * state.position.y;
        let rel_e_err = libm::fabs(e1 - e0) / e0;
        assert!(rel_e_err < 1e-11, "vacuum mechanical energy drifted by rel err {rel_e_err}");

        let omega_err = (state.angular_velocity - omega0).length();
        assert!(
            omega_err < 1e-12,
            "vacuum must conserve angular velocity (no air damping): start {omega0:?}, end {:?}",
            state.angular_velocity
        );
    }
}

#[test]
fn rk4_fourth_order_convergence_in_lapsed_and_env_atmospheres() {
    let mut spec = ProjectileSpec::round_shot_12lb();
    spec.mach_drag_curve = MachDragCurve::Constant;
    let init = ProjectileState::new(DVec3::new(0.0, 20.0, 0.0), launch_direction(0.0, 65.0_f64.to_radians()) * 650.0);

    let integrate = |world: &BallisticWorld<'_>, dt: f64, total_t: f64| -> (ProjectileState, DVec3) {
        let steps = libm::round(total_t / dt) as usize;
        let mut state = init;
        let mut last_accel = DVec3::ZERO;
        for _ in 0..steps {
            let sample = step_rk4(&state, &spec, world, dt).unwrap();
            state = sample.state;
            last_accel = sample.acceleration;
        }
        (state, last_accel)
    };

    // Case A: UniformWind with ISA altitude lapse (density varies smoothly with y).
    let lapsed_world = BallisticWorld {
        gravity: DVec3::new(0.0, -9.81, 0.0),
        atmosphere: WorldAtmosphere::Uniform(UniformWind::isa_lapsed(DVec3::new(15.0, 0.0, -5.0))),
    };
    let (ref_lapsed, _) = integrate(&lapsed_world, 1.0 / 64.0, 4.0);
    let (s_dt1, _) = integrate(&lapsed_world, 1.0, 4.0);
    let (s_dt2, _) = integrate(&lapsed_world, 0.5, 4.0);
    let err1 = (s_dt1.position - ref_lapsed.position).length();
    let err2 = (s_dt2.position - ref_lapsed.position).length();
    let ratio_lapsed = err1 / err2.max(1e-15);
    assert!(
        ratio_lapsed > 12.0,
        "RK4 must achieve O(dt^4) (~16x) convergence in altitude-lapsed air, got {ratio_lapsed:.2}x (err1={err1:.3e}, err2={err2:.3e})"
    );

    // Case B: EnvAtmosphere (smooth mean boundary-layer wind shear + barometric pressure lapse).
    let mut climate = Climate::preset("gale").unwrap();
    for entry in &mut climate.timeline {
        entry.wind_heading_deg = 90.0;
        entry.wind_speed_10m = 22.0;
    }
    climate.changes.amount = 0.0;
    let env = Environment::new(climate, 77).unwrap();
    let moment = env.at(60.0);
    let env_world = BallisticWorld::from_env_moment(&moment, 0.0).with_gusts(false);

    let integrate_env = |dt: f64, total_t: f64| -> (ProjectileState, DVec3) {
        let steps = libm::round(total_t / dt) as usize;
        let mut state =
            ProjectileState::new(DVec3::new(0.0, 200.0, 0.0), launch_direction(0.0, 50.0_f64.to_radians()) * 420.0);
        let mut last_accel = DVec3::ZERO;
        for _ in 0..steps {
            let sample = step_rk4(&state, &spec, &env_world, dt).unwrap();
            state = sample.state;
            last_accel = sample.acceleration;
        }
        (state, last_accel)
    };

    let (ref_env, _) = integrate_env(1.0 / 64.0, 2.0);
    let (e_dt1, accel_end) = integrate_env(0.5, 2.0);
    let (e_dt2, _) = integrate_env(0.25, 2.0);
    let e_err1 = (e_dt1.position - ref_env.position).length();
    let e_err2 = (e_dt2.position - ref_env.position).length();
    let ratio_env = e_err1 / e_err2.max(1e-15);
    assert!(
        ratio_env > 12.0,
        "RK4 must achieve O(dt^4) (~16x) convergence in smooth EnvAtmosphere, got {ratio_env:.2}x (err1={e_err1:.3e}, err2={e_err2:.3e})"
    );

    // End-of-step reported acceleration must match instantaneous acceleration at `sample.state.position`,
    // not stale p4 or p1 air properties.
    let tiny = step_rk4(&e_dt1, &spec, &env_world, 1e-7).unwrap();
    let accel_mismatch = (accel_end - tiny.acceleration).length();
    assert!(
        accel_mismatch < 1e-4,
        "sample.acceleration ({accel_end:?}) does not match instantaneous accel at end position ({:?}), diff={accel_mismatch}",
        tiny.acceleration
    );
}

#[test]
fn extreme_dt_and_light_projectile_drag_stability_and_ke_monotonicity() {
    let world = BallisticWorld::uniform(0.0, 1.225, ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S, DVec3::ZERO);
    let musket = ProjectileSpec::musket_ball_69cal();
    let mut dart = ProjectileSpec::longbow_arrow();
    dart.mass_kg = 0.005;

    for (spec, v0) in [(&musket, 600.0_f64), (&dart, 1000.0_f64)] {
        let init = ProjectileState::new(DVec3::ZERO, DVec3::new(0.0, 0.0, -v0));
        let ke_in = init.kinetic_energy_j(spec.mass_kg);
        for &dt in &[1.0_f64, 2.5, 5.0] {
            let sample = step_rk4(&init, spec, &world, dt).unwrap();
            assert!(
                sample.state.position.is_finite() && sample.state.velocity.is_finite(),
                "{} at dt={dt} produced non-finite state: {:?}",
                spec.name,
                sample.state
            );
            assert!(
                sample.state.velocity.dot(init.velocity) >= 0.0,
                "{} at dt={dt} reversed velocity under pure drag: {:?}",
                spec.name,
                sample.state.velocity
            );
            assert!(
                sample.kinetic_energy_j <= ke_in + 1e-9,
                "{} at dt={dt} gained KE under pure drag: {} > {ke_in}",
                spec.name,
                sample.kinetic_energy_j
            );
        }
    }
}

#[test]
fn simulate_to_plane_short_hop_from_plane_finds_true_landing() {
    let spec = ProjectileSpec::round_shot_24lb();
    let g = 9.81;
    let world = BallisticWorld::vacuum(g);

    for &(vy, vx, dt) in &[(0.5_f64, 100.0_f64, 0.2_f64), (0.05, 200.0, 1.0 / 60.0)] {
        let init = ProjectileState::new(DVec3::ZERO, DVec3::new(0.0, vy, -vx));
        let summary = simulate_to_plane(init, &spec, &world, 0.0, dt, 10.0).unwrap();
        let expected_t = 2.0 * vy / g;
        let expected_r = vx * expected_t;
        assert!(summary.hit_plane, "short hop vy={vy}, dt={dt} must hit plane");
        assert!(
            libm::fabs(summary.flight_time_s - expected_t) < 1e-6,
            "short hop snapped to launch instead of landing: got t={}, expected {expected_t}",
            summary.flight_time_s
        );
        assert!(
            libm::fabs(summary.horizontal_range_m - expected_r) < 1e-4,
            "short hop range wrong: got {}, expected {expected_r}",
            summary.horizontal_range_m
        );
    }
}

#[test]
fn fire_control_high_angle_near_target_and_updraft_never_return_false_ok() {
    let shot = ProjectileSpec::round_shot_12lb();
    let vac = BallisticWorld::vacuum(9.81);

    // 1. Reachable near target on HighAngle branch (exact vacuum angle = 89.775 deg).
    let near_target = DVec3::new(0.0, 0.0, -50.0);
    let sol =
        solve_firing_solution(&shot, &vac, DVec3::ZERO, near_target, 250.0, TrajectoryBranch::HighAngle, 1.0 / 60.0)
            .unwrap();
    assert!(
        sol.miss_distance_3d_m < 0.5,
        "HighAngle near target (50 m) returned huge miss {} m at {:.3} deg",
        sol.miss_distance_3d_m,
        sol.elevation_rad.to_degrees()
    );

    // 2. Strong updraft where required aim is BELOW geometric line-of-sight.
    let updraft = BallisticWorld::isa_sea_level(DVec3::new(0.0, 30.0, 0.0));
    let arrow = ProjectileSpec::longbow_arrow();
    let up_sol = solve_elevation_for_range(
        &arrow,
        &updraft,
        DVec3::ZERO,
        60.0,
        0.0,
        0.0,
        58.0,
        TrajectoryBranch::LowAngle,
        1.0 / 60.0,
    )
    .unwrap();
    assert!(
        libm::fabs(up_sol.impact_state.position.y) < 0.25,
        "updraft elevation solver failed to aim below LOS: impact y = {} m at {:.2} deg",
        up_sol.impact_state.position.y,
        up_sol.elevation_rad.to_degrees()
    );

    // 3. Extreme crosswind on HighAngle: must either genuinely converge (< 1 m miss) or return SolverFailed.
    let hurricane = BallisticWorld::isa_sea_level(DVec3::new(45.0, 0.0, 0.0));
    if let Ok(sol_h) = solve_firing_solution(
        &shot,
        &hurricane,
        DVec3::ZERO,
        DVec3::new(0.0, 0.0, -400.0),
        250.0,
        TrajectoryBranch::HighAngle,
        1.0 / 60.0,
    ) {
        assert!(
            sol_h.miss_distance_3d_m < 1.0,
            "solver returned Ok with unconverged miss_distance_3d_m = {} m",
            sol_h.miss_distance_3d_m
        );
    }
}

#[test]
fn poncelet_small_b_cohesive_limit_and_perforation_energy_accuracy() {
    let shot = ProjectileSpec::round_shot_24lb();
    let mut cohesive = PenetrationTarget::white_oak(0.5);
    cohesive.poncelet_b_kg_m3 = 1e-13; // Essentially pure static resistance a = 45 MPa.

    let v = 400.0;
    let expected_depth = (0.5 * shot.mass_kg * v * v) / (shot.reference_area_m2 * cohesive.poncelet_a_pa);
    let depth = poncelet_penetration_depth_m(&shot, &cohesive, v).unwrap();
    let rel_err = libm::fabs(depth - expected_depth) / expected_depth;
    assert!(
        rel_err < 1e-6,
        "Poncelet depth lost precision for small b: got {depth}, expected {expected_depth} (rel err {rel_err})"
    );

    let e_in = 0.5 * shot.mass_kg * v * v;
    let expected_work = shot.reference_area_m2 * cohesive.poncelet_a_pa * cohesive.thickness_m;
    match evaluate_penetration(&shot, DVec3::new(0.0, 0.0, -v), DVec3::Z, &cohesive).unwrap() {
        PenetrationOutcome::Perforated { exit_energy_j, .. } => {
            let expected_exit = e_in - expected_work;
            let e_rel_err = libm::fabs(exit_energy_j - expected_exit) / expected_exit;
            assert!(
                e_rel_err < 1e-5,
                "Poncelet perforation energy lost precision for small b: got {exit_energy_j}, expected {expected_exit}"
            );
        }
        other => panic!("expected Perforated in cohesive limit (P={expected_depth:.3} m > T=0.5 m), got {other:?}"),
    }
}

#[test]
fn terminal_nan_inf_negative_and_huge_normal_safety() {
    let shot = ProjectileSpec::round_shot_24lb();
    let oak = PenetrationTarget::white_oak(0.45);

    // critical_water_skip_angle_rad must never return NaN or positive angle for invalid/negative inputs.
    for &(speed, rho) in
        &[(f64::NAN, 1025.0), (350.0, f64::NAN), (-350.0, 1025.0), (350.0, -1025.0), (350.0, 0.0), (0.0, 1025.0)]
    {
        let ang = critical_water_skip_angle_rad(&shot, speed, rho);
        assert!(
            ang.is_finite() && ang == 0.0,
            "critical_water_skip_angle_rad(speed={speed}, rho={rho}) must be 0.0, got {ang}"
        );
    }

    // Huge finite surface normal (1e160) must normalize cleanly instead of overflowing len_sq to Inf -> DVec3::ZERO.
    let huge_normal = DVec3::new(0.0, 0.0, 1e160);
    let res_huge = evaluate_penetration(&shot, DVec3::new(0.0, 0.0, -400.0), huge_normal, &oak).unwrap();
    let res_unit = evaluate_penetration(&shot, DVec3::new(0.0, 0.0, -400.0), DVec3::Z, &oak).unwrap();
    assert_eq!(res_huge, res_unit, "unnormalized huge finite normal must match unit normal");

    // Water skip with huge finite normal must also match calm sea.
    let wave_huge = WaterImpactSurface::from_wave_sample(DVec3::new(0.0, 1e160, 0.0), DVec3::ZERO);
    let w_huge = evaluate_water_skip(&shot, launch_direction(0.0, -5.0_f64.to_radians()) * 350.0, &wave_huge).unwrap();
    let w_unit = evaluate_water_skip(
        &shot,
        launch_direction(0.0, -5.0_f64.to_radians()) * 350.0,
        &WaterImpactSurface::calm_sea(),
    )
    .unwrap();
    assert_eq!(w_huge, w_unit);

    // Extreme finite impact speed must not yield NaN in splinter mass or exit energy.
    let extreme = evaluate_penetration(&shot, DVec3::new(0.0, 0.0, -1e160), DVec3::Z, &oak);
    match extreme {
        Ok(PenetrationOutcome::Perforated {
            residual_velocity,
            splinter_mass_kg,
            splinter_cone_half_angle_rad,
            ..
        }) => {
            assert!(residual_velocity.is_finite());
            assert!(!splinter_mass_kg.is_nan() && !splinter_cone_half_angle_rad.is_nan());
        }
        Err(BallisticsError::InvalidParameter { .. } | BallisticsError::InvalidConfig(_)) => {}
        other => panic!("unexpected extreme-speed penetration outcome: {other:?}"),
    }
}

#[test]
fn galilean_wind_and_moving_target_frame_invariance_and_ke_bounds() {
    let spec = ProjectileSpec::round_shot_12lb();
    let wind = DVec3::new(28.0, -6.0, 14.0);
    let v0_rel = launch_direction(0.4, 22.0_f64.to_radians()) * 310.0;
    let omega = DVec3::new(20.0, -15.0, 8.0);

    // Zero-gravity uniform-air Galilean boost invariance: (v0 + W, W) == (v0, 0) + W * t.
    let w_rest = BallisticWorld::uniform(0.0, 1.225, ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S, DVec3::ZERO);
    let w_boost = BallisticWorld::uniform(0.0, 1.225, ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S, wind);
    let mut s_rest = ProjectileState::with_spin(DVec3::ZERO, v0_rel, omega);
    let mut s_boost = ProjectileState::with_spin(DVec3::ZERO, v0_rel + wind, omega);
    let dt = 1.0 / 60.0;
    for _ in 0..120 {
        s_rest = step_rk4(&s_rest, &spec, &w_rest, dt).unwrap().state;
        s_boost = step_rk4(&s_boost, &spec, &w_boost, dt).unwrap().state;
    }
    let pos_diff = (s_boost.position - wind * s_boost.time_s - s_rest.position).length();
    let vel_diff = (s_boost.velocity - wind - s_rest.velocity).length();
    assert!(pos_diff < 1e-10 && vel_diff < 1e-11, "Galilean wind invariance violated: dp={pos_diff}, dv={vel_diff}");

    // Moving water surface Galilean boost invariance.
    let u_water = DVec3::new(12.0, -1.5, 8.0);
    let v_water_rel = launch_direction(0.0, -5.0_f64.to_radians()) * 340.0;
    let s0 = WaterImpactSurface::calm_sea();
    let s1 = WaterImpactSurface::from_wave_sample(DVec3::Y, u_water);
    let o0 = evaluate_water_skip(&spec, v_water_rel, &s0).unwrap();
    let o1 = evaluate_water_skip(&spec, v_water_rel + u_water, &s1).unwrap();
    match (o0, o1) {
        (
            WaterSkipOutcome::Ricochet { exit_velocity: e0, energy_loss_j: l0, .. },
            WaterSkipOutcome::Ricochet { exit_velocity: e1, energy_loss_j: l1, .. },
        ) => {
            assert!((e1 - u_water - e0).length() < 1e-10);
            assert!(libm::fabs(l1 - l0) < 1e-8);
        }
        other => panic!("expected matching Ricochet under Galilean boost, got {other:?}"),
    }

    // Moving solid target relative velocity + 3D rotational invariance + transferred KE <= incoming KE.
    let target_vel = DVec3::new(-18.0, 2.0, 25.0);
    let rot = DQuat::from_euler(glam::EulerRot::YXZ, 0.7, -0.4, 0.9);
    let oak = PenetrationTarget::white_oak(0.45);
    for deg in (0..89).step_by(7) {
        let phi = f64::from(deg).to_radians();
        let v_rel = DVec3::new(380.0 * libm::sin(phi), 0.0, -380.0 * libm::cos(phi));
        let v_proj = v_rel + target_vel;
        let ke_in = 0.5 * spec.mass_kg * v_rel.length_squared();

        let base = evaluate_penetration(&spec, v_proj - target_vel, DVec3::Z, &oak).unwrap();
        let rotated = evaluate_penetration(&spec, rot * (v_proj - target_vel), rot * DVec3::Z, &oak).unwrap();

        match (base, rotated) {
            (
                PenetrationOutcome::Perforated { residual_velocity: r0, exit_energy_j: e0, .. },
                PenetrationOutcome::Perforated { residual_velocity: r1, exit_energy_j: e1, .. },
            ) => {
                let transferred = ke_in - e0;
                assert!(transferred >= -1e-9 && transferred <= ke_in + 1e-9);
                assert!((rot * r0 - r1).length() < 1e-9 && libm::fabs(e0 - e1) < 1e-6);
            }
            (
                PenetrationOutcome::Embedded { energy_absorbed_j: a0, depth_m: d0, .. },
                PenetrationOutcome::Embedded { energy_absorbed_j: a1, depth_m: d1, .. },
            ) => {
                assert!(a0 >= 0.0 && a0 <= ke_in + 1e-6);
                assert!(libm::fabs(a0 - a1) < 1e-6 && libm::fabs(d0 - d1) < 1e-12);
            }
            (
                PenetrationOutcome::Ricochet { exit_velocity: x0, surface_gouge_energy_j: g0, .. },
                PenetrationOutcome::Ricochet { exit_velocity: x1, surface_gouge_energy_j: g1, .. },
            ) => {
                let ke_out = 0.5 * spec.mass_kg * x0.length_squared();
                assert!(ke_out <= ke_in + 1e-6 && g0 >= 0.0 && g0 <= ke_in + 1e-6);
                assert!((rot * x0 - x1).length() < 1e-9 && libm::fabs(g0 - g1) < 1e-6);
            }
            other => panic!("rotational invariance mismatch at {deg} deg: {other:?}"),
        }
    }
}

#[test]
fn magnus_force_does_zero_work_when_drag_zero_and_mirrors_under_spin_flip() {
    let mut spec = ProjectileSpec::round_shot_12lb();
    spec.base_cd = 0.0;
    spec.mach_drag_curve = MachDragCurve::Constant;
    spec.spin_decay_rate = 0.0;
    let world = BallisticWorld::uniform(0.0, 1.225, ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S, DVec3::ZERO);

    let v0 = DVec3::new(0.0, 0.0, -300.0);
    let mut s_pos = ProjectileState::with_spin(DVec3::ZERO, v0, DVec3::new(0.0, 120.0, 0.0));
    let mut s_neg = ProjectileState::with_spin(DVec3::ZERO, v0, DVec3::new(0.0, -120.0, 0.0));
    for _ in 0..240 {
        s_pos = step_rk4(&s_pos, &spec, &world, 1.0 / 120.0).unwrap().state;
        s_neg = step_rk4(&s_neg, &spec, &world, 1.0 / 120.0).unwrap().state;
    }
    let ke0 = 0.5 * spec.mass_kg * v0.length_squared();
    let ke_pos = s_pos.kinetic_energy_j(spec.mass_kg);
    assert!(
        libm::fabs(ke_pos - ke0) / ke0 < 1e-9,
        "Magnus force is perpendicular to velocity and must conserve KE: {ke0} -> {ke_pos}"
    );
    assert!(s_pos.position.x < -1.0 && libm::fabs(s_pos.position.x + s_neg.position.x) < 1e-10);
    assert!(libm::fabs(s_pos.position.z - s_neg.position.z) < 1e-10);
}
