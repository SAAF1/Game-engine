//! Runnable verification and timing demo for `eng-cloth`.
//!
//! Exercises:
//! 1. Hanging hemp rope catenary equilibrium (`40` segments, `16` substeps).
//! 2. Multi-sail LOD comparison in a live `eng-env` `20 m/s` sea gale against a mast capsule:
//!    - Hero sail (`20x16` = `357` verts, `640` tris, `8` substeps)
//!    - Standard multi-sail rig (`10x8` = `99` verts, `160` tris, `4` substeps)
//!    - Distant fleet sail (`6x5` = `42` verts, `60` tris, `3` substeps)
//! 3. Measured 12-sail full-rigged ship (sequential 1-core cost at `10x8` @ `4` substeps).
//! 4. Triangular jib/staysail built with `ClothBody::from_mesh` (`28` verts, `36` tris).
//!
//! Run with: `cargo run --release -p eng-cloth --example demo`

use eng_cloth::{ClothBody, ClothMaterial, Collider, EnvWind, RopeBody, RopeMaterial, UniformWind};
use eng_env::{Climate, Conditions, Environment, Surface};
use glam::DVec3;
use std::time::Instant;

fn make_square_sail(cols: usize, rows: usize, substeps: usize) -> ClothBody {
    let mut sail = ClothBody::grid(
        8.0,
        6.0,
        cols,
        rows,
        DVec3::new(-4.0, 14.0, -0.4),
        DVec3::X,
        -DVec3::Y,
        ClothMaterial::sail_canvas(),
    )
    .unwrap();
    sail.set_substeps(substeps).unwrap();
    for c in 0..=cols {
        let p = sail.positions()[c];
        sail.set_pin(c, p);
    }
    sail
}

fn bench_sail(label: &str, cols: usize, rows: usize, substeps: usize, env: &Environment, mast: &[Collider]) -> f64 {
    let mut sail = make_square_sail(cols, rows, substeps);
    let steps = 180usize;
    let t0 = Instant::now();
    let mut worst_clearance = f64::INFINITY;
    for step in 0..steps {
        let moment = env.at(step as f64 / 60.0);
        let wind = EnvWind::new(&moment, 0.0);
        sail.step(1.0 / 60.0, &wind, mast).unwrap();
        worst_clearance = worst_clearance.min(sail.min_collider_clearance(mast));
    }
    let us_per_step = t0.elapsed().as_secs_f64() * 1e6 / (steps as f64);
    println!(
        "{label:<22} ({:>3} verts, {:>3} tris, {substeps} substeps): aero = {:>6.1} N, min clearance = {worst_clearance:.5} m, step = {:>7.1} us ({:.2}% of 60 Hz)",
        sail.vertex_count(),
        sail.active_triangles().len(),
        sail.last_aero_force_n().length(),
        us_per_step,
        us_per_step / 16_666.7 * 100.0
    );
    us_per_step
}

fn make_triangular_jib(subdivs: usize) -> ClothBody {
    let tack = DVec3::new(0.0, 2.0, 0.0);
    let clew = DVec3::new(-1.2, 2.5, 5.0);
    let head = DVec3::new(0.0, 10.0, 2.5);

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

    let mut jib = ClothBody::from_mesh(positions, triangles, ClothMaterial::sail_canvas()).unwrap();
    jib.set_substeps(6).unwrap();
    for corner in [idx(0, 0), idx(0, subdivs), idx(subdivs, 0)] {
        let p = jib.positions()[corner];
        jib.set_pin(corner, p);
    }
    jib
}

