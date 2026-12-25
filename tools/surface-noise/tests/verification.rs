//! Thorough verification tests for `tools/surface-noise`:
//! - Deterministic 3D texture generation & exact analytical moments
//! - Plain-WGSL Naga 30.0.2 validation + Metal 3.0 & HLSL SM 6.0 translation of `surface_noise.wesl`
//! - Exact function signature checks (`noise(p: vec3<f32>) -> f32`, `rough_noise(p: vec3<f32>, pixel: f32) -> f32`)
//! - CPU-reference algebraic identity of octave fadeout skipping
//! - Live Lavapipe GPU parity (all 7 noise layers within 2% mean & std-dev of `old`)
//! - Live Lavapipe GPU bit/float equivalence of early-out skipping vs unskipped variants
//! - Live Lavapipe GPU 20 m wall autocorrelation / non-tiling check

use naga::{back, valid};
use surface_noise::gpu::SurfaceNoiseGpu;
use surface_noise::noise_tex::{
    COMPACT_TEX_SIZE, NOISE_TEX_SIZE, generate_noise_volume, old_noise_cpu, old_rough_noise_cpu, surface_hash,
    tex3d_noise_cpu, tex3d_rough_noise_cpu,
};
use surface_noise::scene::{DISTANCES_M, SurfaceOrientation, WALL_HEIGHT_M, WALL_WIDTH_M};
use surface_noise::shaders::{DROP_IN_SURFACE_NOISE_WGSL, NoiseVariant, build_wall_shader};
use surface_noise::stats::{Moments, TimingStats, analyze_autocorrelation, relative_diff_pct, rgba_to_luminance};

#[test]
fn noise_volume_is_deterministic_and_exact_size() {
    let a = generate_noise_volume(NOISE_TEX_SIZE);
    let b = generate_noise_volume(NOISE_TEX_SIZE);
    assert_eq!(a.len(), 64 * 64 * 64);
    assert_eq!(a.len(), 262_144);
    assert_eq!(a, b);

    let compact = generate_noise_volume(COMPACT_TEX_SIZE);
    assert_eq!(compact.len(), 32 * 32 * 32);
    assert_eq!(compact.len(), 32_768);

    // Uniform [0, 1] has theoretical mean 0.5 and std-dev 1/sqrt(12) ~= 0.288675.
    let floats: Vec<f32> = a.iter().map(|&v| f32::from(v) / 255.0).collect();
    let m = Moments::from_slice(&floats);
    assert!(relative_diff_pct(m.mean, 0.5) < 0.5, "volume mean {} drifted from 0.5", m.mean);
    let expected_std = (1.0_f64 / 12.0).sqrt();
    assert!(relative_diff_pct(m.std_dev, expected_std) < 0.5, "volume std {} drifted from {}", m.std_dev, expected_std);
}

#[test]
fn drop_in_wesl_has_exact_signatures_and_validates_to_metal_and_hlsl() {
    assert!(
        DROP_IN_SURFACE_NOISE_WGSL.contains("fn noise(p: vec3<f32>) -> f32"),
        "surface_noise.wesl must keep exact `noise` signature"
    );
    assert!(
        DROP_IN_SURFACE_NOISE_WGSL.contains("fn rough_noise(p: vec3<f32>, pixel: f32) -> f32"),
        "surface_noise.wesl must keep exact `rough_noise` signature"
    );

    // Wrap with a minimal fragment entry point so Naga validates & translates the functions and bindings.
    let wrapped = format!(
        "{DROP_IN_SURFACE_NOISE_WGSL}\n@fragment fn check_entry(@location(0) p: vec3<f32>) -> @location(0) vec4<f32> {{\n    let a = noise(p);\n    let b = rough_noise(p, 0.15);\n    return vec4<f32>(a, b, 0.0, 1.0);\n}}\n"
    );

    let module = naga::front::wgsl::parse_str(&wrapped)
        .unwrap_or_else(|e| panic!("WGSL parse failed:\n{}", e.emit_to_string(&wrapped)));
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all())
        .validate(&module)
        .unwrap_or_else(|e| panic!("WGSL validation failed:\n{}", e.emit_to_string(&wrapped)));

    let msl_opts = back::msl::Options { lang_version: (3, 0), fake_missing_bindings: true, ..Default::default() };
    let (msl, _) =
        back::msl::write_string(&module, &info, &msl_opts, &Default::default()).expect("Metal 3.0 translation failed");
    assert!(msl.contains("rough_noise"), "Metal output missing rough_noise");

    let hlsl_opts = back::hlsl::Options {
        shader_model: back::hlsl::ShaderModel::V6_0,
        fake_missing_bindings: true,
        ..Default::default()
    };
    let mut hlsl = String::new();
    back::hlsl::Writer::new(&mut hlsl, &hlsl_opts, &Default::default())
        .write(&module, &info, None)
        .expect("HLSL SM 6.0 translation failed");
    assert!(hlsl.contains("rough_noise"), "HLSL output missing rough_noise");
}

