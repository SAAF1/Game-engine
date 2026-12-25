//! Bit-exact cross-platform deterministic math helpers built strictly on `libm`.
//!
//! `std` floating-point transcendentals (`f64::sin`, `f64::cos`, `f64::acos`, `f64::exp`, etc.)
//! delegate to the host OS `libm`, which can differ by 1 ULP across Linux glibc, macOS libSystem,
//! and Windows UCRT. All transcendental and quaternion helpers in `eng-ik` route through pure-Rust
//! `libm` so Linux x86_64 and Apple Silicon produce identical IEEE-754 bit patterns.

use glam::{DQuat, DVec3};

/// Deterministic vector length using `libm::sqrt`.
#[inline]
pub(crate) fn vec_len(v: DVec3) -> f64 {
    libm::sqrt(v.x * v.x + v.y * v.y + v.z * v.z)
}

/// Deterministic vector normalization returning `None` if length is below `1e-12`.
#[inline]
pub(crate) fn try_normalize(v: DVec3) -> Option<DVec3> {
    let len_sq = v.x * v.x + v.y * v.y + v.z * v.z;
    if len_sq <= 1e-24 {
        return None;
    }
    let inv = 1.0 / libm::sqrt(len_sq);
    Some(DVec3::new(v.x * inv, v.y * inv, v.z * inv))
}

/// Deterministic quaternion normalization using `libm::sqrt`.
#[inline]
pub(crate) fn quat_normalize(q: DQuat) -> DQuat {
    let norm_sq = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
    if norm_sq <= 1e-24 {
        return DQuat::IDENTITY;
    }
    let inv = 1.0 / libm::sqrt(norm_sq);
    DQuat::from_xyzw(q.x * inv, q.y * inv, q.z * inv, q.w * inv)
}

/// Deterministic quaternion from unit axis and angle (radians) using `libm::sin`/`libm::cos`.
#[inline]
pub(crate) fn quat_from_axis_angle(axis: DVec3, angle_rad: f64) -> DQuat {
    let Some(u) = try_normalize(axis) else {
        return DQuat::IDENTITY;
    };
    let half = 0.5 * angle_rad;
    let s = libm::sin(half);
    let c = libm::cos(half);
    DQuat::from_xyzw(u.x * s, u.y * s, u.z * s, c)
}

/// Deterministic shortest-arc rotation quaternion mapping unit `from` to unit `to`.
#[inline]
pub(crate) fn quat_from_rotation_arc(from: DVec3, to: DVec3) -> DQuat {
    let Some(a) = try_normalize(from) else {
        return DQuat::IDENTITY;
    };
    let Some(b) = try_normalize(to) else {
        return DQuat::IDENTITY;
    };
    let dot = a.dot(b);
    if dot >= 1.0 - 1e-12 {
        return DQuat::IDENTITY;
    }
    if dot <= -1.0 + 1e-12 {
        // 180-degree rotation around a deterministic canonical perpendicular axis.
        let axis = canonical_perpendicular(a);
        return DQuat::from_xyzw(axis.x, axis.y, axis.z, 0.0);
    }
    let c = a.cross(b);
    let w = 1.0 + dot;
    quat_normalize(DQuat::from_xyzw(c.x, c.y, c.z, w))
}

/// Deterministic canonical unit vector perpendicular to unit vector `v`.
#[inline]
pub(crate) fn canonical_perpendicular(v: DVec3) -> DVec3 {
    let candidate = if libm::fabs(v.x) < 0.9 { DVec3::X } else { DVec3::Z };
    try_normalize(v.cross(candidate)).unwrap_or(DVec3::Y)
}

/// Converts a right-handed orthonormal 3x3 basis (columns `col_x`, `col_y`, `col_z`) to a unit
/// quaternion using Shepperd's branch-optimal method with `libm::sqrt`.
///
/// The resulting quaternion `q` satisfies `q * DVec3::X == col_x`, `q * DVec3::Y == col_y`,
/// and `q * DVec3::Z == col_z`.
#[inline]
pub(crate) fn quat_from_basis(col_x: DVec3, col_y: DVec3, col_z: DVec3) -> DQuat {
    let m00 = col_x.x;
    let m01 = col_y.x;
    let m02 = col_z.x;
    let m10 = col_x.y;
    let m11 = col_y.y;
    let m12 = col_z.y;
    let m20 = col_x.z;
    let m21 = col_y.z;
    let m22 = col_z.z;

    let trace = m00 + m11 + m22;
    let q = if trace > 0.0 {
        let s = 2.0 * libm::sqrt(trace + 1.0);
        let inv = 1.0 / s;
        DQuat::from_xyzw((m21 - m12) * inv, (m02 - m20) * inv, (m10 - m01) * inv, 0.25 * s)
    } else if m00 > m11 && m00 > m22 {
        let s = 2.0 * libm::sqrt(1.0 + m00 - m11 - m22);
        let inv = 1.0 / s;
        DQuat::from_xyzw(0.25 * s, (m01 + m10) * inv, (m02 + m20) * inv, (m21 - m12) * inv)
    } else if m11 > m22 {
        let s = 2.0 * libm::sqrt(1.0 + m11 - m00 - m22);
        let inv = 1.0 / s;
        DQuat::from_xyzw((m01 + m10) * inv, 0.25 * s, (m12 + m21) * inv, (m02 - m20) * inv)
    } else {
        let s = 2.0 * libm::sqrt(1.0 + m22 - m00 - m11);
        let inv = 1.0 / s;
        DQuat::from_xyzw((m02 + m20) * inv, (m12 + m21) * inv, 0.25 * s, (m10 - m01) * inv)
    };
    quat_normalize(q)
}

