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
}
