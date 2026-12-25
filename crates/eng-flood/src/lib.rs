//! Standalone, Bevy-free, bit-exact deterministic naval compartment flooding, hull breach inflow,
//! and hydrostatic stability crate.
//!
//! # Units & Coordinate System
//! - SI units throughout: metres (`m`), kilograms (`kg`), seconds (`s`), newtons (`N`),
//!   pascals (`Pa`), radians (`rad`).
//! - Right-handed Y-up coordinates matching `eng-core`:
//!   - `+X` = starboard, `-X` = port
//!   - `+Y` = up from keel baseline (`y = 0` keel, `y = depth_m` weather/freeboard deck)
//!   - `-Z` = forward (bow), `+Z` = aft (stern)
//! - Sign conventions:
//!   - `heel_rad > 0` = heel to starboard (`+X` dips down, caused by `TCG > 0`);
//!     `heel_rad < 0` = heel to port (`-X` dips down).
//!   - `trim_rad > 0` = trim by the stern (`+Z` dips down, caused by `LCG > LCB`);
//!     `trim_rad < 0` = trim by the bow (`-Z` dips down).

pub mod compartment;
pub mod error;
pub mod hydrostatics;
pub mod solver;

pub use compartment::{
    Breach, BulkheadOpening, CompartmentSpec, DEFAULT_DISCHARGE_COEFF, HullSpec, PatchJob, PumpSpec,
    frigate_hull_compartments, three_compartment_barge,
};
pub use error::FloodError;
pub use hydrostatics::{
    FSE_FILL_MAX, FSE_FILL_MIN, StabilitySnapshot, VesselState, VesselStatus, evaluate_stability,
    evaluate_stability_with_loll_sign, evaluate_vessel_stability, hydrostatic_pose,
};
pub use solver::{CalmWaterline, CompartmentStatus, DEFAULT_MAX_SUBSTEP_S, FloodMetrics, FloodSim, WaterlineQuery};

#[cfg(test)]
mod tests {
    use core::f64::consts::PI;

    use eng_core::{DT, DVec3, GRAVITY, Pose, WATER_DENSITY};

    use super::*;

    /// 1. Exact Torricelli instantaneous orifice discharge rate & analytical fill time.
    ///
    /// For a rectangular tank of net plan area `A_c` filling from a constant external head `h0`
    /// above the bottom orifice to remaining head `h1`:
    ///   dV/dt = C_d * A_o * sqrt(2 g (h_ext - h_int))
    ///   t = (2 A_c / (C_d A_o sqrt(2g))) * (sqrt(h0) - sqrt(h1))
    #[test]
    fn torricelli_instantaneous_rate_and_analytical_fill_time() {
        let hull = three_compartment_barge();
        let mut sim = FloodSim::new(hull.clone()).unwrap();

        let cd = 0.62;
        let a_orifice = 0.12;
        let comp_idx = 1; // midship: 10 m x 10 m, mu = 1.0 -> A_c = 100 m^2
        let a_comp = hull.compartments[comp_idx].net_plan_area_m2();

        // Pin hull so keel is at y = -2.0 m (constant external head h0 = 2.0 m above floor y=0).
        let h0 = 2.0;
        let h1 = 0.25;
        let fixed_pose = Pose { position: DVec3::new(0.0, -h0, 0.0), rotation: eng_core::DQuat::IDENTITY };
        let water = CalmWaterline::new(0.0);

        sim.add_breach(Breach {
            compartment: comp_idx,
            local_pos: DVec3::new(0.0, 0.0, 0.0),
            area_m2: a_orifice,
            discharge_coeff: cd,
            plugged_fraction: 0.0,
        })
        .unwrap();

        // Check instantaneous initial rate over a tiny step.
        let dt_tiny = 0.001;
        let m0 = sim.step_with_pose(dt_tiny, fixed_pose, &water).unwrap();
        let expected_q0 = cd * a_orifice * libm::sqrt(2.0 * GRAVITY * h0);
        let rel_q_err = libm::fabs(m0.breach_inflow_rate_m3_s - expected_q0) / expected_q0;
        assert!(
            rel_q_err < 1e-3,
            "initial Torricelli rate mismatch: got {}, expected {}, rel_err = {}",
            m0.breach_inflow_rate_m3_s,
            expected_q0,
            rel_q_err
        );

        // Analytical time to fill from remaining head h0 to h1 (depth = h0 - h1 = 1.75 m).
        let target_depth = h0 - h1;
        let expected_t =
            (2.0 * a_comp / (cd * a_orifice * libm::sqrt(2.0 * GRAVITY))) * (libm::sqrt(h0) - libm::sqrt(h1));

        // Step at 60 Hz until internal depth crosses target_depth, interpolating crossing time.
        let mut prev_t = dt_tiny;
        let mut prev_depth = hull.compartments[comp_idx].water_depth_m(sim.compartment_volumes_m3()[comp_idx]);
        let mut measured_t = None;
        for _ in 0..200_000 {
            let m = sim.step_with_pose(DT, fixed_pose, &water).unwrap();
            let depth = hull.compartments[comp_idx].water_depth_m(sim.compartment_volumes_m3()[comp_idx]);
            if depth >= target_depth {
                let frac = (target_depth - prev_depth) / (depth - prev_depth);
                measured_t = Some(prev_t + frac * (m.sim_time_s - prev_t));
                break;
            }
            prev_t = m.sim_time_s;
            prev_depth = depth;
        }
        let measured_t = measured_t.expect("compartment should reach target depth");
        let rel_t_err = libm::fabs(measured_t - expected_t) / expected_t;
        assert!(
            rel_t_err < 0.005,
            "Torricelli fill time mismatch: got {measured_t:.4} s, expected {expected_t:.4} s (rel_err = {:.4}%)",
            rel_t_err * 100.0
        );
    }

