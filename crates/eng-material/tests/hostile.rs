use eng_material::{
    BeamOutcome, BeamSupport, ContactShape, CrossSection, EnvironmentState, Impact, MaterialError, MaterialProfile,
    StructuralBeam, SurfaceOutcome, evaluate_surface_impact,
};
use glam::{DVec2, DVec3};

fn normal_impact(mass_kg: f64, speed_m_s: f64, shape: ContactShape) -> Impact {
    Impact {
        contact_point: DVec3::ZERO,
        surface_normal: DVec3::Z,
        strike_direction: -DVec3::Z,
        striker_mass_kg: mass_kg,
        relative_speed_m_s: speed_m_s,
        shape,
    }
}

#[test]
fn brittle_shatter_must_conserve_energy_no_perpetual_motion() {
    let env = EnvironmentState::default();
    let panel = DVec2::new(1.0, 1.0);

    // 25 J thrown rock against 625 kg glass slab, and 360 J hit against 212 kg granite slab.
    let cases = [
        (
            MaterialProfile::soda_lime_glass(),
            0.25,
            normal_impact(0.5, 10.0, ContactShape::BluntSphere { radius_m: 0.04 }),
        ),
        (MaterialProfile::granite(), 0.08, normal_impact(5.0, 12.0, ContactShape::BluntSphere { radius_m: 0.06 })),
    ];

    for (mat, thickness, hit) in cases {
        let e_in = hit.normal_kinetic_energy_j();
        match evaluate_surface_impact(&mat, env, &hit, thickness, panel, DVec2::new(0.1, -0.05)).unwrap() {
            SurfaceOutcome::BrittleShatter { fragments, .. } => {
                let e_shards: f64 =
                    fragments.iter().map(|f| 0.5 * f.mass_kg * f.ejection_velocity.length_squared()).sum();
                assert!(
                    e_shards <= e_in + 1e-9,
                    "{}: shard kinetic energy ({e_shards:.3} J) exceeded impact energy ({e_in:.3} J)",
                    mat.name
                );
            }
            other => panic!("{}: expected BrittleShatter, got {other:?}", mat.name),
        }
    }
}

#[test]
fn ductile_plastic_dent_must_respect_restitution_and_energy_bounds() {
    let env = EnvironmentState::default();
    let panel = DVec2::ONE;

    // Perfectly inelastic (e = 0.0) and low-restitution (e = 0.15) ductile plates struck moderately above yield.
    for restitution in [0.0, 0.15] {
        let mut mat = MaterialProfile::mild_steel();
        mat.restitution = restitution;

        // Flat face chosen so dent depth > 0.05 mm while elastic_limit_energy (~8.14 J) is a
        // meaningful fraction of total impact energy (61.25 J).
        let hit = normal_impact(10.0, 3.5, ContactShape::FlatFace { area_m2: 0.0005 });
        let e_in = hit.normal_kinetic_energy_j();
        let e_rebound_max = e_in * restitution * restitution;

        match evaluate_surface_impact(&mat, env, &hit, 0.05, panel, DVec2::ZERO).unwrap() {
            SurfaceOutcome::PlasticDent(dent) => {
                assert!(dent.plastic_energy_j >= 0.0 && dent.rebound_energy_j >= 0.0);
                assert!(
                    dent.plastic_energy_j + dent.rebound_energy_j <= e_in + 1e-9,
                    "e={restitution}: plastic ({}) + rebound ({}) exceeded input ({e_in})",
                    dent.plastic_energy_j,
                    dent.rebound_energy_j
                );
                assert!(
                    dent.rebound_energy_j <= e_rebound_max + 1e-9,
                    "e={restitution}: rebound ({:.6} J) exceeded max elastic rebound e^2*E ({e_rebound_max:.6} J)",
                    dent.rebound_energy_j
                );
                let work = mat.effective(env).hardness_pa * 0.0005 * dent.depth_m;
                assert!(
                    libm::fabs(work - dent.plastic_energy_j) <= 1e-6 * dent.plastic_energy_j.max(1.0),
                    "Brinell work ({work}) must match plastic_energy_j ({})",
                    dent.plastic_energy_j
                );
            }
            other => panic!("e={restitution}: expected PlasticDent, got {other:?}"),
        }
    }
}