/// Computes the exact world rotation mapping a bind-pose frame `(bind_along, bind_pole)` to a
/// world-space frame `(world_along, world_pole)`.
///
/// Both pairs must be orthonormal (or nearly orthonormal; the side axis is formed via cross
/// product). In bind pose (`world == bind`) this returns `DQuat::IDENTITY`.
#[inline]
pub(crate) fn quat_align_frames(bind_along: DVec3, bind_pole: DVec3, world_along: DVec3, world_pole: DVec3) -> DQuat {
    let b_side = bind_along.cross(bind_pole);
    let w_side = world_along.cross(world_pole);
    let q_bind = quat_from_basis(b_side, bind_along, bind_pole);
    let q_world = quat_from_basis(w_side, world_along, world_pole);
    quat_normalize(q_world * q_bind.conjugate())
}

/// Deterministic shortest-path spherical linear interpolation (SLERP) using `libm`.
#[inline]
pub(crate) fn quat_slerp(a: DQuat, b: DQuat, t: f64) -> DQuat {
    let t = clamp(t, 0.0, 1.0);
    let a = quat_normalize(a);
    let mut b = quat_normalize(b);
    let mut dot = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
    if dot < 0.0 {
        b = DQuat::from_xyzw(-b.x, -b.y, -b.z, -b.w);
        dot = -dot;
    }
    if dot > 1.0 - 1e-8 {
        return quat_nlerp_aligned(a, b, t);
    }
    let theta = libm::acos(clamp(dot, -1.0, 1.0));
    let sin_theta = libm::sin(theta);
    let wa = libm::sin((1.0 - t) * theta) / sin_theta;
    let wb = libm::sin(t * theta) / sin_theta;
    quat_normalize(DQuat::from_xyzw(wa * a.x + wb * b.x, wa * a.y + wb * b.y, wa * a.z + wb * b.z, wa * a.w + wb * b.w))
}

#[inline]
fn quat_nlerp_aligned(a: DQuat, b: DQuat, t: f64) -> DQuat {
    let s = 1.0 - t;
    quat_normalize(DQuat::from_xyzw(s * a.x + t * b.x, s * a.y + t * b.y, s * a.z + t * b.z, s * a.w + t * b.w))
}

/// Unsigned angular distance (radians in `[0, pi]`) between two unit quaternions via `libm::atan2`.
#[cfg(test)]
#[inline]
pub(crate) fn quat_angle_between(a: DQuat, b: DQuat) -> f64 {
    let rel = quat_normalize(a).conjugate() * quat_normalize(b);
    let imag_len = libm::sqrt(rel.x * rel.x + rel.y * rel.y + rel.z * rel.z);
    2.0 * libm::atan2(imag_len, libm::fabs(rel.w))
}

/// Deterministic scalar clamp.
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

/// Quintic C^2 smoothstep on `[0, 1]`: `6t^5 - 15t^4 + 10t^3`.
#[inline]
pub(crate) fn smoothstep_quintic(t: f64) -> f64 {
    let u = clamp(t, 0.0, 1.0);
    u * u * u * (u * (u * 6.0 - 15.0) + 10.0)
}

/// Smooth C^1 bell curve on `[0, 1]`: `16 u^2 (1 - u)^2`, zero value and slope at `0` and `1`,
/// peaking at `1.0` when `u = 0.5`.
#[inline]
pub(crate) fn swing_bell_c1(u: f64) -> f64 {
    let u = clamp(u, 0.0, 1.0);
    let v = 1.0 - u;
    16.0 * u * u * v * v
}

/// Exact exponential decay factor `1 - exp(-dt / tau)` for time constant `tau > 0`.
#[inline]
pub(crate) fn exp_smoothing_alpha(dt: f64, tau: f64) -> f64 {
    if dt <= 0.0 {
        return 0.0;
    }
    if tau <= 1e-9 {
        return 1.0;
    }
    1.0 - libm::exp(-dt / tau)
}

/// Exact closed-form critically-damped spring update (Lowe, *Game Programming Gems 4*).
///
/// Advances `(value, velocity)` toward `target` over timestep `dt` with time constant `tau > 0`
/// (natural frequency `omega = 2 / tau`). Unconditionally stable for any `dt >= 0`.
#[inline]
pub(crate) fn critically_damped_step(value: f64, velocity: f64, target: f64, dt: f64, tau: f64) -> (f64, f64) {
    if dt <= 0.0 {
        return (value, velocity);
    }
    if tau <= 1e-9 {
        return (target, 0.0);
    }
    let omega = 2.0 / tau;
    let x = omega * dt;
    let exp_term = libm::exp(-x);
    let c0 = value - target;
    let c1 = velocity + omega * c0;
    let new_value = target + (c0 + c1 * dt) * exp_term;
    let new_velocity = (velocity - omega * c1 * dt) * exp_term;
    (new_value, new_velocity)
}

/// Rotates a vector by a quaternion without relying on `std` trig or normalization.
#[inline]
pub(crate) fn rotate_vec(q: DQuat, v: DVec3) -> DVec3 {
    let qv = DVec3::new(q.x, q.y, q.z);
    let t = 2.0 * qv.cross(v);
    v + q.w * t + qv.cross(t)
}