    /// 2. Breach above external waterline drains internal water back to sea at Torricelli rate.
    #[test]
    fn torricelli_outflow_draining_above_waterline() {
        let hull = three_compartment_barge();
        let mut sim = FloodSim::new(hull.clone()).unwrap();
        let comp_idx = 1;
        // Fill midship to 3.0 m depth (300 m^3).
        sim.set_compartment_volume_m3(comp_idx, 300.0).unwrap();

        // Pin hull so keel is at y = 0.0 (waterline y = 0.0, breach at y = 2.0 m is above sea!).
        let fixed_pose = Pose::IDENTITY;
        let water = CalmWaterline::new(0.0);
        sim.add_breach(Breach {
            compartment: comp_idx,
            local_pos: DVec3::new(5.0, 2.0, 0.0),
            area_m2: 0.25,
            discharge_coeff: 0.62,
            plugged_fraction: 0.0,
        })
        .unwrap();

        let m_first = sim.step_with_pose(0.01, fixed_pose, &water).unwrap();
        let expected_q = -0.62 * 0.25 * libm::sqrt(2.0 * GRAVITY * (3.0 - 2.0));
        assert!(
            libm::fabs(m_first.breach_inflow_rate_m3_s - expected_q) / libm::fabs(expected_q) < 1e-2,
            "outflow rate mismatch: got {}, expected {}",
            m_first.breach_inflow_rate_m3_s,
            expected_q
        );

        // Run until drained down to breach sill y = 2.0 m (200 m^3).
        for _ in 0..4000 {
            sim.step_with_pose(0.1, fixed_pose, &water).unwrap();
        }
        let depth = hull.compartments[comp_idx].water_depth_m(sim.compartment_volumes_m3()[comp_idx]);
        assert!(libm::fabs(depth - 2.0) < 1e-3, "expected drain equilibrium at breach height 2.0 m, got {depth}");
    }

    /// 3. Exact hydrostatic draft sinkage `delta_draft = delta_m / (rho_w * A_wp)` (< 1e-9)
    ///    and exact box-barge `KB = T/2`, `BM_T = B^2 / (12 T)`, `BM_L = L^2 / (12 T)`.
    #[test]
    fn hydrostatic_draft_sinkage_and_box_barge_exact() {
        for hull in [three_compartment_barge(), frigate_hull_compartments()] {
            let n = hull.compartments.len();
            let dry = evaluate_stability(&hull, &vec![0.0; n]).unwrap();
            let mut vols = vec![0.0; n];
            vols[0] = 75.0; // m^3
            let wet = evaluate_stability(&hull, &vols).unwrap();

            let delta_m = 75.0 * hull.water_density_kg_m3;
            let expected_delta_t = delta_m / (hull.water_density_kg_m3 * hull.waterplane_area_m2());
            let actual_delta_t = wet.draft_m - dry.draft_m;
            assert!(
                libm::fabs(actual_delta_t - expected_delta_t) < 1e-9,
                "{}: draft sinkage mismatch: got {}, expected {}",
                hull.name,
                actual_delta_t,
                expected_delta_t
            );
            assert!(libm::fabs(wet.draft_increase_m - expected_delta_t) < 1e-12);
        }

        // Exact box-barge KB, BM_T, BM_L check both dry and flooded.
        let barge = three_compartment_barge();
        let wet = evaluate_stability(&barge, &[0.0, 150.0, 0.0]).unwrap();
        let expected_t = (barge.lightship_mass_kg + 150.0 * WATER_DENSITY) / (WATER_DENSITY * 300.0);
        assert!(libm::fabs(wet.draft_m - expected_t) < 1e-12);
        assert!(libm::fabs(wet.kb_m - 0.5 * expected_t) < 1e-12);
        assert!(libm::fabs(wet.bm_t_m - (barge.beam_m * barge.beam_m) / (12.0 * expected_t)) < 1e-12);
        assert!(libm::fabs(wet.bm_l_m - (barge.length_m * barge.length_m) / (12.0 * expected_t)) < 1e-12);
    }

