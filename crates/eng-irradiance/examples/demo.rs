//! Runnable demonstration and release benchmark for `eng-irradiance`.
//!
//! Builds an open-sided architectural alcove with a warm timber floor, shaded roof overhang,
//! dark stone back wall, and an angled sunlit cream panel opposite the opening. Bakes an
//! `8x4x8` (256-probe) volumetric grid on CPU, relights all 256 probes live across noon,
//! golden hour, and night+lantern conditions, and measures real step & query timings.

use eng_irradiance::{
    BakeConfig, Bvh, LightEnvironment, LitProbeGrid, PointLightSpec, SceneMesh, Sh9, bake_probe_grid,
    relight_grid_into, relight_sample_breakdown, sample_probe_grid,
};
use glam::DVec3;
use std::hint::black_box;
use std::time::Instant;

fn build_demo_scene() -> SceneMesh {
    let mut mesh = SceneMesh::new();

    // Linear RGB diffuse albedos (physically plausible sRGB-to-linear reflectance).
    let warm_timber_floor = DVec3::new(0.62, 0.34, 0.14);
    let stone_wall = DVec3::new(0.28, 0.27, 0.25);
    let timber_ceiling = DVec3::new(0.42, 0.30, 0.18);
    let sunlit_canvas_panel = DVec3::new(0.84, 0.78, 0.66);
    let dark_beam = DVec3::new(0.18, 0.13, 0.09);

    // Wide courtyard & alcove floor at y = 0 (x in [-4, 8], z in [-5, 5]).
    mesh.push_quad(
        DVec3::new(-4.0, 0.0, 5.0),
        DVec3::new(8.0, 0.0, 5.0),
        DVec3::new(8.0, 0.0, -5.0),
        DVec3::new(-4.0, 0.0, -5.0),
        warm_timber_floor,
        true,
    );

    // Shaded roof overhang covering x in [-4, 1.0] at y = 3.2.
    mesh.push_quad(
        DVec3::new(-4.0, 3.2, -4.0),
        DVec3::new(1.0, 3.2, -4.0),
        DVec3::new(1.0, 3.2, 4.0),
        DVec3::new(-4.0, 3.2, 4.0),
        timber_ceiling,
        true,
    );

    // Stone back wall at x = -4.0.
    mesh.push_quad(
        DVec3::new(-4.0, 0.0, -4.0),
        DVec3::new(-4.0, 0.0, 4.0),
        DVec3::new(-4.0, 3.2, 4.0),
        DVec3::new(-4.0, 3.2, -4.0),
        stone_wall,
        true,
    );

    // North & south side walls under the overhang (z = -4.0 and z = +4.0).
    mesh.push_quad(
        DVec3::new(-4.0, 0.0, -4.0),
        DVec3::new(-4.0, 3.2, -4.0),
        DVec3::new(1.0, 3.2, -4.0),
        DVec3::new(1.0, 0.0, -4.0),
        stone_wall,
        true,
    );
    mesh.push_quad(
        DVec3::new(-4.0, 0.0, 4.0),
        DVec3::new(1.0, 0.0, 4.0),
        DVec3::new(1.0, 3.2, 4.0),
        DVec3::new(-4.0, 3.2, 4.0),
        stone_wall,
        true,
    );

    // Two support columns along the front edge of the overhang (x = 0.85, z = +/-2.5).
    mesh.push_box(DVec3::new(0.7, 0.0, -2.7), DVec3::new(1.0, 3.2, -2.3), dark_beam, false);
    mesh.push_box(DVec3::new(0.7, 0.0, 2.3), DVec3::new(1.0, 3.2, 2.7), dark_beam, false);

    // Tall sunlit bright cream bounce panel on the north flank of the courtyard (facing +Z / -X),
    // catching both noon and low golden-hour sunlight and bouncing warm light into the shaded alcove.
    mesh.push_quad(
        DVec3::new(1.5, 0.2, -4.4),
        DVec3::new(5.8, 0.2, -2.4),
        DVec3::new(5.8, 4.2, -2.4),
        DVec3::new(1.5, 4.2, -4.4),
        sunlit_canvas_panel,
        true,
    );

    mesh
}