#[test]
fn all_six_wall_shaders_validate_with_naga() {
    for variant in NoiseVariant::ALL {
        let src = build_wall_shader(variant, NOISE_TEX_SIZE);
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{} WGSL parse failed:\n{}", variant.name(), e.emit_to_string(&src)));
        valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{} WGSL validation failed:\n{}", variant.name(), e.emit_to_string(&src)));
    }
}

#[test]
fn cpu_tex3d_matches_old_hash_inside_primary_period_and_wraps_negatives() {
    let vol = generate_noise_volume(NOISE_TEX_SIZE);

    // Inside [0, 63)^3, tex3d uses the exact same lattice hashes rounded to R8Unorm (max error <= 0.5/255).
    for i in 0..200 {
        let p = [0.37 + (i as f32 * 0.29) % 60.0, 1.13 + (i as f32 * 0.53) % 60.0, 2.71 + (i as f32 * 0.41) % 60.0];
        assert!(p[0] < 63.0 && p[1] < 63.0 && p[2] < 63.0);
        let a = old_noise_cpu(p);
        let b = tex3d_noise_cpu(&vol, NOISE_TEX_SIZE, p);
        assert!((a - b).abs() <= 0.0025, "mismatch at {p:?}: old={a}, tex3d={b}");
    }

    // Periodic wrapping must be continuous across 0 and 64, including negative coordinates.
    let p_neg = [-0.25_f32, -17.625, -63.125];
    let p_pos = [p_neg[0] + 64.0, p_neg[1] + 64.0, p_neg[2] + 64.0];
    let v_neg = tex3d_noise_cpu(&vol, NOISE_TEX_SIZE, p_neg);
    let v_pos = tex3d_noise_cpu(&vol, NOISE_TEX_SIZE, p_pos);
    assert!((v_neg - v_pos).abs() < 1e-6, "wrap discontinuity: {v_neg} vs {v_pos}");

    // Spot-check integer hash bounds.
    for z in -3..=3 {
        for y in -3..=3 {
            for x in -3..=3 {
                let h = surface_hash(x, y, z);
                assert!((0.0..=1.0).contains(&h), "hash out of [0, 1]: {h}");
            }
        }
    }
}

#[test]
fn early_out_skip_is_algebraically_identical_across_all_filter_widths() {
    let vol = generate_noise_volume(NOISE_TEX_SIZE);
    let widths = [0.0, 0.001, 0.05, 0.082, 0.176, 0.299, 0.3, 0.375, 0.3756, 0.55, 0.7999, 0.8, 0.8001, 1.5, 10.0];
    for &w in &widths {
        for i in 0..25 {
            let p = [i as f32 * 1.37 - 5.2, i as f32 * 0.83 + 11.0, i as f32 * 2.19];
            let no_skip = tex3d_rough_noise_cpu(&vol, NOISE_TEX_SIZE, p, w, false);
            let with_skip = tex3d_rough_noise_cpu(&vol, NOISE_TEX_SIZE, p, w, true);
            assert!(
                (no_skip - with_skip).abs() < 1e-6,
                "early-out diverged at width={w}, p={p:?}: no_skip={no_skip}, with_skip={with_skip}"
            );
            if w >= 0.8 {
                assert!((with_skip - 0.5).abs() < 1e-6, "width={w} must collapse to 0.5, got {with_skip}");
            }
        }
    }

    // Verify old_rough_noise_cpu also collapses cleanly to 0.5 when pixel >= 0.8.
    assert!((old_rough_noise_cpu([3.1, 4.2, 5.3], 0.8) - 0.5).abs() < 1e-6);
}

