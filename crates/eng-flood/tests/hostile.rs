//! Hostile adversarial test suite for `eng-flood` (Lane 8).
//!
//! Probes exact tilted-box wedge water elevation (Archimedes volume conservation),
//! full-compartment pressurized up-flooding through ceiling hatches, symmetric multi-opening
//! cross-flooding, dry-compartment breach equilibrium overshoot, simultaneous breach+pump
//! capacity balance, extreme/NaN/Inf/non-unit inputs, timestep halving convergence,
//! yaw + 100 km translation invariance, and M3 Gate 1 API hygiene.

use eng_core::{DQuat, DT, DVec3, Pose};
use eng_flood::{
    Breach, BulkheadOpening, CalmWaterline, CompartmentSpec, DEFAULT_DISCHARGE_COEFF, FloodSim, PatchJob,
    evaluate_stability, evaluate_stability_with_loll_sign, multi_deck_hull_compartments, three_compartment_barge,
};
use glam::DVec2;

/// 1. Tilted rectangular tank water surface must match exact wedge volume geometry, not linear
///    interpolation of the box support span (`y_min + fill * span` is off by >1 m at 30 deg heel!).
#[test]
fn tilted_compartment_water_surface_matches_exact_wedge_geometry() {
    let comp = CompartmentSpec {
        name: "tank".into(),
        min_m: DVec3::new(-5.0, 0.0, -5.0),
        max_m: DVec3::new(5.0, 4.0, 5.0),
        permeability: 1.0,
    };
    let heel = 30.0_f64.to_radians();
    let pose = Pose { position: DVec3::ZERO, rotation: DQuat::from_rotation_z(-heel) };
    let (s, c) = libm::sincos(heel);

    // Lowest corner of the 10 m x 4 m x 10 m box when heeled 30 deg to starboard (+X dips down):
    // local (+5, 0, z) -> y_min = -5 * sin(30) = -2.5 m.
    let y_min = -5.0 * s;
    let y_max = 5.0 * s + 4.0 * c;

    // At 10% fill (V = 40 m^3, L = 10 m -> area = 4 m^2), the water sits in a 90 deg corner wedge:
    // A(h) = h^2 / (2 sin(30) cos(30)) = h^2 / sin(60), so h_exact = sqrt(4 * sin(60)) = 1.86121 m.
    // Check it hasn't touched the ceiling or opposite floor: h / sin(30) = 3.72 m < 10 m, h / cos(30) = 2.15 m < 4 m.
    let h_exact_10 = libm::sqrt(4.0 * libm::sin(2.0 * heel));
    let expected_y_10 = y_min + h_exact_10;
    let (got_y_10, got_area_10) = comp.water_surface_world_y_and_area(40.0, pose);
    assert!(
        (got_y_10 - expected_y_10).abs() < 1e-3,
        "30 deg heeled tank at 10% fill: got water y={got_y_10:.4} m, exact wedge y={expected_y_10:.4} m (err={:.4} m)",
        (got_y_10 - expected_y_10).abs()
    );
    // Exact horizontal free-surface area dV/dy = L * 2 * h / sin(2*heel).
    let expected_area_10 = 10.0 * 2.0 * h_exact_10 / libm::sin(2.0 * heel);
    assert!(
        (got_area_10 - expected_area_10).abs() / expected_area_10 < 1e-2,
        "30 deg heeled tank area at 10% fill: got {got_area_10:.3} m^2, expected {expected_area_10:.3} m^2"
    );

    // Symmetry: 90% fill (360 m^3) leaves an identical 40 m^3 air pocket at the top corner.
    let expected_y_90 = y_max - h_exact_10;
    let got_y_90 = comp.water_surface_world_y(360.0, pose);
    assert!(
        (got_y_90 - expected_y_90).abs() < 1e-3,
        "30 deg heeled tank at 90% fill: got y={got_y_90:.4} m, exact={expected_y_90:.4} m"
    );

    // Compound 3D roll (20 deg) + pitch (15 deg): verify water surface against dense 3D voxel integral.
    let pose_3d = Pose {
        position: DVec3::new(1.5, -2.0, -3.0),
        rotation: (DQuat::from_rotation_x(15.0_f64.to_radians()) * DQuat::from_rotation_z(-20.0_f64.to_radians()))
            .normalize(),
    };
    let target_vol = 60.0; // 15% of 400 m^3
    let y_surf = comp.water_surface_world_y(target_vol, pose_3d);
    let nx = 40;
    let ny = 24;
    let nz = 40;
    let cell_vol = comp.max_flood_volume_m3() / ((nx * ny * nz) as f64);
    let mut submerged_vol = 0.0;
    for ix in 0..nx {
        let lx = comp.min_m.x + ((ix as f64) + 0.5) * comp.width_x() / (nx as f64);
        for iy in 0..ny {
            let ly = comp.min_m.y + ((iy as f64) + 0.5) * comp.height_y() / (ny as f64);
            for iz in 0..nz {
                let lz = comp.min_m.z + ((iz as f64) + 0.5) * comp.length_z() / (nz as f64);
                if pose_3d.point_to_world(DVec3::new(lx, ly, lz)).y <= y_surf {
                    submerged_vol += cell_vol;
                }
            }
        }
    }
    let rel_vol_err = (submerged_vol - target_vol).abs() / target_vol;
    assert!(
        rel_vol_err < 0.02,
        "3D roll+pitch water surface y={y_surf:.4} encloses {submerged_vol:.2} m^3 != {target_vol:.2} m^3 (err {:.1}%)",
        rel_vol_err * 100.0
    );
}

