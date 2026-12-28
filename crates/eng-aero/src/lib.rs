//! Deterministic, Bevy-free aerodynamics and hydrodynamics for sailing rigs, hulls/keels, and winged airframes.
//!
//! # Units & Coordinate Frame
//! - Strict SI units throughout: metres (`m`), kilograms (`kg`), seconds (`s`), newtons (`N`),
//!   pascals (`Pa`), newton-metres (`N*m`), and radians (`rad`).
//! - Right-handed Y-up coordinates matching `eng-core` and `eng-env`:
//!   - `+Y` up
//!   - `-Z` forward (ship bow / aircraft nose / north)
//!   - `+X` right (starboard / right wing / east)
//! - Wind velocity vectors point in the direction the air moves *to* (matching `eng-env::Moment::wind`).
//!
//! # Determinism
//! All transcendental functions use pure-Rust `libm` and iteration orders are fixed slice traversals,
//! guaranteeing bit-identical outputs across architectures and operating systems.

pub mod error;
pub mod hull_hydro;
pub mod polar;
pub mod sail;
pub mod wing;

pub use error::AeroError;
pub use hull_hydro::{
    HullHydroSpec, HydroForces, PolarPoint, SEAWATER_KINEMATIC_VISCOSITY, compute_sailing_polar, ittc_1957_cf,
    solve_equilibrium,
};
pub use polar::{FoilPolar, PolarSample};
pub use sail::{
    AIR_DENSITY_ISA, EnvWind, RigForces, SailBreakdown, SailControl, SailRig, SailSpec, UniformWind, WindField,
    WindSample,
};
pub use wing::{
    AirframeAero, AirframeForces, ControlChannel, ControlInputs, ControlSurface, GlideSolution, PanelBreakdown,
    WingPanel, verify_glide_pose,
};

#[cfg(test)]
mod tests {
    use std::f64::consts::{FRAC_PI_2, PI, TAU};

    use eng_core::{DQuat, DVec3, GRAVITY, Motion, Pose};
    use eng_env::{Climate, Conditions, Environment, Surface};

    use super::*;

    #[test]
    fn naca_0012_lift_slope_and_symmetry() {
        // Test exact finite-aspect-ratio lifting-line slope with ideal elliptical span efficiency e = 1.0:
        // dCl/dalpha = 2*pi / (1 + 2/AR).
        let mut ideal = FoilPolar::naca_0012();
        ideal.oswald_efficiency = 1.0;
        ideal.aspect_ratio = 6.0;
        let expected_ideal = TAU / (1.0 + 2.0 / 6.0);
        let h = 1e-6;
        let numerical_slope = (ideal.evaluate(h).cl - ideal.evaluate(-h).cl) / (2.0 * h);
        assert!(
            (ideal.finite_lift_slope() - expected_ideal).abs() < 1e-12,
            "finite_lift_slope {} != expected {}",
            ideal.finite_lift_slope(),
            expected_ideal
        );
        assert!(
            (numerical_slope - expected_ideal).abs() < 1e-6,
            "numerical slope {} != expected {}",
            numerical_slope,
            expected_ideal
        );

        // Default NACA 0012 (e = 0.85, AR = 6.0) zero-lift and odd/even symmetry across full [-pi, pi].
        let foil = FoilPolar::naca_0012();
        let zero = foil.evaluate(0.0);
        assert_eq!(zero.cl, 0.0);
        assert_eq!(zero.cm, 0.0);
        assert!((zero.cd - foil.cd0).abs() < 1e-15);
        assert_eq!(zero.stall_factor, 0.0);

        for deg in [2.0_f64, 6.0, 12.0, 20.0, 45.0, 90.0, 135.0, 170.0] {
            let a = deg.to_radians();
            let pos = foil.evaluate(a);
            let neg = foil.evaluate(-a);
            assert!((pos.cl + neg.cl).abs() < 1e-12, "Cl not odd at {deg} deg: {} vs {}", pos.cl, neg.cl);
            assert!((pos.cd - neg.cd).abs() < 1e-12, "Cd not even at {deg} deg: {} vs {}", pos.cd, neg.cd);
            assert!((pos.cm + neg.cm).abs() < 1e-12, "Cm not odd at {deg} deg: {} vs {}", pos.cm, neg.cm);
        }

        // At 90 degrees, bluff-body drag matches cd90 and lift vanishes.
        let at_90 = foil.evaluate(FRAC_PI_2);
        assert!(at_90.cl.abs() < 1e-12);
        assert!((at_90.cd - foil.cd90).abs() < 1e-12);
        assert_eq!(at_90.stall_factor, 1.0);
    }

