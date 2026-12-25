//! Deterministic external and terminal ballistics for land and naval projectiles.
//!
//! Pure Rust, zero Bevy dependency, SI units throughout (`m`, `kg`, `s`, `N`, `Pa`, `J`, `K`, `rad`),
//! right-handed Y-up coordinates (`+Y` up, `-Z` north, `+X` east), and `libm`-backed bit-exact
//! cross-platform math.
//!
//! # Subsystems
//! - [`projectile`]: RON-serializable validated [`ProjectileSpec`], historical & general presets,
//!   and smooth Reynolds + Mach aerodynamic drag curves (`SphereTransonic`, `G1Standard`,
//!   `SubsonicBluff`, custom `Table`).
//! - [`trajectory`]: Classical 4th-order Runge-Kutta (RK4) atmospheric integrator with gravity,
//!   quadratic drag, Magnus spin force, 3D [`eng_env::Moment`] wind shear & humid-air density
//!   bridging, swept collision segments for CCD, and fire-control elevation/windage solvers.
//! - [`terminal`]: Birkhoff / Rosellini water-skip ricochet vs. plunge (compatible with
//!   `eng-ocean` wave normals & velocities), solid oblique ricochet, and Poncelet / de Marre
//!   penetration with exact residual velocity and rear-face splinter-cone output.

pub mod error;
mod math;
pub mod projectile;
pub mod terminal;
pub mod trajectory;

pub use error::BallisticsError;
pub use math::launch_direction;
pub use projectile::{ISA_SEA_LEVEL_KINEMATIC_VISCOSITY_M2_S, MachDragCurve, MachPoint, ProjectileSpec};
pub use terminal::{
    PenetrationOutcome, PenetrationTarget, WaterImpactSurface, WaterSkipOutcome, critical_water_skip_angle_rad,
    de_marre_penetration_depth_m, evaluate_penetration, evaluate_water_skip, poncelet_penetration_depth_m,
};
pub use trajectory::{
    AirSample, BallisticWorld, ElevationSolution, EnvAtmosphere, ISA_SEA_LEVEL_DENSITY_KG_M3,
    ISA_SEA_LEVEL_PRESSURE_PA, ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S, ProjectileState, SweptSegment, TrajectoryBranch,
    TrajectorySample, TrajectorySummary, UniformWind, WorldAtmosphere, simulate_to_plane, solve_elevation_for_range,
    solve_firing_solution, step_rk4, step_rk4_unchecked,
};

#[cfg(test)]
mod tests {
    use super::*;
    use eng_env::{Climate, Environment};
    use glam::DVec3;

    #[test]
    fn vacuum_range_and_apex_exact_rk4() {
        let spec = ProjectileSpec::round_shot_24lb();
        let g = 9.81;
        let world = BallisticWorld::vacuum(g);
        let v0 = 250.0;

        for &deg in &[15.0_f64, 45.0, 70.0] {
            let theta = deg.to_radians();
            let dir = launch_direction(0.0, theta);
            let init = ProjectileState::new(DVec3::ZERO, dir * v0);
            let summary = simulate_to_plane(init, &spec, &world, 0.0, 1.0 / 60.0, 120.0).unwrap();
            assert!(summary.hit_plane, "projectile must land at {deg} deg");

            let expected_range = (v0 * v0 * libm::sin(2.0 * theta)) / g;
            let expected_apex = (v0 * v0 * libm::sin(theta) * libm::sin(theta)) / (2.0 * g);
            let expected_time = (2.0 * v0 * libm::sin(theta)) / g;

            assert!(
                libm::fabs(summary.horizontal_range_m - expected_range) < 1e-8,
                "range mismatch at {deg} deg: got {}, expected {}",
                summary.horizontal_range_m,
                expected_range
            );
            assert!(
                libm::fabs(summary.apex_height_m - expected_apex) < 1e-8,
                "apex mismatch at {deg} deg: got {}, expected {}",
                summary.apex_height_m,
                expected_apex
            );
            assert!(
                libm::fabs(summary.flight_time_s - expected_time) < 1e-8,
                "time mismatch at {deg} deg: got {}, expected {}",
                summary.flight_time_s,
                expected_time
            );
            assert!(libm::fabs(summary.lateral_drift_m) < 1e-12);
        }
    }

