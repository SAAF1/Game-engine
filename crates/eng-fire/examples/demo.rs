//! Runnable showcase and real release-mode benchmark for `eng-fire`.
//!
//! Run with:
//! `cargo run --release -p eng-fire --example demo`

use eng_core::{DT, DVec3};
use eng_env::{Changes, Climate, Conditions, Environment, Surface};
use eng_fire::{
    CombustionConfig, CombustionWorld, FuelNodeSpec, FuelProfile, NodeId, SmokeConfig, SmokeSim,
    heskestad_flame_height_m,
};
use std::time::Instant;

fn make_env(wind_speed_10m: f64, wind_heading_deg: f64, rain_mm_h: f64, temp_c: f64, seed: u64) -> Environment {
    let cloud_cover = if rain_mm_h > 0.0 { 0.92 } else { 0.25 };
    let climate = Climate {
        surface: Surface::Sea,
        changes: Changes::default(),
        timeline: vec![Conditions {
            hour: 0.0,
            wind_speed_10m,
            wind_heading_deg,
            gustiness: 0.5,
            cloud_cover,
            rain_mm_h,
            clear_visibility_m: 25_000.0,
            temperature_c: temp_c,
            humidity: if rain_mm_h > 0.0 { 0.95 } else { 0.50 },
        }],
    };
    Environment::new(climate, seed).expect("valid demo climate")
}

fn run_deck_fire_and_rain_demo() {
    println!("=== 1. Wind-Driven Deck & Rigging Fire + Rain Extinguishment ===");
    // 10 x 3 oak deck (30 nodes) + 2 overhead tarred canvas sail nodes linked in 3D.
    let mut world = CombustionWorld::grid(
        10,
        3,
        1.0,
        DVec3::new(0.0, 2.5, -1.0),
        &FuelProfile::dry_oak_deck(),
        3.5,
        CombustionConfig::default(),
    )
    .expect("grid");

    // Place a stone galley hearth firebreak across column x = 7.
    for iz in 0..3 {
        world
            .set_node_profile(NodeId(iz * 10 + 7), FuelProfile::non_combustible_stone(), 0.0, 220.0)
            .expect("stone firebreak");
    }

    // Add two overhead tarred canvas sail nodes 2.2 m above the deck (3D non-grid links!).
    let sail_a = world
        .add_node(FuelNodeSpec::exposed(DVec3::new(3.0, 4.7, 0.0), 2.5, 2.0, FuelProfile::tarred_canvas_sail()))
        .expect("sail a");
    let sail_b = world
        .add_node(FuelNodeSpec::exposed(DVec3::new(4.0, 4.7, 0.0), 2.5, 2.0, FuelProfile::tarred_canvas_sail()))
        .expect("sail b");
    world.link_nodes(NodeId(13), sail_a, 0.04, 1.2, 0.45).expect("deck->sail");
    world.link_nodes(sail_a, sail_b, 0.05, 1.4, 0.50).expect("sail->sail");

    // Ignite deck node (2, 1) under a 12 m/s East (+X) wind.
    world.ignite(NodeId(12), 1_050.0).expect("ignite");
    let mut smoke = SmokeSim::new(SmokeConfig::default()).expect("smoke");

    let dry_wind = make_env(12.0, 90.0, 0.0, 21.0, 101);
    let squall = make_env(12.0, 90.0, 65.0, 17.0, 102);

    println!(
        "{:>6} | {:>7} | {:>8} | {:>9} | {:>7} | {:>8} | {:>6}",
        "t (s)", "burning", "Q (kW)", "L_f (m)", "Tmax(K)", "char max", "puffs"
    );
    for sec in 1..=105 {
        let env = if sec <= 60 { &dry_wind } else { &squall };
        for sub in 0..10 {
            let t = (sec - 1) as f64 + sub as f64 * 0.1;
            let moment = env.at(t);
            world.step_with_smoke(0.1, &moment, 0.0, &mut smoke).expect("step");
        }
        // At t = 75 s, crew splashes a 4 kg water bucket on the overhead sails.
        if sec == 75 {
            for id in [sail_a, sail_b] {
                let _ = world.apply_water(id, 4.0, 290.0);
            }
        }
        if sec == 1 || sec == 20 || sec == 40 || sec == 50 || sec == 60 || sec == 75 || sec == 90 || sec == 105 {
            let m = world.metrics();
            let max_char = world.nodes().iter().map(|n| n.char_fraction).fold(0.0_f64, f64::max);
            let phase = if sec <= 60 { "dry 12 m/s" } else { "65 mm/h rain" };
            println!(
                "{:>6} | {:>7} | {:>8.1} | {:>9.2} | {:>7.1} | {:>7.1}% | {:>6}  ({})",
                sec,
                m.burning_nodes,
                m.total_heat_release_kw,
                m.max_flame_height_m,
                m.max_temperature_k,
                max_char * 100.0,
                smoke.metrics().active_puffs,
                phase
            );
        }
    }
    println!(
        "Reference Heskestad check: Q = 1000 kW, D = 1.0 m -> L_f = {:.4} m\n",
        heskestad_flame_height_m(1_000.0, 1.0)
    );
}