/// 2. A full lower compartment connected to external sea head ABOVE its ceiling must pressurize
///    and up-flood through an open ceiling hatch (`sill_y == lower.max_m.y`) into the deck above.
#[test]
fn full_lower_hold_upfloods_through_ceiling_hatch_under_sea_head() {
    let mut hull = multi_deck_hull_compartments();
    // Isolate lower_hold (2) -> fore_hatch_to_gun_deck (sill_y = 4.6 == lower_hold.max_m.y) -> gun_deck_fwd (6).
    for o in &mut hull.openings {
        o.open_fraction = if o.name == "fore_hatch_to_gun_deck" { 1.0 } else { 0.0 };
    }
    for p in &mut hull.pumps {
        p.active = false;
    }

    let mut sim = FloodSim::new(hull.clone()).unwrap();
    // Pre-fill lower_hold to 95%, pin hull with sea at local y = 5.6 m (1.0 m above the ceiling hatch!).
    let v_max_lower = hull.compartments[2].max_flood_volume_m3();
    sim.set_compartment_volume_m3(2, 0.95 * v_max_lower).unwrap();
    sim.add_breach(Breach {
        compartment: 2,
        local_pos: DVec3::new(-4.8, 2.0, -9.5),
        area_m2: 0.50,
        discharge_coeff: DEFAULT_DISCHARGE_COEFF,
        plugged_fraction: 0.0,
    })
    .unwrap();

    let fixed_pose = Pose { position: DVec3::new(0.0, -5.6, 0.0), rotation: DQuat::IDENTITY };
    let water = CalmWaterline::new(0.0);
    for _ in 0..600 {
        sim.step_with_pose(0.2, fixed_pose, &water).unwrap();
    }

    let gun_deck_vol = sim.compartment_volumes_m3()[6];
    let gun_deck_y = hull.compartments[6].water_surface_y_local(gun_deck_vol);
    assert!(
        gun_deck_vol > 20.0 && gun_deck_y > 4.8,
        "full lower_hold under 1 m excess sea head failed to up-flood gun_deck_fwd through ceiling hatch: vol={gun_deck_vol:.4} m^3, y={gun_deck_y:.4} m"
    );
}

