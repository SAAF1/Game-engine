//! Runnable demonstration and release microbenchmark for `eng-world`.
//!
//! Exercises:
//! 1. Hybrid procedural + hand-authored archipelago (stamps + Catmull-Rom road + biome scatter).
//! 2. Floating-origin precision at 500 km from world `(0, 0, 0)`.
//! 3. Slow ship voyage (`8 m/s`) with `StreamConfig::sailing_preset()`.
//! 4. High-speed flight (`80 m/s`, `10 km` at `60 Hz`) with `StreamConfig::flight_preset()`.
//! 5. Real wall-clock timings for terrain point queries, chunk heightgrids, streaming steps, and scatter.

use eng_world::{
    BiomeKind, ChunkCoord, FloatingOrigin, HeightStamp, RoadInterpolation, RoadPoint, RoadSpline, ScatterConfig,
    StampFalloff, StampOp, StreamConfig, StreamManager, TerrainField, TerrainSpec, Viewer, WorldPos,
    generate_chunk_scatter,
};
use glam::DVec3;
use std::time::Instant;

fn build_demo_archipelago() -> TerrainField {
    let mut spec = TerrainSpec::archipelago(20_260_601);
    spec.stamps.push(HeightStamp {
        name: "home_island_uplift".to_owned(),
        center_xz: [0.0, 0.0],
        inner_radius_m: 180.0,
        outer_radius_m: 420.0,
        op: StampOp::Add,
        value_m: 65.0,
        falloff: StampFalloff::Quintic,
    });
    spec.stamps.push(HeightStamp {
        name: "port_royal_harbor_pad".to_owned(),
        center_xz: [160.0, -90.0],
        inner_radius_m: 45.0,
        outer_radius_m: 95.0,
        op: StampOp::Flatten,
        value_m: 8.0,
        falloff: StampFalloff::Cosine,
    });
    spec.stamps.push(HeightStamp {
        name: "harbor_shipping_channel".to_owned(),
        center_xz: [265.0, -90.0],
        inner_radius_m: 30.0,
        outer_radius_m: 70.0,
        op: StampOp::Carve,
        value_m: -12.0,
        falloff: StampFalloff::Cubic,
    });
    spec.stamps.push(HeightStamp {
        name: "volcanic_spire".to_owned(),
        center_xz: [-140.0, -110.0],
        inner_radius_m: 25.0,
        outer_radius_m: 140.0,
        op: StampOp::Add,
        value_m: 190.0,
        falloff: StampFalloff::Quintic,
    });
    spec.roads.push(RoadSpline {
        name: "harbor_to_ridge_road".to_owned(),
        points: vec![
            RoadPoint { x: 160.0, z: -90.0, elevation_m: Some(8.0) },
            RoadPoint { x: 75.0, z: -45.0, elevation_m: Some(26.0) },
            RoadPoint { x: -20.0, z: -15.0, elevation_m: Some(42.0) },
            RoadPoint { x: -110.0, z: 40.0, elevation_m: None },
        ],
        half_width_m: 4.5,
        embankment_width_m: 9.0,
        interpolation: RoadInterpolation::CatmullRom { subdivisions_per_segment: 12 },
        min_elevation_m: Some(3.0),
        profile_smoothing_passes: 2,
    });

    // Verify RON round-trip cleanly as part of startup.
    let ron = spec.to_ron().expect("serialize terrain spec");
    let reloaded = TerrainSpec::from_ron(&ron).expect("parse terrain spec");
    TerrainField::new(reloaded).expect("compile hybrid terrain field")
}