    #[test]
    fn analytical_quadratic_drag_terminal_velocity() {
        let mut spec = ProjectileSpec::round_shot_12lb();
        spec.mach_drag_curve = MachDragCurve::Constant;
        let g = 9.81;
        let rho = 1.225;
        let world = BallisticWorld::uniform(g, rho, 340.294, DVec3::ZERO);

        // Exact analytical terminal velocity: v_t = sqrt(2 m g / (rho A C_d)).
        let v_t = libm::sqrt((2.0 * spec.mass_kg * g) / (rho * spec.reference_area_m2 * spec.base_cd));

        let mut state = ProjectileState::new(DVec3::new(0.0, 10_000.0, 0.0), DVec3::ZERO);
        let dt = 0.01;
        // Check intermediate analytical solution v(t) = v_t * tanh(g * t / v_t) at t = 10 s.
        for _ in 0..1000 {
            state = step_rk4(&state, &spec, &world, dt).unwrap().state;
        }
        let expected_10s = v_t * libm::tanh(g * state.time_s / v_t);
        let rel_err_10s = libm::fabs((-state.velocity.y) - expected_10s) / expected_10s;
        assert!(
            rel_err_10s < 1e-6,
            "transient analytical quadratic drag mismatch at 10s: got {}, expected {} (rel err {rel_err_10s})",
            -state.velocity.y,
            expected_10s
        );

        // Continue dropping to t = 120 s (~12 relaxation times -> asymptotic terminal speed).
        for _ in 0..11_000 {
            state = step_rk4(&state, &spec, &world, dt).unwrap().state;
        }
        let rel_err_term = libm::fabs((-state.velocity.y) - v_t) / v_t;
        assert!(
            rel_err_term < 1e-3,
            "terminal velocity mismatch: got {}, expected {} (rel err {rel_err_term})",
            -state.velocity.y,
            v_t
        );
    }

    #[test]
    fn transonic_mach_drag_rise_sphere_and_g1() {
        let shot = ProjectileSpec::round_shot_24lb();
        let a = ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S;

        let cd_150 = shot.drag_coeff(150.0, a);
        let cd_250 = shot.drag_coeff(250.0, a);
        let cd_340 = shot.drag_coeff(340.3, a);
        let cd_450 = shot.drag_coeff(450.0, a);

        assert!((cd_150 - 0.47).abs() < 0.01, "subsonic sphere C_d should be ~0.47, got {cd_150}");
        assert!(cd_250 > cd_150, "transonic drag must begin rising above Ma 0.7");
        assert!(cd_340 > cd_250, "Mach 1.0 drag must exceed Ma 0.73 drag");
        assert!(cd_450 > cd_340, "supersonic 450 m/s drag must exceed Mach 1.0 drag");
        assert!(cd_450 > 0.90 && cd_450 < 1.02, "supersonic sphere C_d at 450 m/s should be ~0.95, got {cd_450}");

        // Verify G1 artillery shell wave-drag barrier peak and supersonic taper.
        let shell = ProjectileSpec::rifled_shell();
        let g1_sub = shell.drag_coeff(150.0, a);
        let g1_peak = shell.drag_coeff(1.15 * a, a);
        let g1_mach2 = shell.drag_coeff(2.0 * a, a);
        assert!(g1_sub < 0.25);
        assert!(g1_peak > 0.55);
        assert!(g1_mach2 < g1_peak && g1_mach2 > g1_sub);
    }

    #[test]
    fn eng_env_moment_crosswind_and_boundary_layer_shear() {
        let mut climate = Climate::preset("gale").unwrap();
        // Force steady easterly wind (blowing toward +X = 90 deg clockwise from north -Z).
        for entry in &mut climate.timeline {
            entry.wind_heading_deg = 90.0;
            entry.wind_speed_10m = 18.0;
        }
        climate.changes.amount = 0.0;
        let env = Environment::new(climate, 42).unwrap();
        let moment = env.at(120.0);

        let world = BallisticWorld::from_env_moment(&moment, 0.0).with_gusts(false);
        let shot = ProjectileSpec::round_shot_24lb();

        // Verify boundary-layer wind shear increases wind speed with altitude.
        let w_low = world.sample_air(DVec3::new(0.0, 5.0, 0.0)).wind_velocity_m_s;
        let w_high = world.sample_air(DVec3::new(0.0, 120.0, 0.0)).wind_velocity_m_s;
        assert!(w_low.x > 10.0 && w_high.x > w_low.x, "mean wind must blow +X and strengthen aloft");

        // Fire due north (-Z): easterly wind (+X) must push trajectory strictly downwind (+X).
        let init_low =
            ProjectileState::new(DVec3::new(0.0, 2.0, 0.0), launch_direction(0.0, 6.0_f64.to_radians()) * 400.0);
        let init_high =
            ProjectileState::new(DVec3::new(0.0, 2.0, 0.0), launch_direction(0.0, 30.0_f64.to_radians()) * 400.0);
        let res_low = simulate_to_plane(init_low, &shot, &world, 0.0, 1.0 / 60.0, 60.0).unwrap();
        let res_high = simulate_to_plane(init_high, &shot, &world, 0.0, 1.0 / 60.0, 60.0).unwrap();

        assert!(
            res_low.impact_state.position.x > 2.0,
            "crosswind must deflect shot downwind (+X), got x = {}",
            res_low.impact_state.position.x
        );
        assert!(
            res_high.impact_state.position.x > res_low.impact_state.position.x * 3.0,
            "higher-arc shot spends longer in stronger upper wind shear and must drift further downwind"
        );
    }