#[test]
fn thin_ductile_foil_must_perforate_not_elastically_rebound() {
    let steel = MaterialProfile::mild_steel();
    let env = EnvironmentState::default();
    // 20-micron steel foil struck hard enough to indent ~35-45 microns (deeply past thickness, yet < 50 microns).
    let foil_thickness = 2.0e-5;
    let hit = normal_impact(0.05, 1.6, ContactShape::BluntSphere { radius_m: 0.01 });

    let outcome = evaluate_surface_impact(&steel, env, &hit, foil_thickness, DVec2::ONE, DVec2::ZERO).unwrap();
    assert!(
        matches!(outcome, SurfaceOutcome::DuctilePerforation { .. }),
        "impact indenting past {foil_thickness} m foil must perforate, got {outcome:?}"
    );
}

#[test]
fn granular_crater_displaced_mass_is_monotonic_and_energy_consistent_beyond_hemisphere() {
    let snow = MaterialProfile::packed_snow();
    let env = EnvironmentState { wetness: 0.0, temperature_c: -3.0 };
    let eff = snow.effective(env);
    let r = 0.05; // 5 cm sphere
    let thickness = 0.5;

    // Energies chosen so depth spans < r, ~1.5 r, and ~3 r (well beyond hemisphere!).
    let mut prev_mass = 0.0;
    let mut prev_depth = 0.0;
    for speed in [2.5, 5.0, 8.0] {
        let hit = normal_impact(2.0, speed, ContactShape::BluntSphere { radius_m: r });
        let e_in = hit.normal_kinetic_energy_j();
        match evaluate_surface_impact(&snow, env, &hit, thickness, DVec2::ONE, DVec2::ZERO).unwrap() {
            SurfaceOutcome::GranularCrater { depth_m, displaced_mass_kg, .. } => {
                assert!(depth_m > prev_depth, "crater depth must grow monotonically with speed");
                assert!(
                    displaced_mass_kg > prev_mass,
                    "displaced mass must grow monotonically with depth (speed={speed}: {displaced_mass_kg} <= {prev_mass})"
                );
                let vol_from_mass = displaced_mass_kg / eff.density_kg_m3;
                let work = eff.hardness_pa * vol_from_mass;
                assert!(
                    libm::fabs(work - e_in) / e_in < 1e-5,
                    "granular indentation work ({work:.4} J) must equal impact energy ({e_in:.4} J) at depth={depth_m:.4} m"
                );
                prev_depth = depth_m;
                prev_mass = displaced_mass_kg;
            }
            other => panic!("expected GranularCrater, got {other:?}"),
        }
    }

    // Also verify clamped depth (thin snow layer) updates radius consistently with clamped depth < r.
    let shallow_hit = normal_impact(2.0, 5.0, ContactShape::BluntSphere { radius_m: r });
    let thin_layer = 0.01; // 1 cm snow layer (< r = 5 cm)
    match evaluate_surface_impact(&snow, env, &shallow_hit, thin_layer, DVec2::ONE, DVec2::ZERO).unwrap() {
        SurfaceOutcome::GranularCrater { depth_m, radius_m, .. } => {
            assert!(libm::fabs(depth_m - thin_layer) < 1e-12);
            let expected_r = libm::sqrt(2.0 * r * thin_layer - thin_layer * thin_layer);
            assert!(
                libm::fabs(radius_m - expected_r) < 1e-6,
                "clamped crater radius ({radius_m:.5}) must match spherical cap radius at clamped depth ({expected_r:.5})"
            );
        }
        other => panic!("expected GranularCrater, got {other:?}"),
    }
}

#[test]
fn cantilever_tip_static_deflection_matches_exact_euler_bernoulli() {
    let env = EnvironmentState::default();
    let oak = MaterialProfile::white_oak();
    let l = 2.0;
    let b = 0.08;
    let d = 0.10;
    let section = CrossSection::Rectangular { width_m: b, depth_m: d };
    let mut beam = StructuralBeam::new(oak.clone(), section, l, BeamSupport::Cantilever, 21).unwrap();

    let force = 1_000.0;
    let i = b * d * d * d / 12.0;
    let expected_deflection = force * l * l * l / (3.0 * oak.youngs_modulus_pa * i);

    match beam.apply_static_force(l, force, env).unwrap() {
        BeamOutcome::ElasticFlex { max_deflection_m, .. } => {
            let rel_err = libm::fabs(max_deflection_m - expected_deflection) / expected_deflection;
            assert!(
                rel_err < 1e-9,
                "cantilever tip deflection ({max_deflection_m:.6e} m) diverged from exact FL^3/(3EI) ({expected_deflection:.6e} m), rel_err={rel_err:.3e}"
            );
        }
        other => panic!("expected ElasticFlex, got {other:?}"),
    }
}