    #[test]
    fn induced_drag_matches_prandtl_formula_exactly() {
        for foil in
            [FoilPolar::naca_0012(), FoilPolar::naca_2412(), FoilPolar::high_camber_wing(), FoilPolar::keel_foil()]
        {
            for deg in [-8.0_f64, -3.0, 0.0, 4.0, 8.0] {
                let s = foil.evaluate(deg.to_radians());
                assert_eq!(s.stall_factor, 0.0, "{} stalled unexpectedly at {deg} deg", foil.name);
                let expected_cdi = (s.cl * s.cl) / (PI * foil.oswald_efficiency * foil.aspect_ratio);
                let actual_cdi = s.cd - foil.cd0;
                assert!(
                    (actual_cdi - expected_cdi).abs() < 1e-12,
                    "{} at {deg} deg: actual Cdi {actual_cdi} != expected {expected_cdi}",
                    foil.name
                );
            }
        }
    }

    #[test]
    fn cambered_naca_2412_and_post_stall_drop() {
        let foil = FoilPolar::naca_2412();
        // Positive camber: positive lift and negative pitching moment at alpha = 0.
        let s0 = foil.evaluate(0.0);
        assert!(s0.cl > 0.15 && s0.cl < 0.25, "NACA 2412 Cl(0) = {} out of expected range", s0.cl);
        assert!((s0.cm - (-0.05)).abs() < 1e-12);

        // Zero lift at alpha_0 (-2.1 deg).
        let s_zl = foil.evaluate(foil.zero_lift_angle_rad);
        assert!(s_zl.cl.abs() < 1e-12, "Cl(alpha_0) should be 0, got {}", s_zl.cl);

        // Stall above critical alpha reduces lift compared to peak pre-stall lift and raises drag.
        let pre_peak = foil.evaluate(12.0_f64.to_radians());
        let post_stall = foil.evaluate(25.0_f64.to_radians());
        assert_eq!(pre_peak.stall_factor, 0.0);
        assert!(post_stall.stall_factor > 0.99);
        assert!(
            post_stall.cl < pre_peak.cl,
            "post-stall Cl ({}) should drop below pre-stall Cl ({})",
            post_stall.cl,
            pre_peak.cl
        );
        assert!(post_stall.cd > pre_peak.cd * 3.0);
    }

    #[test]
    fn ittc_1957_skin_friction_matches_published_values() {
        // Published ITTC-1957 values:
        // Re = 1e6 -> 0.075 / (6 - 2)^2 = 0.0046875
        // Re = 1e7 -> 0.075 / (7 - 2)^2 = 0.0030000
        // Re = 1e8 -> 0.075 / (8 - 2)^2 = 0.0020833...
        let cf_1e6 = ittc_1957_cf(1.0e6);
        let cf_1e7 = ittc_1957_cf(1.0e7);
        let cf_1e8 = ittc_1957_cf(1.0e8);

        assert!((cf_1e6 - 0.004_687_5).abs() < 1e-12);
        assert!((cf_1e7 - 0.003_000_0).abs() < 1e-12);
        assert!((cf_1e8 - 0.075 / 36.0).abs() < 1e-12);
        assert!((cf_1e8 - 0.002_07).abs() / 0.002_07 < 0.01);
        assert!(cf_1e6 > cf_1e7 && cf_1e7 > cf_1e8);
    }

