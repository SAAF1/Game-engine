//! Bit-exact deterministic `libm` math helpers and octahedral direction mapping.

use glam::DVec3;
use std::f64::consts::PI;

/// Golden ratio conjugate `(sqrt(5) - 1) / 2` for low-discrepancy Fibonacci lattices.
pub(crate) const GOLDEN_RATIO_CONJUGATE: f64 = 0.618_033_988_749_894_9;

/// Resolution (`N x N`) of each probe's octahedral radial distance map.
pub(crate) const OCT_RES: usize = 8;

#[inline]
pub(crate) fn vec_len(v: DVec3) -> f64 {
    libm::sqrt(v.x * v.x + v.y * v.y + v.z * v.z)
}

#[inline]
pub(crate) fn try_normalize(v: DVec3) -> Option<DVec3> {
    let len_sq = v.x * v.x + v.y * v.y + v.z * v.z;
    if len_sq <= 1e-24 { None } else { Some(v * (1.0 / libm::sqrt(len_sq))) }
}

#[inline]
pub(crate) fn normalize_or(v: DVec3, fallback: DVec3) -> DVec3 {
    try_normalize(v).unwrap_or(fallback)
}

/// Branchless revised orthonormal basis (Duff et al. 2017).
#[inline]
pub(crate) fn orthonormal_basis(n: DVec3) -> (DVec3, DVec3) {
    let sign = if n.z >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (sign + n.z);
    let b = n.x * n.y * a;
    (DVec3::new(1.0 + sign * n.x * n.x * a, sign * b, -sign * n.x), DVec3::new(b, sign + n.y * n.y * a, -n.y))
}

#[inline]
pub(crate) fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let span = edge1 - edge0;
    if span.abs() <= 1e-18 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub(crate) fn fract_pos(x: f64) -> f64 {
    x - libm::floor(x)
}

#[inline]
pub(crate) fn fibonacci_sphere_dir(index: usize, count: usize) -> DVec3 {
    let y = 1.0 - 2.0 * (index as f64 + 0.5) / (count.max(1) as f64);
    let r = libm::sqrt((1.0 - y * y).max(0.0));
    let phi = 2.0 * PI * fract_pos(index as f64 * GOLDEN_RATIO_CONJUGATE);
    DVec3::new(r * libm::cos(phi), y, r * libm::sin(phi))
}

/// Antithetic-paired cosine-weighted hemisphere direction around `normal`.
#[inline]
pub(crate) fn cosine_hemisphere_dir(index: usize, count: usize, normal: DVec3, t: DVec3, b: DVec3) -> DVec3 {
    let pairs = (count / 2).max(1);
    let pair_idx = index / 2;
    if pair_idx >= pairs {
        return normal;
    }
    let u1 = (pair_idx as f64 + 0.5) / (pairs as f64);
    let phi = 2.0 * PI * fract_pos(pair_idx as f64 * GOLDEN_RATIO_CONJUGATE) + if (index & 1) == 1 { PI } else { 0.0 };
    let r = libm::sqrt(u1.clamp(0.0, 1.0));
    let z = libm::sqrt((1.0 - u1).max(0.0));
    t * (r * libm::cos(phi)) + b * (r * libm::sin(phi)) + normal * z
}

#[inline]
fn oct_fold(ox: f64, oz: f64) -> (f64, f64) {
    let sx = if ox >= 0.0 { 1.0 } else { -1.0 };
    let sz = if oz >= 0.0 { 1.0 } else { -1.0 };
    ((1.0 - oz.abs()) * sx, (1.0 - ox.abs()) * sz)
}

/// Encodes a unit direction into octahedral `[-1, 1]^2` coordinates (Cigolle et al. 2014).
#[inline]
pub(crate) fn oct_encode(d: DVec3) -> (f64, f64) {
    let inv_l1 = 1.0 / (d.x.abs() + d.y.abs() + d.z.abs()).max(1e-24);
    let (ox, oz) = (d.x * inv_l1, d.z * inv_l1);
    if d.y < 0.0 { oct_fold(ox, oz) } else { (ox, oz) }
}

/// Decodes octahedral `[-1, 1]^2` coordinates to a unit direction.
#[inline]
pub(crate) fn oct_decode(ox: f64, oz: f64) -> DVec3 {
    let y = 1.0 - ox.abs() - oz.abs();
    let (x, z) = if y < 0.0 { oct_fold(ox, oz) } else { (ox, oz) };
    normalize_or(DVec3::new(x, y, z), DVec3::Y)
}

#[inline]
fn oct_wrap(mut ix: isize, mut iz: isize) -> (usize, usize) {
    let n = OCT_RES as isize;
    if ix < 0 {
        ix = 0;
        iz = n - 1 - iz;
    } else if ix >= n {
        ix = n - 1;
        iz = n - 1 - iz;
    }
    if iz < 0 {
        iz = 0;
        ix = n - 1 - ix;
    } else if iz >= n {
        iz = n - 1;
        ix = n - 1 - ix;
    }
    (ix as usize, iz as usize)
}

/// Bilinearly samples `(mean_dist, mean_dist_sq)` from an `OCT_RES x OCT_RES` octahedral depth map.
#[inline]
pub(crate) fn oct_sample_moments(map: &[[f32; OCT_RES]; OCT_RES], unit_dir: DVec3) -> (f64, f64) {
    let (ox, oz) = oct_encode(unit_dir);
    let n = OCT_RES as f64;
    let fx = (ox * 0.5 + 0.5) * n - 0.5;
    let fz = (oz * 0.5 + 0.5) * n - 0.5;
    let ix0 = libm::floor(fx) as isize;
    let iz0 = libm::floor(fz) as isize;
    let tx = fx - (ix0 as f64);
    let tz = fz - (iz0 as f64);

    let (x00, z00) = oct_wrap(ix0, iz0);
    let (x10, z10) = oct_wrap(ix0 + 1, iz0);
    let (x01, z01) = oct_wrap(ix0, iz0 + 1);
    let (x11, z11) = oct_wrap(ix0 + 1, iz0 + 1);

    let d00 = map[z00][x00] as f64;
    let d10 = map[z10][x10] as f64;
    let d01 = map[z01][x01] as f64;
    let d11 = map[z11][x11] as f64;

    let w00 = (1.0 - tx) * (1.0 - tz);
    let w10 = tx * (1.0 - tz);
    let w01 = (1.0 - tx) * tz;
    let w11 = tx * tz;

    let mean = d00 * w00 + d10 * w10 + d01 * w01 + d11 * w11;
    let mean2 = d00 * d00 * w00 + d10 * d10 * w10 + d01 * d01 * w01 + d11 * d11 * w11;
    (mean, mean2)
}
