//! Hostile adversarial test suite for `eng-aero` (Lane 8).
//!
//! Tests published physical values not quoted by the crate (ISO 2533 / US Standard Atmosphere 1976
//! stratospheric density, thin-airfoil 2*pi lift-slope bound), 360-degree energy passivity,
//! 3D quaternion rotation and 100 km translation invariance, VPP equilibrium residuals,
//! ForceAt force/torque equivalence, half-timestep convergence, asymmetric keels, extreme/NaN
//! inputs, and M3 Gate 1 API hygiene.

use std::f64::consts::{FRAC_PI_2, TAU};

use eng_aero::{
    AIR_DENSITY_ISA, AirframeAero, ControlChannel, ControlInputs, ControlSurface, EnvWind, FoilPolar, HullHydroSpec,
    SailControl, SailRig, UniformWind, WindField, WindSample, WingPanel, solve_equilibrium,
};
use eng_core::{DQuat, DVec3, Motion, Pose};
use eng_env::{Climate, Conditions, Environment, Surface};

fn iso_2533_env() -> Environment {
    let climate = Climate {
        surface: Surface::Sea,
        changes: Default::default(),
        timeline: vec![Conditions {
            hour: 0.0,
            wind_speed_10m: 5.0,
            wind_heading_deg: 180.0,
            gustiness: 0.0,
            cloud_cover: 0.0,
            rain_mm_h: 0.0,
            clear_visibility_m: 30_000.0,
            temperature_c: 15.0,
            humidity: 0.0,
        }],
    };
    Environment::new(climate, 1).unwrap()
}

/// Published ISO 2533 / US Standard Atmosphere 1976 air densities from sea level through 20 km
/// lower stratosphere (troposphere 0..11 km, isothermal stratosphere 11..20 km at 216.65 K).
#[test]
fn isa_density_matches_iso_2533_through_stratosphere() {
    let env = iso_2533_env();
    let moment = env.at(0.0);
    let wind = EnvWind::new(&moment, 0.0).mean_only();

    // Published ISO 2533 (1975) / USSA 1976 table values (kg/m^3):
    // 0 m: 1.2250, 5000 m: 0.73612, 11000 m: 0.36392, 15000 m: 0.19476, 20000 m: 0.08891.
    let table = [(0.0, 1.2250), (5_000.0, 0.736_12), (11_000.0, 0.363_92), (15_000.0, 0.194_76), (20_000.0, 0.088_91)];
    for (alt_m, expected_rho) in table {
        let got = wind.sample(DVec3::new(0.0, alt_m, 0.0), 1.0).density;
        let rel = (got - expected_rho).abs() / expected_rho;
        assert!(
            rel < 0.02,
            "ISO 2533 density at {alt_m} m: got {got:.5} kg/m^3, expected {expected_rho:.5} (rel err {:.1}%)",
            rel * 100.0
        );
    }
}

/// Thin-airfoil theory (Abbott & von Doenhoff): no unblown 2D or finite-AR foil/sail can exceed
/// lift-curve slope `2*pi` (6.283 /rad) at zero angle of attack; reversible cloth camber must not
/// create an unphysical >2*pi vertical cliff through luff (`alpha = 0`).
#[test]
fn reversible_camber_lift_slope_respects_thin_airfoil_bound() {
    let h = 1e-4;
    for foil in [FoilPolar::square_sail(), FoilPolar::fore_and_aft_jib(), FoilPolar::gaff_mainsail()] {
        let slope_0 = (foil.evaluate(h).cl - foil.evaluate(-h).cl) / (2.0 * h);
        assert!(
            slope_0 <= TAU,
            "{}: dCl/dalpha at alpha=0 is {slope_0:.3} /rad, exceeding 2*pi ({TAU:.3}) thin-airfoil bound",
            foil.name
        );
        // Must also stay monotonically increasing in the attached positive range before stall.
        let mut prev_cl = 0.0;
        for deg in 1..=15 {
            let cl = foil.evaluate((deg as f64).to_radians()).cl;
            assert!(cl > prev_cl, "{}: Cl not monotonic at {deg} deg ({cl} <= {prev_cl})", foil.name);
            prev_cl = cl;
        }
    }
}