    #[test]
    fn magnus_spin_right_hand_rule_signs() {
        let shot = ProjectileSpec::round_shot_12lb();
        let world = BallisticWorld::isa_sea_level(DVec3::ZERO);
        let v0 = launch_direction(0.0, 8.0_f64.to_radians()) * 300.0; // forward along -Z
        let origin = DVec3::new(0.0, 2.0, 0.0);

        let no_spin =
            simulate_to_plane(ProjectileState::new(origin, v0), &shot, &world, 0.0, 1.0 / 60.0, 60.0).unwrap();
        // Forward is -Z: right-hand rule backspin is +X omega (omega x v = +X x -Z = +Y lift!).
        let backspin = simulate_to_plane(
            ProjectileState::with_spin(origin, v0, DVec3::new(80.0, 0.0, 0.0)),
            &shot,
            &world,
            0.0,
            1.0 / 60.0,
            60.0,
        )
        .unwrap();
        // Topspin is -X omega (omega x v = -X x -Z = -Y downward!).
        let topspin = simulate_to_plane(
            ProjectileState::with_spin(origin, v0, DVec3::new(-80.0, 0.0, 0.0)),
            &shot,
            &world,
            0.0,
            1.0 / 60.0,
            60.0,
        )
        .unwrap();
        // +Y sidespin: +Y x -Z = -X (curves left!).
        let left_spin = simulate_to_plane(
            ProjectileState::with_spin(origin, v0, DVec3::new(0.0, 80.0, 0.0)),
            &shot,
            &world,
            0.0,
            1.0 / 60.0,
            60.0,
        )
        .unwrap();
        // -Y sidespin: -Y x -Z = +X (curves right!).
        let right_spin = simulate_to_plane(
            ProjectileState::with_spin(origin, v0, DVec3::new(0.0, -80.0, 0.0)),
            &shot,
            &world,
            0.0,
            1.0 / 60.0,
            60.0,
        )
        .unwrap();

        // Verify exact analytical initial Magnus acceleration F_m / m = (0.5*rho*A*r*C_m/m) * (omega x v0).
        let probe_dt = 1e-4;
        let sample_zero = step_rk4(&ProjectileState::new(origin, v0), &shot, &world, probe_dt).unwrap();
        let sample_back =
            step_rk4(&ProjectileState::with_spin(origin, v0, DVec3::new(80.0, 0.0, 0.0)), &shot, &world, probe_dt)
                .unwrap();
        let expected_magnus_a = DVec3::new(80.0, 0.0, 0.0).cross(v0)
            * (0.5 * ISA_SEA_LEVEL_DENSITY_KG_M3 * shot.reference_area_m2 * shot.radius_m() * shot.magnus_coeff
                / shot.mass_kg);
        let measured_magnus_a = sample_back.acceleration - sample_zero.acceleration;
        assert!(
            (measured_magnus_a - expected_magnus_a).length() < 1e-3,
            "Magnus acceleration mismatch: got {measured_magnus_a:?}, expected {expected_magnus_a:?}"
        );

        assert!(
            backspin.horizontal_range_m > no_spin.horizontal_range_m + 15.0,
            "backspin must increase range: {} vs {}",
            backspin.horizontal_range_m,
            no_spin.horizontal_range_m
        );
        assert!(backspin.apex_height_m > no_spin.apex_height_m);

        assert!(
            topspin.horizontal_range_m < no_spin.horizontal_range_m - 15.0,
            "topspin must curve downward and reduce range: {} vs {}",
            topspin.horizontal_range_m,
            no_spin.horizontal_range_m
        );
        assert!(topspin.apex_height_m < no_spin.apex_height_m);

        assert!(
            left_spin.impact_state.position.x < -4.0,
            "+Y spin along -Z must curve left (-X), got {}",
            left_spin.impact_state.position.x
        );
        assert!(
            right_spin.impact_state.position.x > 4.0,
            "-Y spin along -Z must curve right (+X), got {}",
            right_spin.impact_state.position.x
        );
        assert!(
            libm::fabs(left_spin.impact_state.position.x + right_spin.impact_state.position.x) < 1e-6,
            "symmetric left/right sidespin deflections must be exact mirror images"
        );

        // Verify exponential spin decay matches analytical omega_0 * exp(-lambda * t).
        let expected_omega = 80.0 * libm::exp(-shot.spin_decay_rate * backspin.flight_time_s);
        let rel_omega_err = libm::fabs(backspin.impact_state.angular_velocity.x - expected_omega) / expected_omega;
        assert!(rel_omega_err < 1e-6, "spin decay error {rel_omega_err}");
    }