fn main() {
    println!("=== eng-world Demo & Benchmark ===\n");

    let terrain = build_demo_archipelago();
    let scatter_cfg = ScatterConfig::archipelago_default();

    // 1. Floating-origin precision check at 500 km.
    let far_world = WorldPos::new(500_000.0, 220.0, -490_000.0);
    let mut fo_far = FloatingOrigin::new(WorldPos::ZERO, 512.0).unwrap();
    let _ = fo_far.update(far_world);
    let probe = WorldPos(far_world.0 + DVec3::new(345.6789, -123.4567, 412.3456));
    let local = fo_far.world_to_local(probe);
    let rt_err_um = probe.distance_to(fo_far.local_to_world(local)) * 1e6;
    println!(
        "[1] Floating Origin @ 500 km: local=({:.2}, {:.2}, {:.2}) m, round-trip error = {:.2} um",
        local.0.x, local.0.y, local.0.z, rt_err_um
    );

    // 2. Terrain point-query & chunk heightmap benchmarks.
    let sample_count = 50_000usize;
    let t0 = Instant::now();
    let mut elev_acc = 0.0_f64;
    for i in 0..sample_count {
        let x = ((i % 250) as f64 - 125.0) * 4.0;
        let z = ((i / 250) as f64 - 100.0) * 4.0;
        elev_acc += terrain.sample(x, z).elevation_m;
    }
    let sample_elapsed = t0.elapsed();
    let ns_per_sample = sample_elapsed.as_secs_f64() * 1e9 / sample_count as f64;
    println!(
        "[2] TerrainField::sample ({sample_count} pts): {:.2} ms total ({:.1} ns/sample, checksum={:.1})",
        sample_elapsed.as_secs_f64() * 1e3,
        ns_per_sample,
        elev_acc
    );

    let grid_chunks = 64usize;
    let t1 = Instant::now();
    let mut min_h = f64::INFINITY;
    let mut max_h = f64::NEG_INFINITY;
    for i in 0..grid_chunks {
        let cx = (i % 8) as i64 - 4;
        let cz = (i / 8) as i64 - 4;
        let grid = terrain.sample_chunk_grid(ChunkCoord::new(0, cx, cz), 64.0, 33).unwrap();
        min_h = min_h.min(grid.min_elevation_m);
        max_h = max_h.max(grid.max_elevation_m);
    }
    let grid_elapsed = t1.elapsed();
    let us_per_grid = grid_elapsed.as_secs_f64() * 1e6 / grid_chunks as f64;
    println!(
        "[3] ChunkHeightGrid 33x33 ({grid_chunks} chunks): {:.2} ms total ({:.1} us/chunk, elev=[{:.1}, {:.1}] m)",
        grid_elapsed.as_secs_f64() * 1e3,
        us_per_grid,
        min_h,
        max_h
    );

    // 3. Chunk-boundary-safe biome scatter benchmark over the island (6 x 6 LOD0 chunks).
    let t2 = Instant::now();
    let mut total_insts = 0usize;
    let mut pine_count = 0usize;
    let mut shrub_count = 0usize;
    let mut boulder_count = 0usize;
    let mut biome_counts = [0usize; 5];
    let scatter_chunks = 36usize;
    for cz in -3..3 {
        for cx in -3..3 {
            let insts = generate_chunk_scatter(&terrain, ChunkCoord::new(0, cx, cz), 64.0, &scatter_cfg.rules).unwrap();
            total_insts += insts.len();
            for inst in &insts {
                match inst.rule_index {
                    0 => pine_count += 1,
                    1 => shrub_count += 1,
                    _ => boulder_count += 1,
                }
                let bi = match inst.biome {
                    BiomeKind::Seabed => 0,
                    BiomeKind::Beach => 1,
                    BiomeKind::Grassland => 2,
                    BiomeKind::Forest => 3,
                    BiomeKind::AlpineRock => 4,
                };
                biome_counts[bi] += 1;
            }
        }
    }
    let scatter_elapsed = t2.elapsed();
    let us_per_scatter = scatter_elapsed.as_secs_f64() * 1e6 / scatter_chunks as f64;
    println!(
        "[4] Chunk Scatter ({scatter_chunks} LOD0 chunks, 3 rules): {:.2} ms total ({:.1} us/chunk)",
        scatter_elapsed.as_secs_f64() * 1e3,
        us_per_scatter
    );
    println!(
        "    instances={total_insts} (pines={pine_count}, shrubs={shrub_count}, boulders={boulder_count}), biomes=[seabed={}, beach={}, grass={}, forest={}, rock={}]",
        biome_counts[0], biome_counts[1], biome_counts[2], biome_counts[3], biome_counts[4]
    );

    // 4. Slow sailing ship voyage (8 m/s, 3,600 steps = 60 s simulated, 480 m sailed).
    let sail_cfg = StreamConfig::sailing_preset();
    let mut sail_mgr = StreamManager::new(sail_cfg).unwrap();
    let mut sail_origin = FloatingOrigin::new(WorldPos::new(350.0, 2.0, 200.0), 512.0).unwrap();
    let sail_vel = DVec3::new(-8.0, 0.0, -3.0);
    let mut sail_pos = sail_origin.origin();
    sail_mgr.warmup(&[Viewer::new(sail_pos, sail_vel)]);

    let sail_steps = 3_600usize;
    let mut sail_step_us = Vec::with_capacity(sail_steps);
    let t3 = Instant::now();
    for _ in 0..sail_steps {
        sail_pos.0 += sail_vel * (1.0 / 60.0);
        let _ = sail_origin.update(sail_pos);
        let ts = Instant::now();
        let _ = sail_mgr.step(sail_pos, sail_vel);
        sail_step_us.push(ts.elapsed().as_secs_f64() * 1e6);
    }
    let sail_elapsed = t3.elapsed();
    sail_step_us.sort_by(f64::total_cmp);
    let sail_p50 = sail_step_us[sail_steps / 2];
    let sail_p95 = sail_step_us[(sail_steps * 95) / 100];
    let sail_m = sail_mgr.metrics();
    println!(
        "[5] Ship Voyage (8.5 m/s, {sail_steps} steps @ 60 Hz): {:.2} ms total ({:.1} us avg, {:.1} us p50, {:.1} us p95)",
        sail_elapsed.as_secs_f64() * 1e3,
        sail_elapsed.as_secs_f64() * 1e6 / sail_steps as f64,
        sail_p50,
        sail_p95
    );
    println!(
        "    peak_loaded={}/{}, total_loads={}, total_unloads={}, rebases={}",
        sail_m.peak_loaded_count,
        sail_mgr.config().max_loaded_chunks,
        sail_m.total_loads,
        sail_m.total_unloads,
        sail_origin.rebase_count()
    );

    // 5. High-speed flight over 10 km at 80 m/s (7,500 steps @ 60 Hz).
    let flight_cfg = StreamConfig::flight_preset();
    let mut flight_mgr = StreamManager::new(flight_cfg).unwrap();
    let mut flight_origin = FloatingOrigin::new(WorldPos::new(0.0, 280.0, 0.0), 512.0).unwrap();
    let flight_dir = DVec3::new(0.8, 0.0, -0.6);
    let flight_vel = flight_dir * 80.0;
    let mut flight_pos = flight_origin.origin();
    flight_mgr.warmup(&[Viewer::new(flight_pos, flight_vel)]);

    let flight_steps = 7_500usize;
    let mut missing_ahead_lod01 = 0usize;
    let mut flight_step_us = Vec::with_capacity(flight_steps);
    let t4 = Instant::now();
    for _ in 0..flight_steps {
        flight_pos.0 += flight_vel * (1.0 / 60.0);
        let _ = flight_origin.update(flight_pos);
        let ts = Instant::now();
        let _ = flight_mgr.step(flight_pos, flight_vel);
        flight_step_us.push(ts.elapsed().as_secs_f64() * 1e6);
        for &c in flight_mgr.desired_chunks() {
            if c.lod <= 1 && !flight_mgr.is_loaded(c) {
                let center = c.center_world_xz(flight_mgr.config().base_chunk_m);
                let ahead = (center.x - flight_pos.0.x) * flight_dir.x + (center.y - flight_pos.0.z) * flight_dir.z;
                if ahead >= 0.0 {
                    missing_ahead_lod01 += 1;
                }
            }
        }
    }
    let flight_elapsed = t4.elapsed();
    flight_step_us.sort_by(f64::total_cmp);
    let flight_p50 = flight_step_us[flight_steps / 2];
    let flight_p95 = flight_step_us[(flight_steps * 95) / 100];
    let fm = flight_mgr.metrics();
    println!(
        "[6] Flight Test (80 m/s, 10 km, {flight_steps} steps @ 60 Hz): {:.2} ms total ({:.1} us avg, {:.1} us p50, {:.1} us p95)",
        flight_elapsed.as_secs_f64() * 1e3,
        flight_elapsed.as_secs_f64() * 1e6 / flight_steps as f64,
        flight_p50,
        flight_p95
    );
    println!(
        "    peak_loaded={}/{}, total_loads={}, total_unloads={}, rebases={}, missing_ahead_lod01={}",
        fm.peak_loaded_count,
        flight_mgr.config().max_loaded_chunks,
        fm.total_loads,
        fm.total_unloads,
        flight_origin.rebase_count(),
        missing_ahead_lod01
    );
}