/// 3. Two identical symmetric openings draining a central compartment must transfer identical
///    volumes (independent of opening slice order) while conserving total water mass exactly.
#[test]
fn symmetric_multi_opening_drain_preserves_bow_stern_symmetry() {
    let mut hull = three_compartment_barge();
    hull.openings = vec![
        BulkheadOpening {
            name: "mid_to_bow".into(),
            from: 1,
            to: 0,
            sill_y_m: 0.0,
            area_m2: 25.0,
            discharge_coeff: DEFAULT_DISCHARGE_COEFF,
            open_fraction: 1.0,
        },
        BulkheadOpening {
            name: "mid_to_stern".into(),
            from: 1,
            to: 2,
            sill_y_m: 0.0,
            area_m2: 25.0,
            discharge_coeff: DEFAULT_DISCHARGE_COEFF,
            open_fraction: 1.0,
        },
    ];
    hull.pumps.clear();

    let mut sim = FloodSim::new(hull).unwrap();
    sim.set_max_substep_s(0.3).unwrap();
    sim.set_compartment_volume_m3(1, 2.5).unwrap(); // raw q*dt > avail on first substep -> exposes sequential starvation
    let fixed_pose = Pose { position: DVec3::new(0.0, -2.0, 0.0), rotation: DQuat::IDENTITY };
    let water = CalmWaterline::new(0.0);

    for _ in 0..10 {
        sim.step_with_pose(0.3, fixed_pose, &water).unwrap();
        let vols = sim.compartment_volumes_m3();
        let total: f64 = vols.iter().sum();
        assert!((total - 2.5).abs() < 1e-12, "mass conservation violated: total={total}");
        assert!(
            (vols[0] - vols[2]).abs() < 1e-12,
            "bow/stern symmetry broken by opening order: bow={:.6} vs stern={:.6} (mid={:.6})",
            vols[0],
            vols[2],
            vols[1]
        );
    }
}

/// 4. A dry small compartment with a large breach must never overshoot external sea level on a
///    coarse substep (`volumes[c] == 0` previously skipped the equilibrium cap!).
#[test]
fn dry_compartment_breach_never_overshoots_external_sea_level() {
    let mut hull = three_compartment_barge();
    hull.compartments = vec![CompartmentSpec {
        name: "small_tank".into(),
        min_m: DVec3::new(-0.5, 0.0, -0.5),
        max_m: DVec3::new(0.5, 4.0, 0.5),
        permeability: 1.0,
    }];
    hull.openings.clear();
    hull.pumps.clear();

    let mut sim = FloodSim::new(hull).unwrap();
    sim.set_max_substep_s(1.0).unwrap();
    sim.add_breach(Breach {
        compartment: 0,
        local_pos: DVec3::new(0.0, 0.8, 0.0), // breach 0.2 m below sea, 0.8 m above floor -> skips eq_cap!
        area_m2: 1.0,
        discharge_coeff: DEFAULT_DISCHARGE_COEFF,
        plugged_fraction: 0.0,
    })
    .unwrap();

    // Sea is 1.0 m above floor -> equilibrium volume is exactly 1.0 m^3.
    let fixed_pose = Pose { position: DVec3::new(0.0, -1.0, 0.0), rotation: DQuat::IDENTITY };
    sim.step_with_pose(1.0, fixed_pose, &CalmWaterline::new(0.0)).unwrap();
    let v = sim.compartment_volumes_m3()[0];
    assert!(v <= 1.0 + 1e-9, "dry compartment breach overshot external sea level (1.0 m^3): got {v:.4} m^3");
}

/// 5. A full compartment whose submerged breach inflow massively exceeds bilge pumping must stay
///    full rather than artificially dropping by `Q_pump * dt` due to sequential clamping order.
#[test]
fn pump_and_large_breach_simultaneous_net_balance() {
    let mut hull = three_compartment_barge();
    hull.compartments = vec![CompartmentSpec {
        name: "sump".into(),
        min_m: DVec3::new(-1.0, 0.0, -1.25),
        max_m: DVec3::new(1.0, 4.0, 1.25),
        permeability: 1.0,
    }];
    hull.openings.clear();
    hull.pumps[0].compartment = 0;
    hull.pumps[0].max_rate_m3_s = 2.0;
    hull.pumps[0].active = true;

    let mut sim = FloodSim::new(hull).unwrap();
    sim.set_max_substep_s(1.0).unwrap();
    sim.set_compartment_volume_m3(0, 10.0).unwrap(); // 100% full (2 * 2.5 * 4? No, 2*2.5*4 = 20 m^3; use 20 m^3!)
    sim.set_compartment_volume_m3(0, 20.0).unwrap();
    sim.add_breach(Breach {
        compartment: 0,
        local_pos: DVec3::new(0.0, 0.0, 0.0),
        area_m2: 4.0, // at 2 m head above ceiling -> Q_in ~ 15.5 m^3/s >> 2.0 m^3/s pump!
        discharge_coeff: DEFAULT_DISCHARGE_COEFF,
        plugged_fraction: 0.0,
    })
    .unwrap();

    // Sea is 6.0 m above floor (2.0 m above ceiling) -> massive positive net inflow even with 2 m^3/s pump.
    let fixed_pose = Pose { position: DVec3::new(0.0, -6.0, 0.0), rotation: DQuat::IDENTITY };
    sim.step_with_pose(1.0, fixed_pose, &CalmWaterline::new(0.0)).unwrap();
    let v = sim.compartment_volumes_m3()[0];
    assert!(
        (v - 20.0).abs() < 1e-6,
        "full sump with 15.5 m^3/s inflow vs 2 m^3/s pump should stay full (20.0 m^3), got {v:.4} m^3"
    );
}

