//! Deterministic pure-`libm` math helpers for cross-platform bit-exactness.
//!
//! Standard-library `f64::sin`/`cos`/`atan2`/`acos`/`exp`/`powf` delegate to the host OS `libm`
//! and can differ by 1 ULP across Linux/macOS/Windows or x86_64/aarch64. All transcendental
//! operations in `eng-biomech` route through `libm` via this module.

use glam::{DQuat, DVec2, DVec3};

/// Euclidean norm of a `DVec3` using `libm::sqrt`.
#[inline]
pub(crate) fn vec3_len(v: DVec3) -> f64 {
    libm::sqrt(v.length_squared())
}

/// Normalizes a `DVec3` using `libm::sqrt`, returning `DVec3::ZERO` if length <= `eps`.
#[inline]
pub(crate) fn vec3_normalize_or_zero(v: DVec3) -> DVec3 {
    let len_sq = v.length_squared();
    if len_sq <= 1e-24 { DVec3::ZERO } else { v / libm::sqrt(len_sq) }
}

/// Euclidean norm of a `DVec2` using `libm::sqrt`.
#[inline]
pub(crate) fn vec2_len(v: DVec2) -> f64 {
    libm::sqrt(v.length_squared())
}

/// Normalizes a quaternion using `libm::sqrt`, falling back to `DQuat::IDENTITY`.
#[inline]
pub(crate) fn quat_normalize(q: DQuat) -> DQuat {
    let n2 = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
    if n2 <= 1e-24 {
        DQuat::IDENTITY
    } else {
        let inv = 1.0 / libm::sqrt(n2);
        DQuat::from_xyzw(q.x * inv, q.y * inv, q.z * inv, q.w * inv)
    }
}

/// Builds a unit quaternion from intrinsic Z-Y-X / extrinsic X-Y-Z Euler angles:
/// `R = Rz(z) * Ry(y) * Rx(x)`.
#[inline]
pub(crate) fn quat_from_euler_xyz(angles: DVec3) -> DQuat {
    let (sx, cx) = libm::sincos(0.5 * angles.x);
    let (sy, cy) = libm::sincos(0.5 * angles.y);
    let (sz, cz) = libm::sincos(0.5 * angles.z);
    let qx = DQuat::from_xyzw(sx, 0.0, 0.0, cx);
    let qy = DQuat::from_xyzw(0.0, sy, 0.0, cy);
    let qz = DQuat::from_xyzw(0.0, 0.0, sz, cz);
    quat_normalize(qz * qy * qx)
}

/// Extracts Euler angles `(x, y, z)` in radians corresponding to `R = Rz(z) * Ry(y) * Rx(x)`
/// using pure `libm` transcendentals.
#[inline]
pub(crate) fn quat_to_euler_xyz(q: DQuat) -> DVec3 {
    let q = quat_normalize(q);
    // Rotation matrix elements for R = Rz(z) * Ry(y) * Rx(x)
    let sinr_cosp = 2.0 * (q.w * q.x + q.y * q.z);
    let cosr_cosp = 1.0 - 2.0 * (q.x * q.x + q.y * q.y);
    let x = libm::atan2(sinr_cosp, cosr_cosp);

    let sinp = (2.0 * (q.w * q.y - q.z * q.x)).clamp(-1.0, 1.0);
    let y = libm::asin(sinp);

    let siny_cosp = 2.0 * (q.w * q.z + q.x * q.y);
    let cosy_cosp = 1.0 - 2.0 * (q.y * q.y + q.z * q.z);
    let z = libm::atan2(siny_cosp, cosy_cosp);

    DVec3::new(x, y, z)
}

/// Extracts the shortest-arc rotation vector `axis * angle` (rad) from a quaternion.
#[inline]
pub(crate) fn quat_to_scaled_axis(q: DQuat) -> DVec3 {
    let mut q = quat_normalize(q);
    if q.w < 0.0 {
        q = -q;
    }
    let v = DVec3::new(q.x, q.y, q.z);
    let sin_half = vec3_len(v);
    if sin_half < 1e-12 {
        return 2.0 * v;
    }
    let angle = 2.0 * libm::atan2(sin_half, q.w);
    v * (angle / sin_half)
}

/// Shortest-arc spherical linear interpolation between two quaternions using pure `libm`.
#[inline]
pub(crate) fn quat_slerp(a: DQuat, b: DQuat, t: f64) -> DQuat {
    let t = t.clamp(0.0, 1.0);
    let a = quat_normalize(a);
    let mut b = quat_normalize(b);
    let mut dot = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
    if dot < 0.0 {
        b = -b;
        dot = -dot;
    }
    if dot > 0.999_995 {
        return quat_normalize(DQuat::from_xyzw(
            a.x + t * (b.x - a.x),
            a.y + t * (b.y - a.y),
            a.z + t * (b.z - a.z),
            a.w + t * (b.w - a.w),
        ));
    }
    let theta = libm::acos(dot.clamp(-1.0, 1.0));
    let sin_theta = libm::sin(theta);
    let w0 = libm::sin((1.0 - t) * theta) / sin_theta;
    let w1 = libm::sin(t * theta) / sin_theta;
    quat_normalize(DQuat::from_xyzw(w0 * a.x + w1 * b.x, w0 * a.y + w1 * b.y, w0 * a.z + w1 * b.z, w0 * a.w + w1 * b.w))
}

/// Rotates a principal diagonal inertia tensor `I_local` into world space and multiplies by `omega`:
/// `R * diag(I_local) * R^T * omega`.
#[inline]
pub(crate) fn world_inertia_mul(rotation: DQuat, inertia_principal: DVec3, omega_world: DVec3) -> DVec3 {
    let omega_local = rotation.conjugate() * omega_world;
    let l_local = DVec3::new(
        inertia_principal.x * omega_local.x,
        inertia_principal.y * omega_local.y,
        inertia_principal.z * omega_local.z,
    );
    rotation * l_local
}