    /// 4. Exact off-center list angle: flooding a port-side wing compartment shifts TCG
    ///    and matches textbook `tan(phi) = m_flood * y_off / (total_mass * GM_T_eff)` within < 1%.
    #[test]
    fn off_center_wing_flooding_list_angle() {
        let mut hull = three_compartment_barge();
        // Replace midship compartment with port and starboard wing tanks (x in [-5, -3] and [3, 5]).
        hull.compartments = vec![
            CompartmentSpec {
                name: "port_wing".to_string(),
                min_m: DVec3::new(-5.0, 0.0, -5.0),
                max_m: DVec3::new(-3.0, 4.0, 5.0),
                permeability: 1.0,
            },
            CompartmentSpec {
                name: "stbd_wing".to_string(),
                min_m: DVec3::new(3.0, 0.0, -5.0),
                max_m: DVec3::new(5.0, 4.0, 5.0),
                permeability: 1.0,
            },
        ];
        hull.openings.clear();
        hull.pumps.clear();
        hull.validate().unwrap();

        // Flood port wing tank with 40 m^3 (center x = -4.0 m, fill = 0.50 -> slack!).
        let vol = 40.0;
        let snap = evaluate_stability(&hull, &[vol, 0.0]).unwrap();
        let m_flood = vol * hull.water_density_kg_m3;
        let y_off = -4.0;
        let expected_tan_phi = (m_flood * y_off) / (snap.total_mass_kg * snap.gm_t_eff_m);
        let actual_tan_phi = libm::tan(snap.heel_rad);

        assert!(snap.heel_rad < 0.0, "port wing flooding must heel to port (< 0)");
        let rel_err = libm::fabs(actual_tan_phi - expected_tan_phi) / libm::fabs(expected_tan_phi);
        assert!(
            rel_err < 0.01,
            "list angle mismatch: tan(phi) = {}, textbook = {}, rel_err = {:.4}%",
            actual_tan_phi,
            expected_tan_phi,
            rel_err * 100.0
        );
        // Small-angle field should match the linear formula to machine precision.
        assert!(
            libm::fabs(libm::tan(snap.small_angle_heel_rad) - expected_tan_phi) < 1e-12,
            "small-angle formula mismatch"
        );
    }

    /// 5. Longitudinal bow flooding trims by the bow (`trim_rad < 0`) and reduces bow freeboard.
    #[test]
    fn longitudinal_bow_flooding_trim_angle() {
        let barge = three_compartment_barge();
        let snap = evaluate_stability(&barge, &[120.0, 0.0, 0.0]).unwrap();
        // Bow compartment center z = -10.0 m.
        let m_flood = 120.0 * WATER_DENSITY;
        let expected_lcg_shift = (m_flood * (-10.0)) / snap.total_mass_kg;
        let expected_trim = libm::atan2(expected_lcg_shift, snap.gm_l_eff_m);

        assert!(snap.trim_rad < 0.0, "bow flooding must trim by the bow (< 0)");
        assert!(libm::fabs(snap.trim_rad - expected_trim) < 1e-12);
        assert!(
            snap.bow_freeboard_m < snap.freeboard_m && snap.stern_freeboard_m > snap.freeboard_m,
            "bow freeboard ({}) must be lower than stern freeboard ({})",
            snap.bow_freeboard_m,
            snap.stern_freeboard_m
        );
    }