/// 6. Runtime stepping and stability evaluation must reject NaN/Inf waterlines, non-unit/NaN poses,
///    corrupted HullSpecs, and extreme dt that would hang substepping.
#[test]
fn rejects_nan_inf_waterline_nonunit_pose_corrupted_hull_and_huge_dt() {
    let hull = three_compartment_barge();
    let mut sim = FloodSim::new(hull.clone()).unwrap();
    sim.add_breach(Breach::from_hole_radius(1, DVec3::new(0.0, 0.5, 0.0), 0.15, 0.62).unwrap()).unwrap();

    let nan_water = CalmWaterline::new(f64::NAN);
    let inf_water = |_: DVec3| f64::INFINITY;
    let ok_water = CalmWaterline::new(0.0);

    assert!(sim.step(0.1, &nan_water).is_err(), "step accepted NaN waterline");
    assert!(sim.step(0.1, &inf_water).is_err(), "step accepted Inf waterline");
    assert!(sim.step_with_pose(0.1, Pose::IDENTITY, &nan_water).is_err(), "step_with_pose accepted NaN waterline");
    assert!(sim.step_with_pose(0.1, Pose::IDENTITY, &inf_water).is_err(), "step_with_pose accepted Inf waterline");

    let bad_poses = [
        ("NaN pos", Pose { position: DVec3::NAN, rotation: DQuat::IDENTITY }),
        ("Inf pos", Pose { position: DVec3::INFINITY, rotation: DQuat::IDENTITY }),
        ("scaled quat", Pose { position: DVec3::ZERO, rotation: DQuat::from_xyzw(0.0, 0.0, 0.0, 2.0) }),
        ("zero quat", Pose { position: DVec3::ZERO, rotation: DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0) }),
    ];
    for (label, p) in bad_poses {
        assert!(sim.step_with_pose(0.1, p, &ok_water).is_err(), "step_with_pose accepted {label}");
    }

    // Extreme dt / substep ratio must fail cleanly instead of hanging.
    assert!(sim.step(1.0e12, &ok_water).is_err(), "step accepted 1e12 s dt (substep overflow/hang)");

    // Corrupted HullSpec or NaN loll_sign passed to evaluate_stability_with_loll_sign must return Err.
    let mut bad_hull = hull.clone();
    bad_hull.dry_mass_kg = -100.0;
    assert!(evaluate_stability(&bad_hull, &[0.0, 0.0, 0.0]).is_err(), "evaluate_stability accepted negative dry mass");
    assert!(
        evaluate_stability_with_loll_sign(&hull, &[0.0, 0.0, 0.0], f64::NAN).is_err(),
        "evaluate_stability_with_loll_sign accepted NaN loll_sign"
    );
}

/// 7. Pure helper methods (`water_depth_m`, `fill_fraction`, `water_surface_world_y`, `righting_arm_gz`)
///    must never emit NaN/Inf on non-finite inputs.
#[test]
fn helper_methods_and_gz_never_emit_nan() {
    let hull = three_compartment_barge();
    let comp = &hull.compartments[0];
    assert!(comp.fill_fraction(f64::NAN).is_finite());
    assert!(comp.water_depth_m(f64::NAN).is_finite());
    assert!(comp.water_surface_world_y(f64::NAN, Pose::IDENTITY).is_finite());
    assert!(comp.water_surface_world_y(f64::INFINITY, Pose::IDENTITY).is_finite());

    let snap = evaluate_stability(&hull, &[0.0, 50.0, 0.0]).unwrap();
    assert!(snap.righting_arm_gz(f64::NAN).is_finite(), "GZ(NaN) was NaN");
    assert!(snap.righting_arm_gz(f64::INFINITY).is_finite(), "GZ(Inf) was non-finite");
    assert!(snap.righting_arm_gz(f64::NEG_INFINITY).is_finite(), "GZ(-Inf) was non-finite");
}

