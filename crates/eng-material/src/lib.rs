//! Deterministic, Bevy-free unified material physics and fracture solver (`eng-material`).
//!
//! Covers all five core material families across land and sea without HP bars or pre-canned
//! fracture animations:
//! - **Ductile (metals):** Hertzian elastic rebound -> Brinell/Meyer plastic denting & beam bending -> perforation/shearing.
//! - **Anisotropic fibrous (woods, bone):** localized sharp-edge wedge notching with cumulative cross-section weakening + Euler-Bernoulli grain-aligned snapping.
//! - **Brittle (stone, brick, glass, ice):** Griffith energy-scaled radial/ring shatter into convex polygon shards.
//! - **Granular/soft (mud, sand, snow):** moisture- and temperature-dependent crater/track indentation.
//! - **Woven/tensile:** tensile tearing threshold aligned with `eng-cloth`.
//!
//! Outputs convex pieces and deformation records directly compatible with Jolt's convex/compound
//! colliders (never relying on dynamic triangle-mesh colliders for moving bodies).

mod beam;
mod error;
mod impact;
mod profile;
mod surface;

pub use beam::{BeamNotch, BeamOutcome, BeamSupport, ChildBeamPiece, ChipDebris, CrossSection, StructuralBeam};
pub use error::MaterialError;
pub use impact::{ContactShape, Impact};
pub use profile::{EffectiveProperties, EnvironmentState, MaterialClass, MaterialProfile};
pub use surface::{BrittleFragment, DentPocket, SurfaceOutcome, evaluate_surface_impact};

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DVec2, DVec3};

    #[test]
    fn euler_bernoulli_oak_beam_breaking_force_matches_textbook() {
        // Simply supported dry white oak beam: span L = 2.0 m, width b = 0.08 m, depth d = 0.10 m.
        // Textbook MOR = 105 MPa, S = b * d^2 / 6 = 1.3333e-4 m^3.
        // Midspan breaking load: F_break = 4 * MOR * S / L = 4 * 105e6 * 1.3333e-4 / 2.0 = 28,000 N.
        let env = EnvironmentState::default();
        let section = CrossSection::Rectangular { width_m: 0.08, depth_m: 0.10 };
        let mut beam =
            StructuralBeam::new(MaterialProfile::white_oak(), section, 2.0, BeamSupport::SimplySupported, 21).unwrap();

        let expected_f = 4.0 * 105.0e6 * (0.08 * 0.10 * 0.10 / 6.0) / 2.0; // 28,000 N
        let predicted_f = beam.undamaged_breaking_force_n(1.0, env);
        assert!(libm::fabs(predicted_f - expected_f) < 1e-6);

        // 90% of breaking load -> elastic flex (still intact).
        let flex = beam.apply_static_force(1.0, 0.90 * expected_f, env).unwrap();
        assert!(matches!(flex, BeamOutcome::ElasticFlex { .. }), "expected elastic flex below MOR, got {flex:?}");
        assert!(!beam.is_broken());

        // 102% of breaking load -> dynamic snap right at midspan (1.0 m) with wood splinters.
        let snap = beam.apply_static_force(1.0, 1.02 * expected_f, env).unwrap();
        match snap {
            BeamOutcome::Snapped { break_axial_m, pieces, splinters, .. } => {
                assert!(libm::fabs(break_axial_m - 1.0) < 0.05, "expected midspan snap, got {break_axial_m}");
                assert!(pieces[0].mass_kg > 0.0 && pieces[1].mass_kg > 0.0);
                assert!(!splinters.is_empty(), "fibrous oak snap should produce grain-aligned splinters");
            }
            other => panic!("expected beam to snap above MOR, got {other:?}"),
        }
    }

    #[test]
    fn hatchet_notches_oak_railing_cumulatively_and_weakens_until_snap() {
        // 1.5 m white oak railing (7 cm x 7 cm), simply supported.
        let env = EnvironmentState::default();
        let section = CrossSection::Rectangular { width_m: 0.07, depth_m: 0.07 };
        let mut notched_beam =
            StructuralBeam::new(MaterialProfile::white_oak(), section, 1.5, BeamSupport::SimplySupported, 31).unwrap();
        let mut fresh_beam = notched_beam.clone();

        // Single-handed hatchet swing: 0.85 kg at 14 m/s (83.3 J), sharp 8 cm blade.
        let hatchet = Impact {
            contact_point: DVec3::new(0.75, 0.035, 0.0),
            surface_normal: DVec3::Y,
            strike_direction: -DVec3::Y,
            striker_mass_kg: 0.85,
            relative_speed_m_s: 14.0,
            shape: ContactShape::SharpEdge {
                blade_length_m: 0.08,
                wedge_half_angle_rad: 12.0_f64.to_radians(),
                edge_radius_m: 0.0004,
            },
        };

        // 4 swings chop a realistic ~28 mm notch (~40% through a 70 mm oak railing).
        let mut last_ratio = 1.0;
        for _ in 0..4 {
            let outcome = notched_beam.apply_impact(0.75, &hatchet, env).unwrap();
            match outcome {
                BeamOutcome::Notched { added_depth_m, remaining_strength_ratio, chip, .. } => {
                    assert!(
                        (0.004..=0.015).contains(&added_depth_m),
                        "expected realistic 4-15 mm oak hatchet notch, got {:.2} mm",
                        added_depth_m * 1e3
                    );
                    assert!(remaining_strength_ratio < last_ratio);
                    assert!(chip.mass_kg > 0.0);
                    last_ratio = remaining_strength_ratio;
                }
                other => panic!("expected localized wood notch from hatchet, got {other:?}"),
            }
        }
        assert!(last_ratio < 0.35, "4 deep notches should cut strength below 35%, got {last_ratio:.2}");

        // Now push both beams with a 4,000 N lateral shove: undamaged oak easily holds (~16,000 N capacity),
        // while the chopped railing snaps right at the notch!
        let fresh_res = fresh_beam.apply_static_force(0.75, 4_000.0, env).unwrap();
        assert!(matches!(fresh_res, BeamOutcome::ElasticFlex { .. }), "undamaged oak should easily hold 4 kN");

        let notched_res = notched_beam.apply_static_force(0.75, 4_000.0, env).unwrap();
        match notched_res {
            BeamOutcome::Snapped { break_axial_m, .. } => {
                assert!(libm::fabs(break_axial_m - 0.75) < 0.06, "chopped beam must snap at the notch");
            }
            other => panic!("notched oak beam should snap under 4 kN load, got {other:?}"),
        }
    }

    #[test]
    fn mild_steel_plate_rebounds_lightly_dents_moderately_and_perforates_heavily() {
        let steel = MaterialProfile::mild_steel();
        let env = EnvironmentState::default();
        let panel = DVec2::new(1.0, 1.0);
        let uv = DVec2::ZERO;

        // 1. Gentle tap (0.2 kg at 0.04 m/s, R = 25 mm): below mild steel Hertz yield velocity (~0.07 m/s) -> pure elastic rebound.
        let tap = Impact {
            contact_point: DVec3::ZERO,
            surface_normal: DVec3::Z,
            strike_direction: -DVec3::Z,
            striker_mass_kg: 0.2,
            relative_speed_m_s: 0.04,
            shape: ContactShape::BluntSphere { radius_m: 0.025 },
        };
        let r1 = evaluate_surface_impact(&steel, env, &tap, 0.012, panel, uv).unwrap();
        assert!(matches!(r1, SurfaceOutcome::ElasticRebound { .. }), "light tap should rebound elastically: {r1:?}");

        // 2. Heavy hammer blow (1.5 kg at 12 m/s, 108 J): realistic ~1-2 mm plastic dent in 12 mm mild steel.
        let hammer = Impact { striker_mass_kg: 1.5, relative_speed_m_s: 12.0, ..tap };
        let r2 = evaluate_surface_impact(&steel, env, &hammer, 0.012, panel, uv).unwrap();
        match r2 {
            SurfaceOutcome::PlasticDent(dent) => {
                assert!(
                    (0.0005..=0.003).contains(&dent.depth_m),
                    "expected ~1-2 mm steel dent from 108 J hammer blow, got {:.3} mm",
                    dent.depth_m * 1e3
                );
                assert!(dent.plastic_energy_j > 50.0);
                // Check bronze dents deeper than steel under the exact same hammer blow!
                let bronze = MaterialProfile::cast_bronze();
                let r_bronze = evaluate_surface_impact(&bronze, env, &hammer, 0.012, panel, uv).unwrap();
                match r_bronze {
                    SurfaceOutcome::PlasticDent(b_dent) => {
                        assert!(b_dent.depth_m > dent.depth_m * 1.15, "softer bronze must dent deeper than steel");
                    }
                    other => panic!("expected bronze dent, got {other:?}"),
                }
            }
            other => panic!("expected plastic dent in mild steel, got {other:?}"),
        }

        // 3. Round shot (11 kg at 380 m/s, ~794 kJ): cleanly perforates 12 mm steel plate.
        let cannonball = Impact {
            striker_mass_kg: 11.0,
            relative_speed_m_s: 380.0,
            shape: ContactShape::BluntSphere { radius_m: 0.072 },
            ..tap
        };
        let r3 = evaluate_surface_impact(&steel, env, &cannonball, 0.012, panel, uv).unwrap();
        assert!(matches!(r3, SurfaceOutcome::DuctilePerforation { .. }), "cannonball should perforate 12 mm steel");
    }

    #[test]
    fn granite_panel_shatters_into_mass_conserving_convex_shards_scaling_with_energy() {
        let granite = MaterialProfile::granite();
        let env = EnvironmentState::default();
        let panel = DVec2::new(1.0, 1.0);
        let thickness = 0.08; // 8 cm stone slab

        let medium_hit = Impact {
            contact_point: DVec3::ZERO,
            surface_normal: DVec3::Z,
            strike_direction: -DVec3::Z,
            striker_mass_kg: 5.0,
            relative_speed_m_s: 12.0, // 360 J
            shape: ContactShape::BluntSphere { radius_m: 0.06 },
        };
        let heavy_hit = Impact { striker_mass_kg: 25.0, relative_speed_m_s: 35.0, ..medium_hit }; // 15.3 kJ

        let res_med =
            evaluate_surface_impact(&granite, env, &medium_hit, thickness, panel, DVec2::new(0.1, -0.05)).unwrap();
        let res_heavy =
            evaluate_surface_impact(&granite, env, &heavy_hit, thickness, panel, DVec2::new(0.1, -0.05)).unwrap();

        let (med_frags, heavy_frags) = match (res_med, res_heavy) {
            (
                SurfaceOutcome::BrittleShatter { fragments: f1, .. },
                SurfaceOutcome::BrittleShatter { fragments: f2, .. },
            ) => (f1, f2),
            other => panic!("expected brittle shatter for both hits, got {other:?}"),
        };

        assert!(
            heavy_frags.len() > med_frags.len(),
            "higher energy impact should create more shards: heavy={}, med={}",
            heavy_frags.len(),
            med_frags.len()
        );

        // Verify mass conservation across all shards (sum of convex polygon shard masses == slab mass).
        let expected_mass = panel.x * panel.y * thickness * granite.density_kg_m3;
        let sum_mass: f64 = heavy_frags.iter().map(|f| f.mass_kg).sum();
        assert!(
            libm::fabs(sum_mass - expected_mass) / expected_mass < 1e-6,
            "shard mass conservation mismatch: sum={sum_mass:.3} kg, expected={expected_mass:.3} kg"
        );
    }

    #[test]
    fn wetness_and_freezing_modulate_friction_wood_strength_and_mud_depth() {
        let dry = EnvironmentState { wetness: 0.0, temperature_c: 15.0 };
        let wet = EnvironmentState { wetness: 1.0, temperature_c: 12.0 };
        let icy = EnvironmentState { wetness: 1.0, temperature_c: -5.0 };

        // 1. Oak friction drops dry -> wet -> icy, and wet oak MOR drops ~32% (USDA Wood Handbook).
        let oak = MaterialProfile::white_oak();
        let e_dry = oak.effective(dry);
        let e_wet = oak.effective(wet);
        let e_icy = oak.effective(icy);
        assert!(e_dry.friction > e_wet.friction && e_wet.friction > e_icy.friction);
        assert!(e_icy.friction < 0.12);
        assert!(e_wet.ultimate_strength_pa < e_dry.ultimate_strength_pa * 0.75);
        assert!(e_wet.density_kg_m3 > e_dry.density_kg_m3 * 1.3);

        // 2. Wet mud dents much deeper than dry clay, and frozen mud hardens sharply.
        let clay = MaterialProfile::earth_clay();
        let footstep = Impact {
            contact_point: DVec3::ZERO,
            surface_normal: DVec3::Y,
            strike_direction: -DVec3::Y,
            striker_mass_kg: 80.0,
            relative_speed_m_s: 1.5,
            shape: ContactShape::FlatFace { area_m2: 0.025 },
        };
        let depth_of =
            |env: EnvironmentState| match evaluate_surface_impact(&clay, env, &footstep, 0.5, DVec2::ONE, DVec2::ZERO)
                .unwrap()
            {
                SurfaceOutcome::GranularCrater { depth_m, .. } => depth_m,
                other => panic!("expected granular crater, got {other:?}"),
            };
        let d_dry = depth_of(dry);
        let d_wet = depth_of(wet);
        let d_icy = depth_of(icy);
        assert!(d_wet > d_dry * 3.0, "wet mud ({d_wet:.4} m) should dent much deeper than dry clay ({d_dry:.4} m)");
        assert!(d_icy < d_wet * 0.3, "frozen earth ({d_icy:.4} m) should resist indentation compared to wet mud");
    }

    #[test]
    fn ron_round_trip_and_determinism() {
        let oak = MaterialProfile::white_oak();
        let text = ron::to_string(&oak).unwrap();
        assert_eq!(oak, MaterialProfile::from_ron(&text).unwrap());

        let granite = MaterialProfile::granite();
        let hit = Impact {
            contact_point: DVec3::ZERO,
            surface_normal: DVec3::Z,
            strike_direction: -DVec3::Z,
            striker_mass_kg: 12.0,
            relative_speed_m_s: 20.0,
            shape: ContactShape::BluntSphere { radius_m: 0.05 },
        };
        let a = evaluate_surface_impact(&granite, EnvironmentState::default(), &hit, 0.06, DVec2::ONE, DVec2::ZERO)
            .unwrap();
        let b = evaluate_surface_impact(&granite, EnvironmentState::default(), &hit, 0.06, DVec2::ONE, DVec2::ZERO)
            .unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn circular_pine_mast_cantilever_modulus_breaking_load_and_base_snap() {
        let env = EnvironmentState::default();
        let d = 0.24; // 24 cm diameter Scots pine mast
        let length = 6.0;
        let section = CrossSection::Circular { diameter_m: d };

        // Exact circular geometry checks: A = pi r^2, I = pi d^4 / 64, S = pi d^3 / 32.
        let expected_area = std::f64::consts::PI * (0.5 * d) * (0.5 * d);
        let expected_i = std::f64::consts::PI * d.powi(4) / 64.0;
        let expected_s = std::f64::consts::PI * d.powi(3) / 32.0;
        assert!(libm::fabs(section.effective_area(0.0) - expected_area) < 1e-12);
        assert!(libm::fabs(section.effective_inertia(0.0) - expected_i) < 1e-15);
        assert!(libm::fabs(section.effective_section_modulus(0.0) - expected_s) < 1e-15);
        // Half-diameter chord notch removes exactly half the circular cross-sectional area.
        assert!(libm::fabs(section.effective_area(0.5 * d) - 0.5 * expected_area) < 1e-12);

        let mut mast =
            StructuralBeam::new(MaterialProfile::scots_pine(), section, length, BeamSupport::Cantilever, 31).unwrap();

        // Exact cantilever breaking force: F_break = MOR * S / a (Scots pine dry MOR = 80 MPa).
        let expected_tip_f = 80.0e6 * expected_s / length;
        let expected_mid_f = 80.0e6 * expected_s / 4.0;
        assert!(libm::fabs(mast.undamaged_breaking_force_n(length, env) - expected_tip_f) < 1e-6);
        assert!(libm::fabs(mast.undamaged_breaking_force_n(4.0, env) - expected_mid_f) < 1e-6);

        // 90% tip load -> elastic flex, stays intact.
        let flex = mast.apply_static_force(length, 0.90 * expected_tip_f, env).unwrap();
        assert!(matches!(flex, BeamOutcome::ElasticFlex { .. }), "expected elastic flex below MOR, got {flex:?}");
        assert!(!mast.is_broken());

        // Dynamic overload at the tip (heavy spar/yardarm impact: 120 kg at 12 m/s = 8.64 kJ) snaps at the base (x ~ 0)!
        let tip_overload = Impact {
            contact_point: DVec3::new(length, 0.0, 0.0),
            surface_normal: DVec3::Z,
            strike_direction: -DVec3::Z,
            striker_mass_kg: 120.0,
            relative_speed_m_s: 12.0,
            shape: ContactShape::BluntSphere { radius_m: 0.15 },
        };
        let snap = mast.apply_impact(length, &tip_overload, env).unwrap();
        match snap {
            BeamOutcome::Snapped { break_axial_m, pieces, splinters, .. } => {
                assert!(
                    break_axial_m <= 0.03 * length,
                    "cantilever tip overload must snap at base (x ~ 0), got {break_axial_m:.3} m"
                );
                assert!(mast.is_broken());
                let total_mass = expected_area * length * MaterialProfile::scots_pine().density_kg_m3;
                let piece_mass = pieces[0].mass_kg + pieces[1].mass_kg;
                assert!(libm::fabs(piece_mass - total_mass) / total_mass < 1e-9);
                assert!(!splinters.is_empty(), "pine mast fracture should emit grain-aligned splinters");
            }
            other => panic!("expected cantilever mast to snap at base, got {other:?}"),
        }
    }

    #[test]
    fn fixed_fixed_beam_doubles_midspan_breaking_load_over_simply_supported() {
        let env = EnvironmentState::default();
        let section = CrossSection::Rectangular { width_m: 0.08, depth_m: 0.10 };
        let mut simple =
            StructuralBeam::new(MaterialProfile::white_oak(), section, 2.0, BeamSupport::SimplySupported, 21).unwrap();
        let mut fixed =
            StructuralBeam::new(MaterialProfile::white_oak(), section, 2.0, BeamSupport::FixedFixed, 21).unwrap();

        let f_simple = simple.undamaged_breaking_force_n(1.0, env);
        let f_fixed = fixed.undamaged_breaking_force_n(1.0, env);
        // Textbook Euler-Bernoulli: M_max(fixed-fixed) = F*L/8 vs M_max(simply supported) = F*L/4 -> exact 2x ratio.
        assert!(
            libm::fabs(f_fixed / f_simple - 2.0) < 1e-12,
            "FixedFixed must have exact 2x midspan breaking load: fixed={f_fixed}, simple={f_simple}"
        );

        // At 1.5x simply-supported breaking load: simply-supported snaps, fixed-fixed flexes elastically!
        let mid_load = 1.5 * f_simple;
        assert!(matches!(simple.apply_static_force(1.0, mid_load, env).unwrap(), BeamOutcome::Snapped { .. }));
        assert!(matches!(fixed.apply_static_force(1.0, mid_load, env).unwrap(), BeamOutcome::ElasticFlex { .. }));
        assert!(!fixed.is_broken());

        // Above 2x (at 2.05x simply-supported breaking load): fixed-fixed finally snaps.
        assert!(matches!(fixed.apply_static_force(1.0, 2.05 * f_simple, env).unwrap(), BeamOutcome::Snapped { .. }));
        assert!(fixed.is_broken());
    }

    #[test]
    fn ductile_steel_stanchion_bends_plastically_without_shattering_or_splintering() {
        let env = EnvironmentState::default();
        let section = CrossSection::Circular { diameter_m: 0.05 };
        let mut static_stanchion =
            StructuralBeam::new(MaterialProfile::mild_steel(), section, 1.2, BeamSupport::Cantilever, 25).unwrap();
        let mut dynamic_stanchion = static_stanchion.clone();

        let f_yield = static_stanchion.undamaged_yield_force_n(1.0, env);
        let f_break = static_stanchion.undamaged_breaking_force_n(1.0, env);
        assert!(libm::fabs(f_break / f_yield - (400.0 / 250.0)) < 1e-12);

        // 1. Static overload between yield and ultimate -> permanent PlasticBend, stays intact!
        let mid_force = 0.5 * (f_yield + f_break);
        match static_stanchion.apply_static_force(1.0, mid_force, env).unwrap() {
            BeamOutcome::PlasticBend { permanent_bend_rad, peak_stress_pa, .. } => {
                assert!(permanent_bend_rad > 0.0);
                assert!(peak_stress_pa > 250.0e6 && peak_stress_pa < 400.0e6);
                assert!(!static_stanchion.is_broken());
                assert_eq!(static_stanchion.plastic_bend_rad(), permanent_bend_rad);
            }
            other => panic!("expected ductile PlasticBend for mild steel above yield, got {other:?}"),
        }

        // 2. Dynamic blunt maul blow (2.0 kg at 6.5 m/s = 42.25 J -> ~321 MPa, between 250 and 400 MPa).
        let maul = Impact {
            contact_point: DVec3::new(1.0, 0.0, 0.0),
            surface_normal: DVec3::Z,
            strike_direction: -DVec3::Z,
            striker_mass_kg: 2.0,
            relative_speed_m_s: 6.5,
            shape: ContactShape::BluntSphere { radius_m: 0.03 },
        };
        let first_bend = match dynamic_stanchion.apply_impact(1.0, &maul, env).unwrap() {
            BeamOutcome::PlasticBend { permanent_bend_rad, dent_depth_m, peak_stress_pa, .. } => {
                assert!(permanent_bend_rad > 0.0);
                assert!(dent_depth_m > 0.0);
                assert!(peak_stress_pa > 250.0e6 && peak_stress_pa < 400.0e6);
                assert!(!dynamic_stanchion.is_broken());
                permanent_bend_rad
            }
            other => panic!("expected dynamic PlasticBend on steel stanchion, got {other:?}"),
        };
        // Second identical blow accumulates strictly more permanent bend while remaining intact.
        match dynamic_stanchion.apply_impact(1.0, &maul, env).unwrap() {
            BeamOutcome::PlasticBend { permanent_bend_rad, .. } => {
                assert!(permanent_bend_rad > first_bend);
                assert!(!dynamic_stanchion.is_broken());
            }
            other => panic!("expected cumulative PlasticBend on second blow, got {other:?}"),
        }

        // 3. Contrast: granite and white oak have no ductile PlasticBend regime — overloading them snaps directly.
        let mut granite_post =
            StructuralBeam::new(MaterialProfile::granite(), section, 1.2, BeamSupport::Cantilever, 25).unwrap();
        let g_break = granite_post.undamaged_breaking_force_n(1.0, env);
        match granite_post.apply_static_force(1.0, 1.05 * g_break, env).unwrap() {
            BeamOutcome::Snapped { splinters, .. } => assert!(splinters.is_empty()),
            other => panic!("expected brittle granite post to snap without splinters, got {other:?}"),
        }

        let mut oak_post =
            StructuralBeam::new(MaterialProfile::white_oak(), section, 1.2, BeamSupport::Cantilever, 25).unwrap();
        let o_break = oak_post.undamaged_breaking_force_n(1.0, env);
        match oak_post.apply_static_force(1.0, 1.05 * o_break, env).unwrap() {
            BeamOutcome::Snapped { splinters, .. } => assert!(!splinters.is_empty()),
            other => panic!("expected fibrous oak post to snap with splinters, got {other:?}"),
        }
    }

    #[test]
    fn wood_species_blade_sharpness_and_moisture_physics_comparison() {
        let dry = EnvironmentState::default();
        let wet = EnvironmentState { wetness: 1.0, temperature_c: 12.0 };
        let section = CrossSection::Rectangular { width_m: 0.07, depth_m: 0.07 };

        let sharp_hatchet = Impact {
            contact_point: DVec3::new(0.75, 0.035, 0.0),
            surface_normal: DVec3::Y,
            strike_direction: -DVec3::Y,
            striker_mass_kg: 0.85,
            relative_speed_m_s: 14.0,
            shape: ContactShape::SharpEdge {
                blade_length_m: 0.08,
                wedge_half_angle_rad: 12.0_f64.to_radians(),
                edge_radius_m: 0.0004,
            },
        };
        let dull_hatchet = Impact {
            shape: ContactShape::SharpEdge {
                blade_length_m: 0.08,
                wedge_half_angle_rad: 12.0_f64.to_radians(),
                edge_radius_m: 0.003,
            },
            ..sharp_hatchet
        };

        let mut oak_sharp =
            StructuralBeam::new(MaterialProfile::white_oak(), section, 1.5, BeamSupport::SimplySupported, 31).unwrap();
        let mut oak_dull = oak_sharp.clone();
        let mut pine_sharp =
            StructuralBeam::new(MaterialProfile::scots_pine(), section, 1.5, BeamSupport::SimplySupported, 31).unwrap();

        let depth_of = |res: BeamOutcome| match res {
            BeamOutcome::Notched { added_depth_m, .. } => added_depth_m,
            other => panic!("expected Notched outcome, got {other:?}"),
        };

        let d_oak_sharp = depth_of(oak_sharp.apply_impact(0.75, &sharp_hatchet, dry).unwrap());
        let d_oak_dull = depth_of(oak_dull.apply_impact(0.75, &dull_hatchet, dry).unwrap());
        let d_pine_sharp = depth_of(pine_sharp.apply_impact(0.75, &sharp_hatchet, dry).unwrap());

        // Softer Scots pine notches strictly deeper than dense white oak under identical energy.
        assert!(
            d_pine_sharp > d_oak_sharp * 1.25,
            "pine ({:.2} mm) must notch deeper than white oak ({:.2} mm)",
            d_pine_sharp * 1e3,
            d_oak_sharp * 1e3
        );
        // Dull hatchet (edge_radius = 3 mm) cuts strictly shallower than sharp hatchet (0.4 mm).
        assert!(
            d_oak_dull < d_oak_sharp,
            "dull hatchet ({:.2} mm) must cut shallower than sharp hatchet ({:.2} mm)",
            d_oak_dull * 1e3,
            d_oak_sharp * 1e3
        );

        // Wet oak (wetness = 1.0) snaps at a strictly lower bending load than dry oak (68% of dry MOR).
        let mut dry_oak =
            StructuralBeam::new(MaterialProfile::white_oak(), section, 1.5, BeamSupport::SimplySupported, 21).unwrap();
        let mut wet_oak = dry_oak.clone();
        let f_dry = dry_oak.undamaged_breaking_force_n(0.75, dry);
        let f_wet = wet_oak.undamaged_breaking_force_n(0.75, wet);
        assert!(libm::fabs(f_wet / f_dry - 0.68) < 1e-12);

        let test_load = 0.80 * f_dry;
        assert!(matches!(dry_oak.apply_static_force(0.75, test_load, dry).unwrap(), BeamOutcome::ElasticFlex { .. }));
        assert!(matches!(wet_oak.apply_static_force(0.75, test_load, wet).unwrap(), BeamOutcome::Snapped { .. }));
    }

    #[test]
    fn brittle_spectrum_glass_limestone_and_granite_under_25j_rock_throw() {
        let env = EnvironmentState::default();
        let panel = DVec2::new(1.0, 1.0);
        let uv = DVec2::ZERO;

        // 25 J thrown rock: 0.5 kg at 10.0 m/s.
        let rock = Impact {
            contact_point: DVec3::ZERO,
            surface_normal: DVec3::Z,
            strike_direction: -DVec3::Z,
            striker_mass_kg: 0.5,
            relative_speed_m_s: 10.0,
            shape: ContactShape::BluntSphere { radius_m: 0.04 },
        };
        assert!(libm::fabs(rock.normal_kinetic_energy_j() - 25.0) < 1e-12);

        // 1. Identical 25 cm slab thickness across all three brittle materials:
        //    - soda-lime glass (G_c = 8 J/m^2, E_min = 4 J) -> shatters cleanly
        //    - limestone (G_c = 55 J/m^2, E_min = 27.5 J, H = 60 MPa) -> surface chip
        //    - granite (G_c = 120 J/m^2, E_min = 60 J, H = 140 MPa) -> smaller surface chip
        let glass_res =
            evaluate_surface_impact(&MaterialProfile::soda_lime_glass(), env, &rock, 0.25, panel, uv).unwrap();
        let lime_res = evaluate_surface_impact(&MaterialProfile::limestone(), env, &rock, 0.25, panel, uv).unwrap();
        let granite_res = evaluate_surface_impact(&MaterialProfile::granite(), env, &rock, 0.25, panel, uv).unwrap();

        match glass_res {
            SurfaceOutcome::BrittleShatter { fragments, .. } => {
                assert!(fragments.len() >= 4, "25 J rock should shatter glass into shards");
            }
            other => panic!("expected soda-lime glass to shatter at 25 J, got {other:?}"),
        }
        let (lime_depth, lime_mass) = match lime_res {
            SurfaceOutcome::BrittleChip { chip_depth_m, chip_mass_kg } => (chip_depth_m, chip_mass_kg),
            other => panic!("expected limestone to chip at 25 J, got {other:?}"),
        };
        let (gran_depth, gran_mass) = match granite_res {
            SurfaceOutcome::BrittleChip { chip_depth_m, chip_mass_kg } => (chip_depth_m, chip_mass_kg),
            other => panic!("expected thick granite to chip minimally at 25 J, got {other:?}"),
        };
        assert!(
            gran_depth < lime_depth && gran_mass < lime_mass,
            "harder granite ({gran_depth:.4} m, {gran_mass:.4} kg) must chip less than limestone ({lime_depth:.4} m, {lime_mass:.4} kg)"
        );

        // 2. Broad 25 J rock face against realistic window glass (6 mm) vs thick granite wall (25 cm):
        //    glass still shatters cleanly while thick granite rebounds elastically!
        let broad_rock = Impact { shape: ContactShape::FlatFace { area_m2: 0.04 }, ..rock };
        let pane_res =
            evaluate_surface_impact(&MaterialProfile::soda_lime_glass(), env, &broad_rock, 0.006, panel, uv).unwrap();
        let wall_res = evaluate_surface_impact(&MaterialProfile::granite(), env, &broad_rock, 0.25, panel, uv).unwrap();
        assert!(matches!(pane_res, SurfaceOutcome::BrittleShatter { .. }));
        assert!(matches!(wall_res, SurfaceOutcome::ElasticRebound { .. }));
    }

    #[test]
    fn off_center_brittle_shatter_preserves_strict_convexity_positive_area_and_mass() {
        let env = EnvironmentState::default();
        let granite = MaterialProfile::granite();
        let panel = DVec2::new(1.2, 0.9);
        let half_w = 0.5 * panel.x;
        let half_h = 0.5 * panel.y;
        let thickness = 0.07;
        let off_center = DVec2::new(0.35, -0.25);

        // Sweep across low, medium, and extreme impact energies (1 ring -> multi-ring shatter).
        for speed in [8.0, 22.0, 65.0] {
            let hit = Impact {
                contact_point: DVec3::ZERO,
                surface_normal: DVec3::Z,
                strike_direction: -DVec3::Z,
                striker_mass_kg: 12.0,
                relative_speed_m_s: speed,
                shape: ContactShape::BluntSphere { radius_m: 0.06 },
            };
            let outcome = evaluate_surface_impact(&granite, env, &hit, thickness, panel, off_center).unwrap();
            let fragments = match outcome {
                SurfaceOutcome::BrittleShatter { fragments, .. } => fragments,
                other => panic!("expected BrittleShatter at speed={speed}, got {other:?}"),
            };
            assert!(fragments.len() >= 4);

            let mut sum_mass = 0.0;
            for (idx, frag) in fragments.iter().enumerate() {
                let pts = &frag.polygon_uv;
                assert!(pts.len() >= 3, "shard {idx} has fewer than 3 vertices");

                // Verify every vertex stays inside the slab bounds.
                for p in pts {
                    assert!(
                        libm::fabs(p.x) <= half_w + 1e-9 && libm::fabs(p.y) <= half_h + 1e-9,
                        "shard {idx} vertex {p:?} escaped slab bounds ({half_w}, {half_h})"
                    );
                }

                // Verify strict CCW convexity: every consecutive edge cross product is strictly positive.
                let n = pts.len();
                let mut signed_area2 = 0.0;
                for i in 0..n {
                    let a = pts[i];
                    let b = pts[(i + 1) % n];
                    let c = pts[(i + 2) % n];
                    let cross = (b - a).perp_dot(c - b);
                    assert!(
                        cross > 0.0,
                        "shard {idx} at speed={speed} is not strictly convex CCW at vertex {i}: cross={cross:.3e}, pts={pts:?}"
                    );
                    signed_area2 += a.x * b.y - b.x * a.y;
                }
                let area = 0.5 * signed_area2;
                assert!(area > 0.0, "shard {idx} must have strictly positive area");

                let expected_frag_mass = area * thickness * granite.density_kg_m3;
                assert!(libm::fabs(frag.mass_kg - expected_frag_mass) < 1e-10);
                sum_mass += frag.mass_kg;
            }

            let expected_slab_mass = panel.x * panel.y * thickness * granite.density_kg_m3;
            assert!(
                libm::fabs(sum_mass - expected_slab_mass) / expected_slab_mass < 1e-6,
                "off-center shatter mass mismatch at speed={speed}: sum={sum_mass:.6}, expected={expected_slab_mass:.6}"
            );
        }
    }

    #[test]
    fn packed_snow_wet_mud_and_dry_clay_crater_depth_ordering() {
        let dry = EnvironmentState { wetness: 0.0, temperature_c: 15.0 };
        let wet = EnvironmentState { wetness: 1.0, temperature_c: 12.0 };
        let snowy = EnvironmentState { wetness: 0.0, temperature_c: -3.0 };

        let boot = Impact {
            contact_point: DVec3::ZERO,
            surface_normal: DVec3::Y,
            strike_direction: -DVec3::Y,
            striker_mass_kg: 80.0,
            relative_speed_m_s: 2.0,
            shape: ContactShape::FlatFace { area_m2: 0.03 },
        };
        let boulder = Impact {
            striker_mass_kg: 12.0,
            relative_speed_m_s: 6.0,
            shape: ContactShape::BluntSphere { radius_m: 0.14 },
            ..boot
        };

        let snow = MaterialProfile::packed_snow();
        let clay = MaterialProfile::earth_clay();

        for impact in [boot, boulder] {
            let crater_depth = |mat: &MaterialProfile, env: EnvironmentState| match evaluate_surface_impact(
                mat,
                env,
                &impact,
                0.6,
                DVec2::new(2.0, 2.0),
                DVec2::ZERO,
            )
            .unwrap()
            {
                SurfaceOutcome::GranularCrater { depth_m, radius_m, displaced_mass_kg } => {
                    assert!(radius_m > 0.0 && displaced_mass_kg > 0.0);
                    depth_m
                }
                other => panic!("expected GranularCrater, got {other:?}"),
            };

            let d_snow = crater_depth(&snow, snowy);
            let d_mud = crater_depth(&clay, wet);
            let d_clay = crater_depth(&clay, dry);
            assert!(
                d_snow > d_mud && d_mud > d_clay,
                "expected snow ({d_snow:.4} m) > wet mud ({d_mud:.4} m) > dry clay ({d_clay:.4} m)"
            );
        }
    }

    #[test]
    fn woven_tensile_sailcloth_holds_light_load_and_tears_under_heavy_strike() {
        let sailcloth_ron = r#"(
            name: "hemp_sailcloth",
            class: WovenTensile,
            density_kg_m3: 620.0,
            youngs_modulus_pa: 1.8e9,
            transverse_modulus_pa: 1.6e9,
            yield_strength_pa: 28.0e6,
            ultimate_strength_pa: 45.0e6,
            shear_strength_pa: 22.0e6,
            hardness_pa: 15.0e6,
            fracture_energy_j_m2: 1800.0,
            restitution: 0.15,
            friction_dry: 0.50,
            friction_wet: 0.42,
            friction_icy: 0.12,
            moisture_density_gain: 0.55,
            wet_strength_multiplier: 1.05,
            wet_toughness_multiplier: 1.10,
        )"#;
        let sail = MaterialProfile::from_ron(sailcloth_ron).unwrap();
        let env = EnvironmentState::default();
        let thickness = 0.002; // 2 mm heavy canvas -> limit = 90 kN/m
        let panel = DVec2::new(4.0, 6.0);

        let gentle_bump = Impact {
            contact_point: DVec3::ZERO,
            surface_normal: DVec3::Z,
            strike_direction: -DVec3::Z,
            striker_mass_kg: 0.5,
            relative_speed_m_s: 2.0,
            shape: ContactShape::BluntSphere { radius_m: 0.05 },
        };
        match evaluate_surface_impact(&sail, env, &gentle_bump, thickness, panel, DVec2::ZERO).unwrap() {
            SurfaceOutcome::WovenResponse { torn, peak_tension_n_m } => {
                assert!(!torn, "light bump should not tear heavy sailcloth");
                assert!(peak_tension_n_m > 0.0 && peak_tension_n_m < 45.0e6 * thickness);
            }
            other => panic!("expected WovenResponse, got {other:?}"),
        }

        let slash = Impact {
            striker_mass_kg: 1.2,
            relative_speed_m_s: 25.0,
            shape: ContactShape::SharpEdge {
                blade_length_m: 0.06,
                wedge_half_angle_rad: 10.0_f64.to_radians(),
                edge_radius_m: 0.0003,
            },
            ..gentle_bump
        };
        match evaluate_surface_impact(&sail, env, &slash, thickness, panel, DVec2::ZERO).unwrap() {
            SurfaceOutcome::WovenResponse { torn, peak_tension_n_m } => {
                assert!(torn, "heavy sharp slash must tear sailcloth");
                assert!(peak_tension_n_m >= 45.0e6 * thickness);
            }
            other => panic!("expected torn WovenResponse, got {other:?}"),
        }
    }

    #[test]
    fn validation_rejects_invalid_profiles_impacts_geometries_and_broken_beams() {
        let env = EnvironmentState::default();

        // 1. Invalid MaterialProfile cases.
        let mut bad_ultimate = MaterialProfile::mild_steel();
        bad_ultimate.ultimate_strength_pa = bad_ultimate.yield_strength_pa - 1.0;
        assert!(matches!(
            bad_ultimate.validate(),
            Err(MaterialError::InvalidProperty { field: "ultimate_strength_pa", .. })
        ));

        let mut bad_rest_hi = MaterialProfile::mild_steel();
        bad_rest_hi.restitution = 1.05;
        assert!(matches!(bad_rest_hi.validate(), Err(MaterialError::InvalidProperty { field: "restitution", .. })));

        let mut bad_rest_lo = MaterialProfile::mild_steel();
        bad_rest_lo.restitution = -0.1;
        assert!(matches!(bad_rest_lo.validate(), Err(MaterialError::InvalidProperty { field: "restitution", .. })));

        let mut nan_density = MaterialProfile::white_oak();
        nan_density.density_kg_m3 = f64::NAN;
        assert!(matches!(nan_density.validate(), Err(MaterialError::InvalidProperty { field: "density_kg_m3", .. })));

        let mut inf_modulus = MaterialProfile::granite();
        inf_modulus.youngs_modulus_pa = f64::INFINITY;
        assert!(matches!(
            inf_modulus.validate(),
            Err(MaterialError::InvalidProperty { field: "youngs_modulus_pa", .. })
        ));

        assert!(matches!(MaterialProfile::from_ron("not valid ron ((("), Err(MaterialError::ParseRon(_))));

        // 2. Invalid Impact / ContactShape cases.
        let valid_hit = Impact {
            contact_point: DVec3::ZERO,
            surface_normal: DVec3::Y,
            strike_direction: -DVec3::Y,
            striker_mass_kg: 1.0,
            relative_speed_m_s: 5.0,
            shape: ContactShape::BluntSphere { radius_m: 0.05 },
        };
        assert!(matches!(
            Impact { striker_mass_kg: 0.0, ..valid_hit }.validate(),
            Err(MaterialError::InvalidImpact(_))
        ));
        assert!(matches!(
            Impact { relative_speed_m_s: -1.0, ..valid_hit }.validate(),
            Err(MaterialError::InvalidImpact(_))
        ));
        assert!(matches!(
            Impact { surface_normal: DVec3::ZERO, ..valid_hit }.validate(),
            Err(MaterialError::InvalidImpact(_))
        ));
        assert!(matches!(
            Impact { contact_point: DVec3::new(f64::NAN, 0.0, 0.0), ..valid_hit }.validate(),
            Err(MaterialError::InvalidImpact(_))
        ));
        assert!(matches!(
            Impact {
                shape: ContactShape::SharpEdge { blade_length_m: 0.1, wedge_half_angle_rad: 1.5, edge_radius_m: 0.001 },
                ..valid_hit
            }
            .validate(),
            Err(MaterialError::InvalidImpact(_))
        ));
        assert!(matches!(
            Impact { shape: ContactShape::FlatFace { area_m2: -0.01 }, ..valid_hit }.validate(),
            Err(MaterialError::InvalidImpact(_))
        ));

        // 3. Invalid surface geometry & NaN impact_uv / environment.
        let steel = MaterialProfile::mild_steel();
        assert!(matches!(
            evaluate_surface_impact(&steel, env, &valid_hit, 0.0, DVec2::ONE, DVec2::ZERO),
            Err(MaterialError::InvalidGeometry(_))
        ));
        assert!(matches!(
            evaluate_surface_impact(&steel, env, &valid_hit, 0.01, DVec2::new(1.0, 0.0), DVec2::ZERO),
            Err(MaterialError::InvalidGeometry(_))
        ));
        assert!(matches!(
            evaluate_surface_impact(&steel, env, &valid_hit, 0.01, DVec2::ONE, DVec2::new(f64::NAN, 0.0)),
            Err(MaterialError::InvalidImpact(_))
        ));
        let nan_env = EnvironmentState { wetness: f64::NAN, temperature_c: 15.0 };
        assert!(matches!(
            evaluate_surface_impact(&steel, nan_env, &valid_hit, 0.01, DVec2::ONE, DVec2::ZERO),
            Err(MaterialError::InvalidImpact(_))
        ));

        // 4. Invalid beam geometry, out-of-range load positions, and already-broken beam errors.
        assert!(matches!(
            StructuralBeam::new(
                MaterialProfile::white_oak(),
                CrossSection::Circular { diameter_m: 0.0 },
                2.0,
                BeamSupport::Cantilever,
                11
            ),
            Err(MaterialError::InvalidGeometry(_))
        ));
        assert!(matches!(
            StructuralBeam::new(
                MaterialProfile::white_oak(),
                CrossSection::Circular { diameter_m: 0.1 },
                -1.0,
                BeamSupport::Cantilever,
                11
            ),
            Err(MaterialError::InvalidGeometry(_))
        ));

        let mut beam = StructuralBeam::new(
            MaterialProfile::white_oak(),
            CrossSection::Rectangular { width_m: 0.08, depth_m: 0.10 },
            2.0,
            BeamSupport::SimplySupported,
            21,
        )
        .unwrap();
        assert!(matches!(beam.apply_static_force(2.5, 1_000.0, env), Err(MaterialError::InvalidImpact(_))));
        assert!(matches!(beam.apply_static_force(1.0, -50.0, env), Err(MaterialError::InvalidImpact(_))));

        // Break the beam, then verify subsequent static force and impact calls error cleanly.
        let f_break = beam.undamaged_breaking_force_n(1.0, env);
        assert!(matches!(beam.apply_static_force(1.0, 1.1 * f_break, env).unwrap(), BeamOutcome::Snapped { .. }));
        assert!(beam.is_broken());
        assert!(matches!(beam.apply_static_force(1.0, 100.0, env), Err(MaterialError::InvalidGeometry(_))));
        assert!(matches!(beam.apply_impact(1.0, &valid_hit, env), Err(MaterialError::InvalidGeometry(_))));
    }

    #[test]
    fn oblique_impact_and_glancing_hit_follow_cosine_normal_projection() {
        let angle = 60.0_f64.to_radians(); // cos(60 deg) = 0.5 -> normal E_k = 0.25 * E_total
        let oblique = Impact {
            contact_point: DVec3::ZERO,
            surface_normal: DVec3::Y,
            strike_direction: DVec3::new(libm::sin(angle), -libm::cos(angle), 0.0),
            striker_mass_kg: 4.0,
            relative_speed_m_s: 10.0,
            shape: ContactShape::BluntSphere { radius_m: 0.04 },
        };
        assert!(libm::fabs(oblique.normal_speed_m_s() - 5.0) < 1e-12);
        assert!(libm::fabs(oblique.normal_kinetic_energy_j() - 50.0) < 1e-12);
        assert!(libm::fabs(oblique.normal_momentum_n_s() - 20.0) < 1e-12);

        // Purely tangential / separating hit delivers 0 normal energy and produces zero-energy elastic rebound.
        let glancing = Impact { strike_direction: DVec3::X, ..oblique };
        assert_eq!(glancing.normal_speed_m_s(), 0.0);
        assert_eq!(glancing.normal_kinetic_energy_j(), 0.0);
        let res = evaluate_surface_impact(
            &MaterialProfile::granite(),
            EnvironmentState::default(),
            &glancing,
            0.05,
            DVec2::ONE,
            DVec2::ZERO,
        )
        .unwrap();
        assert_eq!(res, SurfaceOutcome::ElasticRebound { peak_pressure_pa: 0.0, rebound_energy_j: 0.0 });
    }

    #[test]
    fn bit_exact_determinism_across_beam_and_surface_solvers() {
        let env = EnvironmentState { wetness: 0.45, temperature_c: -1.5 };

        let run_scenario = || {
            let mut beam = StructuralBeam::new(
                MaterialProfile::white_oak(),
                CrossSection::Rectangular { width_m: 0.07, depth_m: 0.07 },
                1.5,
                BeamSupport::SimplySupported,
                31,
            )
            .unwrap();
            let hatchet = Impact {
                contact_point: DVec3::new(0.75, 0.035, 0.0),
                surface_normal: DVec3::Y,
                strike_direction: -DVec3::Y,
                striker_mass_kg: 0.85,
                relative_speed_m_s: 14.0,
                shape: ContactShape::SharpEdge {
                    blade_length_m: 0.08,
                    wedge_half_angle_rad: 12.0_f64.to_radians(),
                    edge_radius_m: 0.0004,
                },
            };
            let n1 = beam.apply_impact(0.75, &hatchet, env).unwrap();
            let n2 = beam.apply_impact(0.75, &hatchet, env).unwrap();

            let hammer = Impact {
                contact_point: DVec3::ZERO,
                surface_normal: DVec3::Z,
                strike_direction: -DVec3::Z,
                striker_mass_kg: 1.5,
                relative_speed_m_s: 12.0,
                shape: ContactShape::BluntSphere { radius_m: 0.025 },
            };
            let dent =
                evaluate_surface_impact(&MaterialProfile::mild_steel(), env, &hammer, 0.012, DVec2::ONE, DVec2::ZERO)
                    .unwrap();

            let boulder = Impact { striker_mass_kg: 15.0, relative_speed_m_s: 25.0, ..hammer };
            let shatter = evaluate_surface_impact(
                &MaterialProfile::granite(),
                env,
                &boulder,
                0.08,
                DVec2::new(1.2, 0.9),
                DVec2::new(0.35, -0.25),
            )
            .unwrap();
            (n1, n2, dent, shatter)
        };

        let (a_n1, a_n2, a_dent, a_shatter) = run_scenario();
        let (b_n1, b_n2, b_dent, b_shatter) = run_scenario();

        // Check exact bit patterns via `.to_bits()` on every key numeric field.
        match (a_n1, b_n1) {
            (
                BeamOutcome::Notched { added_depth_m: da, remaining_strength_ratio: ra, chip: ca, .. },
                BeamOutcome::Notched { added_depth_m: db, remaining_strength_ratio: rb, chip: cb, .. },
            ) => {
                assert_eq!(da.to_bits(), db.to_bits());
                assert_eq!(ra.to_bits(), rb.to_bits());
                assert_eq!(ca.mass_kg.to_bits(), cb.mass_kg.to_bits());
            }
            _ => panic!("expected Notched"),
        }
        assert_eq!(a_n2, b_n2);

        match (a_dent, b_dent) {
            (SurfaceOutcome::PlasticDent(da), SurfaceOutcome::PlasticDent(db)) => {
                assert_eq!(da.depth_m.to_bits(), db.depth_m.to_bits());
                assert_eq!(da.radius_m.to_bits(), db.radius_m.to_bits());
                assert_eq!(da.plastic_energy_j.to_bits(), db.plastic_energy_j.to_bits());
                assert_eq!(da.rebound_energy_j.to_bits(), db.rebound_energy_j.to_bits());
            }
            _ => panic!("expected PlasticDent"),
        }

        match (a_shatter, b_shatter) {
            (
                SurfaceOutcome::BrittleShatter { total_fracture_area_m2: fa, fragments: frags_a },
                SurfaceOutcome::BrittleShatter { total_fracture_area_m2: fb, fragments: frags_b },
            ) => {
                assert_eq!(fa.to_bits(), fb.to_bits());
                assert_eq!(frags_a.len(), frags_b.len());
                for (sa, sb) in frags_a.iter().zip(frags_b.iter()) {
                    assert_eq!(sa.mass_kg.to_bits(), sb.mass_kg.to_bits());
                    assert_eq!(sa.ejection_velocity.x.to_bits(), sb.ejection_velocity.x.to_bits());
                    assert_eq!(sa.ejection_velocity.y.to_bits(), sb.ejection_velocity.y.to_bits());
                    assert_eq!(sa.ejection_velocity.z.to_bits(), sb.ejection_velocity.z.to_bits());
                    assert_eq!(sa.polygon_uv.len(), sb.polygon_uv.len());
                    for (pa, pb) in sa.polygon_uv.iter().zip(sb.polygon_uv.iter()) {
                        assert_eq!(pa.x.to_bits(), pb.x.to_bits());
                        assert_eq!(pa.y.to_bits(), pb.y.to_bits());
                    }
                }
            }
            _ => panic!("expected BrittleShatter"),
        }
    }
}
