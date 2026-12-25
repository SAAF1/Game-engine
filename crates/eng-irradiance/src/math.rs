//! Bit-exact deterministic math helpers built strictly on `libm`.

use glam::DVec3;
use std::f64::consts::PI;

/// Golden ratio conjugate `(sqrt(5) - 1) / 2` used for low-discrepancy Fibonacci lattices.
pub(crate) const GOLDEN_RATIO_CONJUGATE: f64 = 0.618_033_988_749_894_9;

/// Deterministic Euclidean norm using `libm::sqrt`.
#[inline]
pub(crate) fn vec_len(v: DVec3) -> f64 {
    libm::sqrt(v.x * v.x + v.y * v.y + v.z * v.z)
}

/// Deterministic normalization returning `None` for near-zero vectors.
#[inline]
pub(crate) fn try_normalize(v: DVec3) -> Option<DVec3> {
    let len_sq = v.x * v.x + v.y * v.y + v.z * v.z;
    if len_sq <= 1e-24 {
        return None;
    }
    let inv_len = 1.0 / libm::sqrt(len_sq);
    Some(DVec3::new(v.x * inv_len, v.y * inv_len, v.z * inv_len))
}

/// Deterministic normalization falling back to `fallback` for near-zero vectors.
#[inline]
pub(crate) fn normalize_or(v: DVec3, fallback: DVec3) -> DVec3 {
    try_normalize(v).unwrap_or(fallback)
}

/// Builds a right-handed orthonormal basis `(tangent, bitangent)` perpendicular to unit normal `n`.
///
/// Uses the Frisvad (2012) / Duff et al. (2017) branchless revised orthonormal basis method.
#[inline]
pub(crate) fn orthonormal_basis(n: DVec3) -> (DVec3, DVec3) {
    let sign = if n.z >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (sign + n.z);
    let b = n.x * n.y * a;
    let tangent = DVec3::new(1.0 + sign * n.x * n.x * a, sign * b, -sign * n.x);
    let bitangent = DVec3::new(b, sign + n.y * n.y * a, -n.y);
    (tangent, bitangent)
}

/// Smooth Hermite interpolation in `[0, 1]`.
#[inline]
pub(crate) fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let span = edge1 - edge0;
    if span.abs() <= 1e-18 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Returns the fractional part in `[0, 1)` deterministically using `libm::floor`.
#[inline]
pub(crate) fn fract_pos(x: f64) -> f64 {
    x - libm::floor(x)
}

/// Generates a deterministic low-discrepancy direction on the unit sphere (Fibonacci spiral).
#[inline]
pub(crate) fn fibonacci_sphere_dir(index: usize, count: usize) -> DVec3 {
    let n = count.max(1) as f64;
    let i = index as f64;
    let y = 1.0 - 2.0 * (i + 0.5) / n;
    let r = libm::sqrt((1.0 - y * y).max(0.0));
    let phi = 2.0 * PI * fract_pos(i * GOLDEN_RATIO_CONJUGATE);
    DVec3::new(r * libm::cos(phi), y, r * libm::sin(phi))
}

/// Generates a deterministic antithetic-paired cosine-weighted hemisphere direction around `normal`.
///
/// Even/odd sample pairs share elevation and are separated by `PI` radians in azimuth so that
/// over an unoccluded hemisphere the transverse sums cancel identically to zero, ensuring
/// `bent_normal == normal` to machine precision.
#[inline]
pub(crate) fn cosine_hemisphere_dir(
    index: usize,
    count: usize,
    normal: DVec3,
    tangent: DVec3,
    bitangent: DVec3,
) -> DVec3 {
    let pairs = (count / 2).max(1);
    let pair_idx = index / 2;
    let is_odd = (index & 1) == 1;

    // Handle optional final sample if `count` is odd: shoot straight along `normal`.
    if pair_idx >= pairs {
        return normal;
    }

    let u1 = (pair_idx as f64 + 0.5) / (pairs as f64);
    let u2 = fract_pos(pair_idx as f64 * GOLDEN_RATIO_CONJUGATE);
    let phi = 2.0 * PI * u2 + if is_odd { PI } else { 0.0 };

    let r = libm::sqrt(u1.clamp(0.0, 1.0));
    let z = libm::sqrt((1.0 - u1).max(0.0));
    let lx = r * libm::cos(phi);
    let ly = r * libm::sin(phi);

    tangent * lx + bitangent * ly + normal * z
}
