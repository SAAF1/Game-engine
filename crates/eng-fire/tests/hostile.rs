//! Adversarial thermodynamics, conservation, numerical-stability, and input-validation tests for `eng-fire`.

use eng_core::DVec3;
use eng_env::{Changes, Climate, Conditions, Environment, Surface};
use eng_fire::*;

fn test_env(wind_speed_10m: f64, wind_heading_deg: f64, rain_mm_h: f64, temp_c: f64) -> Environment {
    let climate = Climate {
        surface: Surface::Sea,
        changes: Changes::default(),
        timeline: vec![Conditions {
            hour: 0.0,
            wind_speed_10m,
            wind_heading_deg,
            gustiness: 0.0,
            cloud_cover: if rain_mm_h > 0.0 { 0.9 } else { 0.2 },
            rain_mm_h,
            clear_visibility_m: 25_000.0,
            temperature_c: temp_c,
            humidity: if rain_mm_h > 0.0 { 0.95 } else { 0.45 },
        }],
    };
    Environment::new(climate, 7).expect("valid test climate")
}

#[test]
fn conductive_link_respects_second_law_and_energy_conservation() {
    let cfg = CombustionConfig {
        enable_ambient_losses: false,
        enable_conduction: true,
        enable_convection: false,
        enable_radiation: false,
        ..CombustionConfig::default()
    };
    let mut world = CombustionWorld::new(cfg).unwrap();
    let mut metal = FuelProfile::non_combustible_stone();
    metal.thermal_conductivity_w_m_k = 300.0;

    let a = world
        .add_node(FuelNodeSpec {
            position: DVec3::new(0.0, 1.0, 0.0),
            surface_area_m2: 0.5,
            fuel_kg: 0.0,
            structural_mass_kg: 0.05,
            initial_water_kg: 0.0,
            initial_temp_k: 1_000.0,
            profile: metal.clone(),
            rain_exposure: 0.0,
            wind_exposure: 0.0,
        })
        .unwrap();
    let b = world
        .add_node(FuelNodeSpec {
            position: DVec3::new(0.1, 1.0, 0.0),
            surface_area_m2: 0.5,
            fuel_kg: 0.0,
            structural_mass_kg: 0.05,
            initial_water_kg: 0.0,
            initial_temp_k: 300.0,
            profile: metal,
            rain_exposure: 0.0,
            wind_exposure: 0.0,
        })
        .unwrap();
    world.link_nodes(a, b, 0.5, 0.0, 0.0).unwrap();

    let cap_a = world.node(a).unwrap().solid_heat_capacity_j_k();
    let cap_b = world.node(b).unwrap().solid_heat_capacity_j_k();
    let e_before = cap_a * 1_000.0 + cap_b * 300.0;

    let env = test_env(0.0, 0.0, 0.0, 20.0);
    for _ in 0..10 {
        world.step(0.05, &env.at(0.0), 0.0).unwrap();
        let ta = world.node(a).unwrap().temperature_k;
        let tb = world.node(b).unwrap().temperature_k;
        assert!(ta.is_finite() && tb.is_finite(), "non-finite temperatures: ta={ta}, tb={tb}");
        assert!(ta >= tb - 1e-9, "Second Law violated: hot node ({ta} K) dropped below cold node ({tb} K)");
        assert!((300.0..=1_000.0).contains(&ta) && (300.0..=1_000.0).contains(&tb), "overshoot: ta={ta}, tb={tb}");
        let e_after = cap_a * ta + cap_b * tb;
        assert!((e_after - e_before).abs() < 1e-6, "energy not conserved: {e_before} vs {e_after}");
    }
}