    /// 6. Exact Free-Surface Effect (FSE) and classic 4x reduction when splitting a wide
    ///    compartment with a longitudinal centerline bulkhead: (B/2)^3 * 2 / B^3 = 1/4.
    #[test]
    fn free_surface_effect_exact_and_centerline_bulkhead_4x_reduction() {
        // A: Undivided wide compartment (L = 10 m, B = 10 m, mu = 1.0).
        let mut undivided = three_compartment_barge();
        undivided.compartments = vec![CompartmentSpec {
            name: "wide_hold".to_string(),
            min_m: DVec3::new(-5.0, 0.0, -5.0),
            max_m: DVec3::new(5.0, 4.0, 5.0),
            permeability: 1.0,
        }];
        undivided.openings.clear();
        undivided.pumps.clear();

        // Fill to 50% (200 m^3 -> slack).
        let snap_wide = evaluate_stability(&undivided, &[200.0]).unwrap();
        let i_fs_wide = 10.0 * 10.0_f64.powi(3) / 12.0;
        let expected_fse_wide = -(WATER_DENSITY * i_fs_wide) / snap_wide.total_mass_kg;
        assert!(
            libm::fabs(snap_wide.delta_gm_t_fs_m - expected_fse_wide) < 1e-9,
            "undivided FSE mismatch: got {}, expected {}",
            snap_wide.delta_gm_t_fs_m,
            expected_fse_wide
        );
        assert_eq!(snap_wide.slack_compartment_count, 1);

        // B: Identical hull split by a longitudinal centerline bulkhead into two 5 m-wide halves.
        let mut split = undivided.clone();
        split.compartments = vec![
            CompartmentSpec {
                name: "port_half".to_string(),
                min_m: DVec3::new(-5.0, 0.0, -5.0),
                max_m: DVec3::new(0.0, 4.0, 5.0),
                permeability: 1.0,
            },
            CompartmentSpec {
                name: "stbd_half".to_string(),
                min_m: DVec3::new(0.0, 0.0, -5.0),
                max_m: DVec3::new(5.0, 4.0, 5.0),
                permeability: 1.0,
            },
        ];

        // Same total flood volume (100 m^3 port + 100 m^3 stbd = 200 m^3, same KG, same mass!).
        let snap_split = evaluate_stability(&split, &[100.0, 100.0]).unwrap();
        assert_eq!(snap_split.slack_compartment_count, 2);
        assert!(libm::fabs(snap_split.total_mass_kg - snap_wide.total_mass_kg) < 1e-12);
        assert!(libm::fabs(snap_split.gm_t_solid_m - snap_wide.gm_t_solid_m) < 1e-12);

        let ratio = snap_wide.delta_gm_t_fs_m / snap_split.delta_gm_t_fs_m;
        assert!(libm::fabs(ratio - 4.0) < 1e-12, "centerline bulkhead must cut FSE by exactly 4x, got {ratio}x");

        // C: Nearly dry (fill <= 0.02) and pressed-up (fill >= 0.98) have zero FSE.
        let snap_almost_dry = evaluate_stability(&undivided, &[4.0]).unwrap(); // fill = 0.01
        let snap_pressed_up = evaluate_stability(&undivided, &[396.0]).unwrap(); // fill = 0.99
        assert_eq!(snap_almost_dry.delta_gm_t_fs_m, 0.0);
        assert_eq!(snap_pressed_up.delta_gm_t_fs_m, 0.0);
        assert_eq!(snap_almost_dry.slack_compartment_count, 0);
        assert_eq!(snap_pressed_up.slack_compartment_count, 0);
    }

    /// 7. Wall-sided large-angle GZ curve, deck-edge immersion cap, and exact angle of loll.
    #[test]
    fn large_angle_gz_wall_sided_and_angle_of_loll() {
        let barge = three_compartment_barge();
        let snap = evaluate_stability(&barge, &[0.0, 0.0, 0.0]).unwrap();

        let expected_de = libm::atan2(2.0 * snap.freeboard_m, barge.beam_m);
        assert!(libm::fabs(snap.deck_edge_immersion_rad - expected_de) < 1e-12);

        // Below deck-edge immersion: exact wall-sided formula.
        let phi = 0.25;
        assert!(phi < snap.deck_edge_immersion_rad);
        let tan_p = libm::tan(phi);
        let expected_gz = libm::sin(phi) * (snap.gm_t_eff_m + 0.5 * snap.bm_t_m * tan_p * tan_p);
        assert!(libm::fabs(snap.righting_arm_gz(phi) - expected_gz) < 1e-12);

        // Past deck-edge immersion: GZ is capped and rolls down toward 0.
        let gz_at_de = snap.righting_arm_gz(snap.deck_edge_immersion_rad);
        let gz_past_de = snap.righting_arm_gz(snap.deck_edge_immersion_rad + 0.35);
        assert!(
            gz_past_de < gz_at_de,
            "GZ past deck edge ({gz_past_de}) must be strictly below GZ at deck edge ({gz_at_de})"
        );

        // Stable angle of loll when GM_T_eff is moderately negative (phi_loll < deck_edge_rad).
        let mut tender = three_compartment_barge();
        tender.lightship_cg_m.y = 4.9; // GM_T_eff ~ -0.27 m -> phi_loll ~ 18.1 deg < 25.0 deg deck edge
        let loll_snap = evaluate_stability(&tender, &[0.0, 50.0, 0.0]).unwrap();
        assert!(loll_snap.gm_t_eff_m < 0.0, "expected negative GM_T_eff");
        assert!(
            loll_snap.angle_of_loll_rad < loll_snap.deck_edge_immersion_rad,
            "expected loll angle ({}) < deck edge immersion ({})",
            loll_snap.angle_of_loll_rad,
            loll_snap.deck_edge_immersion_rad
        );
        let expected_loll = libm::atan(libm::sqrt((-2.0 * loll_snap.gm_t_eff_m) / loll_snap.bm_t_m));
        assert!(libm::fabs(loll_snap.angle_of_loll_rad - expected_loll) < 1e-12);
        assert!(libm::fabs(loll_snap.heel_rad - expected_loll) < 1e-12);
        assert!(!loll_snap.capsizing);
        assert_eq!(loll_snap.status, VesselStatus::CriticalStability);
        // Righting arm crosses zero at exact angle of loll!
        assert!(
            libm::fabs(loll_snap.righting_arm_gz(expected_loll)) < 1e-12,
            "GZ(angle_of_loll) must be 0, got {}",
            loll_snap.righting_arm_gz(expected_loll)
        );

        // Severe negative GM where phi_loll > deck_edge_immersion_rad -> capsizes!
        let mut capsizing_hull = three_compartment_barge();
        capsizing_hull.lightship_cg_m.y = 6.2;
        let cap_snap = evaluate_stability(&capsizing_hull, &[0.0, 50.0, 0.0]).unwrap();
        assert!(cap_snap.angle_of_loll_rad > cap_snap.deck_edge_immersion_rad);
        assert!(cap_snap.capsizing);
        assert_eq!(cap_snap.status, VesselStatus::Capsizing);
    }