fn main() {
    // 1. Hanging hemp rope catenary check.
    let mut rope_mat = RopeMaterial::hemp_rope();
    rope_mat.axial_rigidity_n = 5.0e7;
    rope_mat.bend_compliance = 0.0;
    rope_mat.damping = 2.5;
    let mut rope = RopeBody::line(DVec3::new(-6.0, 5.0, 0.0), DVec3::new(6.0, 5.0, 0.0), 40, rope_mat).unwrap();
    rope.set_substeps(16).unwrap();
    rope.set_pin(0, DVec3::new(-5.0, 5.0, 0.0));
    rope.set_pin(40, DVec3::new(5.0, 5.0, 0.0));
    let t0 = Instant::now();
    for _ in 0..600 {
        rope.step(1.0 / 60.0, &UniformWind::CALM, &[], None).unwrap();
    }
    let rope_us = t0.elapsed().as_secs_f64() * 1e6 / 600.0;
    let sag = 5.0 - rope.positions()[20].y;
    println!(
        "Rope catenary (40 segs, 16 substeps): sag = {sag:.4} m, end tension = {:.2} N, step = {rope_us:.1} us ({:.2}% of 60 Hz)",
        rope.segment_tension_n(0),
        rope_us / 16_666.7 * 100.0
    );

    // 2. Live eng-env 20 m/s sea gale + mast capsule for multi-sail LOD comparison.
    let env = Environment::new(
        Climate {
            surface: Surface::Sea,
            changes: eng_env::Changes::default(),
            timeline: vec![Conditions {
                hour: 0.0,
                wind_speed_10m: 20.0,
                wind_heading_deg: 180.0,
                gustiness: 1.0,
                cloud_cover: 0.6,
                rain_mm_h: 2.0,
                clear_visibility_m: 15_000.0,
                temperature_c: 14.0,
                humidity: 0.8,
            }],
        },
        7,
    )
    .unwrap();
    let mast = [Collider::Capsule {
        a: DVec3::new(0.0, 0.0, 0.25),
        b: DVec3::new(0.0, 22.0, 0.25),
        radius: 0.25,
        friction: 0.35,
    }];

    println!("\nMulti-sail LOD comparison (live eng-env 20 m/s gale + mast capsule):");
    let lod0_us = bench_sail("LOD0 hero 20x16", 20, 16, 8, &env, &mast);
    let lod1_us = bench_sail("LOD1 standard 10x8", 10, 8, 4, &env, &mast);
    let _lod2_us = bench_sail("LOD2 distant 6x5", 6, 5, 3, &env, &mast);
    println!("LOD1 vs LOD0 speedup:  {:.1}x faster per sail", lod0_us / lod1_us);

    // 3. Full-rigged 12-sail ship sequentially stepped on 1 core (shared Moment per frame).
    let mut ship_sails: Vec<ClothBody> = (0..12).map(|_| make_square_sail(10, 8, 4)).collect();
    let ship_steps = 120usize;
    let t_ship = Instant::now();
    for step in 0..ship_steps {
        let moment = env.at(step as f64 / 60.0);
        let wind = EnvWind::new(&moment, 0.0);
        for sail in &mut ship_sails {
            sail.step(1.0 / 60.0, &wind, &mast).unwrap();
        }
    }
    let ship_ms = t_ship.elapsed().as_secs_f64() * 1e3 / (ship_steps as f64);
    println!(
        "12-sail ship (10x8 @ 4 substeps, 1 core, shared Moment): {ship_ms:.2} ms / step ({:.1}% of 60 Hz; ~{:.2} ms across 4 cores)",
        ship_ms / 16.6667 * 100.0,
        ship_ms / 4.0
    );

    // 4. Triangular jib/staysail from_mesh benchmark.
    let mut jib = make_triangular_jib(6);
    let jib_wind = UniformWind::new(DVec3::new(-8.0, 0.0, 8.0));
    let jib_steps = 180usize;
    let t_jib = Instant::now();
    for _ in 0..jib_steps {
        jib.step(1.0 / 60.0, &jib_wind, &[]).unwrap();
    }
    let jib_us = t_jib.elapsed().as_secs_f64() * 1e6 / (jib_steps as f64);
    let jib_aero = jib.last_aero_force_n();
    println!(
        "\nTriangular jib from_mesh ({} verts, {} tris, 6 substeps): thrust (-Z) = {:.1} N, total aero = {:.1} N, step = {jib_us:.1} us",
        jib.vertex_count(),
        jib.active_triangles().len(),
        -jib_aero.z,
        jib_aero.length()
    );
}