/// `AirframeForces::to_forces_at` must preserve total force (including fuselage parasitic drag)
/// and must preserve spanwise roll-damping torque on a symmetric zero-Cm rolling wing.
#[test]
fn airframe_to_forces_at_preserves_total_force_and_spanwise_roll_torque() {
    let glider = AirframeAero::standard_glider();
    let pose = Pose {
        position: DVec3::new(12.0, 400.0, -30.0),
        rotation: DQuat::from_euler(glam::EulerRot::YXZ, 0.7, -0.1, 0.2),
    };
    let motion = Motion { linear: DVec3::new(0.0, -1.0, -25.0), angular: DVec3::new(0.0, 0.0, 0.5) };
    let wind = UniformWind::new(DVec3::ZERO);

    let forces = glider.evaluate(pose, motion, &wind, ControlInputs::default()).unwrap();
    let list = forces.to_forces_at(pose, &glider);
    let sum_f: DVec3 = list.iter().map(|fa| fa.force).sum();
    assert!(
        (sum_f - forces.force_world_n).length() < 1e-6,
        "to_forces_at sum_f {sum_f:?} != total force_world_n {:?} (fuselage drag dropped?)",
        forces.force_world_n
    );

    // Pure symmetric wing (cm0 == 0, cm_slope == 0) in steady roll: total torque comes solely from
    // spanwise strip forces, so to_forces_at must reproduce torque_world_nm (not collapse to panel center).
    let sym_wing = AirframeAero::pure_wing(FoilPolar::naca_0012(), 12.0, 12.0, 4).unwrap();
    let roll_motion = Motion { linear: DVec3::new(0.0, 0.0, -25.0), angular: DVec3::new(0.0, 0.0, 0.6) };
    let wf = sym_wing.evaluate(Pose::IDENTITY, roll_motion, &wind, ControlInputs::default()).unwrap();
    let wlist = wf.to_forces_at(Pose::IDENTITY, &sym_wing);
    let sum_t: DVec3 = wlist.iter().map(|fa| fa.point.cross(fa.force)).sum();
    let rel_t_err = (sum_t - wf.torque_world_nm).length() / wf.torque_world_nm.length().max(1.0);
    assert!(
        rel_t_err < 1e-4,
        "to_forces_at torque {sum_t:?} != torque_world_nm {:?} (rel err {:.2}%)",
        wf.torque_world_nm,
        rel_t_err * 100.0
    );
}

