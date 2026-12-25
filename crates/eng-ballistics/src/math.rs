//! Deterministic `libm`-backed vector and scalar math helpers.

use glam::DVec3;

/// Overflow-safe Euclidean length of a `DVec3` using `libm::sqrt`.
#[inline]
pub(crate) fn vec_len(v: DVec3) -> f64 {
    let m = libm::fmax(libm::fabs(v.x), libm::fmax(libm::fabs(v.y), libm::fabs(v.z)));
    if m == 0.0 || !m.is_finite() {
        return m;
    }
    if !(1e-150..=1e150).contains(&m) {
        let (x, y, z) = (v.x / m, v.y / m, v.z / m);
        m * libm::sqrt(x * x + y * y + z * z)
    } else {
        libm::sqrt(v.x * v.x + v.y * v.y + v.z * v.z)
    }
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

/// Clamps `x` to `[lo, hi]` without platform-specific intrinsics.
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

/// Constructs a unit launch direction from azimuth heading (rad clockwise from north `-Z`)
/// and elevation angle (rad above horizontal `+Y`).
#[inline]
pub fn launch_direction(heading_rad: f64, elevation_rad: f64) -> DVec3 {
    let (sin_el, cos_el) = libm::sincos(elevation_rad);
    let (sin_hdg, cos_hdg) = libm::sincos(heading_rad);
    DVec3::new(cos_el * sin_hdg, sin_el, -cos_el * cos_hdg)
}