fn run_broadside_smog_demo() {
    println!("=== 2. 10-Cannon Broadside Battle-Smog Plume & Beer-Lambert Visibility ===");
    let mut smoke = SmokeSim::new(SmokeConfig::default()).expect("smoke");
    let env = make_env(8.0, 0.0, 0.0, 19.0, 202); // 8 m/s wind blowing North (-Z), across +X gun ports

    // Fire 10 18-pounder cannons spaced 2.5 m along the ship's port broadside (z = -11.25..+11.25 m).
    for i in 0..10 {
        let z = -11.25 + i as f64 * 2.5;
        let muzzle = DVec3::new(0.0, 3.2, z);
        let dir = DVec3::new(1.0, 0.06, 0.0);
        smoke.spawn_cannon_blast(muzzle, dir, 2.8, 292.15).expect("cannon blast");
    }

    // Sightline parallel to the broadside 6 m outboard, looking across the gun deck smoke wall.
    let ray_a = DVec3::new(6.0, 4.5, 16.0);
    let ray_b = DVec3::new(6.0, 4.5, -16.0);

    println!(
        "{:>6} | {:>6} | {:>8} | {:>8} | {:>8} | {:>10} | {:>10}",
        "t (s)", "puffs", "mean_r", "max_y", "mean_z", "T_quad", "T_exact"
    );
    let sample_times: [f64; 6] = [0.5, 2.0, 5.0, 10.0, 20.0, 35.0];
    let mut t: f64 = 0.0;
    for target_t in sample_times {
        while t + 1e-9 < target_t {
            let dt = (target_t - t).min(0.05);
            smoke.step(dt, &env.at(t), 0.0).expect("smoke step");
            t += dt;
        }
        let m = smoke.metrics();
        let mean_z = smoke.puffs().iter().map(|p| p.position.z).sum::<f64>() / (smoke.puffs().len().max(1) as f64);
        let t_quad = smoke.ray_transmittance(ray_a, ray_b, 96);
        let t_exact = smoke.ray_transmittance_exact(ray_a, ray_b);
        println!(
            "{:>6.1} | {:>6} | {:>7.2}m | {:>7.2}m | {:>7.1}m | {:>10.5} | {:>10.5}",
            t, m.active_puffs, m.mean_radius_m, m.max_altitude_m, mean_z, t_quad, t_exact
        );
    }
    println!();
}