    /// 8. Closed internal bulkhead cross-flooding conserves total mass to < 1e-12 and equalizes levels
    ///    (exact 80 m^3 each on a level hull; equal world-space water surface on a free-trimming hull).
    #[test]
    fn bulkhead_cross_flooding_mass_conservation_and_equalization() {
        let mut hull = three_compartment_barge();
        hull.openings[0].open_fraction = 1.0;
        hull.openings[1].open_fraction = 1.0;
        let water = CalmWaterline::new(0.0);

        // A: Free-floating hull (trims by the bow while equalizing world water surface).
        let mut sim_free = FloodSim::new(hull.clone()).unwrap();
        sim_free.set_compartment_volume_m3(0, 240.0).unwrap();
        let initial_mass = sim_free.stability().total_flood_mass_kg;

        for _ in 0..600 {
            let m = sim_free.step(0.2, &water).unwrap();
            let mass_err = libm::fabs(m.total_flood_mass_kg - initial_mass);
            assert!(
                mass_err < 1e-12 * initial_mass.max(1.0),
                "free-floating internal mass conservation violated at t={} s: err = {} kg",
                m.sim_time_s,
                mass_err
            );
        }
        // Bow and midship world water elevations equalize (both above sill).
        let pose = sim_free.pose();
        let vols_free = sim_free.compartment_volumes_m3();
        let y_world = |idx: usize| hull.compartments[idx].water_surface_world_y(vols_free[idx], pose);
        assert!(
            libm::fabs(y_world(0) - y_world(1)) < 0.02,
            "world water levels did not equalize across bow/mid bulkhead: bow={}, mid={}",
            y_world(0),
            y_world(1)
        );

        // B: Level upright hull (fixed pose) equalizes all three equal compartments to exact 80 m^3.
        let mut sim_level = FloodSim::new(hull.clone()).unwrap();
        sim_level.set_compartment_volume_m3(0, 240.0).unwrap();
        let level_pose = Pose { position: DVec3::new(0.0, -2.0, 0.0), rotation: eng_core::DQuat::IDENTITY };
        for _ in 0..1200 {
            let m = sim_level.step_with_pose(0.2, level_pose, &water).unwrap();
            let mass_err = libm::fabs(m.total_flood_mass_kg - initial_mass);
            assert!(
                mass_err < 1e-12 * initial_mass.max(1.0),
                "level internal mass conservation violated at t={} s: err = {} kg",
                m.sim_time_s,
                mass_err
            );
        }
        let vols = sim_level.compartment_volumes_m3();
        for (i, &v) in vols.iter().enumerate() {
            assert!(
                libm::fabs(v - 80.0) < 0.05,
                "compartment {i} did not equalize to 80 m^3 on level hull: got {v:.4} m^3"
            );
        }
    }

    /// 9. Bilge pump matching breach inflow holds steady water level; overpowering pump drains dry.
    #[test]
    fn bilge_pump_steady_state_and_drain() {
        let mut hull = three_compartment_barge();
        let fixed_pose = Pose { position: DVec3::new(0.0, -2.0, 0.0), rotation: eng_core::DQuat::IDENTITY };
        let water = CalmWaterline::new(0.0);

        // Breach at y = 0.0 m, initial water depth = 1.0 m -> delta_h = 1.0 m.
        let cd = 0.62;
        let area = 0.05;
        let eq_rate = cd * area * libm::sqrt(2.0 * GRAVITY * 1.0);

        hull.pumps[0].compartment = 1;
        hull.pumps[0].max_rate_m3_s = eq_rate;
        hull.pumps[0].active = true;
        hull.pumps[0].power_fraction = 1.0;

        let mut sim = FloodSim::new(hull).unwrap();
        sim.set_compartment_volume_m3(1, 100.0).unwrap(); // depth = 1.0 m
        sim.add_breach(Breach {
            compartment: 1,
            local_pos: DVec3::new(0.0, 0.0, 0.0),
            area_m2: area,
            discharge_coeff: cd,
            plugged_fraction: 0.0,
        })
        .unwrap();

        for _ in 0..600 {
            sim.step_with_pose(0.1, fixed_pose, &water).unwrap();
        }
        let held_vol = sim.compartment_volumes_m3()[1];
        assert!(
            libm::fabs(held_vol - 100.0) < 1e-3,
            "pump matching inflow should hold 100 m^3 steady, got {held_vol:.6}"
        );

        // Now double pump rate -> drains the compartment.
        let mut hull2 = three_compartment_barge();
        hull2.pumps[0].compartment = 1;
        hull2.pumps[0].max_rate_m3_s = 2.0 * eq_rate;
        hull2.pumps[0].active = true;
        let mut sim2 = FloodSim::new(hull2).unwrap();
        sim2.set_compartment_volume_m3(1, 20.0).unwrap();
        sim2.add_breach(Breach {
            compartment: 1,
            local_pos: DVec3::new(0.0, 0.0, 0.0),
            area_m2: area,
            discharge_coeff: cd,
            plugged_fraction: 0.0,
        })
        .unwrap();

        // Net drain rate ~0.086 m^3/s -> ~233 s needed to drain 20 m^3; run 300 s.
        for _ in 0..3000 {
            sim2.step_with_pose(0.1, fixed_pose, &water).unwrap();
        }
        assert!(
            sim2.compartment_volumes_m3()[1] < 0.01,
            "overpowering bilge pump should drain compartment, remaining = {}",
            sim2.compartment_volumes_m3()[1]
        );
    }