#[test]
fn radiative_link_respects_second_law_and_closed_energy_conservation() {
    let cfg = CombustionConfig {
        enable_ambient_losses: false,
        enable_conduction: false,
        enable_convection: false,
        enable_radiation: true,
        ..CombustionConfig::default()
    };
    let mut world = CombustionWorld::new(cfg).unwrap();
    let mut foil = FuelProfile::non_combustible_stone();
    foil.emissivity = 1.0;
    foil.specific_heat_j_kg_k = 500.0;

    let a = world
        .add_node(FuelNodeSpec {
            position: DVec3::new(0.0, 1.0, 0.0),
            surface_area_m2: 2.0,
            fuel_kg: 0.0,
            structural_mass_kg: 0.02,
            initial_water_kg: 0.0,
            initial_temp_k: 2_000.0,
            profile: foil.clone(),
            rain_exposure: 0.0,
            wind_exposure: 0.0,
        })
        .unwrap();
    let b = world
        .add_node(FuelNodeSpec {
            position: DVec3::new(0.2, 1.0, 0.0),
            surface_area_m2: 2.0,
            fuel_kg: 0.0,
            structural_mass_kg: 0.02,
            initial_water_kg: 0.0,
            initial_temp_k: 300.0,
            profile: foil,
            rain_exposure: 0.0,
            wind_exposure: 0.0,
        })
        .unwrap();
    world.link_nodes(a, b, 0.0, 2.0, 1.0).unwrap();

    let cap = world.node(a).unwrap().solid_heat_capacity_j_k();
    let e_before = cap * (2_000.0 + 300.0);

    let env = test_env(0.0, 0.0, 0.0, 20.0);
    for _ in 0..10 {
        world.step(0.05, &env.at(0.0), 0.0).unwrap();
        let ta = world.node(a).unwrap().temperature_k;
        let tb = world.node(b).unwrap().temperature_k;
        assert!(ta >= tb - 1e-9, "radiative overshoot violated Second Law: ta={ta}, tb={tb}");
        assert!((300.0..=2_000.0).contains(&ta) && (300.0..=2_000.0).contains(&tb), "out of bounds: ta={ta}, tb={tb}");
        let e_after = cap * (ta + tb);
        assert!((e_after - e_before).abs() < 1e-6, "radiative energy drift: {e_before} vs {e_after}");
    }
}

#[test]
fn ambient_losses_with_links_never_create_passive_energy() {
    let cfg = CombustionConfig {
        enable_ambient_losses: true,
        enable_conduction: true,
        enable_convection: false,
        enable_radiation: false,
        ambient_convection_w_m2_k: 0.0,
        ..CombustionConfig::default()
    };
    let mut world = CombustionWorld::new(cfg).unwrap();
    let mut metal = FuelProfile::non_combustible_stone();
    metal.emissivity = 1.0;
    metal.thermal_conductivity_w_m_k = 500.0;
    metal.specific_heat_j_kg_k = 1_000.0;

    let a = world
        .add_node(FuelNodeSpec {
            position: DVec3::new(0.0, 1.0, 0.0),
            surface_area_m2: 2.0,
            fuel_kg: 0.0,
            structural_mass_kg: 1.0,
            initial_water_kg: 0.0,
            initial_temp_k: 1_500.0,
            profile: metal.clone(),
            rain_exposure: 0.0,
            wind_exposure: 0.0,
        })
        .unwrap();
    let b = world
        .add_node(FuelNodeSpec {
            position: DVec3::new(0.1, 1.0, 0.0),
            surface_area_m2: 2.0,
            fuel_kg: 0.0,
            structural_mass_kg: 1.0,
            initial_water_kg: 0.0,
            initial_temp_k: 300.0,
            profile: metal,
            rain_exposure: 0.0,
            wind_exposure: 0.0,
        })
        .unwrap();
    world.link_nodes(a, b, 5.0, 0.0, 0.0).unwrap();

    let cap = world.node(a).unwrap().solid_heat_capacity_j_k();
    let e_before = cap * (1_500.0 + 300.0);

    // Ambient is 20 C (293.15 K), colder than both nodes: total thermal energy MUST strictly decrease!
    let env = test_env(0.0, 0.0, 0.0, 20.0);
    world.step(0.02, &env.at(0.0), 0.0).unwrap();

    let e_after = cap * (world.node(a).unwrap().temperature_k + world.node(b).unwrap().temperature_k);
    assert!(
        e_after <= e_before + 1e-6,
        "passive cooling created thermal energy: before={e_before:.2} J, after={e_after:.2} J"
    );
}