#[test]
fn short_ductile_beam_does_not_mask_bending_yield_under_high_shear() {
    let env = EnvironmentState::default();
    let steel = MaterialProfile::mild_steel();
    // Short deep simply-supported beam: L = 0.07 m, b = 0.05 m, d = 0.10 m.
    // At midspan: tau = 0.75 * F / (b*d), sigma = 1.5 * F * L / (b*d^2) = 1.4 * tau.
    // Pick tau = 0.90 * tau_u (207 MPa) -> sigma = 289.8 MPa (> sigma_y = 250 MPa, < sigma_u = 400 MPa).
    let section = CrossSection::Rectangular { width_m: 0.05, depth_m: 0.10 };
    let mut beam = StructuralBeam::new(steel.clone(), section, 0.07, BeamSupport::SimplySupported, 21).unwrap();

    let target_tau = 0.90 * steel.shear_strength_pa;
    let force = target_tau * (0.05 * 0.10) / 0.75;

    match beam.apply_static_force(0.035, force, env).unwrap() {
        BeamOutcome::PlasticBend { peak_stress_pa, .. } => {
            assert!(
                peak_stress_pa > steel.yield_strength_pa,
                "expected peak bending stress above yield, got {peak_stress_pa}"
            );
        }
        other => panic!("short steel beam above yield (290 MPa > 250 MPa) must PlasticBend, got {other:?}"),
    }
}

#[test]
fn anisotropic_wood_transverse_modulus_and_short_beam_grain_shear_physics() {
    let env = EnvironmentState::default();

    // 1. Transverse indentation on anisotropic wood must depend on transverse_modulus_pa (perpendicular to grain).
    let oak_normal = MaterialProfile::white_oak();
    let mut oak_soft_transverse = oak_normal.clone();
    oak_soft_transverse.transverse_modulus_pa = 0.3e9; // much softer across grain, identical E_L = 12.3 GPa

    let tap = normal_impact(0.1, 0.05, ContactShape::BluntSphere { radius_m: 0.03 });
    let p_normal = match evaluate_surface_impact(&oak_normal, env, &tap, 0.05, DVec2::ONE, DVec2::ZERO).unwrap() {
        SurfaceOutcome::ElasticRebound { peak_pressure_pa, .. } => peak_pressure_pa,
        other => panic!("expected ElasticRebound, got {other:?}"),
    };
    let p_soft = match evaluate_surface_impact(&oak_soft_transverse, env, &tap, 0.05, DVec2::ONE, DVec2::ZERO).unwrap()
    {
        SurfaceOutcome::ElasticRebound { peak_pressure_pa, .. } => peak_pressure_pa,
        other => panic!("expected ElasticRebound, got {other:?}"),
    };
    assert!(
        p_soft < p_normal * 0.6,
        "transverse wood contact pressure must drop with transverse_modulus_pa: soft={p_soft:.3e}, normal={p_normal:.3e}"
    );

    // 2. Short deep white-oak beam fails by parallel-to-grain shear; undamaged_breaking_force_n must match
    //    and splinters must never exceed beam length or beam mass.
    let section = CrossSection::Rectangular { width_m: 0.08, depth_m: 0.10 };
    let length = 0.25;
    let mut beam = StructuralBeam::new(oak_normal.clone(), section, length, BeamSupport::SimplySupported, 21).unwrap();
    let f_break = beam.undamaged_breaking_force_n(0.5 * length, env);

    // 90% of reported breaking force must hold elastically!
    let below = beam.apply_static_force(0.5 * length, 0.90 * f_break, env).unwrap();
    assert!(
        matches!(below, BeamOutcome::ElasticFlex { .. }),
        "90% of undamaged_breaking_force_n ({f_break:.1} N) must hold elastically, got {below:?}"
    );

    // 105% of breaking force must snap by parallel-to-grain shear, with physically bounded splinters.
    let beam_mass = section.effective_area(0.0) * length * oak_normal.density_kg_m3;
    match beam.apply_static_force(0.5 * length, 1.05 * f_break, env).unwrap() {
        BeamOutcome::Snapped { grain_shear_split, splinters, .. } => {
            assert!(grain_shear_split, "short oak beam (L/d = 2.5) must fail via parallel-to-grain shear");
            let splinter_mass: f64 = splinters.iter().map(|s| s.mass_kg).sum();
            assert!(splinter_mass < beam_mass, "splinter mass ({splinter_mass}) must be < beam mass ({beam_mass})");
            for s in &splinters {
                assert!(
                    s.length_along_grain_m <= length + 1e-12,
                    "splinter length ({:.3} m) exceeded entire beam length ({length:.3} m)",
                    s.length_along_grain_m
                );
            }
        }
        other => panic!("expected grain-shear Snapped outcome, got {other:?}"),
    }
}