/// VPP equilibrium solution must satisfy all three coupled balance equations (thrust == drag,
/// aero heeling moment == hydrostatic righting moment, aero side force == keel side force)
/// when re-evaluated at the returned `(boat_speed_mps, heel_rad, leeway_rad)`.
#[test]
fn vpp_equilibrium_satisfies_coupled_force_and_heel_residuals() {
    let rig = SailRig::fore_and_aft_sloop();
    let hull = HullHydroSpec::sloop_hull();
    let tws = 12.0;
    let twa = FRAC_PI_2; // beam reach: strong coupling of heel, leeway, and speed.

    let pt = solve_equilibrium(&rig, &hull, tws, twa, AIR_DENSITY_ISA, None, 1.0).unwrap();
    assert!(pt.boat_speed_mps > 1.0);

    let (sin_l, cos_l) = libm::sincos(pt.leeway_rad);
    let v_hat = DVec3::new(sin_l, 0.0, -cos_l);
    let side_hat = DVec3::new(cos_l, 0.0, sin_l);
    let v_wind = DVec3::new(tws, 0.0, 0.0);
    let pose = Pose { position: DVec3::ZERO, rotation: DQuat::from_rotation_z(-pt.heel_rad) };
    let motion = Motion { linear: v_hat * pt.boat_speed_mps, angular: DVec3::ZERO };
    let v_app_body = pose.rotation.inverse() * (v_wind - motion.linear);
    let controls = rig.auto_trim(v_app_body, 1.0);
    let rf = rig.evaluate(pose, motion, &UniformWind::new(v_wind), &controls).unwrap();
    let hydro = hull.evaluate_hydro(pt.boat_speed_mps, pt.leeway_rad, pt.heel_rad);

    let drive = rf.force_world_n.dot(v_hat);
    let side = rf.force_world_n.dot(side_hat);
    let heel_m = rf.heeling_moment_nm + rf.heeling_force_n * hull.keel_clr_depth_m;
    let right_m = hull.righting_moment_nm(pt.heel_rad);

    let thrust_err = (drive - hydro.total_resistance_n).abs() / hydro.total_resistance_n;
    let heel_err = (heel_m - right_m).abs() / right_m.max(1.0);
    let side_err = (side - hydro.keel_side_force_n).abs() / hydro.keel_side_force_n.max(1.0);

    assert!(
        thrust_err < 1e-4,
        "VPP thrust residual {:.4}% (drive={drive}, R={})",
        thrust_err * 100.0,
        hydro.total_resistance_n
    );
    assert!(heel_err < 1e-3, "VPP heel residual {:.4}% (heel_m={heel_m}, right_m={right_m})", heel_err * 100.0);
    assert!(
        side_err < 1e-3,
        "VPP side-force residual {:.4}% (side={side}, keel={})",
        side_err * 100.0,
        hydro.keel_side_force_n
    );
}

/// Non-physical wind density (<= 0 or NaN), NaN/Inf motion/pose, non-unit rotation quaternions,
/// and corrupted runtime configs (`sub_panels == 0`) must return `Err`, never negative drag or NaN.
#[test]
fn rejects_negative_density_nan_motion_nonunit_pose_and_zero_subpanels() {
    let rig = SailRig::fore_and_aft_sloop();
    let ctrls = [SailControl::default(); 2];
    let glider = AirframeAero::standard_glider();

    struct BadWind(WindSample);
    impl WindField for BadWind {
        fn sample(&self, _: DVec3, _: f64) -> WindSample {
            self.0
        }
    }

    let neg_rho = BadWind(WindSample { velocity: DVec3::new(10.0, 0.0, 0.0), density: -1.225 });
    let nan_wind = BadWind(WindSample { velocity: DVec3::NAN, density: AIR_DENSITY_ISA });
    let ok_wind = UniformWind::new(DVec3::new(8.0, 0.0, 0.0));

    assert!(
        rig.evaluate(Pose::IDENTITY, Motion::default(), &neg_rho, &ctrls).is_err(),
        "rig accepted negative density"
    );
    assert!(rig.evaluate(Pose::IDENTITY, Motion::default(), &nan_wind, &ctrls).is_err(), "rig accepted NaN wind");
    assert!(
        glider.evaluate(Pose::IDENTITY, Motion::default(), &neg_rho, ControlInputs::default()).is_err(),
        "airframe accepted negative density"
    );
    assert!(
        glider.evaluate(Pose::IDENTITY, Motion::default(), &nan_wind, ControlInputs::default()).is_err(),
        "airframe accepted NaN wind"
    );

    let nan_motion = Motion { linear: DVec3::NAN, angular: DVec3::ZERO };
    let inf_pose = Pose { position: DVec3::INFINITY, rotation: DQuat::IDENTITY };
    let scaled_quat_pose = Pose { position: DVec3::ZERO, rotation: DQuat::from_xyzw(0.0, 0.0, 0.0, 2.0) };
    let zero_quat_pose = Pose { position: DVec3::ZERO, rotation: DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0) };

    for (label, p, m) in [
        ("NaN motion", Pose::IDENTITY, nan_motion),
        ("Inf pose", inf_pose, Motion::default()),
        ("non-unit quat", scaled_quat_pose, Motion::default()),
        ("zero quat", zero_quat_pose, Motion::default()),
    ] {
        assert!(rig.evaluate(p, m, &ok_wind, &ctrls).is_err(), "rig accepted {label}");
        assert!(glider.evaluate(p, m, &ok_wind, ControlInputs::default()).is_err(), "airframe accepted {label}");
    }

    let mut bad_glider = glider;
    bad_glider.panels[0].sub_panels = 0;
    assert!(
        bad_glider.evaluate(Pose::IDENTITY, Motion::default(), &ok_wind, ControlInputs::default()).is_err(),
        "airframe accepted sub_panels == 0"
    );
}

