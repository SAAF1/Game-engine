//! Standalone, Bevy-free, deterministic fire propagation and buoyant smoke/battle-smog plume solver.
//!
//! # Architecture
//! - [`fuel`]: Validated SI thermodynamic [`FuelProfile`]s with RON serialization and 7 textbook presets
//!   (oak deck, pine timber, tarred canvas sail, dry grass/brush, lamp oil, black powder, non-combustible stone).
//! - [`combustion`]: General 3D graph-based [`CombustionWorld`] (works identically on flat terrain grids,
//!   multi-deck ships, and buildings) with Stefan-Boltzmann radiation, Rothermel-style wind-tilted
//!   convection coupled to `eng-env`, phase-change water evaporation (`2.26 MJ/kg` boiling plateau at
//!   `373.15 K`), rain/bucket extinguishment, and Heskestad flame height telemetry.
//! - [`smoke`]: Deterministic Lagrangian Gaussian thermal puff solver ([`SmokeSim`]) for continuous
//!   fire/chimney plumes and instantaneous black-powder cannon bursts, featuring Boussinesq buoyancy,
//!   Morton-Taylor-Turner turbulent air entrainment, `eng-env` wind advection and rain washout, and
//!   Beer-Lambert optical extinction / ray transmittance queries.
//!
//! # Units & Coordinate System
//! Strict SI units (`m`, `kg`, `s`, `K`, `W`, `J`, `Pa`), right-handed Y-up (`+Y` up, `-Z` north),
//! `f64` / `eng_core::DVec3`, with `libm` transcendentals for cross-platform bit-exact determinism.

pub mod combustion;
pub mod error;
pub mod fuel;
pub mod smoke;

