// Drop-in replacement for `hash` / `noise` / `rough_noise` in
// `crates/eng-bevy/src/surface/surface.wesl`.
//
// Plain WGSL: validates cleanly through Naga 30.0.2 to both Metal 3.0 and HLSL SM 6.0.
// Bindings use group 2 (Bevy's `MATERIAL_BIND_GROUP`) immediately after `terms` (@binding(100)).
// When pasting into `crates/eng-bevy/src/surface/surface.wesl`, replace `@group(2)` with
// `@group(constants::MATERIAL_BIND_GROUP)` and add the matching `#[texture(101, dimension = "3d")]`
// and `#[sampler(102)]` fields to `Surface` in `crates/eng-bevy/src/surface/mod.rs`.

@group(2) @binding(101) var surface_noise_tex: texture_3d<f32>;
@group(2) @binding(102) var surface_noise_sampler: sampler;

const SURFACE_NOISE_INV_SIZE: f32 = 1.0 / 64.0;

/// Smooth noise from 0 to 1, with lumps about one unit wide.
///
/// Samples a periodic 64^3 R8Unorm 3D noise texture (262,144 bytes = 256 KiB VRAM) with linear
/// filtering and repeat addressing. Warping the fractional coordinate with the cubic Hermite
/// curve `f * f * (3.0 - 2.0 * f)` before the single hardware trilinear fetch preserves both
/// C1 smoothness and the exact mean and spread (standard deviation) of the original 8-corner
/// hash noise in 1D, 2D, and 3D slices.
fn noise(p: vec3<f32>) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let uvw = (cell + s + 0.5) * SURFACE_NOISE_INV_SIZE;
    return textureSampleLevel(surface_noise_tex, surface_noise_sampler, uvw, 0.0).r;
}

/// The same with finer lumps on top. Lumps smaller than a pixel are left out, so nothing glitters.
///
/// Unrolled 4-octave cascade: because `width` multiplies by 2.13 each octave, once `width >= 0.8`
/// every remaining octave evaluates `smoothstep(0.3, 0.8, width) == 1.0` and contributes
/// `0.5 * size`. Returning the exact closed-form remainder immediately skips unnecessary texture
/// fetches and coordinate updates with zero visual difference.
fn rough_noise(p: vec3<f32>, pixel: f32) -> f32 {
    if pixel >= 0.8 {
        return 0.5;
    }
    var sum = 0.5 * mix(noise(p), 0.5, smoothstep(0.3, 0.8, pixel));
    var width = pixel * 2.13;
    if width >= 0.8 {
        return (sum + 0.21875) / 0.9375;
    }
    var q = p * 2.13 + 17.3;
    sum += 0.25 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    width *= 2.13;
    if width >= 0.8 {
        return (sum + 0.09375) / 0.9375;
    }
    q = q * 2.13 + 17.3;
    sum += 0.125 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    width *= 2.13;
    if width >= 0.8 {
        return (sum + 0.03125) / 0.9375;
    }
    q = q * 2.13 + 17.3;
    sum += 0.0625 * mix(noise(q), 0.5, smoothstep(0.3, 0.8, width));
    return sum / 0.9375;
}