#[test]
fn multi_neighbor_convective_plume_never_exceeds_combustion_energy() {
    let cfg = CombustionConfig {
        enable_ambient_losses: false,
        enable_conduction: false,
        enable_convection: true,
        enable_radiation: false,
        flame_feedback_fraction: 0.55,
        ..CombustionConfig::default()
    };
    let mut world = CombustionWorld::new(cfg).unwrap();
    let hot =
        world.add_node(FuelNodeSpec::exposed(DVec3::new(0.0, 1.0, 0.0), 1.0, 5.0, FuelProfile::pine_timber())).unwrap();

    let mut neighbors = Vec::new();
    for offset in
        [DVec3::new(1.0, 0.0, 0.0), DVec3::new(1.0, 1.0, 0.0), DVec3::new(0.0, 1.0, 0.0), DVec3::new(1.0, 0.5, 0.5)]
    {
        let n = world
            .add_node(FuelNodeSpec {
                position: DVec3::new(0.0, 1.0, 0.0) + offset,
                surface_area_m2: 2.0,
                fuel_kg: 0.0,
                structural_mass_kg: 50.0,
                initial_water_kg: 0.0,
                initial_temp_k: 300.0,
                profile: FuelProfile::non_combustible_stone(),
                rain_exposure: 0.0,
                wind_exposure: 1.0,
            })
            .unwrap();
        world.link_nodes(hot, n, 0.0, 2.0, 0.5).unwrap();
        neighbors.push(n);
    }

    world.ignite(hot, 900.0).unwrap();
    let t_before: Vec<f64> = world.nodes().iter().map(|n| n.temperature_k).collect();
    let c_before: Vec<f64> = world.nodes().iter().map(|n| n.total_heat_capacity_j_k()).collect();

    let env = test_env(15.0, 90.0, 0.0, 20.0);
    let tel = world.step(0.05, &env.at(0.0), 0.0).unwrap();

    let chemical_j = tel.fuel_consumed_kg * FuelProfile::pine_timber().heat_of_combustion_j_kg;
    let gained_j: f64 =
        world.nodes().iter().enumerate().map(|(i, n)| c_before[i] * (n.temperature_k - t_before[i])).sum();
    assert!(
        gained_j <= chemical_j * (1.0 + 1e-6),
        "First Law violated: gained {gained_j:.1} J > chemical release {chemical_j:.1} J ({:.2}x)",
        gained_j / chemical_j
    );
}

#[test]
fn negative_add_heat_respects_kelvin_floor_and_quenches_fire() {
    let mut world = CombustionWorld::new(CombustionConfig::default()).unwrap();
    let id = world.add_node(FuelNodeSpec::exposed(DVec3::ZERO, 1.0, 4.0, FuelProfile::dry_oak_deck())).unwrap();
    world.ignite(id, 1_050.0).unwrap();
    assert_eq!(world.node(id).unwrap().state, FireState::Ignited);

    world.add_heat(id, -1e10).unwrap();
    let n = world.node(id).unwrap();
    assert!(n.temperature_k >= 150.0, "temperature dropped below physical floor: {} K", n.temperature_k);
    assert_eq!(n.heat_release_kw, 0.0, "frozen node must not keep zombie heat release");
    assert_ne!(n.state, FireState::Ignited, "frozen node must not remain FireState::Ignited");
}