#[test]
fn sharp_edge_micro_tap_on_beam_must_not_create_phantom_chips_or_notch_steel() {
    let env = EnvironmentState::default();
    let section = CrossSection::Rectangular { width_m: 0.07, depth_m: 0.07 };
    let mut steel_beam =
        StructuralBeam::new(MaterialProfile::mild_steel(), section, 1.5, BeamSupport::SimplySupported, 21).unwrap();

    // Gentle 1e-5 J touch of a sharp blade against solid mild steel.
    let micro_tap = Impact {
        contact_point: DVec3::new(0.75, 0.035, 0.0),
        surface_normal: DVec3::Y,
        strike_direction: -DVec3::Y,
        striker_mass_kg: 0.1,
        relative_speed_m_s: 0.014,
        shape: ContactShape::SharpEdge {
            blade_length_m: 0.08,
            wedge_half_angle_rad: 12.0_f64.to_radians(),
            edge_radius_m: 0.0005,
        },
    };

    let outcome = steel_beam.apply_impact(0.75, &micro_tap, env).unwrap();
    assert!(
        matches!(outcome, BeamOutcome::ElasticFlex { .. }),
        "1e-5 J blade tap on mild steel must flex elastically, not cut a notch/chip: {outcome:?}"
    );
    assert_eq!(steel_beam.notch_depth_at(0.75), 0.0);
}

#[test]
fn broken_beam_reports_zero_remaining_strength_and_repeated_plastic_bend_eventually_fractures() {
    let env = EnvironmentState::default();
    let section = CrossSection::Circular { diameter_m: 0.05 };

    // 1. Snapped beam must report 0.0 remaining strength everywhere along its span.
    let mut broken_beam =
        StructuralBeam::new(MaterialProfile::white_oak(), section, 1.2, BeamSupport::Cantilever, 21).unwrap();
    let f_break = broken_beam.undamaged_breaking_force_n(1.0, env);
    assert!(matches!(broken_beam.apply_static_force(1.0, 1.1 * f_break, env).unwrap(), BeamOutcome::Snapped { .. }));
    assert!(broken_beam.is_broken());
    assert_eq!(
        broken_beam.remaining_strength_ratio_at(0.6),
        0.0,
        "broken beam must report 0.0 remaining strength, not 1.0"
    );

    // 2. Repeated plastic-yielding blows cannot fold a steel bar past 180 deg (PI rad) without fracturing.
    let mut steel_bar =
        StructuralBeam::new(MaterialProfile::mild_steel(), section, 1.2, BeamSupport::Cantilever, 25).unwrap();
    let f_yield = steel_bar.undamaged_yield_force_n(1.0, env);
    let f_ult = steel_bar.undamaged_breaking_force_n(1.0, env);
    let heavy_yield_force = 0.5 * (f_yield + f_ult);

    let mut snapped = false;
    for _ in 0..80 {
        match steel_bar.apply_static_force(1.0, heavy_yield_force, env).unwrap() {
            BeamOutcome::Snapped { .. } => {
                snapped = true;
                break;
            }
            BeamOutcome::PlasticBend { permanent_bend_rad, .. } => {
                assert!(
                    permanent_bend_rad <= std::f64::consts::PI,
                    "ductile bar bent to {permanent_bend_rad:.2} rad (> PI) without snapping"
                );
            }
            other => panic!("unexpected outcome during repeated plastic bending: {other:?}"),
        }
    }
    assert!(snapped, "repeated severe plastic bending must eventually fracture ductile steel");
}

