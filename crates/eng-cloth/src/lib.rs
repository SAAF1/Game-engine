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

    #[test]
    fn triangular_jib_staysail_from_mesh_billows_and_generates_thrust() {
        // Subdivided triangular jib/staysail built with ClothBody::from_mesh (non-grid topology)
        // and pinned only at its three corners: tack, clew, and head.
        let subdivs: usize = 6;
        let tack = DVec3::new(0.0, 2.0, 0.0);
        let clew = DVec3::new(-1.2, 2.5, 5.0); // sheeted slightly to port (-X)
        let head = DVec3::new(0.0, 10.0, 2.5); // raked forestay

        let mut row_offsets = Vec::with_capacity(subdivs + 1);
        let mut positions = Vec::new();
        for r in 0..=subdivs {
            row_offsets.push(positions.len());
            let v = (r as f64) / (subdivs as f64);
            let cols_in_row = subdivs - r;
            for c in 0..=cols_in_row {
                let u = (c as f64) / (subdivs as f64);
                let w = 1.0 - u - v;
                positions.push(tack * w + clew * u + head * v);
            }
        }
        let idx = |r: usize, c: usize| -> usize { row_offsets[r] + c };

        let mut triangles = Vec::new();
        for r in 0..subdivs {
            let cols_in_row = subdivs - r;
            for c in 0..cols_in_row {
                triangles.push([idx(r, c), idx(r, c + 1), idx(r + 1, c)]);
                if c + 1 < cols_in_row {
                    triangles.push([idx(r, c + 1), idx(r + 1, c + 1), idx(r + 1, c)]);
                }
            }
        }
        assert_eq!(positions.len(), (subdivs + 1) * (subdivs + 2) / 2);
        assert_eq!(triangles.len(), subdivs * subdivs);

        // Initial flat plane normal (outward to port/leeward) for measuring billowing depth.
        let plane_n = (clew - tack).cross(head - tack).normalize();
        let center_idx = idx(2, 2);
        let center_initial = positions[center_idx];

        let mut jib = ClothBody::from_mesh(positions, triangles, ClothMaterial::sail_canvas()).expect("valid jib mesh");
        for corner in [idx(0, 0), idx(0, subdivs), idx(subdivs, 0)] {
            let p = jib.positions()[corner];
            jib.set_pin(corner, p);
        }

        // Apparent wind from starboard bow (~45 deg off -Z, speed ~11.3 m/s).
        let wind = UniformWind::new(DVec3::new(-8.0, 0.0, 8.0));
        for _ in 0..240 {
            jib.step(1.0 / 60.0, &wind, &[]).unwrap();
        }

        for &p in jib.positions() {
            assert!(p.is_finite(), "non-finite jib vertex position: {p:?}");
        }
        for &v in jib.velocities() {
            assert!(v.is_finite(), "non-finite jib vertex velocity: {v:?}");
        }
        assert_eq!(jib.torn_edge_count(), 0, "canvas jib should not tear in 11.3 m/s breeze");

        let billow_depth = libm::fabs((jib.positions()[center_idx] - center_initial).dot(plane_n));
        assert!(billow_depth > 0.15, "jib failed to billow out of plane: depth = {billow_depth:.4} m");

        let aero = jib.last_aero_force_n();
        assert!(aero.length() > 200.0, "expected substantial aero force on jib, got {aero:?}");
        assert!(aero.z < -50.0, "sheeted jib in close-reach wind should generate forward (-Z) thrust, got {aero:?}");
    }

    #[test]
    fn dynamic_moving_pin_yard_rotation_tracks_smoothly_around_mast() {
        // Square sail pinned along a top yard that rotates smoothly by 30 deg over 2 seconds
        // around a vertical mast capsule while blown by live eng-env sea wind.
        let env = Environment::new(steady_climate(Surface::Sea, 14.0, 180.0), 17).expect("valid climate");
        let cols = 10;
        let rows = 8;
        let width = 6.0;
        let height = 4.0;
        let yard_y = 12.0;
        let yard_z_offset = -0.55;
        let mut sail = ClothBody::grid(
            width,
            height,
            cols,
            rows,
            DVec3::new(-0.5 * width, yard_y, yard_z_offset),
            DVec3::X,
            -DVec3::Y,
            ClothMaterial::sail_canvas(),
        )
        .expect("valid square sail");

        let rest_top_offsets: Vec<DVec3> =
            (0..=cols).map(|c| sail.positions()[c] - DVec3::new(0.0, yard_y, 0.0)).collect();
        for c in 0..=cols {
            let p = sail.positions()[c];
            sail.set_pin(c, p);
        }

        let mast = [Collider::Capsule {
            a: DVec3::new(0.0, 0.0, 0.0),
            b: DVec3::new(0.0, 20.0, 0.0),
            radius: 0.25,
            friction: 0.35,
        }];

        let target_rad = 30.0_f64.to_radians();
        let rotate_steps = 120usize; // 2.0 s at 60 Hz
        let hold_steps = 60usize; // 1.0 s settle
        let mut worst_clearance = f64::INFINITY;
        let mut peak_speed = 0.0_f64;

        for step in 0..(rotate_steps + hold_steps) {
            let u = ((step + 1) as f64 / (rotate_steps as f64)).min(1.0);
            // Smooth C^1 cosine ramp from 0 to 30 deg around +Y (mast axis).
            let theta = target_rad * 0.5 * (1.0 - libm::cos(std::f64::consts::PI * u));
            let cos_t = libm::cos(theta);
            let sin_t = libm::sin(theta);

            for (c, &rel) in rest_top_offsets.iter().enumerate() {
                let rotated = DVec3::new(rel.x * cos_t + rel.z * sin_t, yard_y, -rel.x * sin_t + rel.z * cos_t);
                sail.set_pin(c, rotated);
            }

            let moment = env.at(step as f64 / 60.0);
            let wind = EnvWind::new(&moment, 0.0);
            sail.step(1.0 / 60.0, &wind, &mast).unwrap();

            worst_clearance = worst_clearance.min(sail.min_collider_clearance(&mast));
            for (&p, &v) in sail.positions().iter().zip(sail.velocities().iter()) {
                assert!(p.is_finite() && v.is_finite(), "non-finite state during yard rotation at step {step}");
                peak_speed = peak_speed.max(v.length());
            }
        }

        assert!(worst_clearance >= -1e-9, "sail penetrated mast during yard rotation: {worst_clearance:.6} m");
        assert!(peak_speed < 35.0, "explosive velocity spike during yard rotation: peak = {peak_speed:.2} m/s");
        assert_eq!(sail.torn_edge_count(), 0, "sail should not tear during smooth 30 deg yard rotation");

        // Verify all horizontal and vertical structural edge lengths stayed near rest length.
        let stride = cols + 1;
        let dx_rest = width / (cols as f64);
        let dy_rest = height / (rows as f64);
        let pos = sail.positions();
        for r in 0..=rows {
            for c in 0..cols {
                let len = (pos[r * stride + c + 1] - pos[r * stride + c]).length();
                assert!(
                    (0.80 * dx_rest..=1.15 * dx_rest).contains(&len),
                    "horizontal edge ({r},{c}) distorted: {len:.4} m vs rest {dx_rest:.4} m"
                );
            }
        }
        for r in 0..rows {
            for c in 0..=cols {
                let len = (pos[(r + 1) * stride + c] - pos[r * stride + c]).length();
                assert!(
                    (0.80 * dy_rest..=1.15 * dy_rest).contains(&len),
                    "vertical edge ({r},{c}) distorted: {len:.4} m vs rest {dy_rest:.4} m"
                );
            }
        }

        // Bottom clew-to-clew chord should track the yard's 30 deg rotation around +Y.
        let foot_vec = pos[rows * stride + cols] - pos[rows * stride];
        let foot_yaw_deg = libm::atan2(-foot_vec.z, foot_vec.x).to_degrees();
        assert!(
            (15.0..=45.0).contains(&foot_yaw_deg),
            "sail foot did not track 30 deg yard rotation: yaw = {foot_yaw_deg:.2} deg"
        );
    }

    #[test]
    fn plane_collider_draping_and_coulomb_friction() {
        let simulate_on_deck = |friction: f64| {
            let deck = [Collider::Plane { point: DVec3::ZERO, normal: DVec3::Y, friction }];
            let mut cloth = ClothBody::grid(
                2.0,
                2.0,
                8,
                8,
                DVec3::new(-1.0, 0.8, -1.0),
                DVec3::X,
                DVec3::Z,
                ClothMaterial::wool_cape(),
            )
            .unwrap();
            let mut worst_clearance = f64::INFINITY;
            // Drop onto horizontal deck under calm air.
            for _ in 0..150 {
                cloth.step(1.0 / 60.0, &UniformWind::CALM, &deck).unwrap();
                worst_clearance = worst_clearance.min(cloth.min_collider_clearance(&deck));
            }
            let settled_x = cloth.positions().iter().map(|p| p.x).sum::<f64>() / (cloth.vertex_count() as f64);
            let settled_max_y = cloth.positions().iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);

            // Push along +X using a mild tilted plane (20 deg slope) so gravity drives tangential sliding.
            let slope_angle = 20.0_f64.to_radians();
            let sloped_gravity = DVec3::new(9.80665 * libm::sin(slope_angle), -9.80665 * libm::cos(slope_angle), 0.0);
            cloth.set_gravity(sloped_gravity);
            for _ in 0..90 {
                cloth.step(1.0 / 60.0, &UniformWind::CALM, &deck).unwrap();
                worst_clearance = worst_clearance.min(cloth.min_collider_clearance(&deck));
            }
            let final_x = cloth.positions().iter().map(|p| p.x).sum::<f64>() / (cloth.vertex_count() as f64);
            (worst_clearance, settled_max_y, final_x - settled_x)
        };

        let (clear_smooth, max_y_smooth, slide_smooth) = simulate_on_deck(0.0);
        let (clear_rough, max_y_rough, slide_rough) = simulate_on_deck(0.8);

        assert!(clear_smooth >= -1e-9 && clear_rough >= -1e-9, "cloth penetrated deck plane");
        assert!(max_y_smooth < 0.05 && max_y_rough < 0.05, "cloth did not settle on deck");
        assert!(
            slide_smooth > 1.5 && slide_rough < 0.25 && slide_smooth > slide_rough * 5.0,
            "Coulomb friction failed on plane: smooth_slide={slide_smooth:.3} m, rough_slide={slide_rough:.3} m"
        );
    }

    #[test]
    fn sphere_collider_draping_with_zero_penetration() {
        let sphere = [Collider::Sphere { center: DVec3::new(0.0, 0.5, 0.0), radius: 0.5, friction: 0.45 }];
        let cols = 12;
        let rows = 12;
        let mut cloth = ClothBody::grid(
            2.0,
            2.0,
            cols,
            rows,
            DVec3::new(-1.0, 1.15, -1.0),
            DVec3::X,
            DVec3::Z,
            ClothMaterial::wool_cape(),
        )
        .unwrap();

        let mut worst_clearance = f64::INFINITY;
        for _ in 0..240 {
            cloth.step(1.0 / 60.0, &UniformWind::CALM, &sphere).unwrap();
            worst_clearance = worst_clearance.min(cloth.min_collider_clearance(&sphere));
        }

        assert!(worst_clearance >= -1e-9, "cloth penetrated sphere dome: clearance = {worst_clearance:.6} m");
        let stride = cols + 1;
        let center_y = cloth.positions()[(rows / 2) * stride + (cols / 2)].y;
        let thickness = cloth.material().thickness_m;
        assert!(
            center_y >= 1.0 + thickness - 1e-4 && center_y < 1.05,
            "cloth center should rest atop sphere apex (1.0 + {thickness}): got y = {center_y:.4} m"
        );
        for corner in [0, cols, rows * stride, rows * stride + cols] {
            let cy = cloth.positions()[corner].y;
            assert!(cy < 0.55, "cloth corner {corner} did not drape below sphere equator: y = {cy:.4} m");
        }
    }

    #[test]
    fn cylinder_collider_cap_and_side_clearance() {
        let cyl = Collider::Cylinder {
            a: DVec3::new(0.0, 0.0, 0.0),
            b: DVec3::new(0.0, 1.2, 0.0),
            radius: 0.4,
            friction: 0.4,
        };

        // 1. Direct analytical SDF verification across cap, side, rim, and interior Voronoi regions.
        let top_cap = cyl.query(DVec3::new(0.1, 1.5, 0.0));
        assert!(libm::fabs(top_cap.signed_distance - 0.3) < 1e-12 && (top_cap.normal - DVec3::Y).length() < 1e-12);

        let bottom_cap = cyl.query(DVec3::new(0.0, -0.25, 0.1));
        assert!(
            libm::fabs(bottom_cap.signed_distance - 0.25) < 1e-12 && (bottom_cap.normal + DVec3::Y).length() < 1e-12
        );

        let side_out = cyl.query(DVec3::new(0.7, 0.6, 0.0));
        assert!(libm::fabs(side_out.signed_distance - 0.3) < 1e-12 && (side_out.normal - DVec3::X).length() < 1e-12);

        let rim_out = cyl.query(DVec3::new(0.7, 1.6, 0.0));
        assert!(libm::fabs(rim_out.signed_distance - 0.5) < 1e-12); // 3-4-5 right triangle (dr=0.3, dz=0.4)

        let inside_side = cyl.query(DVec3::new(0.35, 0.6, 0.0));
        assert!(
            libm::fabs(inside_side.signed_distance + 0.05) < 1e-12 && (inside_side.normal - DVec3::X).length() < 1e-12
        );

        let inside_top = cyl.query(DVec3::new(0.1, 1.15, 0.0));
        assert!(
            libm::fabs(inside_top.signed_distance + 0.05) < 1e-12 && (inside_top.normal - DVec3::Y).length() < 1e-12
        );

        // 2. Dynamic cloth draping over the flat top cap and down the cylindrical side wall.
        let cols = 12;
        let rows = 12;
        let mut cloth = ClothBody::grid(
            2.0,
            2.0,
            cols,
            rows,
            DVec3::new(-1.0, 1.35, -1.0),
            DVec3::X,
            DVec3::Z,
            ClothMaterial::wool_cape(),
        )
        .unwrap();

        let colliders = [cyl];
        let breeze = UniformWind::new(DVec3::new(2.0, 0.0, 0.0));
        let mut worst_clearance = f64::INFINITY;
        for _ in 0..240 {
            cloth.step(1.0 / 60.0, &breeze, &colliders).unwrap();
            worst_clearance = worst_clearance.min(cloth.min_collider_clearance(&colliders));
        }

        assert!(worst_clearance >= -1e-9, "cloth penetrated cylinder cap/side: clearance = {worst_clearance:.6} m");
        let stride = cols + 1;
        let center_y = cloth.positions()[(rows / 2) * stride + (cols / 2)].y;
        assert!(
            center_y >= 1.2 + cloth.material().thickness_m - 1e-4,
            "cloth center fell through cylinder top cap: y = {center_y:.4} m"
        );
        let min_y = cloth.positions().iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        assert!(min_y < 0.85, "cloth edges did not drape down cylinder side wall: min_y = {min_y:.4} m");
    }

    #[test]
    fn rope_draped_over_spar_cylinder_and_capsule_transfers_load() {
        let run_over_spar = |spar: Collider| {
            let mut mat = RopeMaterial::hemp_rope();
            mat.axial_rigidity_n = 2.0e6;
            mat.bend_compliance = 0.0;
            mat.damping = 3.0;
            mat.breaking_load_n = None;

            let segments = 40;
            let mut rope =
                RopeBody::line(DVec3::new(0.0, 5.4, -5.0), DVec3::new(0.0, 5.4, 5.0), segments, mat).unwrap();
            rope.set_substeps(16).unwrap();

            let colliders = [spar];
            let mut ext = vec![DVec3::ZERO; segments + 1];
            let mut worst_clearance = f64::INFINITY;

            for step in 0..420 {
                let ramp = ((step + 1) as f64 / 60.0).min(1.0);
                // Smoothly pull node 0 down to anchor on the -Z side of the horizontal spar.
                let pin_pos = DVec3::new(0.0, 5.4 - 2.4 * ramp, -5.0 + 2.5 * ramp);
                rope.set_pin(0, pin_pos);
                ext[segments] = DVec3::new(0.0, -250.0 * ramp, 0.0);

                rope.step(1.0 / 60.0, &UniformWind::CALM, &colliders, Some(&ext)).unwrap();
                worst_clearance = worst_clearance.min(rope.min_collider_clearance(&colliders));
            }

            let max_y = rope.positions().iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
            let free_end_y = rope.positions()[segments].y;
            let hold_tension = rope.segment_tension_n(0);
            let load_tension = rope.segment_tension_n(segments - 1);
            (worst_clearance, max_y, free_end_y, hold_tension, load_tension)
        };

        let smooth_cyl = Collider::Cylinder {
            a: DVec3::new(-2.0, 5.0, 0.0),
            b: DVec3::new(2.0, 5.0, 0.0),
            radius: 0.25,
            friction: 0.0,
        };
        let rough_cyl = Collider::Cylinder {
            a: DVec3::new(-2.0, 5.0, 0.0),
            b: DVec3::new(2.0, 5.0, 0.0),
            radius: 0.25,
            friction: 0.35,
        };
        let smooth_cap = Collider::Capsule {
            a: DVec3::new(-2.0, 5.0, 0.0),
            b: DVec3::new(2.0, 5.0, 0.0),
            radius: 0.25,
            friction: 0.0,
        };

        let (c_cyl, max_y_cyl, end_y_cyl, t_hold_cyl, t_load_cyl) = run_over_spar(smooth_cyl);
        let (c_rough, _, _, t_hold_rough, _) = run_over_spar(rough_cyl);
        let (c_cap, max_y_cap, end_y_cap, t_hold_cap, t_load_cap) = run_over_spar(smooth_cap);

        assert!(c_cyl >= -1e-9, "rope penetrated cylinder spar: clearance = {c_cyl:.6} m");
        assert!(c_rough >= -1e-9, "rope penetrated rough cylinder spar: clearance = {c_rough:.6} m");
        assert!(c_cap >= -1e-9, "rope penetrated capsule spar: clearance = {c_cap:.6} m");

        // Rope drapes over top of spar (y = 5.25 + radius) while free loaded end hangs below spar.
        assert!(
            max_y_cyl >= 5.20 && end_y_cyl < 3.5,
            "rope did not wrap over cylinder spar: max_y={max_y_cyl:.4}, end_y={end_y_cyl:.4}, hold={t_hold_cyl:.1}, load={t_load_cyl:.1}"
        );
        assert!(
            max_y_cap >= 5.20 && end_y_cap < 3.5,
            "rope did not wrap over capsule spar: max_y={max_y_cap:.4}, end_y={end_y_cap:.4}, hold={t_hold_cap:.1}, load={t_load_cap:.1}"
        );

        // Frictionless spar transfers the 250 N hanging load smoothly to the anchored side.
        assert!(
            t_load_cyl > 230.0 && t_hold_cyl > 200.0 && libm::fabs(t_hold_cyl - t_load_cyl) / t_load_cyl < 0.20,
            "poor load transfer over smooth cylinder: hold={t_hold_cyl:.1} N, load={t_load_cyl:.1} N"
        );
        assert!(
            t_load_cap > 230.0 && t_hold_cap > 200.0 && libm::fabs(t_hold_cap - t_load_cap) / t_load_cap < 0.20,
            "poor load transfer over smooth capsule: hold={t_hold_cap:.1} N, load={t_load_cap:.1} N"
        );

        // Coulomb friction on the rough spar creates Capstan holding resistance (lower tension on anchor side).
        assert!(
            t_hold_rough < t_hold_cyl * 0.90,
            "expected Capstan friction reduction on rough spar: rough={t_hold_rough:.1} N, smooth={t_hold_cyl:.1} N"
        );
    }

    #[test]
    fn wetness_rain_and_drying_from_eng_env_weather() {
        let storm_env = Environment::new(
            Climate {
                surface: Surface::Sea,
                changes: eng_env::Changes::default(),
                timeline: vec![Conditions {
                    hour: 0.0,
                    wind_speed_10m: 12.0,
                    wind_heading_deg: 180.0,
                    gustiness: 0.5,
                    cloud_cover: 1.0,
                    rain_mm_h: 20.0,
                    clear_visibility_m: 10_000.0,
                    temperature_c: 12.0,
                    humidity: 0.96,
                }],
            },
            101,
        )
        .unwrap();

        let clear_env = Environment::new(
            Climate {
                surface: Surface::Sea,
                changes: eng_env::Changes::default(),
                timeline: vec![Conditions {
                    hour: 0.0,
                    wind_speed_10m: 14.0,
                    wind_heading_deg: 90.0,
                    gustiness: 0.3,
                    cloud_cover: 0.05,
                    rain_mm_h: 0.0,
                    clear_visibility_m: 30_000.0,
                    temperature_c: 24.0,
                    humidity: 0.30,
                }],
            },
            202,
        )
        .unwrap();

        let mut cloth = ClothBody::grid(
            2.0,
            2.0,
            4,
            4,
            DVec3::new(0.0, 5.0, 0.0),
            DVec3::X,
            -DVec3::Y,
            ClothMaterial::sail_canvas(),
        )
        .unwrap();
        let mut rope =
            RopeBody::line(DVec3::new(0.0, 5.0, 0.0), DVec3::new(4.0, 5.0, 0.0), 8, RopeMaterial::hemp_rope()).unwrap();

        let dry_cloth_mass = cloth.total_mass_kg();
        let dry_rope_mass = rope.total_mass_kg();
        let probe = DVec3::new(0.0, 5.0, 0.0);

        // 1. Storm phase: verify monotonic wetting driven by eng-env Weather.
        let mut prev_cw = cloth.wetness();
        let mut prev_rw = rope.wetness();
        for minute in 0..30 {
            let moment = storm_env.at((minute as f64) * 60.0);
            let weather = EnvWind::new(&moment, 0.0).weather_at(probe);
            assert!(weather.rain_mm_h > weather.drying_mm_h, "storm should have net positive rainfall");
            cloth.update_wetness(weather.rain_mm_h, weather.drying_mm_h, 0.0, 60.0);
            rope.update_wetness(weather.rain_mm_h, weather.drying_mm_h, 0.0, 60.0);
            assert!(cloth.wetness() >= prev_cw, "cloth wetness decreased during storm");
            assert!(rope.wetness() >= prev_rw, "rope wetness decreased during storm");
            prev_cw = cloth.wetness();
            prev_rw = rope.wetness();
        }
        assert!(cloth.wetness() > 0.99, "cloth should saturate after 30 min of heavy rain: {}", cloth.wetness());
        assert!(rope.wetness() > 0.99, "rope should saturate after 30 min of heavy rain: {}", rope.wetness());
        assert!(cloth.total_mass_kg() > dry_cloth_mass * 1.65);
        assert!(rope.total_mass_kg() > dry_rope_mass * 1.60);

        // Invalid dt values must not mutate wetness or produce NaN.
        cloth.update_wetness(10.0, 0.0, 0.0, -5.0);
        cloth.update_wetness(10.0, 0.0, 0.0, f64::NAN);
        rope.update_wetness(10.0, 0.0, 0.0, 0.0);
        rope.update_wetness(10.0, 0.0, 0.0, f64::INFINITY);
        assert!(cloth.wetness().is_finite() && rope.wetness().is_finite());

        // 2. Clear windy phase: verify monotonic drying driven by eng-env Weather.
        let mut prev_cw = cloth.wetness();
        let mut prev_rw = rope.wetness();
        for chunk in 0..30 {
            let moment = clear_env.at((chunk as f64) * 120.0);
            let weather = EnvWind::new(&moment, 0.0).weather_at(probe);
            assert_eq!(weather.rain_mm_h, 0.0);
            assert!(weather.drying_mm_h > 0.0, "clear windy weather must dry wet fabric");
            cloth.update_wetness(weather.rain_mm_h, weather.drying_mm_h, 0.0, 120.0);
            rope.update_wetness(weather.rain_mm_h, weather.drying_mm_h, 0.0, 120.0);
            assert!(cloth.wetness() <= prev_cw, "cloth wetness increased during dry wind");
            assert!(rope.wetness() <= prev_rw, "rope wetness increased during dry wind");
            prev_cw = cloth.wetness();
            prev_rw = rope.wetness();
        }
        assert!(cloth.wetness() < 0.25, "cloth should dry significantly in warm wind: {}", cloth.wetness());
        assert!(rope.wetness() < 0.65, "rope should dry noticeably in warm wind: {}", rope.wetness());
        assert!(cloth.total_mass_kg() < dry_cloth_mass * 1.20);
    }

    #[test]
    fn invalid_geometry_material_and_step_inputs_return_clean_errors() {
        let mat = ClothMaterial::sail_canvas();
        let rope_mat = RopeMaterial::hemp_rope();

        // ClothBody::grid rejections.
        assert!(matches!(
            ClothBody::grid(0.0, 2.0, 4, 4, DVec3::ZERO, DVec3::X, -DVec3::Y, mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::grid(2.0, f64::NAN, 4, 4, DVec3::ZERO, DVec3::X, -DVec3::Y, mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::grid(2.0, 2.0, 0, 4, DVec3::ZERO, DVec3::X, -DVec3::Y, mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::grid(2.0, 2.0, 4, 0, DVec3::ZERO, DVec3::X, -DVec3::Y, mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::grid(2.0, 2.0, 4, 4, DVec3::ZERO, DVec3::ZERO, -DVec3::Y, mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::grid(2.0, 2.0, 4, 4, DVec3::ZERO, DVec3::X, DVec3::X, mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::grid(2.0, 2.0, 4, 4, DVec3::new(f64::NAN, 0.0, 0.0), DVec3::X, -DVec3::Y, mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));

        // ClothBody::from_mesh rejections.
        assert!(matches!(
            ClothBody::from_mesh(vec![DVec3::ZERO, DVec3::X], vec![[0, 1, 0]], mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::from_mesh(vec![DVec3::ZERO, DVec3::X, DVec3::Y], vec![], mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::from_mesh(
                vec![DVec3::new(f64::NAN, 0.0, 0.0), DVec3::X, DVec3::Y],
                vec![[0, 1, 2]],
                mat.clone(),
            ),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::from_mesh(vec![DVec3::ZERO, DVec3::X, DVec3::Y], vec![[0, 1, 9]], mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::from_mesh(vec![DVec3::ZERO, DVec3::X, DVec3::X * 2.0], vec![[0, 1, 2]], mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            ClothBody::from_mesh(vec![DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::Z], vec![[0, 1, 2]], mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));

        // RopeBody::line rejections.
        assert!(matches!(
            RopeBody::line(DVec3::ZERO, DVec3::X, 0, rope_mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            RopeBody::line(DVec3::ZERO, DVec3::ZERO, 4, rope_mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            RopeBody::line(DVec3::new(f64::NAN, 0.0, 0.0), DVec3::X, 4, rope_mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));
        assert!(matches!(
            RopeBody::line(DVec3::ZERO, DVec3::new(f64::INFINITY, 0.0, 0.0), 4, rope_mat.clone()),
            Err(ClothError::InvalidGeometry(_))
        ));

        // Step & substep rejections on ClothBody and RopeBody.
        let mut cloth = ClothBody::grid(1.0, 1.0, 2, 2, DVec3::ZERO, DVec3::X, -DVec3::Y, mat.clone()).unwrap();
        assert!(matches!(cloth.set_substeps(0), Err(ClothError::InvalidStep(_))));
        for bad_dt in [0.0, -0.016, f64::NAN, f64::INFINITY] {
            assert!(matches!(cloth.step(bad_dt, &UniformWind::CALM, &[]), Err(ClothError::InvalidStep(_))));
        }

        let mut rope = RopeBody::line(DVec3::ZERO, DVec3::new(2.0, 0.0, 0.0), 4, rope_mat.clone()).unwrap();
        assert!(matches!(rope.set_substeps(0), Err(ClothError::InvalidStep(_))));
        for bad_dt in [0.0, -0.016, f64::NAN, f64::INFINITY] {
            assert!(matches!(rope.step(bad_dt, &UniformWind::CALM, &[], None), Err(ClothError::InvalidStep(_))));
        }
        let bad_ext = vec![DVec3::ZERO; 3]; // rope has 5 nodes
        assert!(matches!(
            rope.step(1.0 / 60.0, &UniformWind::CALM, &[], Some(&bad_ext)),
            Err(ClothError::InvalidStep(_))
        ));

        // Material validation and RON parse rejections.
        let mut bad_cloth_mat = mat;
        bad_cloth_mat.stretch_stiffness_n_m = f64::INFINITY;
        assert!(matches!(bad_cloth_mat.validate(), Err(ClothError::InvalidMaterial { .. })));

        let mut bad_rope_mat = rope_mat;
        bad_rope_mat.breaking_load_n = Some(0.0);
        assert!(matches!(bad_rope_mat.validate(), Err(ClothError::InvalidMaterial { .. })));

        assert!(matches!(ClothMaterial::from_ron("not valid ron ((("), Err(ClothError::ParseRon(_))));
        assert!(matches!(RopeMaterial::from_ron("not valid ron ((("), Err(ClothError::ParseRon(_))));
    }
}