#[test]
fn four_octaves_match_old_and_analytical_hermite_spread() {
    let vol = generate_noise_volume(NOISE_TEX_SIZE);
    // Exact analytical 3D value-noise std-dev for uniform [0,1] lattice corners with cubic Hermite
    // interpolation: sqrt((1/12) * (26/35)^3) ~= 0.184824.
    let analytical_std = ((1.0_f64 / 12.0) * (26.0_f64 / 35.0).powi(3)).sqrt();

    let n_samples = 80_000_usize;
    let mut scale = 1.0_f32;
    let mut shift = 0.0_f32;
    for octave in 0..4 {
        let mut old_vals = Vec::with_capacity(n_samples);
        let mut new_vals = Vec::with_capacity(n_samples);
        for i in 0..n_samples as i32 {
            // Independent deterministic 3D points spanning > 100 m (well beyond the 64-cell wrap).
            let px = surface_hash(i, 1, 7) * 137.0;
            let py = surface_hash(i, 2, 13) * 113.0;
            let pz = surface_hash(i, 3, 29) * 97.0;
            let q = [px * scale + shift, py * scale + shift, pz * scale + shift];
            old_vals.push(old_noise_cpu(q));
            new_vals.push(tex3d_noise_cpu(&vol, NOISE_TEX_SIZE, q));
        }
        let om = Moments::from_slice(&old_vals);
        let nm = Moments::from_slice(&new_vals);
        assert!(
            relative_diff_pct(nm.mean, om.mean) <= 1.5,
            "octave {octave} mean drifted: old={}, new={}",
            om.mean,
            nm.mean
        );
        assert!(
            relative_diff_pct(nm.std_dev, om.std_dev) <= 1.5,
            "octave {octave} std-dev drifted: old={}, new={}",
            om.std_dev,
            nm.std_dev
        );
        assert!(
            relative_diff_pct(nm.std_dev, analytical_std) <= 1.0,
            "octave {octave} std-dev {} drifted from analytical Hermite {}",
            nm.std_dev,
            analytical_std
        );
        scale *= 2.13;
        shift = shift * 2.13 + 17.3;
    }
}

#[test]
fn stats_helpers_and_autocorrelation_detect_synthetic_tiling() {
    let ts = TimingStats::from_runs(vec![12.0, 8.0, 10.0, 15.0, 9.0]);
    assert_eq!(ts.min_ms, 8.0);
    assert_eq!(ts.median_ms, 10.0);
    assert_eq!(ts.max_ms, 15.0);
    assert_eq!(relative_diff_pct(0.0, 0.0), 0.0);
    assert!((relative_diff_pct(1.02, 1.0) - 2.0).abs() < 1e-9);

    // Synthetic 20 m x 12.5 m field repeating strictly every 3.7 m along X.
    let (w, h) = (200_usize, 64_usize);
    let mut tiled = vec![0.0_f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let xm = (x as f64) * 20.0 / (w as f64);
            tiled[y * w + x] = (2.0 * std::f64::consts::PI * xm / 3.7).sin() as f32;
        }
    }
    let ac = analyze_autocorrelation(&tiled, w, h, 20.0, 12.5, 1.5);
    assert!(ac.r_at_3_7m > 0.98, "expected strong tiling peak at 3.7 m, got {}", ac.r_at_3_7m);
}

#[test]
fn gpu_early_out_skip_and_vec_hash_match_baseline_on_lavapipe() {
    let gpu = SurfaceNoiseGpu::new(NOISE_TEX_SIZE).expect("Lavapipe GPU init failed");
    let (w, h) = (128_u32, 80_u32);
    for &dist in &DISTANCES_M {
        let old_l = gpu.render_layers(NoiseVariant::Old, dist, SurfaceOrientation::VerticalWall, w, h).unwrap();
        let hs_l = gpu.render_layers(NoiseVariant::HashSkip, dist, SurfaceOrientation::VerticalWall, w, h).unwrap();
        let vh_l = gpu.render_layers(NoiseVariant::VecHashSkip, dist, SurfaceOrientation::VerticalWall, w, h).unwrap();
        let t3_l = gpu.render_layers(NoiseVariant::Tex3d, dist, SurfaceOrientation::VerticalWall, w, h).unwrap();
        let ts_l = gpu.render_layers(NoiseVariant::Tex3dSkip, dist, SurfaceOrientation::VerticalWall, w, h).unwrap();

        for (a, b, label) in [
            (&old_l.broad, &hs_l.broad, "hash_skip broad"),
            (&old_l.patches, &hs_l.patches, "hash_skip patches"),
            (&old_l.grain, &hs_l.grain, "hash_skip grain"),
            (&old_l.run, &hs_l.run, "hash_skip run"),
            (&old_l.broad, &vh_l.broad, "vec_hash_skip broad"),
            (&old_l.patches, &vh_l.patches, "vec_hash_skip patches"),
            (&old_l.grain, &vh_l.grain, "vec_hash_skip grain"),
            (&old_l.sound, &vh_l.sound, "vec_hash_skip sound"),
            (&old_l.run, &vh_l.run, "vec_hash_skip run"),
            (&old_l.chips, &vh_l.chips, "vec_hash_skip chips"),
            (&t3_l.broad, &ts_l.broad, "tex3d broad"),
            (&t3_l.patches, &ts_l.patches, "tex3d patches"),
            (&t3_l.grain, &ts_l.grain, "tex3d grain"),
            (&t3_l.run, &ts_l.run, "tex3d run"),
        ] {
            let max_diff = a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).fold(0.0_f32, f32::max);
            assert!(max_diff < 1e-5, "{label} at {dist} m diverged by {max_diff}");
        }
    }
}

