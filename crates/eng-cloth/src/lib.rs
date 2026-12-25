//! Deterministic, Bevy-free XPBD cloth and rope solver (`eng-cloth`).
//!
//! Designed for both land and maritime scenes: sails, flags, rigging, mooring lines, capes,
//! banners, awnings, and tethers. Uses SI units (`m`, `kg`, `s`, `N`), right-handed Y-up
//! coordinates (`+Y` up, `-Z` north), `f64` / `glam::DVec3`, and pure-Rust `libm` math for
//! bit-for-bit cross-platform determinism.

mod cloth;
mod collider;
mod error;
mod material;
mod rope;
mod wind;

pub use cloth::{ClothBody, ClothTearEvent};
pub use collider::{Collider, Contact};
pub use error::ClothError;
pub use material::{ClothMaterial, RopeMaterial};
pub use rope::{DEFAULT_GRAVITY, RopeBody, RopeSnapEvent};
pub use wind::{EnvWind, STANDARD_AIR_DENSITY_KG_M3, UniformWind, WindField};

#[cfg(test)]
mod tests {
    use super::*;
    use eng_env::{Climate, Conditions, Environment, Surface};
    use glam::DVec3;

    /// Solves the textbook catenary parameter `a` for a hanging rope of total length `L`
    /// suspended between two level pins separated by horizontal span `S < L`:
    /// `2 * a * sinh(S / (2 * a)) = L`.
    fn solve_catenary_a(span: f64, length: f64) -> f64 {
        let mut lo = 1e-4;
        let mut hi = 1e4;
        for _ in 0..100 {
            let mid = 0.5 * (lo + hi);
            let lhs = 2.0 * mid * libm::sinh(0.5 * span / mid);
            if lhs > length {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }

    #[test]
    fn catenary_sag_matches_analytical_hyperbolic_cosine() {
        // 12 m inextensible-like rope hung between two pins 10 m apart at y = 5 m.
        let length = 12.0;
        let span = 10.0;
        let pin_y = 5.0;
        let mut mat = RopeMaterial::hemp_rope();
        mat.axial_rigidity_n = 5.0e7; // very stiff so length stays ~12 m for pure catenary check
        mat.bend_compliance = 0.0;
        mat.damping = 2.5;
        mat.breaking_load_n = None;

        let segments = 40;
        let mut rope = RopeBody::line(DVec3::new(0.0, pin_y, 0.0), DVec3::new(length, pin_y, 0.0), segments, mat)
            .expect("valid rope");
        rope.set_substeps(16).unwrap();
        rope.set_pin(0, DVec3::new(-0.5 * span, pin_y, 0.0));
        rope.set_pin(segments, DVec3::new(0.5 * span, pin_y, 0.0));

        // Pre-shape slightly below pins so it settles smoothly without initial compression snap.
        for step in 0..900 {
            let _ = step;
            rope.step(1.0 / 60.0, &UniformWind::CALM, &[], None).unwrap();
        }

        let a = solve_catenary_a(span, length);
        let analytical_sag = a * (libm::cosh(0.5 * span / a) - 1.0);
        let mid_y = rope.positions()[segments / 2].y;
        let measured_sag = pin_y - mid_y;
        let rel_err = libm::fabs(measured_sag - analytical_sag) / analytical_sag;
        assert!(
            rel_err < 0.015,
            "catenary sag mismatch: measured={measured_sag:.4} m, analytical={analytical_sag:.4} m (err={:.2}%)",
            rel_err * 100.0
        );

        // Also check horizontal tension H = w * a and end tension T_end = w * (a + sag).
        let w = rope.material().linear_density_kg_m * 9.80665;
        let analytical_end_t = w * (a + analytical_sag);
        let measured_end_t = rope.segment_tension_n(0);
        let t_err = libm::fabs(measured_end_t - analytical_end_t) / analytical_end_t;
        assert!(
            t_err < 0.05,
            "catenary end tension mismatch: measured={measured_end_t:.2} N, analytical={analytical_end_t:.2} N"
        );
    }

    #[test]
    fn hookes_law_axial_elongation_matches_theory() {
        // Weightless elastic rope of length L = 10 m, EA = 20_000 N, pulled by F = 1_000 N.
        // Textbook elongation: dL = F * L / EA = 0.50 m.
        let mut mat = RopeMaterial::hemp_rope();
        mat.axial_rigidity_n = 20_000.0;
        mat.bend_compliance = 0.0;
        mat.damping = 4.0;
        mat.breaking_load_n = None;

        let segments = 20;
        let mut rope =
            RopeBody::line(DVec3::new(0.0, 10.0, 0.0), DVec3::new(0.0, 0.0, 0.0), segments, mat).expect("valid rope");
        rope.set_gravity(DVec3::ZERO);
        rope.set_substeps(20).unwrap();
        rope.set_pin(0, DVec3::new(0.0, 10.0, 0.0));

        let mut ext = vec![DVec3::ZERO; segments + 1];
        ext[segments] = DVec3::new(0.0, -1_000.0, 0.0);

        for _ in 0..600 {
            rope.step(1.0 / 60.0, &UniformWind::CALM, &[], Some(&ext)).unwrap();
        }

        let expected_dl = 1_000.0 * 10.0 / 20_000.0; // 0.50 m
        let measured_dl = rope.current_length() - 10.0;
        let rel_err = libm::fabs(measured_dl - expected_dl) / expected_dl;
        assert!(
            rel_err < 0.01,
            "Hooke's law elongation mismatch: measured={measured_dl:.4} m, expected={expected_dl:.4} m"
        );
        let end_t = rope.segment_tension_n(segments - 1);
        assert!(libm::fabs(end_t - 1_000.0) / 1_000.0 < 0.02, "expected ~1000 N tension, got {end_t:.2} N");
    }

    #[test]
    fn normal_wind_drag_matches_flat_plate_equation() {
        // Rigidly pinned 4 m x 3 m flat sail (area = 12 m^2) facing a 15 m/s headwind along +Z.
        // Textbook drag: F = 0.5 * rho * A * C_d * v^2.
        let mat = ClothMaterial::sail_canvas();
        let cd = mat.drag_coeff;
        let mut cloth =
            ClothBody::grid(4.0, 3.0, 8, 6, DVec3::new(-2.0, 3.0, 0.0), DVec3::X, -DVec3::Y, mat).expect("valid grid");
        for i in 0..cloth.vertex_count() {
            let p = cloth.positions()[i];
            cloth.set_pin(i, p);
        }

        let wind = UniformWind::new(DVec3::new(0.0, 0.0, 15.0));
        cloth.step(1.0 / 60.0, &wind, &[]).unwrap();

        let expected_fz = 0.5 * STANDARD_AIR_DENSITY_KG_M3 * 12.0 * cd * 15.0 * 15.0;
        let measured = cloth.last_aero_force_n();
        let rel_err = libm::fabs(measured.z - expected_fz) / expected_fz;
        assert!(
            rel_err < 1e-6 && libm::fabs(measured.x) < 1e-6 && libm::fabs(measured.y) < 1e-6,
            "flat-plate drag mismatch: measured={measured:?}, expected_z={expected_fz:.3}"
        );
    }

    #[test]
    fn angled_sail_generates_both_lift_and_drag() {
        // 4 m x 3 m sail angled at 30 deg to wind along +Z -> plane vector (sin 30, 0, cos 30),
        // oriented normal into wind = (-cos 30, 0, sin 30).
        // Textbook thin-plate lift: C_l = lift_coeff * sin(2 * 30 deg) = lift_coeff * sqrt(3)/2.
        let mat = ClothMaterial::sail_canvas();
        let cl = mat.lift_coeff;
        let cd = mat.drag_coeff;
        let angle = 30.0_f64.to_radians();
        let right = DVec3::new(libm::sin(angle), 0.0, libm::cos(angle));
        let mut cloth = ClothBody::grid(4.0, 3.0, 4, 3, DVec3::ZERO, right, -DVec3::Y, mat).expect("valid angled sail");
        for i in 0..cloth.vertex_count() {
            let p = cloth.positions()[i];
            cloth.set_pin(i, p);
        }

        let wind = UniformWind::new(DVec3::new(0.0, 0.0, 10.0));
        cloth.step(1.0 / 60.0, &wind, &[]).unwrap();

        let q = 0.5 * STANDARD_AIR_DENSITY_KG_M3 * 12.0 * 100.0;
        let expected_lift_mag = q * cl * libm::sin(2.0 * angle);
        let expected_drag_mag = q * cd * libm::sin(angle) * libm::sin(angle);
        // Oriented normal pointing into +Z wind is (-cos(30), 0, sin(30)); lift is perpendicular to +Z along -X.
        let measured = cloth.last_aero_force_n();
        let expected_x = -expected_drag_mag * libm::cos(angle) - expected_lift_mag;
        let expected_z = expected_drag_mag * libm::sin(angle);
        assert!(
            libm::fabs(measured.x - expected_x) < 1e-4 && libm::fabs(measured.z - expected_z) < 1e-4,
            "angled sail aero mismatch: measured={measured:?}, expected=({expected_x:.3}, 0, {expected_z:.3})"
        );
    }

    fn steady_climate(surface: Surface, wind_speed_10m: f64, wind_heading_deg: f64) -> Climate {
        Climate {
            surface,
            changes: eng_env::Changes::default(),
            timeline: vec![Conditions {
                hour: 0.0,
                wind_speed_10m,
                wind_heading_deg,
                gustiness: 1.0,
                cloud_cover: 0.4,
                rain_mm_h: 0.0,
                clear_visibility_m: 20_000.0,
                temperature_c: 15.0,
                humidity: 0.65,
            }],
        }
    }

    #[test]
    fn gale_wind_sail_never_penetrates_mast_capsule() {
        // 6 m x 4 m canvas sail pinned along top yard, blown by 22 m/s eng-env gale into a vertical mast.
        let env = Environment::new(steady_climate(Surface::Sea, 22.0, 180.0), 42).expect("valid climate");
        let mat = ClothMaterial::sail_canvas();
        let cols = 12;
        let rows = 8;
        let mut sail = ClothBody::grid(6.0, 4.0, cols, rows, DVec3::new(-3.0, 12.0, -0.4), DVec3::X, -DVec3::Y, mat)
            .expect("valid sail");
        for c in 0..=cols {
            let p = sail.positions()[c];
            sail.set_pin(c, p);
        }

        // Mast capsule directly downwind of the sail at z = +0.25 m, radius 0.25 m.
        let mast = Collider::Capsule {
            a: DVec3::new(0.0, 0.0, 0.25),
            b: DVec3::new(0.0, 20.0, 0.25),
            radius: 0.25,
            friction: 0.35,
        };
        let colliders = [mast];

        let mut worst_clearance = f64::INFINITY;
        for step in 0..240 {
            let moment = env.at(step as f64 / 60.0);
            let wind = EnvWind::new(&moment, 0.0);
            sail.step(1.0 / 60.0, &wind, &colliders).unwrap();
            let clearance = sail.min_collider_clearance(&colliders);
            if clearance < worst_clearance {
                worst_clearance = clearance;
            }
        }

        assert!(worst_clearance >= -1e-9, "cloth penetrated mast capsule: worst clearance = {worst_clearance:.6} m");
        // Verify the sail actually billowed into the wind (+Z).
        let center_z = sail.positions()[(rows / 2) * (cols + 1) + (cols / 2)].z;
        assert!(center_z > 0.2, "sail did not billow downwind: center_z = {center_z:.3} m");
    }

    #[test]
    fn wetness_increases_mass_and_reduces_wind_deflection() {
        let make_flag = |wetness: f64| {
            let mut flag = ClothBody::grid(
                2.0,
                1.2,
                8,
                5,
                DVec3::new(0.0, 5.0, 0.0),
                DVec3::X,
                -DVec3::Y,
                ClothMaterial::wool_cape(),
            )
            .unwrap();
            // Pin top shoulder edge like a hanging cape/curtain; +Z wind lifts dry cloth higher than wet cloth.
            for c in 0..=8 {
                let p = flag.positions()[c];
                flag.set_pin(c, p);
            }
            flag.set_wetness(wetness);
            // Moderate breeze lifts the dry wool cape noticeably higher than the heavy soaked cape.
            let wind = UniformWind::new(DVec3::new(0.0, 0.0, 4.5));
            for _ in 0..300 {
                flag.step(1.0 / 60.0, &wind, &[]).unwrap();
            }
            flag
        };

        let dry = make_flag(0.0);
        let wet = make_flag(1.0);

        assert!(wet.total_mass_kg() > dry.total_mass_kg() * 1.8);
        let avg_y = |c: &ClothBody| c.positions().iter().map(|p| p.y).sum::<f64>() / (c.vertex_count() as f64);
        assert!(
            avg_y(&wet) < avg_y(&dry) - 0.05,
            "wet cloth should sag lower than dry cloth: wet_y={:.3}, dry_y={:.3}",
            avg_y(&wet),
            avg_y(&dry)
        );
    }

    #[test]
    fn rope_snaps_above_breaking_load_and_holds_below() {
        let mut mat = RopeMaterial::hemp_rope();
        mat.breaking_load_n = Some(500.0);
        mat.damping = 4.0;

        // Quasi-static safe load ramped smoothly to 300 N (< 500 N) -> must hold.
        let mut safe_rope =
            RopeBody::line(DVec3::new(0.0, 5.0, 0.0), DVec3::new(0.0, 0.0, 0.0), 10, mat.clone()).unwrap();
        safe_rope.set_gravity(DVec3::ZERO);
        safe_rope.set_pin(0, DVec3::new(0.0, 5.0, 0.0));
        let mut load = vec![DVec3::ZERO; 11];
        for step in 0..180 {
            let ramp = ((step + 1) as f64 / 120.0).min(1.0);
            load[10] = DVec3::new(0.0, -300.0 * ramp, 0.0);
            safe_rope.step(1.0 / 60.0, &UniformWind::CALM, &[], Some(&load)).unwrap();
        }
        assert!(safe_rope.snaps().is_empty(), "rope snapped below breaking load");

        // Overload ramped to 900 N (> 500 N) -> must snap cleanly.
        let mut broken_rope = RopeBody::line(DVec3::new(0.0, 5.0, 0.0), DVec3::new(0.0, 0.0, 0.0), 10, mat).unwrap();
        broken_rope.set_gravity(DVec3::ZERO);
        broken_rope.set_pin(0, DVec3::new(0.0, 5.0, 0.0));
        for step in 0..180 {
            let ramp = ((step + 1) as f64 / 120.0).min(1.0);
            load[10] = DVec3::new(0.0, -900.0 * ramp, 0.0);
            broken_rope.step(1.0 / 60.0, &UniformWind::CALM, &[], Some(&load)).unwrap();
        }
        assert!(!broken_rope.snaps().is_empty(), "rope failed to snap above breaking load");
    }

    #[test]
    fn cloth_tears_under_extreme_overpressure() {
        let mut mat = ClothMaterial::silk_banner();
        mat.breaking_strength_n_m = Some(60.0); // weak worn silk for fast tear test
        let mut cloth = ClothBody::grid(2.0, 2.0, 6, 6, DVec3::new(-1.0, 3.0, 0.0), DVec3::X, -DVec3::Y, mat).unwrap();
        // Pin all four corners so wind builds high membrane tension.
        for idx in [0, 6, 42, 48] {
            let p = cloth.positions()[idx];
            cloth.set_pin(idx, p);
        }
        let hurricane = UniformWind::new(DVec3::new(0.0, 0.0, 40.0));
        for _ in 0..120 {
            cloth.step(1.0 / 60.0, &hurricane, &[]).unwrap();
        }
        assert!(cloth.torn_edge_count() > 0 && !cloth.tears().is_empty(), "cloth should tear in 40 m/s wind");
        assert!(cloth.active_triangles().len() < 72, "torn triangles should be detached");
    }

    #[test]
    fn bit_exact_determinism_across_independent_runs() {
        let run = || {
            let env = Environment::new(steady_climate(Surface::Land { roughness_m: 0.1 }, 14.0, 90.0), 99).unwrap();
            let mut cloth = ClothBody::grid(
                3.0,
                2.0,
                6,
                4,
                DVec3::new(0.0, 4.0, 0.0),
                DVec3::X,
                -DVec3::Y,
                ClothMaterial::wool_cape(),
            )
            .unwrap();
            for c in 0..=6 {
                let p = cloth.positions()[c];
                cloth.set_pin(c, p);
            }
            let post = [Collider::Cylinder {
                a: DVec3::new(1.5, 0.0, -0.3),
                b: DVec3::new(1.5, 5.0, -0.3),
                radius: 0.2,
                friction: 0.4,
            }];
            for step in 0..90 {
                let m = env.at(step as f64 / 60.0);
                let w = EnvWind::new(&m, 0.0);
                cloth.step(1.0 / 60.0, &w, &post).unwrap();
            }
            cloth.positions().to_vec()
        };

        let a = run();
        let b = run();
        for (pa, pb) in a.iter().zip(b.iter()) {
            assert_eq!(pa.x.to_bits(), pb.x.to_bits());
            assert_eq!(pa.y.to_bits(), pb.y.to_bits());
            assert_eq!(pa.z.to_bits(), pb.z.to_bits());
        }
    }

    #[test]
    fn ron_round_trip_and_validation() {
        let sail = ClothMaterial::sail_canvas();
        let text = ron::to_string(&sail).unwrap();
        let parsed = ClothMaterial::from_ron(&text).unwrap();
        assert_eq!(sail, parsed);

        let mut bad = sail;
        bad.areal_density_kg_m2 = -1.0;
        assert!(bad.validate().is_err());

        let rope = RopeMaterial::steel_cable();
        let r_text = ron::to_string(&rope).unwrap();
        assert_eq!(rope, RopeMaterial::from_ron(&r_text).unwrap());
    }
}
