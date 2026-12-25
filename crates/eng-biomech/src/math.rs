//! Deterministic pure-`libm` math helpers for cross-platform bit-exactness.

use glam::{DQuat, DVec2, DVec3};
use std::f64::consts::{PI, TAU};

#[inline]
pub(crate) fn vec3_len(v: DVec3) -> f64 {
    libm::sqrt(v.length_squared())
}

#[inline]
pub(crate) fn vec2_len(v: DVec2) -> f64 {
    libm::sqrt(v.length_squared())
}

#[inline]
pub(crate) fn vec3_normalize_or_zero(v: DVec3) -> DVec3 {
    if !v.is_finite() {
        return DVec3::ZERO;
    }
    let scale = v.x.abs().max(v.y.abs()).max(v.z.abs());
    if scale <= 1e-12 {
        return DVec3::ZERO;
    }
    let u = v / scale;
    let len = vec3_len(u);
    if len <= 1e-12 { DVec3::ZERO } else { u / len }
}

#[inline]
pub(crate) fn quat_normalize(q: DQuat) -> DQuat {
    if !(q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite()) {
        return DQuat::IDENTITY;
    }
    let scale = q.x.abs().max(q.y.abs()).max(q.z.abs()).max(q.w.abs());
    if scale <= 1e-12 {
        return DQuat::IDENTITY;
    }
    let (x, y, z, w) = (q.x / scale, q.y / scale, q.z / scale, q.w / scale);
    let n = libm::sqrt(x * x + y * y + z * z + w * w);
    if n <= 1e-12 { DQuat::IDENTITY } else { DQuat::from_xyzw(x / n, y / n, z / n, w / n) }
}

#[inline]
pub(crate) fn wrap_pi(angle: f64) -> f64 {
    let r = libm::remainder(angle, TAU);
    if r <= -PI { r + TAU } else { r }
}

/// Builds a unit quaternion from intrinsic Z-Y-X / extrinsic X-Y-Z Euler angles: `R = Rz(z) * Ry(y) * Rx(x)`.
#[inline]
pub(crate) fn quat_from_euler_xyz(angles: DVec3) -> DQuat {
    let (sx, cx) = libm::sincos(0.5 * angles.x);
    let (sy, cy) = libm::sincos(0.5 * angles.y);
    let (sz, cz) = libm::sincos(0.5 * angles.z);
    quat_normalize(
        DQuat::from_xyzw(0.0, 0.0, sz, cz) * DQuat::from_xyzw(0.0, sy, 0.0, cy) * DQuat::from_xyzw(sx, 0.0, 0.0, cx),
    )
}

/// Extracts Euler angles `(x, y, z)` in radians corresponding to `R = Rz(z) * Ry(y) * Rx(x)`.
#[inline]
pub(crate) fn quat_to_euler_xyz(q: DQuat) -> DVec3 {
    let q = quat_normalize(q);
    let x = libm::atan2(2.0 * (q.w * q.x + q.y * q.z), 1.0 - 2.0 * (q.x * q.x + q.y * q.y));
    let y = libm::asin((2.0 * (q.w * q.y - q.z * q.x)).clamp(-1.0, 1.0));
    let z = libm::atan2(2.0 * (q.w * q.z + q.x * q.y), 1.0 - 2.0 * (q.y * q.y + q.z * q.z));
    DVec3::new(x, y, z)
}

/// Extracts the shortest-arc rotation vector `axis * angle` (rad) from a quaternion.
#[inline]
pub(crate) fn quat_to_scaled_axis(q: DQuat) -> DVec3 {
    let q = quat_normalize(q);
    let q = if q.w < 0.0 { -q } else { q };
    let v = DVec3::new(q.x, q.y, q.z);
    let sin_half = vec3_len(v);
    if sin_half < 1e-12 { 2.0 * v } else { v * (2.0 * libm::atan2(sin_half, q.w) / sin_half) }
}

/// Shortest-arc spherical linear interpolation between two quaternions using pure `libm`.
#[inline]
pub(crate) fn quat_slerp(a: DQuat, b: DQuat, t: f64) -> DQuat {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    let a = quat_normalize(a);
    let b = quat_normalize(b);
    let (b, dot) = match a.dot(b) {
        d if d < 0.0 => (-b, -d),
        d => (b, d),
    };
    if dot > 0.999_995 {
        return quat_normalize(DQuat::from_xyzw(
            a.x + t * (b.x - a.x),
            a.y + t * (b.y - a.y),
            a.z + t * (b.z - a.z),
            a.w + t * (b.w - a.w),
        ));
    }
    let theta = libm::acos(dot.clamp(-1.0, 1.0));
    let inv_sin = 1.0 / libm::sin(theta);
    let (w0, w1) = (libm::sin((1.0 - t) * theta) * inv_sin, libm::sin(t * theta) * inv_sin);
    quat_normalize(DQuat::from_xyzw(w0 * a.x + w1 * b.x, w0 * a.y + w1 * b.y, w0 * a.z + w1 * b.z, w0 * a.w + w1 * b.w))
}

/// Computes `R * diag(I_local) * R^T * omega`.
#[inline]
pub(crate) fn world_inertia_mul(rotation: DQuat, inertia_principal: DVec3, omega_world: DVec3) -> DVec3 {
    rotation * (inertia_principal * (rotation.conjugate() * omega_world))
}