    /// 10. Carpenter patch job progressively plugs breach and completely stops inflow.
    #[test]
    fn carpenter_patch_job_stops_inflow() {
        let hull = three_compartment_barge();
        let mut sim = FloodSim::new(hull).unwrap();
        let water = CalmWaterline::new(0.0);

        let bid = sim.add_breach(Breach::from_hole_radius(1, DVec3::new(-5.0, 0.5, 0.0), 0.15, 0.62).unwrap()).unwrap();
        sim.start_patch_job(PatchJob { breach_id: bid, plug_rate_per_s: 1.0 / 20.0, target_plugged_fraction: 1.0 })
            .unwrap();

        // Run 25 seconds (patch completes at 20 s).
        for _ in 0..250 {
            sim.step(0.1, &water).unwrap();
        }
        assert_eq!(sim.breaches()[&bid].plugged_fraction, 1.0);
        assert!(sim.patch_jobs().is_empty());

        let vol_after_patch = sim.compartment_volumes_m3()[1];
        assert!(vol_after_patch > 0.0, "water should have entered while patching");

        // Step another 30 seconds: zero further inflow.
        let m = sim.step(30.0, &water).unwrap();
        assert_eq!(m.breach_inflow_rate_m3_s, 0.0);
        assert!(
            libm::fabs(sim.compartment_volumes_m3()[1] - vol_after_patch) < 1e-12,
            "fully patched breach must admit zero water"
        );
    }

    /// 11. Progressive multi-compartment flooding causes realistic transition
    ///     Normal -> Listing -> Sinking -> Foundered.
    #[test]
    fn progressive_multi_compartment_flooding_transitions() {
        let mut hull = three_compartment_barge();
        hull.openings[0].open_fraction = 1.0;
        hull.openings[1].open_fraction = 1.0;
        let mut sim = FloodSim::new(hull).unwrap();
        let water = CalmWaterline::new(0.0);

        assert_eq!(sim.stability().status, VesselStatus::Normal);

        // Large bow breach below waterline.
        sim.add_breach(Breach {
            compartment: 0,
            local_pos: DVec3::new(0.0, 0.3, -15.0),
            area_m2: 0.45,
            discharge_coeff: 0.62,
            plugged_fraction: 0.0,
        })
        .unwrap();

        let mut seen = vec![sim.stability().status];
        for _ in 0..3000 {
            let m = sim.step(0.5, &water).unwrap();
            if *seen.last().unwrap() != m.status {
                seen.push(m.status);
            }
            if m.status == VesselStatus::Foundered {
                break;
            }
        }

        assert!(seen.contains(&VesselStatus::Normal), "seen: {seen:?}");
        assert!(seen.contains(&VesselStatus::Listing), "seen: {seen:?}");
        assert!(seen.contains(&VesselStatus::Sinking), "seen: {seen:?}");
        assert_eq!(
            *seen.last().unwrap(),
            VesselStatus::Foundered,
            "barge with open bulkheads must eventually founder; transitions = {seen:?}"
        );
    }

    /// 12. Severe off-center flooding on a tender hull drives heeling arm past GZ_max -> Capsizing.
    #[test]
    fn severe_off_center_flooding_capsizes_tender_hull() {
        let mut hull = three_compartment_barge();
        hull.lightship_cg_m.y = 5.4; // tender vessel: GM_T_0 ~ 0.90 m
        hull.compartments = vec![CompartmentSpec {
            name: "port_upper_tank".to_string(),
            min_m: DVec3::new(-5.0, 2.0, -10.0),
            max_m: DVec3::new(-1.0, 4.0, 10.0),
            permeability: 1.0,
        }];
        hull.openings.clear();
        hull.pumps.clear();

        let snap = evaluate_stability(&hull, &[120.0]).unwrap();
        assert!(
            snap.capsizing || matches!(snap.status, VesselStatus::Capsizing | VesselStatus::Foundered),
            "expected capsizing on tender hull with heavy high port floodwater, got {:?}",
            snap.status
        );
    }

