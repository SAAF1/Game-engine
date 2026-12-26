//! Runnable demonstration and release microbenchmark for `eng-world`.
//!
//! Exercises:
//! 1. Hybrid procedural + hand-authored archipelago (stamps + Catmull-Rom road + biome scatter).
//! 2. Floating-origin precision at 500 km from world `(0, 0, 0)`.
//! 3. Slow ship voyage (`8 m/s`) with `StreamConfig::sailing_preset()`.
//! 4. High-speed flight (`80 m/s`, `10 km` at `60 Hz`) with `StreamConfig::flight_preset()`.
//! 5. Real wall-clock timings for terrain point queries, chunk heightgrids, streaming steps, and scatter.

use eng_world::{
    ChunkCoord, FloatingOrigin, HeightStamp, RoadInterpolation, RoadPoint, RoadSpline, ScatterConfig, StampFalloff,
    StampOp, StreamConfig, StreamManager, TerrainField, TerrainSpec, Viewer, WorldPos, generate_chunk_scatter,
};
use glam::DVec3;
use std::time::Instant;

fn build_demo_archipelago() -> TerrainField {
    let mut spec = TerrainSpec::archipelago(20_260_601);
    for (name, center_xz, inner_radius_m, outer_radius_m, op, value_m, falloff) in [
        ("home_island_uplift", [0.0, 0.0], 180.0, 420.0, StampOp::Add, 65.0, StampFalloff::Quintic),
        ("port_royal_harbor_pad", [160.0, -90.0], 45.0, 95.0, StampOp::Flatten, 8.0, StampFalloff::Cosine),
        ("harbor_shipping_channel", [265.0, -90.0], 30.0, 70.0, StampOp::Carve, -12.0, StampFalloff::Cubic),
        ("volcanic_spire", [-140.0, -110.0], 25.0, 140.0, StampOp::Add, 190.0, StampFalloff::Quintic),
    ] {
        spec.stamps.push(HeightStamp {
            name: name.to_owned(),
            center_xz,
            inner_radius_m,
            outer_radius_m,
            op,
            value_m,
            falloff,
        });
    }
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
    let (mut total_insts, mut rule_counts, mut biome_counts, scatter_chunks) = (0usize, [0usize; 3], [0usize; 5], 36);
    for cz in -3..3 {
        for cx in -3..3 {
            let insts = generate_chunk_scatter(&terrain, ChunkCoord::new(0, cx, cz), 64.0, &scatter_cfg.rules).unwrap();
            total_insts += insts.len();
            for inst in &insts {
                rule_counts[inst.rule_index.min(2)] += 1;
                biome_counts[inst.biome as usize] += 1;
            }
        }
    }
    let scatter_elapsed = t2.elapsed();
    println!(
        "[4] Chunk Scatter ({scatter_chunks} LOD0 chunks, 3 rules): {:.2} ms total ({:.1} us/chunk)\n    instances={total_insts} (pines={}, shrubs={}, boulders={}), biomes=[seabed={}, beach={}, grass={}, forest={}, rock={}]",
        scatter_elapsed.as_secs_f64() * 1e3,
        scatter_elapsed.as_secs_f64() * 1e6 / scatter_chunks as f64,
        rule_counts[0],
        rule_counts[1],
        rule_counts[2],
        biome_counts[0],
        biome_counts[1],
        biome_counts[2],
        biome_counts[3],
        biome_counts[4]
    );

    // 4. Slow sailing ship voyage (8.5 m/s, 3,600 steps) and 5. High-speed flight (80 m/s, 7,500 steps).
    run_stream_bench(
        "[5] Ship Voyage (8.5 m/s, 3600 steps @ 60 Hz)",
        StreamConfig::sailing_preset(),
        WorldPos::new(350.0, 2.0, 200.0),
        DVec3::new(-8.0, 0.0, -3.0),
        3_600,
        false,
    );
    run_stream_bench(
        "[6] Flight Test (80 m/s, 10 km, 7500 steps @ 60 Hz)",
        StreamConfig::flight_preset(),
        WorldPos::new(0.0, 280.0, 0.0),
        DVec3::new(0.8, 0.0, -0.6) * 80.0,
        7_500,
        true,
    );
}

fn run_stream_bench(label: &str, cfg: StreamConfig, start: WorldPos, vel: DVec3, steps: usize, track_ahead: bool) {
    let mut mgr = StreamManager::new(cfg).unwrap();
    let mut origin = FloatingOrigin::new(start, 512.0).unwrap();
    let mut pos = origin.origin();
    let dir = vel.normalize_or_zero();
    mgr.warmup(&[Viewer::new(pos, vel)]);

    let mut missing_ahead_lod01 = 0usize;
    let mut step_us = Vec::with_capacity(steps);
    let t0 = Instant::now();
    for _ in 0..steps {
        pos.0 += vel * (1.0 / 60.0);
        let _ = origin.update(pos);
        let ts = Instant::now();
        let _ = mgr.step(pos, vel);
        step_us.push(ts.elapsed().as_secs_f64() * 1e6);
        if track_ahead {
            let base = mgr.config().base_chunk_m;
            for &c in mgr.desired_chunks() {
                if c.lod <= 1 && !mgr.is_loaded(c) {
                    let ctr = c.center_world_xz(base);
                    if (ctr.x - pos.0.x) * dir.x + (ctr.y - pos.0.z) * dir.z >= 0.0 {
                        missing_ahead_lod01 += 1;
                    }
                }
            }
        }
    }
    let elapsed = t0.elapsed();
    step_us.sort_by(f64::total_cmp);
    let m = mgr.metrics();
    println!(
        "{label}: {:.2} ms total ({:.1} us avg, {:.1} us p50, {:.1} us p95)",
        elapsed.as_secs_f64() * 1e3,
        elapsed.as_secs_f64() * 1e6 / steps as f64,
        step_us[steps / 2],
        step_us[(steps * 95) / 100],
    );
    if track_ahead {
        println!(
            "    peak_loaded={}/{}, total_loads={}, total_unloads={}, rebases={}, missing_ahead_lod01={missing_ahead_lod01}",
            m.peak_loaded_count,
            mgr.config().max_loaded_chunks,
            m.total_loads,
            m.total_unloads,
            origin.rebase_count()
        );
    } else {
        println!(
            "    peak_loaded={}/{}, total_loads={}, total_unloads={}, rebases={}",
            m.peak_loaded_count,
            mgr.config().max_loaded_chunks,
            m.total_loads,
            m.total_unloads,
            origin.rebase_count()
        );
    }
}