    #[test]
    fn fire_control_elevation_solver_800m_drag_and_crosswind() {
        let shot = ProjectileSpec::round_shot_24lb();
        // Live drag + strong 15 m/s crosswind blowing east (+X) and slightly headwind (+Z).
        let world = BallisticWorld::isa_sea_level(DVec3::new(15.0, 0.0, 4.0));
        let origin = DVec3::new(0.0, 3.0, 0.0);
        let target = DVec3::new(0.0, 18.0, -800.0); // 800 m north, +15 m uphill!
        let muzzle_speed = 420.0;
        let dt = 1.0 / 60.0;

        let sol =
            solve_firing_solution(&shot, &world, origin, target, muzzle_speed, TrajectoryBranch::LowAngle, dt).unwrap();

        assert!(
            sol.miss_distance_3d_m < 0.5,
            "3D firing solution must hit 800 m uphill target under drag + crosswind within 0.5 m, got {} m",
            sol.miss_distance_3d_m
        );
        // Must aim upwind (negative azimuth, west of north) to compensate for +X crosswind.
        assert!(
            sol.azimuth_rad < 0.0,
            "azimuth must lead upwind (negative rad), got {} deg",
            sol.azimuth_rad.to_degrees()
        );

        // Independently re-verify forward simulation from scratch.
        let mut state = ProjectileState::new(origin, sol.launch_direction * muzzle_speed);
        let mut min_dist = f64::INFINITY;
        while state.time_s < sol.flight_time_s + 0.5 {
            let sample = step_rk4(&state, &shot, &world, dt).unwrap();
            // Closest point on swept segment to target.
            let ab = sample.segment.end - sample.segment.start;
            let t = ((target - sample.segment.start).dot(ab) / ab.length_squared().max(1e-18)).clamp(0.0, 1.0);
            let closest = sample.segment.start + ab * t;
            let dist = (closest - target).length();
            if dist < min_dist {
                min_dist = dist;
            }
            state = sample.state;
        }
        assert!(min_dist < 0.5, "independent RK4 re-simulation closest approach to 800 m target was {min_dist} m");

        // Also test direct fixed-heading elevation solver at 800 m level range.
        let elev_only = solve_elevation_for_range(
            &shot,
            &world,
            origin,
            800.0,
            0.0,
            0.0,
            muzzle_speed,
            TrajectoryBranch::LowAngle,
            dt,
        )
        .unwrap();
        assert!(libm::fabs(elev_only.impact_state.position.y - origin.y) < 0.05);
        assert!(elev_only.lateral_drift_m > 1.0, "fixed-heading shot must report downwind drift");
    }

    #[test]
    fn fire_control_low_and_high_angle_branches_and_out_of_range() {
        let shot = ProjectileSpec::round_shot_12lb();
        let world = BallisticWorld::isa_sea_level(DVec3::ZERO);
        let origin = DVec3::ZERO;
        let target = DVec3::new(0.0, 0.0, -500.0);

        let low = solve_firing_solution(&shot, &world, origin, target, 250.0, TrajectoryBranch::LowAngle, 1.0 / 60.0)
            .unwrap();
        let high = solve_firing_solution(&shot, &world, origin, target, 250.0, TrajectoryBranch::HighAngle, 1.0 / 60.0)
            .unwrap();

        assert!(low.miss_distance_3d_m < 0.1);
        assert!(high.miss_distance_3d_m < 0.1);
        assert!(high.elevation_rad > low.elevation_rad + 0.3);
        assert!(high.flight_time_s > low.flight_time_s * 2.0);

        // Unreachable target at 15 km for 250 m/s smoothbore shot must return SolverFailed.
        let unreachable = solve_firing_solution(
            &shot,
            &world,
            origin,
            DVec3::new(0.0, 0.0, -15_000.0),
            250.0,
            TrajectoryBranch::LowAngle,
            1.0 / 60.0,
        );
        assert!(matches!(unreachable, Err(BallisticsError::SolverFailed(_))));
    }