#[test]
fn no_superheated_liquid_water_via_add_node_or_ignite() {
    let mut world = CombustionWorld::new(CombustionConfig::default()).unwrap();

    // Case 1: add_node with liquid water above 373.15 K must either be rejected or preserve T <= WATER_BOILING_K when water > 0.
    let superheated = FuelNodeSpec {
        position: DVec3::ZERO,
        surface_area_m2: 1.0,
        fuel_kg: 4.0,
        structural_mass_kg: 0.0,
        initial_water_kg: 1.0,
        initial_temp_k: 800.0,
        profile: FuelProfile::dry_oak_deck(),
        rain_exposure: 1.0,
        wind_exposure: 1.0,
    };
    if let Ok(id) = world.add_node(superheated) {
        let n = world.node(id).unwrap();
        assert!(
            n.water_kg == 0.0 || n.temperature_k <= WATER_BOILING_K + 1e-9,
            "superheated liquid water allowed in add_node: {} kg at {} K",
            n.water_kg,
            n.temperature_k
        );
    }

    // Case 2: ignite() on a damp node must boil water before raising temperature above WATER_BOILING_K.
    let wet = world
        .add_node(FuelNodeSpec {
            position: DVec3::new(3.0, 0.0, 0.0),
            surface_area_m2: 1.0,
            fuel_kg: 4.0,
            structural_mass_kg: 0.0,
            initial_water_kg: 0.5,
            initial_temp_k: 293.15,
            profile: FuelProfile::dry_oak_deck(),
            rain_exposure: 1.0,
            wind_exposure: 1.0,
        })
        .unwrap();
    world.ignite(wet, 1_000.0).unwrap();
    let n = world.node(wet).unwrap();
    assert!(
        n.water_kg == 0.0 || n.temperature_k <= WATER_BOILING_K + 1e-9,
        "ignite() left {} kg of superheated liquid water at {} K",
        n.water_kg,
        n.temperature_k
    );
}

#[test]
fn burned_out_node_reports_zero_heat_release_flame_and_smoke() {
    let mut world = CombustionWorld::new(CombustionConfig::default()).unwrap();
    let id = world
        .add_node(FuelNodeSpec {
            position: DVec3::new(0.0, 1.0, 0.0),
            surface_area_m2: 1.0,
            fuel_kg: 0.0005,
            structural_mass_kg: 1.0,
            initial_water_kg: 0.0,
            initial_temp_k: 293.15,
            profile: FuelProfile::black_powder_charge(),
            rain_exposure: 0.0,
            wind_exposure: 0.0,
        })
        .unwrap();
    world.ignite(id, 900.0).unwrap();

    let env = test_env(0.0, 0.0, 0.0, 20.0);
    world.step(0.05, &env.at(0.0), 0.0).unwrap();

    let n = world.node(id).unwrap();
    assert_eq!(n.state, FireState::BurnedOut);
    assert_eq!(n.heat_release_kw, 0.0, "burned-out node still reports heat_release_kw={}", n.heat_release_kw);
    assert_eq!(n.flame_height_m, 0.0, "burned-out node still reports flame_height_m={}", n.flame_height_m);
    assert_eq!(n.smoke_rate_kg_s, 0.0, "burned-out node still reports smoke_rate_kg_s={}", n.smoke_rate_kg_s);
}

#[test]
fn duplicate_heat_links_are_rejected_in_both_directions() {
    let mut world = CombustionWorld::new(CombustionConfig::default()).unwrap();
    let a = world.add_node(FuelNodeSpec::exposed(DVec3::ZERO, 1.0, 2.0, FuelProfile::dry_oak_deck())).unwrap();
    let b = world.add_node(FuelNodeSpec::exposed(DVec3::X, 1.0, 2.0, FuelProfile::dry_oak_deck())).unwrap();
    world.link_nodes(a, b, 0.1, 0.5, 0.3).unwrap();
    assert!(world.link_nodes(a, b, 0.1, 0.5, 0.3).is_err(), "duplicate (a, b) link must be rejected");
    assert!(world.link_nodes(b, a, 0.1, 0.5, 0.3).is_err(), "reverse duplicate (b, a) link must be rejected");
}