#[test]
fn small_brittle_panel_shatter_stays_in_bounds_and_conserves_mass() {
    let env = EnvironmentState::default();
    let glass = MaterialProfile::soda_lime_glass();
    let hit = normal_impact(0.5, 10.0, ContactShape::BluntSphere { radius_m: 0.02 });

    for (panel, thickness, uv) in [
        (DVec2::new(0.005, 0.005), 0.002, DVec2::new(0.002, -0.0018)),
        (DVec2::new(1.0e-4, 1.0e-4), 1.0e-4, DVec2::ZERO),
    ] {
        let half_w = 0.5 * panel.x;
        let half_h = 0.5 * panel.y;
        match evaluate_surface_impact(&glass, env, &hit, thickness, panel, uv).unwrap() {
            SurfaceOutcome::BrittleShatter { fragments, .. } => {
                assert!(!fragments.is_empty(), "small brittle panel ({panel:?}) produced zero fragments");
                let mut sum_mass = 0.0;
                for f in &fragments {
                    for p in &f.polygon_uv {
                        assert!(
                            libm::fabs(p.x) <= half_w + 1e-12 && libm::fabs(p.y) <= half_h + 1e-12,
                            "vertex {p:?} escaped small panel bounds ({half_w}, {half_h})"
                        );
                    }
                    sum_mass += f.mass_kg;
                }
                let expected = panel.x * panel.y * thickness * glass.density_kg_m3;
                assert!(
                    libm::fabs(sum_mass - expected) / expected < 1e-6,
                    "small panel mass mismatch: sum={sum_mass:.3e}, expected={expected:.3e}"
                );
            }
            other => panic!("expected BrittleShatter for small glass tile, got {other:?}"),
        }
    }
}

#[test]
fn extreme_impulses_and_overflow_vectors_never_produce_nan_or_corrupt_normals() {
    let env = EnvironmentState::default();
    let steel = MaterialProfile::mild_steel();

    // 1. Huge normal vector (1e200) overflows length_squared to INF; must reject or preserve direction.
    let huge_normal = Impact {
        contact_point: DVec3::ZERO,
        surface_normal: DVec3::new(1e200, 0.0, 0.0),
        strike_direction: -DVec3::X,
        striker_mass_kg: 1.0,
        relative_speed_m_s: 10.0,
        shape: ContactShape::BluntSphere { radius_m: 0.05 },
    };
    if huge_normal.validate().is_ok() {
        assert!(
            libm::fabs(huge_normal.normal_speed_m_s() - 10.0) < 1e-9,
            "huge X-normal corrupted normal_speed_m_s to {}",
            huge_normal.normal_speed_m_s()
        );
    }

    // 2. Overflowing kinetic energy (m = 1e160, v = 1e160 -> E_k = INF) must be rejected cleanly, never yield NaN.
    let overflow_blade = normal_impact(
        1e160,
        1e160,
        ContactShape::SharpEdge { blade_length_m: 0.1, wedge_half_angle_rad: 0.3, edge_radius_m: 0.001 },
    );
    assert!(
        matches!(overflow_blade.validate(), Err(MaterialError::InvalidImpact(_))),
        "impact with overflowing kinetic energy must be rejected by validate()"
    );
    assert!(
        evaluate_surface_impact(&steel, env, &overflow_blade, 0.02, DVec2::ONE, DVec2::ZERO).is_err(),
        "evaluate_surface_impact must reject overflowing impact instead of emitting NaN"
    );
}