/// `FoilPolar::evaluate` and `evaluate_with_shift` must never return NaN/Inf on non-finite inputs,
/// and `SailRig::auto_trim` must always produce valid `SailControl`s even on NaN reef/wind.
#[test]
fn polar_and_auto_trim_never_emit_nan() {
    let foil = FoilPolar::naca_2412();
    for s in [
        foil.evaluate(f64::NAN),
        foil.evaluate(f64::INFINITY),
        foil.evaluate(f64::NEG_INFINITY),
        foil.evaluate_with_shift(0.1, f64::NAN, 0.0),
        foil.evaluate_with_shift(0.1, 0.0, f64::INFINITY),
    ] {
        assert!(
            s.cl.is_finite() && s.cd.is_finite() && s.cm.is_finite() && s.stall_factor.is_finite(),
            "non-finite PolarSample: {s:?}"
        );
        assert!(s.cd >= 0.0, "negative Cd: {}", s.cd);
    }

    let rig = SailRig::fore_and_aft_sloop();
    for (wind, reef) in [(DVec3::new(10.0, 0.0, 0.0), f64::NAN), (DVec3::NAN, 1.0), (DVec3::INFINITY, -2.0)] {
        let ctrls = rig.auto_trim(wind, reef);
        for c in &ctrls {
            assert!(c.validate().is_ok(), "auto_trim produced invalid control {c:?} for wind={wind:?}, reef={reef}");
        }
    }
}

/// `AirframeAero::best_glide` must find the true peak L/D even when wing incidence or heavy flaps
/// shift the optimal body angle of attack outside the narrow `[-4, +14]` deg window.
#[test]
fn best_glide_finds_optimum_for_pitched_and_flapped_wings() {
    // Wing mounted at -12 deg incidence: zero-lift body alpha is +12 deg, best L/D is near +16..18 deg!
    let inc = -12.0_f64.to_radians();
    let (s, c) = libm::sincos(inc);
    let pitched = AirframeAero {
        name: "Negative-Incidence Wing".into(),
        parasitic_drag_area_m2: 0.0,
        panels: vec![WingPanel {
            name: "Main".into(),
            position_body: DVec3::ZERO,
            chord_dir_body: DVec3::new(0.0, -s, c),
            normal_dir_body: DVec3::new(0.0, c, s),
            area_m2: 12.0,
            span_m: 12.0,
            chord_m: 1.0,
            sub_panels: 2,
            polar: FoilPolar::naca_0012(),
            control: None,
        }],
    };
    let expected =
        AirframeAero::pure_wing(FoilPolar::naca_0012(), 12.0, 12.0, 2).unwrap().best_glide_isa(300.0).unwrap();
    let got = pitched.best_glide_isa(300.0).unwrap();
    assert!(
        (got.glide_ratio - expected.glide_ratio).abs() / expected.glide_ratio < 0.02,
        "pitched wing best L/D {:.2} (at {:.1} deg) missed true peak {:.2}",
        got.glide_ratio,
        got.alpha_rad.to_degrees(),
        expected.glide_ratio
    );

    // Wing with positive flap deflection shifting best-glide alpha below -4 deg.
    let mut flapped = AirframeAero::pure_wing(FoilPolar::high_camber_wing(), 12.0, 13.0, 2).unwrap();
    for p in &mut flapped.panels {
        p.control = Some(ControlSurface {
            channel: ControlChannel::Flap,
            effectiveness: 0.6,
            cm_effectiveness: -0.15,
            gain: 1.0,
            max_deflection_rad: 0.6,
        });
    }
    let flap_ctrl = ControlInputs { flap_rad: 0.45, ..Default::default() };
    let best_flapped = flapped.best_glide(320.0, AIR_DENSITY_ISA, flap_ctrl).unwrap();
    let probe = flapped.steady_glide(320.0, -10.0_f64.to_radians(), AIR_DENSITY_ISA, flap_ctrl).unwrap();
    assert!(
        best_flapped.glide_ratio >= probe.glide_ratio - 1e-3,
        "best_glide ({:.2} at {:.1} deg) beaten by -10 deg ({:.2})",
        best_flapped.glide_ratio,
        best_flapped.alpha_rad.to_degrees(),
        probe.glide_ratio
    );
}