/// 8. Halving `max_substep_s` (0.05 s vs 0.025 s) converges cleanly across coupled breach inflow,
///    cross-flooding, bilge pumping, and carpenter patching.
#[test]
fn substep_halving_convergence() {
    let run = |substep_s: f64| {
        let mut sim = FloodSim::new(multi_deck_hull_compartments()).unwrap();
        sim.set_max_substep_s(substep_s).unwrap();
        let bid =
            sim.add_breach(Breach::from_hole_radius(1, DVec3::new(-3.7, 2.0, -18.5), 0.20, 0.62).unwrap()).unwrap();
        sim.start_patch_job(PatchJob { breach_id: bid, plug_rate_per_s: 0.9 / 120.0, target_plugged_fraction: 0.9 })
            .unwrap();
        let water = CalmWaterline::new(0.0);
        let mut last = None;
        for _ in 0..300 {
            last = Some(sim.step(0.1, &water).unwrap());
        }
        (sim.compartment_volumes_m3().to_vec(), last.unwrap())
    };

    let (v_coarse, m_coarse) = run(0.05);
    let (v_fine, m_fine) = run(0.025);
    let rel_mass =
        (m_coarse.total_flood_mass_kg - m_fine.total_flood_mass_kg).abs() / m_fine.total_flood_mass_kg.max(1.0);
    assert!(rel_mass < 5e-3, "total flood mass diverged on substep halving: rel={:.4}%", rel_mass * 100.0);
    for (i, (&vc, &vf)) in v_coarse.iter().zip(&v_fine).enumerate() {
        assert!((vc - vf).abs() < 0.5, "compartment {i} diverged: coarse={vc:.3}, fine={vf:.3}");
    }
}

/// 9. Odd yaw rotation + 100 km horizontal translation invariance and zero-head passivity.
#[test]
fn yaw_100km_translation_invariance_and_zero_head_passivity() {
    let run = |xz: DVec2, yaw: f64| {
        let mut sim = FloodSim::new(multi_deck_hull_compartments()).unwrap();
        sim.set_world_placement(xz, yaw).unwrap();
        sim.add_breach(Breach::from_hole_radius(1, DVec3::new(-3.7, 2.0, -18.5), 0.18, 0.62).unwrap()).unwrap();
        let water = CalmWaterline::new(0.0);
        let mut last = None;
        for _ in 0..300 {
            last = Some(sim.step(DT, &water).unwrap());
        }
        (sim.compartment_volumes_m3().to_vec(), last.unwrap())
    };

    let (v0, m0) = run(DVec2::ZERO, 0.0);
    let (v1, m1) = run(DVec2::new(100_000.0, -100_000.0), 1.732_050_8);
    for (i, (&a, &b)) in v0.iter().zip(&v1).enumerate() {
        assert!((a - b).abs() < 1e-9, "compartment {i} not yaw/100km invariant: {a} vs {b}");
    }
    assert!((m0.heel_rad - m1.heel_rad).abs() < 1e-12);
    assert!((m0.trim_rad - m1.trim_rad).abs() < 1e-12);
    assert!((m0.draft_m - m1.draft_m).abs() < 1e-12);

    // Zero-head passivity: breach above waterline on dry hull admits strictly zero water.
    let mut dry = FloodSim::new(three_compartment_barge()).unwrap();
    dry.add_breach(Breach::from_hole_radius(1, DVec3::new(5.0, 3.0, 0.0), 0.30, 0.62).unwrap()).unwrap();
    for _ in 0..600 {
        let m = dry.step(0.1, &CalmWaterline::new(0.0)).unwrap();
        assert_eq!(m.total_flood_volume_m3, 0.0);
    }
}

/// 10. M3 Gate 1: no game-specific identifiers in public API source.
#[test]
fn no_game_specific_public_symbols() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in ["lib.rs", "compartment.rs", "hydrostatics.rs", "solver.rs", "error.rs"] {
        let src = std::fs::read_to_string(manifest_dir.join("src").join(file)).unwrap();
        let non_test = src.split("#[cfg(test)]").next().unwrap();
        for line in non_test.lines() {
            let t = line.trim();
            if t.starts_with("pub ") {
                let lower = t.to_lowercase();
                for banned in ["brig", "frigate", "dragon", "pirate", "cannon", "player"] {
                    assert!(!lower.contains(banned), "game-specific word {banned:?} in public item ({file}): {t}");
                }
            }
        }
    }
}