    #[test]
    fn swept_segments_contiguous_for_ccd() {
        let shot = ProjectileSpec::musket_ball_69cal();
        let world = BallisticWorld::isa_sea_level(DVec3::new(4.0, 0.0, -2.0));
        let init = ProjectileState::new(DVec3::new(0.0, 1.6, 0.0), launch_direction(0.2, 4.0_f64.to_radians()) * 320.0);
        let summary = simulate_to_plane(init, &shot, &world, 0.0, 1.0 / 60.0, 15.0).unwrap();
        assert!(summary.samples.len() > 20);
        assert_eq!(summary.samples[0].segment.start, init.position);
        for pair in summary.samples.windows(2) {
            assert_eq!(pair[0].segment.end, pair[1].segment.start);
            assert_eq!(pair[0].segment.t_end, pair[1].segment.t_start);
            assert!(pair[0].segment.length() > 0.0);
        }
    }

    #[test]
    fn water_skip_birkhoff_ricochet_vs_plunge() {
        let shot = ProjectileSpec::round_shot_24lb();
        let calm = WaterImpactSurface::calm_sea();
        let speed = 350.0;

        // 5 deg grazing impact -> clean ricochet retaining > 60% speed.
        let v_5deg = launch_direction(0.0, -5.0_f64.to_radians()) * speed;
        let skip = evaluate_water_skip(&shot, v_5deg, &calm).unwrap();
        match skip {
            WaterSkipOutcome::Ricochet {
                exit_velocity,
                grazing_angle_rad,
                critical_angle_rad,
                energy_loss_j,
                spray_mass_kg,
            } => {
                let exit_speed = exit_velocity.length();
                assert!(
                    exit_speed > 0.60 * speed && exit_speed < speed,
                    "5 deg water skip must retain > 60% speed, got {exit_speed} / {speed}"
                );
                assert!(exit_velocity.y > 0.0, "ricochet must bounce upward (+Y)");
                assert!(libm::fabs(grazing_angle_rad.to_degrees() - 5.0) < 1e-6);
                assert!(
                    critical_angle_rad.to_degrees() > 7.0 && critical_angle_rad.to_degrees() < 10.0,
                    "24-lb iron critical skip angle should be ~7-10 deg, got {} deg",
                    critical_angle_rad.to_degrees()
                );
                assert!(energy_loss_j > 0.0);
                assert!(spray_mass_kg > 1.0 && spray_mass_kg < 50.0);
            }
            other => panic!("expected Ricochet at 5 deg grazing angle, got {other:?}"),
        }

        // 25 deg steep impact -> plunge into water.
        let v_25deg = launch_direction(0.0, -25.0_f64.to_radians()) * speed;
        let plunge = evaluate_water_skip(&shot, v_25deg, &calm).unwrap();
        match plunge {
            WaterSkipOutcome::Plunge { underwater_velocity, grazing_angle_rad, drag_decel, .. } => {
                assert!(underwater_velocity.y < 0.0, "plunge must continue downward");
                assert!(underwater_velocity.length() < speed && underwater_velocity.length() > 0.85 * speed);
                assert!(libm::fabs(grazing_angle_rad.to_degrees() - 25.0) < 1e-6);
                assert!(drag_decel > 10_000.0, "high-speed water entry must produce huge hydrodynamic drag decel");
            }
            other => panic!("expected Plunge at 25 deg, got {other:?}"),
        }

        // Verify Birkhoff density scaling: lighter granite skips at steeper angle than cast iron,
        // which skips at steeper angle than dense lead.
        let theta_granite = critical_water_skip_angle_rad(&ProjectileSpec::siege_boulder(), 100.0, 1025.0);
        let theta_iron = critical_water_skip_angle_rad(&shot, 350.0, 1025.0);
        let theta_lead = critical_water_skip_angle_rad(&ProjectileSpec::musket_ball_69cal(), 350.0, 1025.0);
        assert!(theta_granite > theta_iron && theta_iron > theta_lead);

        // Tilted wave face opposing the shot turns a 5 deg global trajectory into a 17 deg local impact -> Plunge!
        let wave_normal = DVec3::new(0.0, libm::cos(12.0_f64.to_radians()), libm::sin(12.0_f64.to_radians()));
        let wave = WaterImpactSurface::from_wave_sample(wave_normal, DVec3::ZERO);
        assert!(matches!(evaluate_water_skip(&shot, v_5deg, &wave).unwrap(), WaterSkipOutcome::Plunge { .. }));
    }

    #[test]
    fn water_skip_below_minimum_speed_plunges() {
        let shot = ProjectileSpec::round_shot_24lb();
        let calm = WaterImpactSurface::calm_sea();
        let slow_2deg = launch_direction(0.0, -2.0_f64.to_radians()) * 2.0;
        let outcome = evaluate_water_skip(&shot, slow_2deg, &calm).unwrap();
        assert!(
            matches!(outcome, WaterSkipOutcome::Plunge { .. }),
            "slow iron shot below Rosellini/Clanet lift speed must plunge even at 2 deg"
        );
    }