#[test]
fn environment_state_nan_out_of_range_and_low_fracture_energy_invariants() {
    let oak = MaterialProfile::white_oak();
    let hit = normal_impact(1.0, 5.0, ContactShape::BluntSphere { radius_m: 0.04 });

    // 1. NaN environment must not produce NaN in ice_fraction() or effective().
    let nan_wet = EnvironmentState { wetness: f64::NAN, temperature_c: -5.0 };
    assert!(nan_wet.ice_fraction().is_finite(), "ice_fraction returned NaN for NaN wetness");
    assert!(oak.effective(nan_wet).friction.is_finite(), "effective().friction returned NaN");

    let nan_temp = EnvironmentState { wetness: 0.8, temperature_c: f64::NAN };
    assert!(nan_temp.ice_fraction().is_finite(), "ice_fraction returned NaN for NaN temperature_c");
    assert!(oak.effective(nan_temp).friction.is_finite(), "effective().friction returned NaN");

    // 2. Out-of-range wetness (< 0 or > 1) and below-absolute-zero temperature must be rejected by solvers.
    for bad_env in [
        EnvironmentState { wetness: -0.2, temperature_c: 15.0 },
        EnvironmentState { wetness: 1.5, temperature_c: 15.0 },
        EnvironmentState { wetness: 0.5, temperature_c: -300.0 },
    ] {
        assert!(
            evaluate_surface_impact(&oak, bad_env, &hit, 0.05, DVec2::ONE, DVec2::ZERO).is_err(),
            "solver accepted unphysical environment {bad_env:?}"
        );
    }

    // 3. CrossSection query methods must not propagate NaN on NaN notch depth.
    let circ = CrossSection::Circular { diameter_m: 0.2 };
    assert!(circ.effective_area(f64::NAN).is_finite());
    assert!(circ.notch_stress_concentration(f64::NAN, 0.005).is_finite());

    // 4. Validated MaterialProfile with G_c < 1.0 J/m^2 must preserve G_c at dry default environment.
    let mut fragile = MaterialProfile::soda_lime_glass();
    fragile.fracture_energy_j_m2 = 0.25;
    let ron_text = ron::to_string(&fragile).unwrap();
    let loaded = MaterialProfile::from_ron(&ron_text).unwrap();
    let eff = loaded.effective(EnvironmentState::default());
    assert!(
        libm::fabs(eff.fracture_energy_j_m2 - 0.25) < 1e-12,
        "dry effective() silently clamped valid G_c=0.25 up to {}",
        eff.fracture_energy_j_m2
    );
}

#[test]
fn sharp_edge_perforation_residual_energy_scales_physically_at_high_energy() {
    let steel = MaterialProfile::mild_steel();
    let env = EnvironmentState::default();
    let thickness = 0.15;

    // 100 MJ sharp-edge strike on a 15 cm steel plate must perforate with large positive residual energy!
    let extreme_blade = normal_impact(
        200.0,
        1_000.0, // 100 MJ
        ContactShape::SharpEdge { blade_length_m: 0.08, wedge_half_angle_rad: 0.5, edge_radius_m: 0.001 },
    );
    match evaluate_surface_impact(&steel, env, &extreme_blade, thickness, DVec2::ONE, DVec2::ZERO).unwrap() {
        SurfaceOutcome::DuctilePerforation { hole_radius_m, residual_energy_j } => {
            assert!(hole_radius_m.is_finite() && hole_radius_m > 0.0);
            assert!(
                residual_energy_j > 0.5 * extreme_blade.normal_kinetic_energy_j(),
                "100 MJ blade strike on 15 cm plate must retain >50% residual energy, got {residual_energy_j:.3} J"
            );
        }
        other => panic!("expected DuctilePerforation, got {other:?}"),
    }
}

#[test]
fn circular_beam_uses_exact_jourawski_four_thirds_shear_factor() {
    let env = EnvironmentState::default();
    let oak = MaterialProfile::white_oak();
    // Solid circular oak beam: d = 0.20 m, L = 0.40 m (short, shear-governed).
    // Exact Jourawski max shear stress for circle: tau = (4/3) * V / A (not 1.5 * V / A).
    // Load so exact tau = 0.95 * tau_u (while erroneous 1.5 * V / A would be 1.069 * tau_u -> premature snap!).
    let section = CrossSection::Circular { diameter_m: 0.20 };
    let area = section.effective_area(0.0);
    let mut beam = StructuralBeam::new(oak.clone(), section, 0.40, BeamSupport::SimplySupported, 21).unwrap();

    // Midspan load -> V = F / 2 -> F = 2 * (3/4) * A * (0.95 * tau_u) = 1.5 * A * 0.95 * tau_u.
    let force = 1.5 * area * 0.95 * oak.shear_strength_pa;
    let outcome = beam.apply_static_force(0.20, force, env).unwrap();
    assert!(
        matches!(outcome, BeamOutcome::ElasticFlex { .. }),
        "circular beam at 95% exact Jourawski shear limit (4/3 V/A) must stay intact, got {outcome:?}"
    );
}