    /// 13. Wave waterline closure modulates breach inflow dynamically (crest floods, trough drains/stops).
    #[test]
    fn wave_waterline_modulates_breach_inflow() {
        let hull = three_compartment_barge();
        let mut sim = FloodSim::new(hull).unwrap();
        // Breach right at calm waterline (local y = 1.5 m -> world y = 0.0 m).
        let fixed_pose = Pose { position: DVec3::new(0.0, -1.5, 0.0), rotation: eng_core::DQuat::IDENTITY };
        sim.add_breach(Breach {
            compartment: 1,
            local_pos: DVec3::new(-5.0, 1.5, 0.0),
            area_m2: 0.20,
            discharge_coeff: 0.62,
            plugged_fraction: 0.0,
        })
        .unwrap();

        // Wave crest (+1.0 m): breach submerged by 1.0 m -> positive inflow.
        let crest = |_p: DVec3| 1.0;
        let m_crest = sim.step_with_pose(0.1, fixed_pose, &crest).unwrap();
        assert!(m_crest.breach_inflow_rate_m3_s > 0.4);

        // Wave trough (-1.0 m): breach is 1.0 m above water -> zero inflow (water is below breach sill).
        let trough = |_p: DVec3| -1.0;
        let m_trough = sim.step_with_pose(0.1, fixed_pose, &trough).unwrap();
        assert_eq!(m_trough.breach_inflow_rate_m3_s, 0.0);
    }

    /// 14. Parallel-axis theorem check for added_mass_kg, CG offset, and added_inertia_kg_m2.
    #[test]
    fn added_mass_cg_and_inertia_delta_exact() {
        let hull = three_compartment_barge();
        let mut sim = FloodSim::new(hull.clone()).unwrap();
        let vol = 100.0; // bow compartment: 10 x 10, depth = 1.0 m, cg = (0, 0.5, -10)
        sim.set_compartment_volume_m3(0, vol).unwrap();
        let m = sim.step(0.0, &CalmWaterline::new(0.0)).unwrap();

        let m_w = vol * WATER_DENSITY;
        let m_0 = hull.lightship_mass_kg;
        let m_tot = m_0 + m_w;
        assert!(libm::fabs(m.added_mass_kg - m_w) < 1e-9);

        let cg_w = DVec3::new(0.0, 0.5, -10.0);
        let cg_tot = (m_0 * hull.lightship_cg_m + m_w * cg_w) / m_tot;
        assert!((m.local_cg_offset_m - (cg_tot - hull.lightship_cg_m)).length() < 1e-12);

        // Hand-compute parallel-axis inertia about cg_tot.
        let d0 = hull.lightship_cg_m - cg_tot;
        let dw = cg_w - cg_tot;
        let i_own = (m_w / 12.0) * DVec3::new(1.0 + 100.0, 100.0 + 100.0, 100.0 + 1.0);
        let i0_shift =
            m_0 * DVec3::new(d0.y * d0.y + d0.z * d0.z, d0.x * d0.x + d0.z * d0.z, d0.x * d0.x + d0.y * d0.y);
        let iw_shift =
            m_w * DVec3::new(dw.y * dw.y + dw.z * dw.z, dw.x * dw.x + dw.z * dw.z, dw.x * dw.x + dw.y * dw.y);
        let expected_delta = i_own + i0_shift + iw_shift;
        assert!(
            (m.added_inertia_kg_m2 - expected_delta).length() < 1e-6,
            "inertia delta mismatch: got {:?}, expected {:?}",
            m.added_inertia_kg_m2,
            expected_delta
        );
    }

    /// 15. RON round-trip serialization and comprehensive validation error paths.
    #[test]
    fn ron_round_trip_and_validation_rejects_bad_configs() {
        for preset in [three_compartment_barge(), frigate_hull_compartments()] {
            let ron_text = preset.to_ron().unwrap();
            let parsed = HullSpec::from_ron(&ron_text).unwrap();
            assert_eq!(parsed, preset);
        }

        // NaN mass
        let mut bad = three_compartment_barge();
        bad.lightship_mass_kg = f64::NAN;
        assert!(matches!(bad.validate(), Err(FloodError::NonFinite { .. })));

        // Infinite water density
        let mut bad = three_compartment_barge();
        bad.water_density_kg_m3 = f64::INFINITY;
        assert!(matches!(bad.validate(), Err(FloodError::NonFinite { .. })));

        // Out-of-range permeability
        let mut bad = three_compartment_barge();
        bad.compartments[0].permeability = 1.2;
        assert!(matches!(bad.validate(), Err(FloodError::OutOfRange { .. })));

        // Inverted compartment AABB
        let mut bad = three_compartment_barge();
        bad.compartments[0].max_m.y = bad.compartments[0].min_m.y;
        assert!(matches!(bad.validate(), Err(FloodError::InvalidGeometry { .. })));

        // Self-connected bulkhead opening
        let mut bad = three_compartment_barge();
        bad.openings[0].to = bad.openings[0].from;
        assert!(matches!(bad.validate(), Err(FloodError::SelfConnection { .. })));

        // Out-of-bounds opening compartment index
        let mut bad = three_compartment_barge();
        bad.openings[0].to = 99;
        assert!(matches!(bad.validate(), Err(FloodError::InvalidCompartment { .. })));

        // Invalid breach radius / unknown breach id
        assert!(Breach::from_hole_radius(0, DVec3::ZERO, -0.1, 0.62).is_err());
        let mut sim = FloodSim::new(three_compartment_barge()).unwrap();
        assert!(matches!(sim.set_breach_plugged(42, 0.5), Err(FloodError::UnknownBreach(42))));
        assert!(matches!(sim.step(-0.1, &CalmWaterline::default()), Err(FloodError::OutOfRange { .. })));
    }

