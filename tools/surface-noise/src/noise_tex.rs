//! Deterministic CPU 3D noise texture generator and exact CPU reference implementations.
//!
//! Each texel `(x, y, z)` in the periodic `N^3` `R8Unorm` volume stores the exact 24-bit integer
//! lattice hash from `crates/eng-bevy/src/surface/surface.wesl`, quantized to `0..=255` via
//! round-to-nearest. Because the hash is pure integer arithmetic, the texture bytes are bit-exact
//! across every CPU architecture and operating system.

/// Default edge length of the periodic 3D noise texture (`64^3` = 262,144 bytes = 256 KiB VRAM).
pub const NOISE_TEX_SIZE: u32 = 64;

/// Compact comparison size (`32^3` = 32,768 bytes = 32 KiB VRAM).
pub const COMPACT_TEX_SIZE: u32 = 32;

/// Exact integer lattice hash from `crates/eng-bevy/src/surface/surface.wesl`.
#[inline]
pub fn surface_hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(0x8da6_b343)
        .wrapping_add((y as u32).wrapping_mul(0xd816_3841))
        .wrapping_add((z as u32).wrapping_mul(0xcb1a_b31f));
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (((h ^ (h >> 15)) >> 8) as f32) / 16_777_215.0
}

/// Generates a deterministic, periodic `size x size x size` `R8Unorm` 3D noise volume.
///
/// Layout is standard GPU 3D texture row-major order: `index = x + size * (y + size * z)`.
/// Total VRAM size is `size^3` bytes (`262,144` bytes = `256 KiB` for `size = 64`).
pub fn generate_noise_volume(size: u32) -> Vec<u8> {
    assert!(size > 0 && size <= 256, "noise volume size must be in 1..=256");
    let n = size as usize;
    let mut data = Vec::with_capacity(n * n * n);
    for z in 0..size as i32 {
        for y in 0..size as i32 {
            for x in 0..size as i32 {
                let v = surface_hash(x, y, z);
                let q = (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                data.push(q);
            }
        }
    }
    data
}

/// Exact CPU implementation of `old::noise` from `surface.wesl`.
pub fn old_noise_cpu(p: [f32; 3]) -> f32 {
    let cx = p[0].floor() as i32;
    let cy = p[1].floor() as i32;
    let cz = p[2].floor() as i32;
    let fx = p[0] - (cx as f32);
    let fy = p[1] - (cy as f32);
    let fz = p[2] - (cz as f32);
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let sz = fz * fz * (3.0 - 2.0 * fz);

    let x00 = lerp(surface_hash(cx, cy, cz), surface_hash(cx + 1, cy, cz), sx);
    let x10 = lerp(surface_hash(cx, cy + 1, cz), surface_hash(cx + 1, cy + 1, cz), sx);
    let x01 = lerp(surface_hash(cx, cy, cz + 1), surface_hash(cx + 1, cy, cz + 1), sx);
    let x11 = lerp(surface_hash(cx, cy + 1, cz + 1), surface_hash(cx + 1, cy + 1, cz + 1), sx);
    let y0 = lerp(x00, x10, sy);
    let y1 = lerp(x01, x11, sy);
    lerp(y0, y1, sz)
}

/// Exact CPU implementation of `old::rough_noise` from `surface.wesl`.
pub fn old_rough_noise_cpu(p: [f32; 3], pixel: f32) -> f32 {
    let mut sum = 0.0_f32;
    let mut size = 0.5_f32;
    let mut q = p;
    let mut width = pixel;
    for _ in 0..4 {
        let fade = smoothstep(0.3, 0.8, width);
        sum += size * lerp(old_noise_cpu(q), 0.5, fade);
        q = [q[0] * 2.13 + 17.3, q[1] * 2.13 + 17.3, q[2] * 2.13 + 17.3];
        width *= 2.13;
        size *= 0.5;
    }
    sum / 0.9375
}

/// CPU reference matching the hardware trilinear lookup in `surface_noise.wesl`.
pub fn tex3d_noise_cpu(volume: &[u8], tex_size: u32, p: [f32; 3]) -> f32 {
    let n = tex_size as i32;
    let cx = p[0].floor() as i32;
    let cy = p[1].floor() as i32;
    let cz = p[2].floor() as i32;
    let fx = p[0] - (cx as f32);
    let fy = p[1] - (cy as f32);
    let fz = p[2] - (cz as f32);
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let sz = fz * fz * (3.0 - 2.0 * fz);

    let fetch = |x: i32, y: i32, z: i32| -> f32 {
        let wx = x.rem_euclid(n) as usize;
        let wy = y.rem_euclid(n) as usize;
        let wz = z.rem_euclid(n) as usize;
        let ns = tex_size as usize;
        f32::from(volume[wx + ns * (wy + ns * wz)]) / 255.0
    };

    let x00 = lerp(fetch(cx, cy, cz), fetch(cx + 1, cy, cz), sx);
    let x10 = lerp(fetch(cx, cy + 1, cz), fetch(cx + 1, cy + 1, cz), sx);
    let x01 = lerp(fetch(cx, cy, cz + 1), fetch(cx + 1, cy, cz + 1), sx);
    let x11 = lerp(fetch(cx, cy + 1, cz + 1), fetch(cx + 1, cy + 1, cz + 1), sx);
    let y0 = lerp(x00, x10, sy);
    let y1 = lerp(x01, x11, sy);
    lerp(y0, y1, sz)
}

/// CPU reference matching `rough_noise` with optional early-out skipping.
pub fn tex3d_rough_noise_cpu(volume: &[u8], tex_size: u32, p: [f32; 3], pixel: f32, skip: bool) -> f32 {
    let mut sum = 0.0_f32;
    let mut size = 0.5_f32;
    let mut q = p;
    let mut width = pixel;
    for _ in 0..4 {
        if skip && width >= 0.8 {
            sum += 0.5 * (2.0 * size - 0.0625);
            break;
        }
        let fade = smoothstep(0.3, 0.8, width);
        sum += size * lerp(tex3d_noise_cpu(volume, tex_size, q), 0.5, fade);
        q = [q[0] * 2.13 + 17.3, q[1] * 2.13 + 17.3, q[2] * 2.13 + 17.3];
        width *= 2.13;
        size *= 0.5;
    }
    sum / 0.9375
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