#[test]
fn gpu_per_layer_statistical_parity_within_two_percent() {
    let gpu = SurfaceNoiseGpu::new(NOISE_TEX_SIZE).expect("Lavapipe GPU init failed");
    let (ew, eh) = (256_u32, 160_u32);
    let offsets: [[f32; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [23.7, 14.3, 3.1],
        [47.1, 29.5, 7.4],
        [71.3, 41.2, 11.8],
        [95.9, 53.7, 19.2],
        [119.4, 67.1, 27.6],
        [143.2, 81.9, 35.3],
        [167.8, 96.4, 49.7],
    ];

    let mut broad_o = Vec::new();
    let mut broad_n = Vec::new();
    let mut patches_o = Vec::new();
    let mut patches_n = Vec::new();
    let mut grain_o = Vec::new();
    let mut grain_n = Vec::new();
    let mut sound_o = Vec::new();
    let mut sound_n = Vec::new();
    let mut run_o = Vec::new();
    let mut run_n = Vec::new();
    let mut hollow_o = Vec::new();
    let mut hollow_n = Vec::new();
    let mut chips_o = Vec::new();
    let mut chips_n = Vec::new();

    for &off in &offsets {
        let w20_o =
            gpu.render_layers_shifted(NoiseVariant::Old, 20.0, SurfaceOrientation::VerticalWall, ew, eh, off).unwrap();
        let w20_n = gpu
            .render_layers_shifted(NoiseVariant::Tex3dSkip, 20.0, SurfaceOrientation::VerticalWall, ew, eh, off)
            .unwrap();
        broad_o.extend_from_slice(&w20_o.broad);
        broad_n.extend_from_slice(&w20_n.broad);
        patches_o.extend_from_slice(&w20_o.patches);
        patches_n.extend_from_slice(&w20_n.patches);
        sound_o.extend_from_slice(&w20_o.sound);
        sound_n.extend_from_slice(&w20_n.sound);
        chips_o.extend_from_slice(&w20_o.chips);
        chips_n.extend_from_slice(&w20_n.chips);

        let w2_o =
            gpu.render_layers_shifted(NoiseVariant::Old, 2.0, SurfaceOrientation::VerticalWall, ew, eh, off).unwrap();
        let w2_n = gpu
            .render_layers_shifted(NoiseVariant::Tex3dSkip, 2.0, SurfaceOrientation::VerticalWall, ew, eh, off)
            .unwrap();
        grain_o.extend_from_slice(&w2_o.grain);
        grain_n.extend_from_slice(&w2_n.grain);
        run_o.extend_from_slice(&w2_o.run);
        run_n.extend_from_slice(&w2_n.run);

        let d20_o = gpu
            .render_layers_shifted(NoiseVariant::Old, 20.0, SurfaceOrientation::HorizontalDeck, ew, eh, off)
            .unwrap();
        let d20_n = gpu
            .render_layers_shifted(NoiseVariant::Tex3dSkip, 20.0, SurfaceOrientation::HorizontalDeck, ew, eh, off)
            .unwrap();
        hollow_o.extend_from_slice(&d20_o.hollow);
        hollow_n.extend_from_slice(&d20_n.hollow);
    }

    for (name, ov, nv) in [
        ("broad", &broad_o, &broad_n),
        ("patches", &patches_o, &patches_n),
        ("grain", &grain_o, &grain_n),
        ("sound", &sound_o, &sound_n),
        ("run", &run_o, &run_n),
        ("hollow", &hollow_o, &hollow_n),
        ("chips", &chips_o, &chips_n),
    ] {
        let om = Moments::from_slice(ov);
        let nm = Moments::from_slice(nv);
        let me = relative_diff_pct(nm.mean, om.mean);
        let se = relative_diff_pct(nm.std_dev, om.std_dev);
        assert!(me <= 2.0, "{name} mean parity failed: old={} new={} ({me:.3}%)", om.mean, nm.mean);
        assert!(se <= 2.0, "{name} std-dev parity failed: old={} new={} ({se:.3}%)", om.std_dev, nm.std_dev);
    }
}

#[test]
fn gpu_20m_wall_renders_cleanly_and_broad_does_not_tile_at_3_7m() {
    let gpu = SurfaceNoiseGpu::new(NOISE_TEX_SIZE).expect("Lavapipe GPU init failed");
    let (w, h) = (320_u32, 200_u32);

    let wall_old = gpu.render_wall_rgba(NoiseVariant::Old, 20.0, SurfaceOrientation::VerticalWall, w, h).unwrap();
    let wall_new = gpu.render_wall_rgba(NoiseVariant::Tex3dSkip, 20.0, SurfaceOrientation::VerticalWall, w, h).unwrap();
    let lum_old = rgba_to_luminance(&wall_old);
    let lum_new = rgba_to_luminance(&wall_new);

    let om = Moments::from_slice(&lum_old);
    let nm = Moments::from_slice(&lum_new);
    assert!(om.mean > 0.2 && om.mean < 0.9, "unexpected wall luminance mean {}", om.mean);
    assert!(relative_diff_pct(nm.mean, om.mean) < 2.0, "20 m wall luminance mean differed");
    assert!(relative_diff_pct(nm.std_dev, om.std_dev) < 2.0, "20 m wall luminance spread differed");

    let ac_wall = analyze_autocorrelation(
        &lum_new,
        w as usize,
        h as usize,
        f64::from(WALL_WIDTH_M),
        f64::from(WALL_HEIGHT_M),
        1.5,
    );
    assert!(ac_wall.r_at_3_7m.abs() < 0.25, "wall tiled at 3.7 m: r={}", ac_wall.r_at_3_7m);

    let layers_new = gpu.render_layers(NoiseVariant::Tex3dSkip, 20.0, SurfaceOrientation::VerticalWall, w, h).unwrap();
    let ac_broad = analyze_autocorrelation(
        &layers_new.broad,
        w as usize,
        h as usize,
        f64::from(WALL_WIDTH_M),
        f64::from(WALL_HEIGHT_M),
        1.5,
    );
    assert!(ac_broad.r_at_3_7m.abs() < 0.25, "broad tiled at 3.7 m: r={}", ac_broad.r_at_3_7m);
    assert!(ac_broad.peak_x_r < 0.35, "broad showed unexpected horizontal tiling peak {}", ac_broad.peak_x_r);
}

#[test]
fn gpu_fast_hash_skip_has_statistical_parity_and_no_patches_tiling() {
    let gpu = SurfaceNoiseGpu::new(NOISE_TEX_SIZE).expect("Lavapipe GPU init failed");
    let (w, h) = (320_u32, 200_u32);

    let w20_o = gpu.render_layers(NoiseVariant::Old, 20.0, SurfaceOrientation::VerticalWall, w, h).unwrap();
    let w20_f = gpu.render_layers(NoiseVariant::FastHashSkip, 20.0, SurfaceOrientation::VerticalWall, w, h).unwrap();
    let w2_o = gpu.render_layers(NoiseVariant::Old, 2.0, SurfaceOrientation::VerticalWall, w, h).unwrap();
    let w2_f = gpu.render_layers(NoiseVariant::FastHashSkip, 2.0, SurfaceOrientation::VerticalWall, w, h).unwrap();

    for (name, ov, nv) in [
        ("patches (20m)", &w20_o.patches, &w20_f.patches),
        ("sound (20m)", &w20_o.sound, &w20_f.sound),
        ("run (20m)", &w20_o.run, &w20_f.run),
        ("grain (2m)", &w2_o.grain, &w2_f.grain),
    ] {
        let om = Moments::from_slice(ov);
        let nm = Moments::from_slice(nv);
        assert!(
            relative_diff_pct(nm.mean, om.mean) <= 2.0,
            "fast_hash_skip {name} mean drifted: old={}, new={}",
            om.mean,
            nm.mean
        );
        assert!(
            relative_diff_pct(nm.std_dev, om.std_dev) <= 2.0,
            "fast_hash_skip {name} std-dev drifted: old={}, new={}",
            om.std_dev,
            nm.std_dev
        );
    }

    // Unlike 64^3 tex3d (where patches has a 12.80 m period), fast_hash_skip is aperiodic.
    let ac_patches = analyze_autocorrelation(
        &w20_f.patches,
        w as usize,
        h as usize,
        f64::from(WALL_WIDTH_M),
        f64::from(WALL_HEIGHT_M),
        1.5,
    );
    assert!(
        ac_patches.peak_x_r < 0.25,
        "fast_hash_skip patches showed unexpected tiling peak {} @ {:.2} m",
        ac_patches.peak_x_r,
        ac_patches.peak_x_lag_m
    );
}