#[test]
fn excessive_dt_and_emitter_accumulator_are_rejected_without_hanging() {
    let env = test_env(0.0, 0.0, 0.0, 20.0);
    let moment = env.at(0.0);

    let mut world = CombustionWorld::new(CombustionConfig::default()).unwrap();
    assert!(
        matches!(world.step(5_000.0, &moment, 0.0), Err(FireError::InvalidStep(_))),
        "excessive combustion dt must be rejected"
    );

    let mut smoke = SmokeSim::new(SmokeConfig::default()).unwrap();
    assert!(
        matches!(smoke.step(5_000.0, &moment, 0.0), Err(FireError::InvalidStep(_))),
        "excessive smoke dt must be rejected"
    );

    let bad_emitter = SmokeEmitter {
        position: DVec3::new(0.0, 2.0, 0.0),
        heat_release_kw: 100.0,
        smoke_rate_kg_s: 0.05,
        exit_radius_m: 0.4,
        exit_velocity: DVec3::ZERO,
        mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
        soot_density_factor: 0.5,
        spawn_interval_s: 0.01,
        accumulator_s: 5_000.0,
        enabled: true,
        source: SmokeSourceKind::Chimney,
    };
    assert!(
        matches!(smoke.add_emitter(bad_emitter), Err(FireError::InvalidConfig(_))),
        "pathological accumulator_s must be rejected before step()"
    );
}

#[test]
fn small_puff_turbulent_dispersion_is_dt_stable() {
    let spec = SmokePuffSpec {
        position: DVec3::new(0.0, 5.0, 0.0),
        velocity: DVec3::ZERO,
        radius_m: 0.005,
        temperature_k: 293.15,
        smoke_mass_kg: 0.01,
        mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
        soot_density_factor: 0.5,
        max_age_s: 60.0,
        source: SmokeSourceKind::Custom,
    };
    let mut coarse = SmokeSim::new(SmokeConfig::default()).unwrap();
    let mut fine = SmokeSim::new(SmokeConfig::default()).unwrap();
    coarse.spawn_puff(spec).unwrap();
    fine.spawn_puff(spec).unwrap();

    let env = test_env(0.0, 0.0, 0.0, 20.0);
    coarse.step(0.05, &env.at(0.0), 0.0).unwrap();
    for s in 0..50 {
        fine.step(0.001, &env.at(s as f64 * 0.001), 0.0).unwrap();
    }

    let r_coarse = coarse.puffs()[0].radius_m;
    let r_fine = fine.puffs()[0].radius_m;
    let rel_err = (r_coarse - r_fine).abs() / r_fine;
    assert!(
        rel_err < 0.05,
        "small puff diffusion blew up with coarse dt: r_coarse={r_coarse:.4} m vs r_fine={r_fine:.4} m"
    );
}

#[test]
fn ray_transmittance_exact_immune_to_far_origin_cancellation() {
    let mut sim = SmokeSim::new(SmokeConfig::default()).unwrap();
    let r = 0.5;
    let mass = 0.0005;
    let km = 5_000.0;
    sim.spawn_puff(SmokePuffSpec {
        position: DVec3::new(5e7, 5e7, 0.0),
        velocity: DVec3::ZERO,
        radius_m: r,
        temperature_k: 293.15,
        smoke_mass_kg: mass,
        mass_extinction_m2_kg: km,
        soot_density_factor: 0.5,
        max_age_s: 60.0,
        source: SmokeSourceKind::Custom,
    })
    .unwrap();

    let expected = libm::exp(-(km * mass) / (std::f64::consts::TAU * r * r));
    let actual = sim.ray_transmittance_exact(DVec3::ZERO, DVec3::new(1e8, 1e8, 0.0));
    assert!(
        (actual - expected).abs() < 1e-6,
        "far-origin cancellation corrupted exact transmittance: actual={actual}, expected={expected}"
    );
}