    #[test]
    fn oak_penetration_24lb_historical_calibration() {
        let shot = ProjectileSpec::round_shot_24lb();
        let oak_semi_inf = PenetrationTarget::white_oak(5.0);
        let normal = DVec3::Z; // Wall faces +Z; shot travels along -Z.

        // Point-blank (400 m/s): historical 24-lb iron shot penetrates ~1.0-1.2 m of seasoned oak.
        let depth_pb = poncelet_penetration_depth_m(&shot, &oak_semi_inf, 400.0).unwrap();
        assert!(
            (1.0..=1.2).contains(&depth_pb),
            "24-lb point-blank oak penetration should be 1.0-1.2 m, got {depth_pb} m"
        );

        // 500 m range impact speed from 400 m/s muzzle velocity:
        let world = BallisticWorld::isa_sea_level(DVec3::ZERO);
        let sol_500 = solve_elevation_for_range(
            &shot,
            &world,
            DVec3::ZERO,
            500.0,
            0.0,
            0.0,
            400.0,
            TrajectoryBranch::LowAngle,
            1.0 / 60.0,
        )
        .unwrap();
        let speed_500 = sol_500.impact_state.speed_m_s();
        let depth_500 = poncelet_penetration_depth_m(&shot, &oak_semi_inf, speed_500).unwrap();
        assert!(
            (0.48..=0.68).contains(&depth_500),
            "24-lb oak penetration at 500 m (v = {speed_500:.1} m/s) should be ~0.55 m, got {depth_500:.3} m"
        );

        // 1) Punches cleanly through 0.45 m frigate oak hull at 400 m/s.
        let hull = PenetrationTarget::white_oak(0.45);
        let v_normal = DVec3::new(0.0, 0.0, -400.0);
        let e_in = 0.5 * shot.mass_kg * 400.0 * 400.0;
        match evaluate_penetration(&shot, v_normal, normal, &hull).unwrap() {
            PenetrationOutcome::Perforated {
                residual_velocity,
                exit_energy_j,
                splinter_cone_half_angle_rad,
                splinter_mass_kg,
                ..
            } => {
                let v_res = residual_velocity.length();
                assert!(
                    v_res > 200.0 && v_res < 320.0,
                    "expected ~256 m/s residual velocity after 0.45 m oak, got {v_res}"
                );
                assert!(residual_velocity.z < 0.0, "perforating shot must continue through wall (-Z)");
                assert!(exit_energy_j > 0.0 && exit_energy_j < e_in);
                assert!(splinter_cone_half_angle_rad > 0.2 && splinter_cone_half_angle_rad < 0.7);
                assert!(splinter_mass_kg > 5.0 && splinter_mass_kg < 25.0);
            }
            other => panic!("expected Perforated on 0.45 m oak hull, got {other:?}"),
        }

        // 2) Embeds inside 1.5 m thick oak bulwark at 400 m/s.
        let bulwark = PenetrationTarget::white_oak(1.5);
        match evaluate_penetration(&shot, v_normal, normal, &bulwark).unwrap() {
            PenetrationOutcome::Embedded { depth_m, normal_depth_m, energy_absorbed_j, .. } => {
                assert!((depth_m - depth_pb).abs() < 1e-12);
                assert!((normal_depth_m - depth_pb).abs() < 1e-12);
                assert!((energy_absorbed_j - e_in).abs() < 1e-6);
            }
            other => panic!("expected Embedded in 1.5 m bulwark, got {other:?}"),
        }

        // 3) Ricochets off 78 deg oblique glancing shot.
        let obliq = 78.0_f64.to_radians();
        let v_glancing = DVec3::new(400.0 * libm::sin(obliq), 0.0, -400.0 * libm::cos(obliq));
        match evaluate_penetration(&shot, v_glancing, normal, &hull).unwrap() {
            PenetrationOutcome::Ricochet { exit_velocity, obliquity_rad, surface_gouge_energy_j } => {
                assert!(exit_velocity.z > 0.0, "ricochet must deflect back outward (+Z)");
                assert!(exit_velocity.length() < 400.0);
                assert!(libm::fabs(obliquity_rad.to_degrees() - 78.0) < 1e-6);
                assert!(surface_gouge_energy_j > 0.0);
            }
            other => panic!("expected Ricochet at 78 deg obliquity, got {other:?}"),
        }
    }