    /// 16. Bit-exact cross-run determinism (`to_bits()`) on the 8-compartment frigate with
    ///     waves, multiple breaches, cross-flooding, bilge pumps, and carpenter patching.
    #[test]
    fn bit_exact_determinism_to_bits() {
        let run = || {
            let mut sim = FloodSim::new(frigate_hull_compartments()).unwrap();
            let b1 =
                sim.add_breach(Breach::from_hole_radius(1, DVec3::new(-3.7, 2.1, -18.5), 0.19, 0.62).unwrap()).unwrap();
            let _b2 =
                sim.add_breach(Breach::from_hole_radius(2, DVec3::new(-4.7, 2.4, -10.0), 0.14, 0.62).unwrap()).unwrap();
            sim.start_patch_job(PatchJob {
                breach_id: b1,
                plug_rate_per_s: 1.0 / 180.0,
                target_plugged_fraction: 0.90,
            })
            .unwrap();

            let mut last = None;
            for step in 0..1200 {
                let t = (step as f64) * DT;
                let wave = |p: DVec3| {
                    0.45 * libm::sin(2.0 * PI * (p.z / 38.0 - t / 6.5))
                        + 0.20 * libm::cos(2.0 * PI * (p.x / 22.0 + t / 4.2))
                };
                last = Some(sim.step(DT, &wave).unwrap());
            }
            (sim.vessel_state(), last.unwrap())
        };

        let (state_a, m_a) = run();
        let (state_b, m_b) = run();

        assert_eq!(state_a.compartment_volumes_m3.len(), state_b.compartment_volumes_m3.len());
        for (va, vb) in state_a.compartment_volumes_m3.iter().zip(state_b.compartment_volumes_m3.iter()) {
            assert_eq!(va.to_bits(), vb.to_bits());
        }
        assert_eq!(m_a.total_flood_mass_kg.to_bits(), m_b.total_flood_mass_kg.to_bits());
        assert_eq!(m_a.draft_m.to_bits(), m_b.draft_m.to_bits());
        assert_eq!(m_a.freeboard_m.to_bits(), m_b.freeboard_m.to_bits());
        assert_eq!(m_a.heel_rad.to_bits(), m_b.heel_rad.to_bits());
        assert_eq!(m_a.trim_rad.to_bits(), m_b.trim_rad.to_bits());
        assert_eq!(m_a.gm_t_eff_m.to_bits(), m_b.gm_t_eff_m.to_bits());
        assert_eq!(m_a.delta_gm_t_fs_m.to_bits(), m_b.delta_gm_t_fs_m.to_bits());
        assert_eq!(m_a.world_cg_offset_m.x.to_bits(), m_b.world_cg_offset_m.x.to_bits());
        assert_eq!(m_a.world_cg_offset_m.y.to_bits(), m_b.world_cg_offset_m.y.to_bits());
        assert_eq!(m_a.world_cg_offset_m.z.to_bits(), m_b.world_cg_offset_m.z.to_bits());
        assert_eq!(m_a.added_inertia_kg_m2.x.to_bits(), m_b.added_inertia_kg_m2.x.to_bits());
        assert_eq!(m_a.added_inertia_kg_m2.y.to_bits(), m_b.added_inertia_kg_m2.y.to_bits());
        assert_eq!(m_a.added_inertia_kg_m2.z.to_bits(), m_b.added_inertia_kg_m2.z.to_bits());
        assert_eq!(state_a.pose.position.x.to_bits(), state_b.pose.position.x.to_bits());
        assert_eq!(state_a.pose.position.y.to_bits(), state_b.pose.position.y.to_bits());
        assert_eq!(state_a.pose.position.z.to_bits(), state_b.pose.position.z.to_bits());
        assert_eq!(state_a.pose.rotation.x.to_bits(), state_b.pose.rotation.x.to_bits());
        assert_eq!(state_a.pose.rotation.y.to_bits(), state_b.pose.rotation.y.to_bits());
        assert_eq!(state_a.pose.rotation.z.to_bits(), state_b.pose.rotation.z.to_bits());
        assert_eq!(state_a.pose.rotation.w.to_bits(), state_b.pose.rotation.w.to_bits());
        assert_eq!(m_a.status, m_b.status);
    }
}
