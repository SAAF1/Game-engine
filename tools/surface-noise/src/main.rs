//! Runs the full surface-noise trial:
//! 1. Renders the 20 m plank wall at 0.3 m, 2 m, and 20 m on Vulkan/Lavapipe and writes side-by-side
//!    comparison PNGs (`old` vs `tex3d_skip`) into `tools/surface-noise/out/`.
//! 2. Measures per-layer statistical parity (mean and std-dev) for `broad`, `patches`, `grain`,
//!    `sound`, `run`, `hollow`, and `chips`, verifying all stay within 2% of `old`.
//! 3. Measures 2D autocorrelation at 20 m (`1280 x 800`) to check tiling on the 20 m wall.
//! 4. Benchmarks `1280 x 800`, 5 interleaved runs each for `old`, `tex3d`, `tex3d_skip`, and
//!    `hash_skip` (full weathered wall + pure noise-only + `32^3` texture-size ablation).

use std::path::PathBuf;
use std::process::ExitCode;

use surface_noise::gpu::SurfaceNoiseGpu;
use surface_noise::noise_tex::{COMPACT_TEX_SIZE, NOISE_TEX_SIZE};
use surface_noise::scene::{BENCH_HEIGHT, BENCH_WIDTH, DISTANCES_M, SurfaceOrientation, WALL_HEIGHT_M, WALL_WIDTH_M};
use surface_noise::shaders::NoiseVariant;
use surface_noise::stats::{
    Moments, analyze_autocorrelation, relative_diff_pct, rgba_to_luminance, write_side_by_side_png,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("ERROR: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let gpu = SurfaceNoiseGpu::new(NOISE_TEX_SIZE)?;
    println!("=== Surface Noise Trial (wgpu 30.0.2) ===");
    println!(
        "Adapter: {} ({:?}, backend: {:?})",
        gpu.adapter_info.name, gpu.adapter_info.device_type, gpu.adapter_info.backend
    );
    println!(
        "3D Noise Texture: {}^3 R8Unorm = {} bytes ({} KiB VRAM)",
        NOISE_TEX_SIZE,
        NOISE_TEX_SIZE.pow(3),
        NOISE_TEX_SIZE.pow(3) / 1024
    );
    println!(
        "NOTE: All timings below are on this adapter ({:?}); Apple M1 GPU time is NOT measured.\n",
        gpu.adapter_info.device_type
    );

    // 1. Render comparison PNGs at 0.3 m, 2 m, and 20 m + 20 m wall luminance autocorrelation.
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out");
    println!("=== 1. Visual Renders (1280 x 800) & 20 m Wall Tiling Check ===");
    for &dist in &DISTANCES_M {
        let old_rgba =
            gpu.render_wall_rgba(NoiseVariant::Old, dist, SurfaceOrientation::VerticalWall, BENCH_WIDTH, BENCH_HEIGHT)?;
        let new_rgba = gpu.render_wall_rgba(
            NoiseVariant::Tex3dSkip,
            dist,
            SurfaceOrientation::VerticalWall,
            BENCH_WIDTH,
            BENCH_HEIGHT,
        )?;

        let old_lum = rgba_to_luminance(&old_rgba);
        let new_lum = rgba_to_luminance(&new_rgba);
        let om = Moments::from_slice(&old_lum);
        let nm = Moments::from_slice(&new_lum);

        let tag = format!("{dist}m").replace('.', "_");
        let png_path = out_dir.join(format!("wall_{tag}_old_vs_tex3d_skip.png"));
        write_side_by_side_png(&png_path, BENCH_WIDTH, BENCH_HEIGHT, &old_rgba, &new_rgba)?;

        println!(
            "  dist={dist:>4.1} m | lum mean: old={:.4} new={:.4} ({:+.2}%) | lum std: old={:.4} new={:.4} ({:+.2}%) | saved {}",
            om.mean,
            nm.mean,
            (nm.mean - om.mean) / om.mean * 100.0,
            om.std_dev,
            nm.std_dev,
            (nm.std_dev - om.std_dev) / om.std_dev * 100.0,
            png_path.display()
        );

        if (dist - 20.0).abs() < 0.01 {
            let ac_old = analyze_autocorrelation(
                &old_lum,
                BENCH_WIDTH as usize,
                BENCH_HEIGHT as usize,
                f64::from(WALL_WIDTH_M),
                f64::from(WALL_HEIGHT_M),
                1.2,
            );
            let ac_new = analyze_autocorrelation(
                &new_lum,
                BENCH_WIDTH as usize,
                BENCH_HEIGHT as usize,
                f64::from(WALL_WIDTH_M),
                f64::from(WALL_HEIGHT_M),
                1.2,
            );
            println!(
                "  20 m wall luminance autocorr (lags >= 1.2 m): old peak_x={:.3} @ {:.2}m, peak_y={:.3} @ {:.2}m, r(3.7m)={:.3}",
                ac_old.peak_x_r, ac_old.peak_x_lag_m, ac_old.peak_y_r, ac_old.peak_y_lag_m, ac_old.r_at_3_7m
            );
            println!(
                "  20 m wall luminance autocorr (lags >= 1.2 m): new peak_x={:.3} @ {:.2}m, peak_y={:.3} @ {:.2}m, r(3.7m)={:.3}",
                ac_new.peak_x_r, ac_new.peak_x_lag_m, ac_new.peak_y_r, ac_new.peak_y_lag_m, ac_new.r_at_3_7m
            );
        }
    }

    // 2. Per-layer statistical parity over an 8-panel spatial ensemble (eliminates small-sample luck
    //    on coarse layers like `broad` and `hollow` while testing actual GPU f32 shader outputs).
    println!("\n=== 2. Per-Layer Statistical Parity (64^3 tex3d_skip vs old, 8-panel GPU f32 ensemble) ===");
    let (ew, eh) = (320_u32, 200_u32);
    let wall_offsets: [[f32; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [23.7, 14.3, 3.1],
        [47.1, 29.5, 7.4],
        [71.3, 41.2, 11.8],
        [95.9, 53.7, 19.2],
        [119.4, 67.1, 27.6],
        [143.2, 81.9, 35.3],
        [167.8, 96.4, 49.7],
    ];
    let mut ens_broad_old = Vec::new();
    let mut ens_broad_new = Vec::new();
    let mut ens_patches_old = Vec::new();
    let mut ens_patches_new = Vec::new();
    let mut ens_grain_old = Vec::new();
    let mut ens_grain_new = Vec::new();
    let mut ens_sound_old = Vec::new();
    let mut ens_sound_new = Vec::new();
    let mut ens_run_old = Vec::new();
    let mut ens_run_new = Vec::new();
    let mut ens_hollow_old = Vec::new();
    let mut ens_hollow_new = Vec::new();
    let mut ens_chips_old = Vec::new();
    let mut ens_chips_new = Vec::new();

    for &off in &wall_offsets {
        // 20 m wall for broad, patches, sound, chips (thousands of lattice cells per panel);
        // 2 m wall for fine layers (grain, run); 20 m horizontal deck for hollow.
        let w20_o =
            gpu.render_layers_shifted(NoiseVariant::Old, 20.0, SurfaceOrientation::VerticalWall, ew, eh, off)?;
        let w20_n =
            gpu.render_layers_shifted(NoiseVariant::Tex3dSkip, 20.0, SurfaceOrientation::VerticalWall, ew, eh, off)?;
        ens_broad_old.extend_from_slice(&w20_o.broad);
        ens_broad_new.extend_from_slice(&w20_n.broad);
        ens_patches_old.extend_from_slice(&w20_o.patches);
        ens_patches_new.extend_from_slice(&w20_n.patches);
        ens_sound_old.extend_from_slice(&w20_o.sound);
        ens_sound_new.extend_from_slice(&w20_n.sound);
        ens_chips_old.extend_from_slice(&w20_o.chips);
        ens_chips_new.extend_from_slice(&w20_n.chips);

        let w2_o = gpu.render_layers_shifted(NoiseVariant::Old, 2.0, SurfaceOrientation::VerticalWall, ew, eh, off)?;
        let w2_n =
            gpu.render_layers_shifted(NoiseVariant::Tex3dSkip, 2.0, SurfaceOrientation::VerticalWall, ew, eh, off)?;
        ens_grain_old.extend_from_slice(&w2_o.grain);
        ens_grain_new.extend_from_slice(&w2_n.grain);
        ens_run_old.extend_from_slice(&w2_o.run);
        ens_run_new.extend_from_slice(&w2_n.run);

        let d20_o =
            gpu.render_layers_shifted(NoiseVariant::Old, 20.0, SurfaceOrientation::HorizontalDeck, ew, eh, off)?;
        let d20_n =
            gpu.render_layers_shifted(NoiseVariant::Tex3dSkip, 20.0, SurfaceOrientation::HorizontalDeck, ew, eh, off)?;
        ens_hollow_old.extend_from_slice(&d20_o.hollow);
        ens_hollow_new.extend_from_slice(&d20_n.hollow);
    }

    println!(
        "  {:<18} {:>9} {:>9} {:>8} {:>9} {:>9} {:>8}",
        "Layer", "old mean", "new mean", "diff%", "old std", "new std", "diff%"
    );
    let checks: [(&str, &[f32], &[f32]); 7] = [
        ("broad", &ens_broad_old, &ens_broad_new),
        ("patches", &ens_patches_old, &ens_patches_new),
        ("grain", &ens_grain_old, &ens_grain_new),
        ("sound", &ens_sound_old, &ens_sound_new),
        ("run", &ens_run_old, &ens_run_new),
        ("hollow", &ens_hollow_old, &ens_hollow_new),
        ("chips", &ens_chips_old, &ens_chips_new),
    ];
    let mut max_mean_err = 0.0_f64;
    let mut max_std_err = 0.0_f64;
    for (name, old_v, new_v) in checks {
        let om = Moments::from_slice(old_v);
        let nm = Moments::from_slice(new_v);
        let me = relative_diff_pct(nm.mean, om.mean);
        let se = relative_diff_pct(nm.std_dev, om.std_dev);
        max_mean_err = max_mean_err.max(me);
        max_std_err = max_std_err.max(se);
        println!(
            "  {:<18} {:>9.5} {:>9.5} {:>7.3}% {:>9.5} {:>9.5} {:>7.3}%",
            name, om.mean, nm.mean, me, om.std_dev, nm.std_dev, se
        );
    }
    println!("  Max parity error across all 7 layers: mean={max_mean_err:.3}%, std={max_std_err:.3}% (target <= 2.0%)");

    // 3. Per-layer autocorrelation on the full 20 m wall at 1280 x 800.
    println!("\n=== 3. Per-Layer Autocorrelation at 20 m (1280 x 800, lags >= 1.5 m) ===");
    let w20_full_o =
        gpu.render_layers(NoiseVariant::Old, 20.0, SurfaceOrientation::VerticalWall, BENCH_WIDTH, BENCH_HEIGHT)?;
    let w20_full_n =
        gpu.render_layers(NoiseVariant::Tex3dSkip, 20.0, SurfaceOrientation::VerticalWall, BENCH_WIDTH, BENCH_HEIGHT)?;
    let d20_full_o =
        gpu.render_layers(NoiseVariant::Old, 20.0, SurfaceOrientation::HorizontalDeck, BENCH_WIDTH, BENCH_HEIGHT)?;
    let d20_full_n = gpu.render_layers(
        NoiseVariant::Tex3dSkip,
        20.0,
        SurfaceOrientation::HorizontalDeck,
        BENCH_WIDTH,
        BENCH_HEIGHT,
    )?;
    println!(
        "  {:<18} {:>10} {:>10} {:>10} {:>10} {:>10}",
        "Layer", "old peak_x", "new peak_x", "new lag_x", "new peak_y", "new r(3.7m)"
    );
    let ac_layers: [(&str, &[f32], &[f32]); 5] = [
        ("broad (20m wall)", &w20_full_o.broad, &w20_full_n.broad),
        ("sound (20m wall)", &w20_full_o.sound, &w20_full_n.sound),
        ("hollow (20m deck)", &d20_full_o.hollow, &d20_full_n.hollow),
        ("patches (20m wall)", &w20_full_o.patches, &w20_full_n.patches),
        ("run (20m wall)", &w20_full_o.run, &w20_full_n.run),
    ];
    for (name, old_v, new_v) in ac_layers {
        let ao = analyze_autocorrelation(
            old_v,
            BENCH_WIDTH as usize,
            BENCH_HEIGHT as usize,
            f64::from(WALL_WIDTH_M),
            f64::from(WALL_HEIGHT_M),
            1.5,
        );
        let an = analyze_autocorrelation(
            new_v,
            BENCH_WIDTH as usize,
            BENCH_HEIGHT as usize,
            f64::from(WALL_WIDTH_M),
            f64::from(WALL_HEIGHT_M),
            1.5,
        );
        println!(
            "  {:<18} {:>10.3} {:>10.3} {:>8.2} m {:>10.3} {:>10.3}",
            name, ao.peak_x_r, an.peak_x_r, an.peak_x_lag_m, an.peak_y_r, an.r_at_3_7m
        );
    }

    // 4. Interleaved 1280 x 800 Timing Benchmark (5 runs each, full weathered plank wall).
    println!(
        "\n=== 4. Full Plank-Wall Benchmark: {} x {} (5 interleaved runs, Linux Lavapipe — M1 GPU NOT measured) ===",
        BENCH_WIDTH, BENCH_HEIGHT
    );
    println!(
        "  {:<15} {:>7} {:>10} {:>10} {:>10} {:>10}",
        "Variant", "Dist", "Median ms", "Min ms", "Max ms", "vs old"
    );
    for &dist in &DISTANCES_M {
        let results = gpu.benchmark_all_variants(dist, BENCH_WIDTH, BENCH_HEIGHT, false)?;
        let old_median = results[0].1.median_ms;
        for (variant, stats) in &results {
            let speedup = old_median / stats.median_ms;
            println!(
                "  {:<15} {:>5.1} m {:>10.2} {:>10.2} {:>10.2} {:>9.2}x",
                variant.name(),
                dist,
                stats.median_ms,
                stats.min_ms,
                stats.max_ms,
                speedup
            );
        }
        println!();
    }

    // 5. Noise-Only Microbenchmark (isolating the 7 rough_noise calls without lighting/pow/sin).
    println!(
        "=== 5. Noise-Only Microbenchmark: {} x {} (5 interleaved runs, Linux Lavapipe) ===",
        BENCH_WIDTH, BENCH_HEIGHT
    );
    println!(
        "  {:<15} {:>7} {:>10} {:>10} {:>10} {:>10}",
        "Variant", "Dist", "Median ms", "Min ms", "Max ms", "vs old"
    );
    for &dist in &DISTANCES_M {
        let results = gpu.benchmark_all_variants(dist, BENCH_WIDTH, BENCH_HEIGHT, true)?;
        let old_median = results[0].1.median_ms;
        for (variant, stats) in &results {
            let speedup = old_median / stats.median_ms;
            println!(
                "  {:<15} {:>5.1} m {:>10.2} {:>10.2} {:>10.2} {:>9.2}x",
                variant.name(),
                dist,
                stats.median_ms,
                stats.min_ms,
                stats.max_ms,
                speedup
            );
        }
        println!();
    }

    // 6. Texture Size Ablation: 32^3 R8Unorm (32 KiB, L1-resident) vs 64^3 R8Unorm (256 KiB).
    let gpu32 = SurfaceNoiseGpu::new(COMPACT_TEX_SIZE)?;
    println!("=== 6. Texture Size Ablation: 32^3 R8Unorm (32 KiB VRAM) Full Plank-Wall Benchmark ===");
    println!(
        "  {:<15} {:>7} {:>10} {:>10} {:>10} {:>10}",
        "Variant", "Dist", "Median ms", "Min ms", "Max ms", "vs old"
    );
    for &dist in &DISTANCES_M {
        let results = gpu32.benchmark_all_variants(dist, BENCH_WIDTH, BENCH_HEIGHT, false)?;
        let old_median = results[0].1.median_ms;
        for (variant, stats) in &results {
            let speedup = old_median / stats.median_ms;
            println!(
                "  {:<15} {:>5.1} m {:>10.2} {:>10.2} {:>10.2} {:>9.2}x",
                variant.name(),
                dist,
                stats.median_ms,
                stats.min_ms,
                stats.max_ms,
                speedup
            );
        }
        println!();
    }

    Ok(())
}