fn run_performance_benchmark() {
    println!("=== 3. Release Performance Benchmark (200 Combustion Nodes + 500 Smoke Puffs) ===");
    let mut world = CombustionWorld::grid(
        20,
        10,
        1.0,
        DVec3::new(0.0, 2.0, 0.0),
        &FuelProfile::dry_oak_deck(),
        5.0,
        CombustionConfig::default(),
    )
    .expect("200-node grid");
    for iz in [2, 5, 8] {
        for ix in [2, 6, 10, 14] {
            world.ignite(NodeId(iz * 20 + ix), 1_050.0).expect("ignite");
        }
    }

    let mut smoke = SmokeSim::new(SmokeConfig { max_puffs: 500, ..SmokeConfig::default() }).expect("smoke");
    for i in 0..100 {
        let x = (i % 20) as f64 * 1.5;
        let z = (i / 20) as f64 * 2.5;
        smoke.spawn_cannon_blast(DVec3::new(x, 3.0, z), DVec3::new(1.0, 0.1, 0.0), 2.5, 293.15).expect("blast");
    }
    assert_eq!(world.nodes().len(), 200);
    assert_eq!(smoke.puffs().len(), 500);

    let env = make_env(10.0, 75.0, 2.0, 20.0, 303);

    // Warm-up 20 steps.
    for s in 0..20 {
        let moment = env.at(s as f64 * DT);
        world.step(DT, &moment, 0.0).expect("warmup comb");
        smoke.step(DT, &moment, 0.0).expect("warmup smoke");
    }

    let iters = 300;
    let mut comb_us = Vec::with_capacity(iters);
    let mut smoke_us = Vec::with_capacity(iters);
    let mut ray_us = Vec::with_capacity(iters);
    let mut ray_sink = 0.0;

    for s in 0..iters {
        let moment = env.at((20 + s) as f64 * DT);

        let t0 = Instant::now();
        world.step(DT, &moment, 0.0).expect("bench comb");
        comb_us.push(t0.elapsed().as_secs_f64() * 1e6);

        let t1 = Instant::now();
        smoke.step(DT, &moment, 0.0).expect("bench smoke");
        smoke_us.push(t1.elapsed().as_secs_f64() * 1e6);

        let t2 = Instant::now();
        ray_sink += smoke.ray_transmittance_exact(DVec3::new(-5.0, 4.0, 5.0), DVec3::new(40.0, 6.0, 5.0));
        ray_us.push(t2.elapsed().as_secs_f64() * 1e6);
    }

    let stats = |v: &mut Vec<f64>| -> (f64, f64, f64) {
        v.sort_by(|a, b| a.total_cmp(b));
        let mean = v.iter().sum::<f64>() / (v.len() as f64);
        let p50 = v[v.len() / 2];
        let p99 = v[(v.len() * 99) / 100];
        (mean, p50, p99)
    };

    let (cm, c50, c99) = stats(&mut comb_us);
    let (sm, s50, s99) = stats(&mut smoke_us);
    let (rm, r50, r99) = stats(&mut ray_us);

    println!(
        "Combustion (200 nodes, {} links) @ 60 Hz: mean = {:>7.1} us | p50 = {:>7.1} us | p99 = {:>7.1} us",
        world.links().len(),
        cm,
        c50,
        c99
    );
    println!(
        "SmokeSim   ({} puffs)            @ 60 Hz: mean = {:>7.1} us | p50 = {:>7.1} us | p99 = {:>7.1} us",
        smoke.puffs().len(),
        sm,
        s50,
        s99
    );
    println!(
        "Combined step (200 nodes + 500 puffs):   mean = {:>7.1} us ({:.3} ms, {:.2}% of 16.67 ms frame)",
        cm + sm,
        (cm + sm) / 1_000.0,
        (cm + sm) / 16_666.7 * 100.0
    );
    println!(
        "Exact Beer-Lambert ray query (500 puffs): mean = {:>6.2} us | p50 = {:>6.2} us | p99 = {:>6.2} us (acc={:.4})",
        rm, r50, r99, ray_sink
    );
}

fn main() {
    run_deck_fire_and_rain_demo();
    run_broadside_smog_demo();
    run_performance_benchmark();
}