pub use combustion::{
    CombustionConfig, CombustionWorld, FireMetrics, FireState, FuelNode, FuelNodeSpec, HeatLink, NodeId,
    STEFAN_BOLTZMANN, StepTelemetry, heskestad_flame_height_m, stefan_boltzmann_flux_w,
};
pub use error::FireError;
pub use fuel::{
    BLACK_POWDER_SMOKE_EXTINCTION_M2_KG, DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG, FuelProfile, WATER_BOILING_K,
    WATER_LATENT_HEAT_J_KG, WATER_SPECIFIC_HEAT_J_KG_K,
};
pub use smoke::{
    CELSIUS_TO_KELVIN, DEFAULT_ENTRAINMENT_ALPHA, EmitterId, FogSample, SmokeConfig, SmokeEmitter, SmokeMetrics,
    SmokePuff, SmokePuffSpec, SmokeSim, SmokeSourceKind,
};

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::DVec3;
    use eng_env::{Changes, Climate, Conditions, Environment, Surface};

    fn test_env(wind_speed_10m: f64, wind_heading_deg: f64, rain_mm_h: f64, temp_c: f64) -> Environment {
        let cloud_cover = if rain_mm_h > 0.0 { 0.9 } else { 0.2 };
        let climate = Climate {
            surface: Surface::Sea,
            changes: Changes::default(),
            timeline: vec![Conditions {
                hour: 0.0,
                wind_speed_10m,
                wind_heading_deg,
                gustiness: 0.0,
                cloud_cover,
                rain_mm_h,
                clear_visibility_m: 25_000.0,
                temperature_c: temp_c,
                humidity: if rain_mm_h > 0.0 { 0.95 } else { 0.45 },
            }],
        };
        Environment::new(climate, 42).expect("valid test climate")
    }

    #[test]
    fn stefan_boltzmann_radiative_flux_matches_textbook() {
        let eps = 0.85;
        let area = 1.5;
        let view = 0.4;
        let t1 = 1_000.0;
        let t2 = 300.0;
        let expected_w = eps * STEFAN_BOLTZMANN * area * view * (t1 * t1 * t1 * t1 - t2 * t2 * t2 * t2);

        let cfg = CombustionConfig {
            enable_ambient_losses: false,
            enable_conduction: false,
            enable_convection: false,
            enable_radiation: true,
            ..CombustionConfig::default()
        };
        let mut world = CombustionWorld::new(cfg).unwrap();
        let mut stone = FuelProfile::non_combustible_stone();
        stone.emissivity = eps;

        let a = world
            .add_node(FuelNodeSpec {
                position: DVec3::new(0.0, 1.0, 0.0),
                surface_area_m2: area,
                fuel_kg: 0.0,
                structural_mass_kg: 500.0,
                initial_water_kg: 0.0,
                initial_temp_k: t1,
                profile: stone.clone(),
                rain_exposure: 0.0,
                wind_exposure: 0.0,
            })
            .unwrap();
        let b = world
            .add_node(FuelNodeSpec {
                position: DVec3::new(1.0, 1.0, 0.0),
                surface_area_m2: area,
                fuel_kg: 0.0,
                structural_mass_kg: 500.0,
                initial_water_kg: 0.0,
                initial_temp_k: t2,
                profile: stone,
                rain_exposure: 0.0,
                wind_exposure: 0.0,
            })
            .unwrap();
        world.link_nodes(a, b, 0.0, area, view).unwrap();

        // 1. Direct query matches exact textbook equation.
        let queried = world.link_radiative_flux_w(a, b).unwrap();
        let rel_err_query = (queried - expected_w).abs() / expected_w;
        assert!(rel_err_query < 1e-12, "queried {queried} vs expected {expected_w}");

        // 2. Integrated step energy transfer matches textbook equation within 1e-4 and conserves energy.
        let env = test_env(0.0, 0.0, 0.0, 20.0);
        let moment = env.at(0.0);
        let dt = 1e-3;
        let cap_a = world.node(a).unwrap().solid_heat_capacity_j_k();
        let cap_b = world.node(b).unwrap().solid_heat_capacity_j_k();
        let e_before = cap_a * t1 + cap_b * t2;

        world.step(dt, &moment, 0.0).unwrap();

        let t1_after = world.node(a).unwrap().temperature_k;
        let t2_after = world.node(b).unwrap().temperature_k;
        let measured_w = cap_b * (t2_after - t2) / dt;
        let rel_err_step = (measured_w - expected_w).abs() / expected_w;
        assert!(rel_err_step < 1e-4, "step flux {measured_w} W vs textbook {expected_w} W (err={rel_err_step})");

        let e_after = cap_a * t1_after + cap_b * t2_after;
        assert!((e_after - e_before).abs() < 1e-6, "radiative exchange must conserve closed-system energy");
    }

    #[test]
    fn heskestad_flame_height_matches_textbook() {
        // Textbook reference: Q = 1000 kW, D = 1.0 m => 0.235 * 1000^0.4 - 1.02 * 1.0 = 2.704499 m (~2.71 m).
        let lf = heskestad_flame_height_m(1_000.0, 1.0);
        let expected = 0.235 * libm::pow(1_000.0, 0.4) - 1.02;
        assert!((lf - expected).abs() < 1e-12);
        assert!((lf - 2.71).abs() / 2.71 < 0.01, "expected ~2.71 m within 1%, got {lf:.4} m");

        // Zero or tiny heat release clamps cleanly to 0.0.
        assert_eq!(heskestad_flame_height_m(0.0, 1.0), 0.0);
        assert_eq!(heskestad_flame_height_m(5.0, 2.0), 0.0);

        // Active burning FuelNode reports identical Heskestad flame height.
        let mut world = CombustionWorld::new(CombustionConfig::default()).unwrap();
        let id = world
            .add_node(FuelNodeSpec::exposed(DVec3::new(0.0, 1.0, 0.0), 2.0, 10.0, FuelProfile::pine_timber()))
            .unwrap();
        world.ignite(id, 900.0).unwrap();
        let env = test_env(0.0, 0.0, 0.0, 20.0);
        world.step(0.1, &env.at(0.0), 0.0).unwrap();
        let n = world.node(id).unwrap();
        assert!(n.heat_release_kw > 0.0);
        assert_eq!(
            n.flame_height_m.to_bits(),
            heskestad_flame_height_m(n.heat_release_kw, n.equivalent_diameter_m).to_bits()
        );
    }

    #[test]
    fn wind_driven_spread_faster_downwind_than_upwind() {
        // 7-node oak deck line along +X (East); wind blows East (+X) at 12 m/s (heading 90 deg).
        let mut world = CombustionWorld::grid(
            7,
            1,
            1.0,
            DVec3::new(0.0, 2.0, 0.0),
            &FuelProfile::dry_oak_deck(),
            3.5,
            CombustionConfig::default(),
        )
        .unwrap();

        let center = NodeId(3);
        let upwind = NodeId(2);
        let downwind = NodeId(4);
        let far_downwind = NodeId(5);
        world.ignite(center, 1_050.0).unwrap();

        let env = test_env(12.0, 90.0, 0.0, 22.0);
        let mut t_downwind_ign = None;
        let mut t_upwind_ign = None;

        for step in 0..800 {
            let t = step as f64 * 0.1;
            let moment = env.at(t);
            world.step(0.1, &moment, 0.0).unwrap();
            if t_downwind_ign.is_none() && world.node(downwind).unwrap().state == FireState::Ignited {
                t_downwind_ign = Some(t);
            }
            if t_upwind_ign.is_none() && world.node(upwind).unwrap().state == FireState::Ignited {
                t_upwind_ign = Some(t);
            }
        }

        let td = t_downwind_ign.expect("downwind timber node must ignite under 12 m/s wind");
        if let Some(tu) = t_upwind_ign {
            assert!(td < tu, "downwind ignition ({td:.1}s) must be strictly faster than upwind ({tu:.1}s)");
        }
        assert!(
            world.node(downwind).unwrap().char_fraction > world.node(upwind).unwrap().char_fraction,
            "downwind node must char significantly more than upwind node"
        );
        assert!(
            world.node(far_downwind).unwrap().temperature_k > world.node(upwind).unwrap().temperature_k,
            "fire must propagate further downwind than upwind"
        );
    }

    #[test]
    fn stone_firebreak_never_ignites_and_blocks_spread() {
        let mut world = CombustionWorld::grid(
            5,
            1,
            1.0,
            DVec3::new(0.0, 1.5, 0.0),
            &FuelProfile::pine_timber(),
            3.0,
            CombustionConfig::default(),
        )
        .unwrap();

        // Place a heavy stone wall firebreak at node 2.
        let stone_id = NodeId(2);
        world.set_node_profile(stone_id, FuelProfile::non_combustible_stone(), 0.0, 200.0).unwrap();
        world.ignite(NodeId(1), 1_100.0).unwrap();

        let env = test_env(10.0, 90.0, 0.0, 20.0);
        for step in 0..500 {
            let moment = env.at(step as f64 * 0.1);
            world.step(0.1, &moment, 0.0).unwrap();
            let stone = world.node(stone_id).unwrap();
            assert_eq!(stone.state, FireState::NonCombustible);
            assert_eq!(stone.heat_release_kw, 0.0);
            assert_eq!(stone.char_fraction, 0.0);
        }

        // Stone warmed up thermally, yet pine beyond the stone firebreak stayed unignited.
        assert!(world.node(stone_id).unwrap().temperature_k > 310.0);
        assert_ne!(world.node(NodeId(3)).unwrap().state, FireState::Ignited);
    }

    #[test]
    fn wet_wood_boiling_plateau_and_ignition_delay() {
        // Closed-system heating of dry vs wet oak with identical constant power input.
        let cfg = CombustionConfig {
            enable_ambient_losses: false,
            enable_conduction: false,
            enable_convection: false,
            enable_radiation: false,
            ..CombustionConfig::default()
        };
        let mut world = CombustionWorld::new(cfg).unwrap();
        let dry = world
            .add_node(FuelNodeSpec {
                position: DVec3::new(0.0, 1.0, 0.0),
                surface_area_m2: 1.0,
                fuel_kg: 4.0,
                structural_mass_kg: 0.0,
                initial_water_kg: 0.0,
                initial_temp_k: 293.15,
                profile: FuelProfile::dry_oak_deck(),
                rain_exposure: 0.0,
                wind_exposure: 0.0,
            })
            .unwrap();
        let wet = world
            .add_node(FuelNodeSpec {
                position: DVec3::new(5.0, 1.0, 0.0),
                surface_area_m2: 1.0,
                fuel_kg: 4.0,
                structural_mass_kg: 0.0,
                initial_water_kg: 1.0, // 1 kg water => 2.26 MJ latent heat plateau
                initial_temp_k: 293.15,
                profile: FuelProfile::dry_oak_deck(),
                rain_exposure: 0.0,
                wind_exposure: 0.0,
            })
            .unwrap();

        let power_w = 50_000.0; // 50 kW external heater
        let dt = 1.0;
        let mut dry_ign_s = None;
        let mut wet_ign_s = None;
        let mut plateau_steps = 0;

        for s in 1..=150 {
            world.add_heat(dry, power_w * dt).unwrap();
            world.add_heat(wet, power_w * dt).unwrap();

            let n_dry = world.node(dry).unwrap();
            let n_wet = world.node(wet).unwrap();

            if (n_wet.temperature_k - WATER_BOILING_K).abs() < 1e-6 && n_wet.water_kg > 0.0 {
                plateau_steps += 1;
            }
            if dry_ign_s.is_none() && n_dry.temperature_k >= n_dry.profile.ignition_temp_k {
                dry_ign_s = Some(s);
            }
            if wet_ign_s.is_none() && n_wet.temperature_k >= n_wet.profile.ignition_temp_k {
                wet_ign_s = Some(s);
            }
        }

        assert!(
            plateau_steps >= 40,
            "expected >=40 s boiling plateau at 373.15 K (2.26 MJ / 50 kW = 45.2 s), got {plateau_steps}"
        );
        let td = dry_ign_s.expect("dry node must reach ignition");
        let tw = wet_ign_s.expect("wet node must eventually dry and reach ignition");
        assert!(tw > td + 40, "wet wood must ignite much later than dry wood (dry={td}s, wet={tw}s)");
        assert_eq!(world.node(wet).unwrap().water_kg, 0.0);
    }

    #[test]
    fn heavy_rain_extinguishes_exposed_fire_while_sheltered_burns() {
        let mut world = CombustionWorld::new(CombustionConfig::default()).unwrap();
        let exposed = world
            .add_node(FuelNodeSpec {
                position: DVec3::new(0.0, 2.0, 0.0),
                surface_area_m2: 1.0,
                fuel_kg: 10.0,
                structural_mass_kg: 0.0,
                initial_water_kg: 0.0,
                initial_temp_k: 293.15,
                profile: FuelProfile::dry_oak_deck(),
                rain_exposure: 1.0,
                wind_exposure: 1.0,
            })
            .unwrap();
        let sheltered = world
            .add_node(FuelNodeSpec {
                position: DVec3::new(10.0, 2.0, 0.0),
                surface_area_m2: 1.0,
                fuel_kg: 10.0,
                structural_mass_kg: 0.0,
                initial_water_kg: 0.0,
                initial_temp_k: 293.15,
                profile: FuelProfile::dry_oak_deck(),
                rain_exposure: 0.0, // e.g. lower gun deck
                wind_exposure: 0.2,
            })
            .unwrap();

        world.ignite(exposed, 1_000.0).unwrap();
        world.ignite(sheltered, 1_000.0).unwrap();

        // Heavy tropical squall: 65 mm/h rain for 120 s (~5.6 MJ evaporative cooling + convective/rad losses
        // extracts the 7.26 MJ stored in 10 kg of 1000 K oak above 573 K).
        let storm = test_env(10.0, 0.0, 65.0, 18.0);
        for step in 0..1_200 {
            world.step(0.1, &storm.at(step as f64 * 0.1), 0.0).unwrap();
        }

        let exp_node = world.node(exposed).unwrap();
        let sh_node = world.node(sheltered).unwrap();
        assert_ne!(exp_node.state, FireState::Ignited, "heavy rain must extinguish open-deck fire");
        assert_eq!(exp_node.heat_release_kw, 0.0);
        assert!(exp_node.temperature_k < exp_node.profile.ignition_temp_k);

        assert_eq!(sh_node.state, FireState::Ignited, "sheltered lower-deck fire must keep burning");
        assert!(sh_node.heat_release_kw > 100.0);
    }

    #[test]
    fn bucket_water_douse_quenches_active_fire_via_latent_heat() {
        let mut world = CombustionWorld::new(CombustionConfig::default()).unwrap();
        let id = world
            .add_node(FuelNodeSpec::exposed(DVec3::new(0.0, 1.0, 0.0), 1.0, 4.0, FuelProfile::dry_oak_deck()))
            .unwrap();
        world.ignite(id, 1_050.0).unwrap();

        let env = test_env(3.0, 0.0, 0.0, 20.0);
        world.step(1.0, &env.at(0.0), 0.0).unwrap();
        assert_eq!(world.node(id).unwrap().state, FireState::Ignited);

        // Throw a 5 kg bucket of 20 C water onto the burning oak deck.
        let flashed_kg = world.apply_water(id, 5.0, 293.15).unwrap();
        let n = world.node(id).unwrap();
        assert!(flashed_kg > 0.5, "hot timber must flash part of bucket water to steam, got {flashed_kg} kg");
        assert!(n.temperature_k <= WATER_BOILING_K + 1e-6);
        assert_eq!(n.heat_release_kw, 0.0);
        assert_ne!(n.state, FireState::Ignited);
    }

    #[test]
    fn multi_deck_3d_buoyant_fire_spreads_faster_upward() {
        let mut world = CombustionWorld::new(CombustionConfig::default()).unwrap();
        let lower = world
            .add_node(FuelNodeSpec::exposed(DVec3::new(0.0, 0.5, 0.0), 1.0, 3.0, FuelProfile::pine_timber()))
            .unwrap();
        let mid = world
            .add_node(FuelNodeSpec::exposed(DVec3::new(0.0, 2.5, 0.0), 1.0, 3.0, FuelProfile::pine_timber()))
            .unwrap();
        let upper = world
            .add_node(FuelNodeSpec::exposed(DVec3::new(0.0, 4.5, 0.0), 1.0, 3.0, FuelProfile::pine_timber()))
            .unwrap();

        world.link_nodes(lower, mid, 0.05, 0.7, 0.35).unwrap();
        world.link_nodes(mid, upper, 0.05, 0.7, 0.35).unwrap();
        world.ignite(mid, 1_100.0).unwrap();

        let calm = test_env(0.0, 0.0, 0.0, 20.0);
        for step in 0..300 {
            world.step(0.1, &calm.at(step as f64 * 0.1), 0.0).unwrap();
        }

        let t_upper = world.node(upper).unwrap().temperature_k;
        let t_lower = world.node(lower).unwrap().temperature_k;
        assert!(
            t_upper > t_lower + 100.0,
            "buoyant hot gases must heat overhead deck ({t_upper:.1} K) far more than lower deck ({t_lower:.1} K)"
        );
    }

    #[test]
    fn buoyant_hot_puff_rises_above_cool_puff_and_expands_monotonically() {
        let mut sim = SmokeSim::new(SmokeConfig::default()).unwrap();
        let hot_id = sim
            .spawn_puff(SmokePuffSpec {
                position: DVec3::new(0.0, 2.0, 0.0),
                velocity: DVec3::ZERO,
                radius_m: 0.5,
                temperature_k: 850.0,
                smoke_mass_kg: 0.4,
                mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
                soot_density_factor: 0.5,
                max_age_s: 60.0,
                source: SmokeSourceKind::FirePlume,
            })
            .unwrap();
        let cool_id = sim
            .spawn_puff(SmokePuffSpec {
                position: DVec3::new(10.0, 2.0, 0.0),
                velocity: DVec3::ZERO,
                radius_m: 0.5,
                temperature_k: 293.15,
                smoke_mass_kg: 0.4,
                mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
                soot_density_factor: 0.5,
                max_age_s: 60.0,
                source: SmokeSourceKind::Custom,
            })
            .unwrap();

        let calm = test_env(0.0, 0.0, 0.0, 20.0);
        let mut prev_r = 0.5;
        let mut prev_t = 850.0;

        for step in 0..100 {
            sim.step(0.1, &calm.at(step as f64 * 0.1), 0.0).unwrap();
            let hot = sim.puffs().iter().find(|p| p.id == hot_id).unwrap();
            assert!(hot.radius_m > prev_r, "entrainment must expand puff radius monotonically");
            assert!(hot.temperature_k <= prev_t, "entrainment + radiation must cool hot puff monotonically");
            prev_r = hot.radius_m;
            prev_t = hot.temperature_k;
        }

        let hot = sim.puffs().iter().find(|p| p.id == hot_id).unwrap();
        let cool = sim.puffs().iter().find(|p| p.id == cool_id).unwrap();
        assert!(
            hot.position.y > cool.position.y + 8.0,
            "hot puff (y={:.2} m) must rise substantially above cool puff (y={:.2} m)",
            hot.position.y,
            cool.position.y
        );
    }

    #[test]
    fn wind_advects_smoke_plume_downwind() {
        let mut sim = SmokeSim::new(SmokeConfig::default()).unwrap();
        sim.add_emitter(SmokeEmitter {
            position: DVec3::new(0.0, 3.0, 0.0),
            heat_release_kw: 400.0,
            smoke_rate_kg_s: 0.08,
            exit_radius_m: 0.45,
            exit_velocity: DVec3::ZERO,
            mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
            soot_density_factor: 0.6,
            spawn_interval_s: 0.5,
            accumulator_s: 0.5,
            enabled: true,
            source: SmokeSourceKind::Chimney,
        })
        .unwrap();

        // 10 m/s wind blowing East (+X, heading 90 deg).
        let windy = test_env(10.0, 90.0, 0.0, 18.0);
        for step in 0..100 {
            sim.step(0.1, &windy.at(step as f64 * 0.1), 0.0).unwrap();
        }

        assert!(sim.puffs().len() >= 15);
        let max_x = sim.puffs().iter().map(|p| p.position.x).fold(f64::NEG_INFINITY, f64::max);
        let max_y = sim.puffs().iter().map(|p| p.position.y).fold(f64::NEG_INFINITY, f64::max);
        assert!(max_x > 40.0, "plume must drift strongly downwind (+X), got max_x={max_x:.1} m");
        // Briggs (1969) bent-over plume rise for Q=400 kW, U=10 m/s, x~80 m predicts ~3.5-4.0 m rise
        // above the 3.0 m stack (y ~ 6.5-7.0 m).
        assert!(max_y > 5.5, "buoyant chimney plume must rise above 3 m emitter, got max_y={max_y:.1} m");
    }

    #[test]
    fn cannon_broadside_decelerates_and_transmittance_recovers() {
        let mut sim = SmokeSim::new(SmokeConfig::default()).unwrap();
        let charge_kg = 3.0;
        let ids =
            sim.spawn_cannon_blast(DVec3::new(0.0, 3.0, 0.0), DVec3::new(1.0, 0.05, 0.0), charge_kg, 293.15).unwrap();
        assert_eq!(ids.len(), 5);

        // Exact 55% black-powder particulate mass conservation on spawn.
        let mass_0: f64 = sim.puffs().iter().map(|p| p.smoke_mass_kg).sum();
        assert!((mass_0 - 0.55 * charge_kg).abs() < 1e-12);

        let initial_speed = sim.puffs()[0].velocity.length();
        assert!(initial_speed > 35.0);

        let env = test_env(8.0, 0.0, 0.0, 20.0); // 8 m/s wind blowing North (-Z), crosswind to +X barrel!

        // Step 0.5 s: muzzle jet decelerates sharply into a dense drifting smog bank in front of cannon.
        for s in 0..10 {
            sim.step(0.05, &env.at(s as f64 * 0.05), 0.0).unwrap();
        }
        let speed_after_half_s = sim.puffs()[0].velocity.length();
        assert!(
            speed_after_half_s < 0.5 * initial_speed,
            "muzzle jet must decelerate rapidly via entrainment + drag ({initial_speed:.1} -> {speed_after_half_s:.1} m/s)"
        );

        // Measure sightline right through the cannon smog bank (looking parallel to ship side along Z).
        let cloud_x = sim.puffs().iter().map(|p| p.position.x).sum::<f64>() / (sim.puffs().len() as f64);
        let cloud_y = sim.puffs().iter().map(|p| p.position.y).sum::<f64>() / (sim.puffs().len() as f64);
        let ray_start = DVec3::new(cloud_x, cloud_y, 15.0);
        let ray_end = DVec3::new(cloud_x, cloud_y, -15.0);
        let t_dense = sim.ray_transmittance(ray_start, ray_end, 120);
        assert!(t_dense < 0.05, "fresh cannon smog must heavily obscure vision, got T={t_dense:.4}");

        // Advance 25 s: cloud drifts downwind (-Z) and disperses; sightline clears cleanly.
        for s in 0..250 {
            sim.step(0.1, &env.at(0.5 + s as f64 * 0.1), 0.0).unwrap();
        }
        let t_cleared = sim.ray_transmittance(ray_start, ray_end, 120);
        assert!(t_cleared > 0.85, "sightline must recover as smog disperses and drifts downwind, got T={t_cleared:.4}");
    }

    #[test]
    fn beer_lambert_quadrature_matches_exact_erf_and_closed_form() {
        let mut sim = SmokeSim::new(SmokeConfig::default()).unwrap();
        let r = 2.0;
        let mass = 0.005; // 5 g smoke
        let km = 5_000.0;
        sim.spawn_puff(SmokePuffSpec {
            position: DVec3::ZERO,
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

        // Long centered ray through origin: exact infinite optical depth tau = K_m * M / (2 * pi * r^2).
        let start = DVec3::new(-20.0, 0.0, 0.0);
        let end = DVec3::new(20.0, 0.0, 0.0);
        let expected_tau = (km * mass) / (std::f64::consts::TAU * r * r);
        let expected_t = libm::exp(-expected_tau);

        let t_exact = sim.ray_transmittance_exact(start, end);
        let t_quad = sim.ray_transmittance(start, end, 200);
        assert!((t_exact - expected_t).abs() < 1e-9, "exact {t_exact} vs closed-form {expected_t}");
        assert!((t_quad - t_exact).abs() < 1e-3, "quadrature {t_quad} vs exact {t_exact}");

        // Check FogSample Koschmieder visibility consistency at center.
        let sample = sim.sample_fog(DVec3::ZERO, 293.15);
        assert!(sample.extinction_per_m > 0.0);
        assert!((sample.visibility_m * sample.extinction_per_m - 3.912_023_005_428_146).abs() < 1e-6);
    }

    #[test]
    fn rain_washes_out_airborne_smoke_mass() {
        let mut dry_sim = SmokeSim::new(SmokeConfig::default()).unwrap();
        let mut wet_sim = SmokeSim::new(SmokeConfig::default()).unwrap();

        dry_sim.spawn_cannon_blast(DVec3::new(0.0, 3.0, 0.0), DVec3::X, 3.0, 293.15).unwrap();
        wet_sim.spawn_cannon_blast(DVec3::new(0.0, 3.0, 0.0), DVec3::X, 3.0, 293.15).unwrap();

        let dry_env = test_env(4.0, 90.0, 0.0, 18.0);
        let wet_env = test_env(4.0, 90.0, 50.0, 18.0);

        for s in 0..200 {
            let t = s as f64 * 0.1;
            dry_sim.step(0.1, &dry_env.at(t), 0.0).unwrap();
            wet_sim.step(0.1, &wet_env.at(t), 0.0).unwrap();
        }

        let m_dry = dry_sim.metrics().total_smoke_mass_kg;
        let m_wet = wet_sim.metrics().total_smoke_mass_kg;
        assert!(m_wet < 0.90 * m_dry, "50 mm/h rain must wash out airborne smoke (dry={m_dry:.3}, wet={m_wet:.3})");
    }

    #[test]
    fn coupled_combustion_spawns_buoyant_smoke_puffs() {
        let mut world = CombustionWorld::grid(
            2,
            2,
            1.0,
            DVec3::new(0.0, 2.0, 0.0),
            &FuelProfile::tarred_canvas_sail(),
            2.0,
            CombustionConfig::default(),
        )
        .unwrap();
        let mut smoke = SmokeSim::new(SmokeConfig::default()).unwrap();

        world.ignite(NodeId(0), 1_000.0).unwrap();
        let env = test_env(6.0, 90.0, 0.0, 20.0);

        let mut spawned = 0;
        for s in 0..60 {
            let tel = world.step_with_smoke(0.1, &env.at(s as f64 * 0.1), 0.0, &mut smoke).unwrap();
            spawned += tel.puffs_spawned;
        }

        assert!(spawned >= 10, "burning sail must spawn buoyant smoke puffs, got {spawned}");
        assert!(smoke.metrics().active_puffs >= 10);
        assert!(smoke.metrics().total_smoke_mass_kg > 0.01);
        assert!(smoke.metrics().max_altitude_m > 5.0);
    }

    #[test]
    fn ron_round_trip_and_validation_rejects_bad_configs() {
        let presets = [
            FuelProfile::dry_oak_deck(),
            FuelProfile::pine_timber(),
            FuelProfile::tarred_canvas_sail(),
            FuelProfile::dry_grass_brush(),
            FuelProfile::lamp_oil(),
            FuelProfile::black_powder_charge(),
            FuelProfile::non_combustible_stone(),
        ];
        for p in presets {
            let ron = p.to_ron().expect("serialize fuel preset");
            let parsed = FuelProfile::from_ron(&ron).expect("parse fuel preset");
            assert_eq!(p, parsed);
        }

        let c_cfg = CombustionConfig::default();
        assert_eq!(CombustionConfig::from_ron(&c_cfg.to_ron().unwrap()).unwrap(), c_cfg);

        let s_cfg = SmokeConfig::default();
        assert_eq!(SmokeConfig::from_ron(&s_cfg.to_ron().unwrap()).unwrap(), s_cfg);

        // Reject NaNs, infinities, out-of-range values, and invalid runtime calls.
        let mut bad_fuel = FuelProfile::dry_oak_deck();
        bad_fuel.ignition_temp_k = f64::NAN;
        assert!(matches!(bad_fuel.validate(), Err(FireError::InvalidConfig(_))));

        let mut bad_flame = FuelProfile::pine_timber();
        bad_flame.flame_temperature_k = bad_flame.ignition_temp_k - 10.0;
        assert!(matches!(bad_flame.validate(), Err(FireError::InvalidConfig(_))));

        let bad_smoke = SmokeConfig { max_puffs: 0, ..SmokeConfig::default() };
        assert!(matches!(bad_smoke.validate(), Err(FireError::InvalidConfig(_))));

        let bad_smoke_inf = SmokeConfig { entrainment_alpha: f64::INFINITY, ..SmokeConfig::default() };
        assert!(matches!(bad_smoke_inf.validate(), Err(FireError::InvalidConfig(_))));

        assert!(matches!(FuelProfile::from_ron("(unknown_field: 1)"), Err(FireError::ParseError(_))));

        let mut world = CombustionWorld::new(CombustionConfig::default()).unwrap();
        let a = world.add_node(FuelNodeSpec::exposed(DVec3::ZERO, 1.0, 2.0, FuelProfile::dry_oak_deck())).unwrap();
        assert!(matches!(world.link_nodes(a, a, 0.1, 0.5, 0.3), Err(FireError::SelfLink(0))));
        assert!(matches!(world.link_nodes(a, NodeId(99), 0.1, 0.5, 0.3), Err(FireError::UnknownNode(99))));

        let env = test_env(0.0, 0.0, 0.0, 20.0);
        assert!(matches!(world.step(0.0, &env.at(0.0), 0.0), Err(FireError::InvalidStep(_))));
        assert!(matches!(world.step(f64::NAN, &env.at(0.0), 0.0), Err(FireError::InvalidStep(_))));
    }

    #[test]
    fn bit_exact_determinism_combustion_and_smoke() {
        let run_once = || {
            let mut world = CombustionWorld::grid(
                4,
                3,
                1.0,
                DVec3::new(0.0, 2.0, 0.0),
                &FuelProfile::dry_oak_deck(),
                3.5,
                CombustionConfig::default(),
            )
            .unwrap();
            let mut smoke = SmokeSim::new(SmokeConfig::default()).unwrap();
            world.ignite(NodeId(4), 1_050.0).unwrap();
            smoke.spawn_cannon_blast(DVec3::new(0.0, 3.0, 0.0), DVec3::new(1.0, 0.1, 0.2), 2.5, 293.15).unwrap();

            let env = test_env(9.5, 65.0, 8.0, 19.0);
            for step in 0..120 {
                let t = step as f64 * (1.0 / 30.0);
                let moment = env.at(t);
                if step == 60 {
                    world.apply_water(NodeId(4), 1.5, 290.0).unwrap();
                }
                world.step_with_smoke(1.0 / 30.0, &moment, 0.0, &mut smoke).unwrap();
            }
            let trans = smoke.ray_transmittance(DVec3::new(0.0, 3.5, -10.0), DVec3::new(12.0, 4.5, 10.0), 64);
            (world, smoke, trans)
        };

        let (w1, s1, t1) = run_once();
        let (w2, s2, t2) = run_once();

        assert_eq!(t1.to_bits(), t2.to_bits());
        assert_eq!(w1.nodes().len(), w2.nodes().len());
        for (a, b) in w1.nodes().iter().zip(w2.nodes().iter()) {
            assert_eq!(a.temperature_k.to_bits(), b.temperature_k.to_bits());
            assert_eq!(a.fuel_kg.to_bits(), b.fuel_kg.to_bits());
            assert_eq!(a.char_kg.to_bits(), b.char_kg.to_bits());
            assert_eq!(a.water_kg.to_bits(), b.water_kg.to_bits());
            assert_eq!(a.flame_height_m.to_bits(), b.flame_height_m.to_bits());
            assert_eq!(a.heat_release_kw.to_bits(), b.heat_release_kw.to_bits());
        }
        assert_eq!(s1.puffs().len(), s2.puffs().len());
        for (a, b) in s1.puffs().iter().zip(s2.puffs().iter()) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.position.x.to_bits(), b.position.x.to_bits());
            assert_eq!(a.position.y.to_bits(), b.position.y.to_bits());
            assert_eq!(a.position.z.to_bits(), b.position.z.to_bits());
            assert_eq!(a.velocity.x.to_bits(), b.velocity.x.to_bits());
            assert_eq!(a.velocity.y.to_bits(), b.velocity.y.to_bits());
            assert_eq!(a.velocity.z.to_bits(), b.velocity.z.to_bits());
            assert_eq!(a.radius_m.to_bits(), b.radius_m.to_bits());
            assert_eq!(a.temperature_k.to_bits(), b.temperature_k.to_bits());
            assert_eq!(a.smoke_mass_kg.to_bits(), b.smoke_mass_kg.to_bits());
        }
    }
}