/// Hydrodynamic evaluation must stay finite on NaN leeway/heel, and `solve_leeway` must respect
/// asymmetric/cambered keel polars for both positive and negative target side forces.
#[test]
fn hydro_asymmetric_keel_and_nan_safety() {
    let mut hull = HullHydroSpec::sloop_hull();
    hull.keel_polar = FoilPolar::naca_2412(); // cambered & asymmetric stall (+15 deg / -12 deg)

    let target = -1_500.0;
    let leeway = hull.solve_leeway(3.5, 0.15, target);
    let actual_side = hull.evaluate_hydro(3.5, leeway, 0.15).keel_side_force_n;
    assert!(
        (actual_side - target).abs() < 5.0,
        "asymmetric keel solve_leeway={:.4} rad gave side force {actual_side:.1} N != target {target:.1} N",
        leeway
    );

    for h in [
        hull.evaluate_hydro(5.0, f64::NAN, 0.0),
        hull.evaluate_hydro(5.0, 0.05, f64::NAN),
        hull.evaluate_hydro(f64::NAN, 0.05, 0.1),
    ] {
        assert!(h.total_resistance_n.is_finite() && h.keel_side_force_n.is_finite(), "non-finite HydroForces: {h:?}");
    }
}

/// 3D rotational frame invariance under an arbitrary odd quaternion + 100 km origin shift,
/// plus strict 360-degree energy passivity (`F . v_app >= 0`) and half-timestep convergence.
#[test]
fn rotation_100km_translation_passivity_and_timestep_convergence() {
    let q = DQuat::from_euler(glam::EulerRot::YXZ, 1.234_567, -0.789_012, 2.345_678).normalize();
    let far = DVec3::new(100_000.0, 5_000.0, -100_000.0);

    // 1. SailRig 3D rotation + 100 km translation invariance.
    let rig = SailRig::square_rigged_vessel();
    let v_wind0 = DVec3::new(9.0, -1.5, 4.0);
    let m0 = Motion { linear: DVec3::new(0.4, -0.1, -4.5), angular: DVec3::new(0.05, -0.03, 0.08) };
    let ctrls = rig.auto_trim(v_wind0 - m0.linear, 0.8);
    let r0 = rig.evaluate(Pose::IDENTITY, m0, &UniformWind::new(v_wind0), &ctrls).unwrap();
    let r1 = rig
        .evaluate(
            Pose { position: far, rotation: q },
            Motion { linear: q * m0.linear, angular: q * m0.angular },
            &UniformWind::new(q * v_wind0),
            &ctrls,
        )
        .unwrap();
    assert!((r1.force_world_n - q * r0.force_world_n).length() < 1e-7, "rig force not rotation/100km invariant");
    assert!((r1.torque_world_nm - q * r0.torque_world_nm).length() < 1e-6, "rig torque not rotation/100km invariant");

    // 2. AirframeAero 3D rotation + 100 km translation invariance.
    let glider = AirframeAero::standard_glider();
    let gm0 = Motion { linear: DVec3::new(1.0, -1.5, -26.0), angular: DVec3::new(0.1, -0.07, 0.15) };
    let gctrl = ControlInputs { aileron_rad: 0.08, elevator_rad: -0.04, rudder_rad: 0.05, flap_rad: 0.0 };
    let a0 = glider.evaluate(Pose::IDENTITY, gm0, &UniformWind::new(v_wind0), gctrl).unwrap();
    let a1 = glider
        .evaluate(
            Pose { position: far, rotation: q },
            Motion { linear: q * gm0.linear, angular: q * gm0.angular },
            &UniformWind::new(q * v_wind0),
            gctrl,
        )
        .unwrap();
    assert!((a1.force_world_n - q * a0.force_world_n).length() < 1e-7, "airframe force not rotation/100km invariant");
    assert!(
        (a1.torque_world_nm - q * a0.torque_world_nm).length() < 1e-6,
        "airframe torque not rotation/100km invariant"
    );

    // 3. Energy passivity across all 360 degrees: in still air (v_wind=0, omega=0), F . v_body <= 0.
    let still = UniformWind::new(DVec3::ZERO);
    for deg in (-180..180).step_by(3) {
        let a = (deg as f64).to_radians();
        let (sa, ca) = libm::sincos(a);
        let v_ship = DVec3::new(10.0 * sa, 0.0, -10.0 * ca);
        let rf = rig.evaluate(Pose::IDENTITY, Motion { linear: v_ship, angular: DVec3::ZERO }, &still, &ctrls).unwrap();
        assert!(rf.force_world_n.dot(v_ship) <= 1e-9, "sail rig injected energy at {deg} deg");

        let v_air = DVec3::new(0.0, -20.0 * sa, -20.0 * ca);
        let af =
            glider.evaluate(Pose::IDENTITY, Motion { linear: v_air, angular: DVec3::ZERO }, &still, gctrl).unwrap();
        assert!(af.force_world_n.dot(v_air) <= 1e-9, "airframe injected energy at {deg} deg");
    }

    // 4. Halving timestep convergence (60 s downwind ship acceleration, dt=1/60 vs dt=1/120).
    let hull = HullHydroSpec::displacement_hull();
    let wind = UniformWind::new(DVec3::new(0.0, 0.0, -12.0));
    let sq_ctrls = [SailControl { trim_angle_rad: FRAC_PI_2, reef_factor: 1.0 }; 6];
    let sim = |dt: f64| -> (f64, f64) {
        let mut z = 0.0;
        let mut v = 0.0;
        let steps = (60.0 / dt).round() as usize;
        for _ in 0..steps {
            let rf = rig
                .evaluate(
                    Pose { position: DVec3::new(0.0, 0.0, z), rotation: DQuat::IDENTITY },
                    Motion { linear: DVec3::new(0.0, 0.0, -v), angular: DVec3::ZERO },
                    &wind,
                    &sq_ctrls,
                )
                .unwrap();
            let drag = hull.evaluate_hydro(v, 0.0, 0.0).total_resistance_n;
            let acc = (rf.driving_force_n - drag) / hull.displacement_kg;
            v += acc * dt;
            z -= v * dt;
        }
        (v, z)
    };
    let (v60, z60) = sim(1.0 / 60.0);
    let (v120, z120) = sim(1.0 / 120.0);
    assert!((v60 - v120).abs() / v120 < 1e-3, "speed diverged when halving dt: {v60} vs {v120}");
    assert!((z60 - z120).abs() / z120.abs() < 1e-3, "distance diverged when halving dt: {z60} vs {z120}");
}

/// M3 Gate 1: no game-specific identifiers (brig, dragon, cannon, pirate, player) in public API source.
#[test]
fn no_game_specific_public_symbols() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in ["lib.rs", "polar.rs", "sail.rs", "wing.rs", "hull_hydro.rs", "error.rs"] {
        let src = std::fs::read_to_string(manifest_dir.join("src").join(file)).unwrap();
        let non_test = src.split("#[cfg(test)]").next().unwrap();
        for line in non_test.lines() {
            let t = line.trim();
            if t.starts_with("pub ") {
                let lower = t.to_lowercase();
                for banned in ["brig", "dragon", "pirate", "cannon", "player"] {
                    assert!(!lower.contains(banned), "game-specific word {banned:?} in public item ({file}): {t}");
                }
            }
        }
    }
}