#[test]
fn smoke_eviction_never_replaces_dense_puff_with_dilute_newcomer() {
    let mut sim = SmokeSim::new(SmokeConfig { max_puffs: 2, ..SmokeConfig::default() }).unwrap();
    let dense = SmokePuffSpec {
        position: DVec3::new(0.0, 2.0, 0.0),
        velocity: DVec3::ZERO,
        radius_m: 0.5,
        temperature_k: 300.0,
        smoke_mass_kg: 1.0,
        mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
        soot_density_factor: 0.5,
        max_age_s: 60.0,
        source: SmokeSourceKind::FirePlume,
    };
    sim.spawn_puff(dense).unwrap();
    sim.spawn_puff(dense).unwrap();

    let dilute = SmokePuffSpec { radius_m: 5.0, smoke_mass_kg: 1e-4, ..dense };
    sim.spawn_puff(dilute).unwrap();

    assert_eq!(sim.puffs().len(), 2);
    assert!(
        sim.puffs().iter().all(|p| p.smoke_mass_kg >= 0.99),
        "dense puff was evicted for a 10,000x more dilute newcomer: {:?}",
        sim.puffs().iter().map(|p| p.smoke_mass_kg).collect::<Vec<_>>()
    );
}

#[test]
fn low_rate_smoke_emitter_accumulates_instead_of_dropping_all_mass() {
    let mut sim = SmokeSim::new(SmokeConfig::default()).unwrap();
    sim.add_emitter(SmokeEmitter {
        position: DVec3::new(0.0, 3.0, 0.0),
        heat_release_kw: 50.0,
        smoke_rate_kg_s: 1e-4, // 5e-6 kg per 0.05 s interval < default min_smoke_mass_kg (1e-5 kg)
        exit_radius_m: 0.3,
        exit_velocity: DVec3::ZERO,
        mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
        soot_density_factor: 0.4,
        spawn_interval_s: 0.05,
        accumulator_s: 0.0,
        enabled: true,
        source: SmokeSourceKind::Chimney,
    })
    .unwrap();

    let env = test_env(2.0, 90.0, 0.0, 20.0);
    for s in 0..100 {
        sim.step(0.1, &env.at(s as f64 * 0.1), 0.0).unwrap();
    }

    let total_mass = sim.metrics().total_smoke_mass_kg;
    assert!(
        total_mass > 5e-4,
        "low-rate emitter silently dropped emitted smoke mass: total_mass={total_mass:.6} kg (expected ~0.001 kg)"
    );
}

#[test]
fn combustible_fuel_with_zero_extinguish_wetness_rejected() {
    let mut fuel = FuelProfile::dry_oak_deck();
    fuel.extinguish_wetness = 0.0;
    assert!(
        matches!(fuel.validate(), Err(FireError::InvalidConfig(_))),
        "combustible fuel with extinguish_wetness=0.0 can never burn even when dry and must be rejected"
    );
}

#[test]
fn smoke_queries_guard_non_finite_inputs() {
    let mut sim = SmokeSim::new(SmokeConfig::default()).unwrap();
    sim.spawn_puff(SmokePuffSpec {
        position: DVec3::ZERO,
        velocity: DVec3::ZERO,
        radius_m: 1.0,
        temperature_k: 400.0,
        smoke_mass_kg: 0.1,
        mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
        soot_density_factor: 0.5,
        max_age_s: 60.0,
        source: SmokeSourceKind::Custom,
    })
    .unwrap();

    let ext_nan = sim.sample_extinction(DVec3::NAN);
    assert!(ext_nan.is_finite() && ext_nan == 0.0, "sample_extinction(NAN) returned {ext_nan}");

    let fog_nan_pos = sim.sample_fog(DVec3::NAN, 293.15);
    assert!(
        fog_nan_pos.extinction_per_m.is_finite() && fog_nan_pos.temperature_k.is_finite(),
        "sample_fog(NAN, 293.15) returned non-finite: {fog_nan_pos:?}"
    );

    let fog_nan_temp = sim.sample_fog(DVec3::new(100.0, 0.0, 0.0), f64::NAN);
    assert!(
        fog_nan_temp.temperature_k.is_finite(),
        "sample_fog(far, NAN) returned non-finite temperature: {fog_nan_temp:?}"
    );
}