fn main() {
    let mesh = build_demo_scene();
    let t_bvh = Instant::now();
    let bvh = Bvh::build(&mesh).expect("valid demo scene mesh");
    let bvh_us = t_bvh.elapsed().as_secs_f64() * 1e6;

    let bake_cfg =
        BakeConfig { samples_per_probe: 128, bounce_sky_samples: 12, ray_bias: 1e-3, max_bounce_distance: 30.0 };

    let origin = DVec3::new(-3.5, 0.4, -3.5);
    let extent = DVec3::new(7.5, 2.4, 7.0);
    let dims = [8, 4, 8]; // 256 probes
    let probe_count = dims[0] * dims[1] * dims[2];

    let t_bake = Instant::now();
    let grid = bake_probe_grid(&bvh, origin, extent, dims, &bake_cfg).expect("bake 8x4x8 probe grid");
    let bake_ms = t_bake.elapsed().as_secs_f64() * 1e3;

    println!("=== eng-irradiance Demo & Benchmark ===");
    println!("Scene: {} triangles, {} BVH nodes (BVH build: {:.1} us)", bvh.triangle_count(), bvh.node_count(), bvh_us);
    println!(
        "Bake : {}x{}x{} = {} probes ({} primary rays + {} bounce sky rays) -> {:.2} ms ({:.1} us/probe)",
        dims[0],
        dims[1],
        dims[2],
        probe_count,
        bake_cfg.samples_per_probe,
        bake_cfg.bounce_sky_samples,
        bake_ms,
        (bake_ms * 1e3) / (probe_count as f64)
    );

    // Inspect a deep shaded alcove probe (x=1, y=2, z=4) vs an open courtyard probe (x=6, y=2, z=4).
    let shaded_idx = grid.probe_index(1, 2, 4);
    let open_idx = grid.probe_index(6, 2, 4);
    let shaded_sample = &grid.samples[shaded_idx];
    let open_sample = &grid.samples[open_idx];
    println!(
        "\nShaded alcove probe at ({:.2}, {:.2}, {:.2}): sky_vis = {:.3}, bent_normal = ({:+.3}, {:+.3}, {:+.3})",
        shaded_sample.position.x,
        shaded_sample.position.y,
        shaded_sample.position.z,
        shaded_sample.sky_vis,
        shaded_sample.bent_normal.x,
        shaded_sample.bent_normal.y,
        shaded_sample.bent_normal.z
    );
    println!(
        "Open courtyard probe at ({:.2}, {:.2}, {:.2}): sky_vis = {:.3}, bent_normal = ({:+.3}, {:+.3}, {:+.3})",
        open_sample.position.x,
        open_sample.position.y,
        open_sample.position.z,
        open_sample.sky_vis,
        open_sample.bent_normal.x,
        open_sample.bent_normal.y,
        open_sample.bent_normal.z
    );

    let scenarios: [(&str, LightEnvironment); 3] = [
        (
            "High Noon (overhead sun + clear blue sky)",
            LightEnvironment::from_sky_and_sun(
                DVec3::new(0.25, 0.92, 0.15).normalize(),
                DVec3::new(4.2, 4.0, 3.6),
                DVec3::new(0.22, 0.44, 0.95),
                DVec3::new(0.58, 0.72, 0.92),
                DVec3::new(0.14, 0.12, 0.10),
            ),
        ),
        (
            "Golden Hour (low warm sun from +X illuminating floor & wall)",
            LightEnvironment::from_sky_and_sun(
                DVec3::new(0.90, 0.34, 0.12).normalize(),
                DVec3::new(4.8, 2.3, 0.75),
                DVec3::new(0.16, 0.22, 0.45),
                DVec3::new(0.85, 0.45, 0.20),
                DVec3::new(0.10, 0.06, 0.03),
            ),
        ),
        ("Night + Warm Lantern (moonlit sky + alcove lantern)", {
            let env = LightEnvironment {
                sun_dir: DVec3::new(-0.3, 0.7, -0.5).normalize(),
                sun_rgb: DVec3::ZERO,
                sky_sh: Sh9::project_hemisphere_sky(
                    DVec3::new(0.012, 0.018, 0.038),
                    DVec3::new(0.020, 0.028, 0.052),
                    DVec3::new(0.005, 0.006, 0.008),
                ),
                ground_rgb: DVec3::new(0.005, 0.006, 0.008),
                local_lights: vec![PointLightSpec {
                    position: DVec3::new(-1.8, 1.8, 0.0),
                    intensity_rgb: DVec3::new(14.0, 6.5, 1.8),
                    range: 7.5,
                    soft_radius: 0.25,
                }],
                bounce_gain: 1.0,
            };
            env.validate().expect("valid night env");
            env
        }),
    ];

    let mut lit_grid = LitProbeGrid::allocate_for(&grid);
    let ceiling_normal = DVec3::NEG_Y;

    println!("\n--- Live Relighting Breakdown (shaded alcove underside, normal = -Y) ---");
    for (name, env) in &scenarios {
        relight_grid_into(&grid, env, &mut lit_grid).expect("relight grid");
        let bd = relight_sample_breakdown(shaded_sample, env);
        let e_sky = bd.sky.evaluate_clamped(ceiling_normal);
        let e_sun_b = bd.sun_bounce.evaluate_clamped(ceiling_normal);
        let e_sky_b = bd.sky_bounce.evaluate_clamped(ceiling_normal);
        let e_local = bd.local_lights.evaluate_clamped(ceiling_normal);
        let e_tot = bd.total().evaluate_clamped(ceiling_normal);
        let e_interp = sample_probe_grid(&lit_grid, DVec3::new(-2.1, 2.0, 0.0), ceiling_normal);

        println!("\n[{name}]");
        println!("  direct sky   : ({:.3}, {:.3}, {:.3}) W/m^2", e_sky.x, e_sky.y, e_sky.z);
        println!("  sun bounce   : ({:.3}, {:.3}, {:.3}) W/m^2", e_sun_b.x, e_sun_b.y, e_sun_b.z);
        println!("  sky bounce   : ({:.3}, {:.3}, {:.3}) W/m^2", e_sky_b.x, e_sky_b.y, e_sky_b.z);
        println!("  local lights : ({:.3}, {:.3}, {:.3}) W/m^2", e_local.x, e_local.y, e_local.z);
        println!("  TOTAL probe  : ({:.3}, {:.3}, {:.3}) W/m^2", e_tot.x, e_tot.y, e_tot.z);
        println!("  trilinear @(-2.1,2.0,0): ({:.3}, {:.3}, {:.3}) W/m^2", e_interp.x, e_interp.y, e_interp.z);
    }

    // Benchmark live relighting (256 probes, golden hour + 1 local lantern active).
    let mut bench_env = scenarios[1].1.clone();
    bench_env.local_lights.push(PointLightSpec::new(DVec3::new(-1.8, 1.8, 0.0), DVec3::new(10.0, 4.5, 1.2), 7.0));

    let relight_iters = 5_000usize;
    let t_relight = Instant::now();
    for _ in 0..relight_iters {
        relight_grid_into(black_box(&grid), black_box(&bench_env), &mut lit_grid).expect("bench relight");
        black_box(&lit_grid.probes[0]);
    }
    let relight_us = (t_relight.elapsed().as_secs_f64() * 1e6) / (relight_iters as f64);
    let relight_ns_per_probe = (relight_us * 1e3) / (probe_count as f64);

    // Benchmark trilinear probe-grid irradiance queries.
    let query_iters = 200_000usize;
    let mut acc = DVec3::ZERO;
    let t_query = Instant::now();
    for i in 0..query_iters {
        let f = (i & 255) as f64 / 255.0;
        let pos = origin + extent * DVec3::new(f, 0.5, 1.0 - f);
        let n = DVec3::new(0.2, -0.9, 0.3);
        acc += sample_probe_grid(black_box(&lit_grid), black_box(pos), black_box(n));
    }
    let query_ns = (t_query.elapsed().as_secs_f64() * 1e9) / (query_iters as f64);
    black_box(acc);

    println!("\n--- Measured Live Timings ---");
    println!(
        "Relight 256 probes (sky + 6-lobe bounce + 1 lantern): {:.2} us/frame ({:.1} ns/probe)",
        relight_us, relight_ns_per_probe
    );
    println!("Trilinear sample_probe_grid(pos, normal)            : {:.1} ns/query", query_ns);
}
