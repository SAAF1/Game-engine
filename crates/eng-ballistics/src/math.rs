//! Deterministic `libm`-backed vector and scalar math helpers.
//!
//! All transcendental and square-root operations go through `libm` so results are bit-exact
//! across Linux x86_64, macOS ARM64, and Windows x86_64.

use glam::DVec3;

/// Euclidean length of a `DVec3` using `libm::sqrt`.
#[inline]
pub(crate) fn vec_len(v: DVec3) -> f64 {
    libm::sqrt(v.x * v.x + v.y * v.y + v.z * v.z)
}

/// Squared Euclidean length of a `DVec3`.
#[inline]
pub(crate) fn vec_len_sq(v: DVec3) -> f64 {
    v.x * v.x + v.y * v.y + v.z * v.z
}

/// Horizontal distance in the XZ plane using `libm::hypot`.
#[inline]
pub(crate) fn horiz_len(x: f64, z: f64) -> f64 {
    libm::hypot(x, z)
}

/// Clamps `x` to `[lo, hi]` without relying on platform-specific intrinsics.
#[inline]
pub(crate) fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

/// Constructs a unit launch direction from azimuth heading (radians clockwise from north `-Z`)
/// and elevation angle (radians above horizontal `+Y`).
///
/// Right-handed Y-up convention:
/// - `heading_rad = 0` -> north `(0, 0, -1)`
/// - `heading_rad = +PI/2` -> east `(+1, 0, 0)`
/// - `elevation_rad = +PI/2` -> straight up `(0, +1, 0)`
#[inline]
pub fn launch_direction(heading_rad: f64, elevation_rad: f64) -> DVec3 {
    let (sin_el, cos_el) = libm::sincos(elevation_rad);
    let (sin_hdg, cos_hdg) = libm::sincos(heading_rad);
    DVec3::new(cos_el * sin_hdg, sin_el, -cos_el * cos_hdg)
}