    #[test]
    fn downwind_vpp_matches_closed_form_theory_within_one_percent() {
        // Single square sail running dead downwind (TWA = 180 deg, braced square at +90 deg).
        // Analytical equilibrium: 0.5 * rho_a * (U - v)^2 * A * C_d90 == R_viscous(v) + R_wave(v) + R_keel0(v).
        let sail_polar = FoilPolar::square_sail();
        let sail_area = 250.0;
        let rig = SailRig {
            name: "Single Downwind Square Sail".into(),
            blanketing_strength: 0.0,
            sails: vec![SailSpec {
                name: "Main Course".into(),
                area_m2: sail_area,
                hoist_m: 12.0,
                foot_position: DVec3::new(0.0, 4.0, 0.0),
                ce_height_fraction: 0.5,
                min_trim_rad: FRAC_PI_2,
                max_trim_rad: FRAC_PI_2,
                polar: sail_polar.clone(),
            }],
        };
        let hull = HullHydroSpec::displacement_hull();
        let tws = 12.0;

        let pt = solve_equilibrium(&rig, &hull, tws, PI, AIR_DENSITY_ISA, None, 1.0).unwrap();

        // Compute closed-form analytical residual at `pt.boat_speed_mps`.
        let v = pt.boat_speed_mps;
        let analytical_thrust = 0.5 * AIR_DENSITY_ISA * (tws - v) * (tws - v) * sail_area * sail_polar.cd90;
        let hydro = hull.evaluate_hydro(v, 0.0, 0.0);
        let rel_force_err = (analytical_thrust - hydro.total_resistance_n).abs() / analytical_thrust;
        assert!(
            rel_force_err < 1e-6,
            "VPP thrust ({analytical_thrust}) vs hull resistance ({}) rel err = {rel_force_err}",
            hydro.total_resistance_n
        );

        // Solve analytical speed independently by bisection and confirm speed agreement < 0.1% (M4 gate is 10%).
        let mut lo = 0.0;
        let mut hi = tws;
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            let thrust = 0.5 * AIR_DENSITY_ISA * (tws - mid) * (tws - mid) * sail_area * sail_polar.cd90;
            let drag = hull.evaluate_hydro(mid, 0.0, 0.0).total_resistance_n;
            if thrust > drag {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let theory_speed = 0.5 * (lo + hi);
        let rel_speed_err = (pt.boat_speed_mps - theory_speed).abs() / theory_speed;
        assert!(
            rel_speed_err < 1e-3,
            "VPP speed {} m/s vs analytical {} m/s (rel err = {:.4}%)",
            pt.boat_speed_mps,
            theory_speed,
            rel_speed_err * 100.0
        );
        assert!(pt.heel_rad.abs() < 1e-12, "pure square sail dead downwind must have zero heel");
        assert!(pt.leeway_rad.abs() < 1e-12, "pure square sail dead downwind must have zero leeway");
    }

    #[test]
    fn square_rigged_vessel_sailing_polar_physics() {
        let rig = SailRig::square_rigged_vessel();
        let hull = HullHydroSpec::displacement_hull();
        let v_hull = hull.hull_speed_mps();

        // 0 deg TWA (in irons): strictly zero forward progress.
        let in_irons = solve_equilibrium(&rig, &hull, 10.0, 0.0, AIR_DENSITY_ISA, None, 1.0).unwrap();
        assert_eq!(in_irons.boat_speed_mps, 0.0, "ship must make zero progress directly into irons");

        // Full polar sweep at 10 m/s (~19.4 kt fresh breeze).
        let angles = [55.0, 70.0, 90.0, 120.0, 140.0, 160.0, 180.0];
        let polar = compute_sailing_polar(&rig, &hull, 10.0, &angles).unwrap();

        let close_hauled = polar[0]; // 55 deg
        let beam_reach = polar[2]; // 90 deg
        let broad_reach = polar[3]; // 120 deg
        let dead_run = polar[6]; // 180 deg

        // Realistic brig speeds: broad reach faster than close-hauled, bounded near hull speed (~6.61 m/s).
        assert!(
            broad_reach.boat_speed_mps > close_hauled.boat_speed_mps,
            "broad reach ({:.2} m/s) should beat close-hauled ({:.2} m/s)",
            broad_reach.boat_speed_mps,
            close_hauled.boat_speed_mps
        );
        assert!(
            broad_reach.boat_speed_mps > 0.65 * v_hull && broad_reach.boat_speed_mps < 1.15 * v_hull,
            "brig broad reach speed {:.2} m/s outside realistic hull-speed band (v_hull={:.2})",
            broad_reach.boat_speed_mps,
            v_hull
        );
        // Because aft sails blanket forward sails dead downwind, broad reach beats dead run.
        assert!(
            broad_reach.boat_speed_mps > dead_run.boat_speed_mps,
            "broad reach ({:.2} m/s) should outpace blanketed dead run ({:.2} m/s)",
            broad_reach.boat_speed_mps,
            dead_run.boat_speed_mps
        );
        // Reaching generates positive heel and leeway; dead run generates negligible heel and leeway
        // (tiny < 0.5 deg residual from jib/spanker max sheet angles of 75/82 deg).
        assert!(beam_reach.heel_rad > 0.03, "expected positive heel on beam reach, got {}", beam_reach.heel_rad);
        assert!(beam_reach.leeway_rad > 0.005, "expected positive leeway on beam reach, got {}", beam_reach.leeway_rad);
        assert!(dead_run.heel_rad.abs() < 0.5_f64.to_radians());
        assert!(dead_run.leeway_rad.abs() < 0.5_f64.to_radians());

        // Even in a 20 m/s gale, Froude wave-making drag bounds speed near displacement hull speed.
        let gale = solve_equilibrium(&rig, &hull, 20.0, 130.0_f64.to_radians(), AIR_DENSITY_ISA, None, 1.0).unwrap();
        assert!(
            gale.boat_speed_mps > broad_reach.boat_speed_mps && gale.boat_speed_mps < 1.25 * v_hull,
            "gale speed {:.2} m/s should be hull-speed-limited near v_hull={:.2}",
            gale.boat_speed_mps,
            v_hull
        );
    }

    #[test]
    fn upwind_sail_blanketing_reduces_downwind_thrust() {
        let sq = FoilPolar::square_sail();
        let rig = SailRig {
            name: "Two-Mast Blanketing Test".into(),
            blanketing_strength: 0.70,
            sails: vec![
                SailSpec {
                    name: "Aft Main".into(),
                    area_m2: 80.0,
                    hoist_m: 8.0,
                    foot_position: DVec3::new(0.0, 4.0, 5.0),
                    ce_height_fraction: 0.5,
                    min_trim_rad: 0.0,
                    max_trim_rad: FRAC_PI_2,
                    polar: sq.clone(),
                },
                SailSpec {
                    name: "Forward Fore".into(),
                    area_m2: 80.0,
                    hoist_m: 8.0,
                    foot_position: DVec3::new(0.0, 4.0, -5.0),
                    ce_height_fraction: 0.5,
                    min_trim_rad: 0.0,
                    max_trim_rad: FRAC_PI_2,
                    polar: sq,
                },
            ],
        };

        // Wind blowing dead from stern (+Z) to bow (-Z): Aft Main is directly upwind of Forward Fore.
        let wind = UniformWind::new(DVec3::new(0.0, 0.0, -10.0));
        let both_set = [SailControl { trim_angle_rad: FRAC_PI_2, reef_factor: 1.0 }; 2];
        let aft_furled = [
            SailControl { trim_angle_rad: FRAC_PI_2, reef_factor: 0.0 },
            SailControl { trim_angle_rad: FRAC_PI_2, reef_factor: 1.0 },
        ];

        let with_shadow = rig.evaluate(Pose::IDENTITY, Motion::default(), &wind, &both_set).unwrap();
        let clean_air = rig.evaluate(Pose::IDENTITY, Motion::default(), &wind, &aft_furled).unwrap();

        assert_eq!(with_shadow.sails[0].blanketing_factor, 1.0, "upwind sail sees clean air");
        assert!(
            with_shadow.sails[1].blanketing_factor < 0.75,
            "downwind sail should be significantly blanketed, got {}",
            with_shadow.sails[1].blanketing_factor
        );
        assert_eq!(clean_air.sails[1].blanketing_factor, 1.0, "furling upwind sail removes blanketing");
        assert!(
            -with_shadow.sails[1].force_body_n.z < -clean_air.sails[1].force_body_n.z,
            "blanketed downwind sail thrust ({}) must be strictly less than clean-air thrust ({})",
            -with_shadow.sails[1].force_body_n.z,
            -clean_air.sails[1].force_body_n.z
        );
    }

    #[test]
    fn reefing_lowers_ce_and_reduces_heeling_moment_superlinearly() {
        let rig = SailRig::fore_and_aft_sloop();
        let wind = UniformWind::new(DVec3::new(10.0, 0.0, 4.0)); // Wind from port-ahead
        let full_ctrl = [SailControl { trim_angle_rad: 25.0_f64.to_radians(), reef_factor: 1.0 }; 2];
        let half_ctrl = [SailControl { trim_angle_rad: 25.0_f64.to_radians(), reef_factor: 0.5 }; 2];
        let furled_ctrl = [SailControl { trim_angle_rad: 25.0_f64.to_radians(), reef_factor: 0.0 }; 2];

        let full = rig.evaluate(Pose::IDENTITY, Motion::default(), &wind, &full_ctrl).unwrap();
        let half = rig.evaluate(Pose::IDENTITY, Motion::default(), &wind, &half_ctrl).unwrap();
        let furled = rig.evaluate(Pose::IDENTITY, Motion::default(), &wind, &furled_ctrl).unwrap();

        for (s_full, s_half) in full.sails.iter().zip(half.sails.iter()) {
            assert!((s_half.effective_area_m2 - 0.5 * s_full.effective_area_m2).abs() < 1e-12);
            assert!(
                s_half.center_of_effort_body.y < s_full.center_of_effort_body.y,
                "reefing must lower center of effort vertically"
            );
        }

        // Because CE height drops when reefed, heeling moment drops strictly faster than 0.5x!
        assert!(
            half.heeling_moment_nm < 0.48 * full.heeling_moment_nm,
            "50% reef heeling moment ({:.1}) should be strictly < 48% of full ({:.1})",
            half.heeling_moment_nm,
            full.heeling_moment_nm
        );
        assert_eq!(furled.force_world_n, DVec3::ZERO);
        assert_eq!(furled.torque_world_nm, DVec3::ZERO);
    }

    #[test]
    fn weather_helm_and_heeling_sign_conventions() {
        // Single sail positioned aft of reference origin (+Z) with wind from port (-X blowing to +X).
        let rig = SailRig {
            name: "Aft Spanker".into(),
            blanketing_strength: 0.0,
            sails: vec![SailSpec {
                name: "Spanker".into(),
                area_m2: 60.0,
                hoist_m: 10.0,
                foot_position: DVec3::new(0.0, 3.0, 8.0),
                ce_height_fraction: 0.5,
                min_trim_rad: 0.0,
                max_trim_rad: FRAC_PI_2,
                polar: FoilPolar::gaff_mainsail(),
            }],
        };

        let wind = UniformWind::new(DVec3::new(10.0, 0.0, 3.0)); // Port beam/forward wind blowing to +X
        let ctrl = [SailControl { trim_angle_rad: 20.0_f64.to_radians(), reef_factor: 1.0 }];
        let f = rig.evaluate(Pose::IDENTITY, Motion::default(), &wind, &ctrl).unwrap();

        assert!(f.driving_force_n > 0.0, "expected forward driving thrust, got {}", f.driving_force_n);
        assert!(f.heeling_force_n > 0.0, "port wind must push toward starboard (+X)");
        assert!(f.heeling_moment_nm > 0.0, "port wind must heel starboard rail down (+heeling_moment)");
        assert!(
            f.weather_helm_torque_nm > 0.0,
            "aft sail pushed to +X must create +Y weather helm turning bow into port wind"
        );
    }

    #[test]
    fn winged_glider_steady_glide_ratio_matches_analytical_cl_over_cd() {
        // Pure wing with zero fuselage drag: steady glide L/D must match FoilPolar's exact Cl / Cd.
        let polar = FoilPolar::high_camber_wing();
        let wing = AirframeAero::pure_wing(polar.clone(), 12.0, 13.0, 4).unwrap();
        let alpha = 4.0_f64.to_radians();
        let mass_kg = 320.0;

        let sol = wing.steady_glide(mass_kg, alpha, AIR_DENSITY_ISA, ControlInputs::default()).unwrap();
        let expected_polar = polar.evaluate(alpha);
        let expected_ld = expected_polar.cl / expected_polar.cd;

        let rel_err = (sol.glide_ratio - expected_ld).abs() / expected_ld;
        assert!(
            rel_err < 1e-6,
            "glide L/D ({:.6}) != analytical Cl/Cd ({:.6}), rel err = {rel_err}",
            sol.glide_ratio,
            expected_ld
        );

        // Verify world-space aerodynamic force magnitude at glide pose equals weight m * g.
        let forces = verify_glide_pose(&wing, &sol, AIR_DENSITY_ISA, ControlInputs::default()).unwrap();
        let weight = mass_kg * GRAVITY;
        assert!(
            (forces.force_world_n.length() - weight).abs() / weight < 1e-6,
            "world aero force ({}) != weight ({weight})",
            forces.force_world_n.length()
        );
        // In steady glide, net horizontal aerodynamic force is zero and vertical aerodynamic force equals +weight!
        assert!(forces.force_world_n.z.abs() < 1e-6, "residual horizontal force: {}", forces.force_world_n.z);
        assert!((forces.force_world_n.y - weight).abs() < 1e-5, "vertical lift balance error");

        // Full standard 15m glider with tail & fuselage achieves realistic sailplane L/D > 20.
        let glider = AirframeAero::standard_glider();
        let best = glider.best_glide_isa(320.0).unwrap();
        assert!(
            best.glide_ratio > 20.0 && best.glide_ratio < 40.0,
            "standard 15m glider best L/D = {:.2} outside realistic sailplane range",
            best.glide_ratio
        );
    }

    #[test]
    fn airframe_rotational_damping_opposes_roll_pitch_and_yaw_rates() {
        let glider = AirframeAero::standard_glider();
        let wind = UniformWind::new(DVec3::ZERO);
        let v_fwd = DVec3::new(0.0, 0.0, -25.0);
        let neutral = ControlInputs::default();

        // Roll rate about +Z (rolling left) must produce negative Z roll-damping torque.
        let roll_motion = Motion { linear: v_fwd, angular: DVec3::new(0.0, 0.0, 0.5) };
        let roll_forces = glider.evaluate(Pose::IDENTITY, roll_motion, &wind, neutral).unwrap();
        assert!(
            roll_forces.torque_body_nm.z < -500.0,
            "positive omega_z must produce strong negative Z damping torque, got {}",
            roll_forces.torque_body_nm.z
        );

        // Pitch-up rate (+omega_x) moves tail down -> increases tail alpha -> more upward tail lift -> negative X torque.
        let base_pitch = glider
            .evaluate(Pose::IDENTITY, Motion { linear: v_fwd, angular: DVec3::ZERO }, &wind, neutral)
            .unwrap()
            .torque_body_nm
            .x;
        let pitch_up = glider
            .evaluate(Pose::IDENTITY, Motion { linear: v_fwd, angular: DVec3::new(0.5, 0.0, 0.0) }, &wind, neutral)
            .unwrap()
            .torque_body_nm
            .x;
        assert!(
            pitch_up - base_pitch < -200.0,
            "positive pitch rate must add opposing negative X damping torque (delta = {})",
            pitch_up - base_pitch
        );

        // Yaw-left rate (+omega_y) moves vertical fin to starboard (+X) -> negative Y restoring damping torque.
        let yaw_left = glider
            .evaluate(Pose::IDENTITY, Motion { linear: v_fwd, angular: DVec3::new(0.0, 0.5, 0.0) }, &wind, neutral)
            .unwrap();
        assert!(
            yaw_left.torque_body_nm.y < -200.0,
            "positive yaw rate must produce negative Y damping torque, got {}",
            yaw_left.torque_body_nm.y
        );
    }

    #[test]
    fn airframe_control_surfaces_and_stall_detection() {
        let glider = AirframeAero::standard_glider();
        let wind = UniformWind::new(DVec3::ZERO);
        let cruise = Motion { linear: DVec3::new(0.0, 0.0, -25.0), angular: DVec3::ZERO };
        let base = glider.evaluate(Pose::IDENTITY, cruise, &wind, ControlInputs::default()).unwrap();

        // Positive aileron -> roll right (-Z torque).
        let ail = glider
            .evaluate(Pose::IDENTITY, cruise, &wind, ControlInputs { aileron_rad: 0.15, ..Default::default() })
            .unwrap();
        assert!(ail.torque_body_nm.z < -200.0, "positive aileron should roll right (-Z), got {}", ail.torque_body_nm.z);

        // Positive elevator -> pitch up (+X torque).
        let elev = glider
            .evaluate(Pose::IDENTITY, cruise, &wind, ControlInputs { elevator_rad: 0.15, ..Default::default() })
            .unwrap();
        assert!(elev.torque_body_nm.x > base.torque_body_nm.x + 100.0, "positive elevator should pitch up (+X)");

        // Positive rudder -> yaw left (+Y torque).
        let rud = glider
            .evaluate(Pose::IDENTITY, cruise, &wind, ControlInputs { rudder_rad: 0.15, ..Default::default() })
            .unwrap();
        assert!(rud.torque_body_nm.y > 100.0, "positive rudder should yaw left (+Y), got {}", rud.torque_body_nm.y);

        // High angle of attack triggers stall detection and reduces wing lift vs pre-stall peak.
        let pre_alpha = 8.0_f64.to_radians();
        let post_alpha = 24.0_f64.to_radians();
        let (sp, cp) = libm::sincos(pre_alpha);
        let (ss, cs) = libm::sincos(post_alpha);
        let f_pre = glider
            .evaluate(
                Pose::IDENTITY,
                Motion { linear: DVec3::new(0.0, -25.0 * sp, -25.0 * cp), angular: DVec3::ZERO },
                &wind,
                ControlInputs::default(),
            )
            .unwrap();
        let f_post = glider
            .evaluate(
                Pose::IDENTITY,
                Motion { linear: DVec3::new(0.0, -25.0 * ss, -25.0 * cs), angular: DVec3::ZERO },
                &wind,
                ControlInputs::default(),
            )
            .unwrap();

        assert_eq!(f_pre.max_stall_factor, 0.0);
        assert!(f_post.max_stall_factor > 0.99, "expected full stall at 24 deg, got {}", f_post.max_stall_factor);
        let lift_pre = f_pre.force_body_n.dot(DVec3::new(0.0, cp, -sp));
        let lift_post = f_post.force_body_n.dot(DVec3::new(0.0, cs, -ss));
        assert!(lift_post < lift_pre, "stalled wing lift ({lift_post}) must drop below pre-stall lift ({lift_pre})");
    }

    #[test]
    fn eng_env_moment_integration_sea_and_land() {
        // 1. Maritime sailing rig evaluated directly against eng-env Surface::Sea ("breeze" preset).
        let sea_climate = Climate::preset("breeze").unwrap();
        let sea_env = Environment::new(sea_climate, 42).unwrap();
        let sea_moment = sea_env.at(120.0);

        let rig = SailRig::square_rigged_vessel();
        let mean_wind_10m = sea_moment.mean_wind(10.0);
        let controls = rig.auto_trim(mean_wind_10m, 1.0);

        // Pass `Moment` directly via `WindField` impl AND via `EnvWind::mean_only` to verify wind shear.
        let gusty_forces = rig.evaluate(Pose::IDENTITY, Motion::default(), &sea_moment, &controls).unwrap();
        let mean_env_wind = EnvWind::new(&sea_moment, 0.0).mean_only();
        let mean_forces = rig.evaluate(Pose::IDENTITY, Motion::default(), &mean_env_wind, &controls).unwrap();

        assert!(gusty_forces.force_world_n.length() > 100.0);
        assert!(mean_forces.force_world_n.length() > 100.0);
        // Fore Topsail (higher CE) must see stronger mean apparent wind than Fore Course (lower CE) due to boundary-layer shear!
        let fore_course_v = mean_forces.sails[1].apparent_wind_body.length();
        let fore_topsail_v = mean_forces.sails[2].apparent_wind_body.length();
        assert!(
            fore_topsail_v > fore_course_v,
            "higher topsail ({fore_topsail_v:.3} m/s) should feel stronger boundary-layer wind than lower course ({fore_course_v:.3} m/s)"
        );

        // 2. Winged glider flying over Surface::Land { roughness_m: 0.03 } (open grass).
        let land_climate = Climate {
            surface: Surface::Land { roughness_m: 0.03 },
            changes: Default::default(),
            timeline: vec![Conditions {
                hour: 0.0,
                wind_speed_10m: 8.0,
                wind_heading_deg: 180.0,
                gustiness: 1.0,
                cloud_cover: 0.3,
                rain_mm_h: 0.0,
                clear_visibility_m: 25_000.0,
                temperature_c: 15.0,
                humidity: 0.5,
            }],
        };
        let land_env = Environment::new(land_climate, 99).unwrap();
        let land_moment = land_env.at(60.0);
        let land_wind = EnvWind::new(&land_moment, 50.0); // Ground at y = 50 m

        let glider = AirframeAero::standard_glider();
        let pose = Pose { position: DVec3::new(0.0, 250.0, 0.0), rotation: DQuat::IDENTITY };
        let motion = Motion { linear: DVec3::new(0.0, -0.8, -24.0), angular: DVec3::ZERO };
        let forces = glider.evaluate(pose, motion, &land_wind, ControlInputs::default()).unwrap();
        assert!(forces.force_world_n.y > 1_000.0, "glider over land should generate strong upward lift");
    }

    #[test]
    fn ron_round_trip_and_invalid_config_rejection() {
        // Valid round-trip for every top-level serializable config type.
        let polar_ron = FoilPolar::naca_2412().to_ron().unwrap();
        assert_eq!(FoilPolar::from_ron(&polar_ron).unwrap(), FoilPolar::naca_2412());

        let rig_ron = SailRig::square_rigged_vessel().to_ron().unwrap();
        assert_eq!(SailRig::from_ron(&rig_ron).unwrap(), SailRig::square_rigged_vessel());

        let hull_ron = HullHydroSpec::displacement_hull().to_ron().unwrap();
        assert_eq!(HullHydroSpec::from_ron(&hull_ron).unwrap(), HullHydroSpec::displacement_hull());

        let airframe_ron = AirframeAero::standard_glider().to_ron().unwrap();
        assert_eq!(AirframeAero::from_ron(&airframe_ron).unwrap(), AirframeAero::standard_glider());

        // Reject NaN, infinity, out-of-range parameters, and degenerate geometry.
        let mut bad_polar = FoilPolar::naca_0012();
        bad_polar.aspect_ratio = f64::NAN;
        assert!(bad_polar.validate().is_err());

        let mut bad_eff = FoilPolar::naca_0012();
        bad_eff.oswald_efficiency = 1.25;
        assert!(bad_eff.validate().is_err());

        let mut bad_cd = FoilPolar::naca_0012();
        bad_cd.cd90 = 0.001; // < cd0
        assert!(bad_cd.validate().is_err());

        let mut bad_rig = SailRig::fore_and_aft_sloop();
        bad_rig.sails[0].area_m2 = -5.0;
        assert!(bad_rig.validate().is_err());

        let mut bad_hull = HullHydroSpec::displacement_hull();
        bad_hull.waterline_length_m = f64::INFINITY;
        assert!(bad_hull.validate().is_err());

        let mut bad_airframe = AirframeAero::standard_glider();
        bad_airframe.panels[0].normal_dir_body = DVec3::Z; // parallel to chord_dir_body
        assert!(bad_airframe.validate().is_err());

        assert!(SailControl::new(0.0, 1.5).is_err());
        assert!(SailControl::new(f64::NAN, 1.0).is_err());
        assert!(FoilPolar::from_ron("not valid ron (((").is_err());
    }

    #[test]
    fn bit_exact_determinism_across_repeated_evaluations() {
        let env = Environment::new(Climate::preset("gale").unwrap(), 1337).unwrap();
        let moment = env.at(420.5);

        let rig = SailRig::square_rigged_vessel();
        let hull = HullHydroSpec::displacement_hull();
        let glider = AirframeAero::standard_glider();

        let pose = Pose {
            position: DVec3::new(125.0, 0.0, -340.0),
            rotation: DQuat::from_euler(glam::EulerRot::YXZ, 0.4, 0.03, -0.18),
        };
        let motion = Motion { linear: DVec3::new(1.2, -0.1, -4.8), angular: DVec3::new(0.02, -0.05, 0.07) };
        let controls = rig.auto_trim(DVec3::new(6.0, 0.0, 4.0), 0.75);

        let r1 = rig.evaluate(pose, motion, &moment, &controls).unwrap();
        let r2 = rig.evaluate(pose, motion, &moment, &controls).unwrap();
        assert_eq!(r1.force_world_n.x.to_bits(), r2.force_world_n.x.to_bits());
        assert_eq!(r1.force_world_n.y.to_bits(), r2.force_world_n.y.to_bits());
        assert_eq!(r1.force_world_n.z.to_bits(), r2.force_world_n.z.to_bits());
        assert_eq!(r1.torque_world_nm.x.to_bits(), r2.torque_world_nm.x.to_bits());
        assert_eq!(r1.torque_world_nm.y.to_bits(), r2.torque_world_nm.y.to_bits());
        assert_eq!(r1.torque_world_nm.z.to_bits(), r2.torque_world_nm.z.to_bits());

        let p1 = solve_equilibrium(&rig, &hull, 12.0, 125.0_f64.to_radians(), AIR_DENSITY_ISA, None, 1.0).unwrap();
        let p2 = solve_equilibrium(&rig, &hull, 12.0, 125.0_f64.to_radians(), AIR_DENSITY_ISA, None, 1.0).unwrap();
        assert_eq!(p1.boat_speed_mps.to_bits(), p2.boat_speed_mps.to_bits());
        assert_eq!(p1.leeway_rad.to_bits(), p2.leeway_rad.to_bits());
        assert_eq!(p1.heel_rad.to_bits(), p2.heel_rad.to_bits());

        let g_pose = Pose { position: DVec3::new(0.0, 300.0, 0.0), rotation: DQuat::from_rotation_x(0.06) };
        let g_motion = Motion { linear: DVec3::new(0.5, -1.1, -26.0), angular: DVec3::new(0.1, -0.05, 0.2) };
        let g_ctrl = ControlInputs { aileron_rad: 0.08, elevator_rad: -0.04, rudder_rad: 0.03, flap_rad: 0.0 };
        let a1 = glider.evaluate(g_pose, g_motion, &moment, g_ctrl).unwrap();
        let a2 = glider.evaluate(g_pose, g_motion, &moment, g_ctrl).unwrap();
        assert_eq!(a1.force_world_n.x.to_bits(), a2.force_world_n.x.to_bits());
        assert_eq!(a1.force_world_n.y.to_bits(), a2.force_world_n.y.to_bits());
        assert_eq!(a1.force_world_n.z.to_bits(), a2.force_world_n.z.to_bits());
        assert_eq!(a1.torque_world_nm.x.to_bits(), a2.torque_world_nm.x.to_bits());
        assert_eq!(a1.torque_world_nm.y.to_bits(), a2.torque_world_nm.y.to_bits());
        assert_eq!(a1.torque_world_nm.z.to_bits(), a2.torque_world_nm.z.to_bits());
    }

    #[test]
    fn fore_and_aft_sloop_outpoints_square_rigged_vessel_upwind() {
        let vessel = SailRig::square_rigged_vessel();
        let vessel_hull = HullHydroSpec::displacement_hull();
        let sloop = SailRig::fore_and_aft_sloop();
        let sloop_hull = HullHydroSpec::sloop_hull();

        // At 45 deg TWA in 10 m/s wind, fore-and-aft sloop achieves positive upwind VMG while
        // square-rigged vessel (limited by 35 deg yard brace angle) points much worse.
        let sloop_45 =
            solve_equilibrium(&sloop, &sloop_hull, 10.0, 45.0_f64.to_radians(), AIR_DENSITY_ISA, None, 1.0).unwrap();
        let vessel_45 =
            solve_equilibrium(&vessel, &vessel_hull, 10.0, 45.0_f64.to_radians(), AIR_DENSITY_ISA, None, 1.0).unwrap();

        assert!(
            sloop_45.vmg_mps > 1.0,
            "sloop should sail upwind cleanly at 45 deg TWA (vmg = {:.2} m/s)",
            sloop_45.vmg_mps
        );
        assert!(
            sloop_45.boat_speed_mps / sloop_hull.hull_speed_mps()
                > vessel_45.boat_speed_mps / vessel_hull.hull_speed_mps(),
            "sloop should outperform square-rigged vessel in relative hull speed at 45 deg TWA"
        );
    }

    #[test]
    fn force_at_conversion_matches_total_force_and_torque() {
        let rig = SailRig::square_rigged_vessel();
        let wind = UniformWind::new(DVec3::new(9.0, 0.0, -3.0));
        let pose = Pose { position: DVec3::new(10.0, 0.0, -20.0), rotation: DQuat::from_rotation_y(0.5) };
        let controls = rig.auto_trim(DVec3::new(9.0, 0.0, -3.0), 1.0);

        let forces = rig.evaluate(pose, Motion::default(), &wind, &controls).unwrap();
        let force_list = forces.to_forces_at(pose);

        let sum_f: DVec3 = force_list.iter().map(|fa| fa.force).sum();
        let sum_t: DVec3 = force_list.iter().map(|fa| (fa.point - pose.position).cross(fa.force)).sum();

        assert!((sum_f - forces.force_world_n).length() < 1e-9);
        assert!((sum_t - forces.torque_world_nm).length() < 1e-9);
    }
}