    #[test]
    fn poncelet_continuity_at_ballistic_limit_and_de_marre_steel() {
        let shot = ProjectileSpec::round_shot_24lb();
        let steel = PenetrationTarget::mild_steel(0.05);
        let p_poncelet = poncelet_penetration_depth_m(&shot, &steel, 400.0).unwrap();
        let p_demar = de_marre_penetration_depth_m(&shot, 400.0, steel.de_marre_k_si.unwrap()).unwrap();

        // Both models should predict ~42-50 mm wrought-iron / mild-steel limit for 24-pdr at 400 m/s.
        assert!(p_poncelet > 0.040 && p_poncelet < 0.055, "Poncelet steel limit: {p_poncelet}");
        assert!(p_demar > 0.040 && p_demar < 0.055, "de Marre steel limit: {p_demar}");

        // Continuity across ballistic limit: slightly thinner perforates with tiny v_res;
        // slightly thicker embeds with depth == p_poncelet.
        let just_below = PenetrationTarget::mild_steel(p_poncelet - 1e-5);
        let just_above = PenetrationTarget::mild_steel(p_poncelet + 1e-5);
        let v_in = DVec3::new(0.0, 0.0, -400.0);

        match evaluate_penetration(&shot, v_in, DVec3::Z, &just_below).unwrap() {
            PenetrationOutcome::Perforated { residual_velocity, .. } => {
                assert!(residual_velocity.length() < 15.0, "near ballistic limit v_res must approach 0");
            }
            other => panic!("expected Perforated just below ballistic limit, got {other:?}"),
        }
        assert!(matches!(
            evaluate_penetration(&shot, v_in, DVec3::Z, &just_above).unwrap(),
            PenetrationOutcome::Embedded { .. }
        ));
    }

    #[test]
    fn historical_presets_validation_and_longbow_range() {
        let presets = [
            ProjectileSpec::round_shot_12lb(),
            ProjectileSpec::round_shot_24lb(),
            ProjectileSpec::musket_ball_69cal(),
            ProjectileSpec::longbow_arrow(),
            ProjectileSpec::siege_boulder(),
            ProjectileSpec::rifled_shell(),
            ProjectileSpec::chain_shot_12lb(),
            ProjectileSpec::grapeshot_ball(),
        ];
        for p in &presets {
            p.validate().unwrap_or_else(|e| panic!("preset {} invalid: {e}", p.name));
        }

        let targets = [
            PenetrationTarget::white_oak(0.5),
            PenetrationTarget::douglas_fir(0.5),
            PenetrationTarget::limestone(0.5),
            PenetrationTarget::granite(0.5),
            PenetrationTarget::mild_steel(0.05),
        ];
        for t in &targets {
            t.validate().unwrap_or_else(|e| panic!("target {} invalid: {e}", t.name));
        }

        // Verify English warbow arrow at 58 m/s & 42 deg achieves realistic historical ~200-270 m range.
        let arrow = ProjectileSpec::longbow_arrow();
        let world = BallisticWorld::isa_sea_level(DVec3::ZERO);
        let init = ProjectileState::new(DVec3::new(0.0, 1.5, 0.0), launch_direction(0.0, 42.0_f64.to_radians()) * 58.0);
        let flight = simulate_to_plane(init, &arrow, &world, 0.0, 1.0 / 60.0, 30.0).unwrap();
        assert!(
            flight.horizontal_range_m >= 200.0 && flight.horizontal_range_m <= 270.0,
            "warbow arrow range should be 200-270 m, got {:.1} m",
            flight.horizontal_range_m
        );
    }

    #[test]
    fn ron_round_trip_projectile_and_target() {
        let mut custom = ProjectileSpec::rifled_shell();
        custom.mach_drag_curve = MachDragCurve::Table(vec![
            MachPoint { mach: 0.0, cd_multiplier: 1.0 },
            MachPoint { mach: 0.9, cd_multiplier: 1.35 },
            MachPoint { mach: 1.2, cd_multiplier: 2.5 },
            MachPoint { mach: 2.5, cd_multiplier: 1.6 },
        ]);
        let ron_text = custom.to_ron().unwrap();
        let parsed = ProjectileSpec::from_ron(&ron_text).unwrap();
        assert_eq!(custom, parsed);

        let target = PenetrationTarget::mild_steel(0.06);
        let target_ron = target.to_ron().unwrap();
        let parsed_target = PenetrationTarget::from_ron(&target_ron).unwrap();
        assert_eq!(target, parsed_target);
    }

    #[test]
    fn validation_rejects_nan_infinity_and_out_of_range() {
        let mut bad = ProjectileSpec::round_shot_24lb();
        bad.mass_kg = f64::NAN;
        assert!(bad.validate().is_err());

        let mut bad_inf = ProjectileSpec::round_shot_24lb();
        bad_inf.base_cd = f64::INFINITY;
        assert!(bad_inf.validate().is_err());

        let mut bad_rest = ProjectileSpec::round_shot_24lb();
        bad_rest.restitution = 1.5;
        assert!(bad_rest.validate().is_err());

        let mut bad_table = ProjectileSpec::round_shot_24lb();
        bad_table.mach_drag_curve = MachDragCurve::Table(vec![
            MachPoint { mach: 0.0, cd_multiplier: 1.0 },
            MachPoint { mach: 1.0, cd_multiplier: 1.8 },
            MachPoint { mach: 0.8, cd_multiplier: 1.5 }, // non-monotonic!
        ]);
        assert!(bad_table.validate().is_err());

        let mut bad_target = PenetrationTarget::white_oak(0.5);
        bad_target.thickness_m = -0.1;
        assert!(bad_target.validate().is_err());

        // Non-impacting velocity (moving away from surface) must error cleanly.
        let shot = ProjectileSpec::round_shot_24lb();
        let hull = PenetrationTarget::white_oak(0.45);
        assert!(evaluate_penetration(&shot, DVec3::new(0.0, 0.0, 100.0), DVec3::Z, &hull).is_err());
        assert!(evaluate_penetration(&shot, DVec3::new(0.0, 0.0, -100.0), DVec3::ZERO, &hull).is_err());

        let calm = WaterImpactSurface::calm_sea();
        assert!(evaluate_water_skip(&shot, DVec3::new(0.0, 50.0, -300.0), &calm).is_err());

        // Invalid dt must fail step_rk4.
        let state = ProjectileState::new(DVec3::ZERO, DVec3::new(0.0, 10.0, -100.0));
        let world = BallisticWorld::vacuum(9.81);
        assert!(step_rk4(&state, &shot, &world, 0.0).is_err());
        assert!(step_rk4(&state, &shot, &world, f64::NAN).is_err());
    }

    #[test]
    fn bit_exact_cross_platform_determinism() {
        let run_scenario = || -> Vec<u64> {
            let climate = Climate::preset("breeze").unwrap();
            let env = Environment::new(climate, 1776).unwrap();
            let moment = env.at(360.0);
            let world = BallisticWorld::from_env_moment(&moment, 0.0);
            let shot = ProjectileSpec::round_shot_24lb();

            let init = ProjectileState::with_spin(
                DVec3::new(10.0, 4.0, -20.0),
                launch_direction(0.35, 7.5_f64.to_radians()) * 410.0,
                DVec3::new(12.0, -8.0, 3.0),
            );
            let flight = simulate_to_plane(init, &shot, &world, 0.0, 1.0 / 60.0, 60.0).unwrap();

            let water_res = evaluate_water_skip(
                &shot,
                launch_direction(0.0, -5.0_f64.to_radians()) * 340.0,
                &WaterImpactSurface::calm_sea(),
            )
            .unwrap();
            let oak_res = evaluate_penetration(
                &shot,
                DVec3::new(40.0, -15.0, -390.0),
                DVec3::Z,
                &PenetrationTarget::white_oak(0.45),
            )
            .unwrap();

            let mut bits = vec![
                flight.impact_state.position.x.to_bits(),
                flight.impact_state.position.y.to_bits(),
                flight.impact_state.position.z.to_bits(),
                flight.impact_state.velocity.x.to_bits(),
                flight.impact_state.velocity.y.to_bits(),
                flight.impact_state.velocity.z.to_bits(),
                flight.impact_state.angular_velocity.x.to_bits(),
                flight.impact_state.angular_velocity.y.to_bits(),
                flight.impact_state.angular_velocity.z.to_bits(),
                flight.apex_height_m.to_bits(),
                flight.flight_time_s.to_bits(),
            ];
            if let WaterSkipOutcome::Ricochet { exit_velocity, energy_loss_j, spray_mass_kg, .. } = water_res {
                bits.push(exit_velocity.x.to_bits());
                bits.push(exit_velocity.y.to_bits());
                bits.push(exit_velocity.z.to_bits());
                bits.push(energy_loss_j.to_bits());
                bits.push(spray_mass_kg.to_bits());
            }
            if let PenetrationOutcome::Perforated {
                residual_velocity,
                exit_energy_j,
                splinter_cone_half_angle_rad,
                splinter_mass_kg,
                ..
            } = oak_res
            {
                bits.push(residual_velocity.x.to_bits());
                bits.push(residual_velocity.y.to_bits());
                bits.push(residual_velocity.z.to_bits());
                bits.push(exit_energy_j.to_bits());
                bits.push(splinter_cone_half_angle_rad.to_bits());
                bits.push(splinter_mass_kg.to_bits());
            }
            bits
        };

        let a = run_scenario();
        let b = run_scenario();
        assert_eq!(a.len(), 22);
        assert_eq!(a, b, "independent runs must produce bit-identical IEEE-754 outputs");
    }
}
