//! Bit-exact cross-platform deterministic math helpers built strictly on `libm`.
//!
//! Copied and trimmed to the helpers needed by foot-lock, two-bone IK, and pose blending from
//! `origin/gemini/hold-eng-ik` commit `84c5b29628f7efac1c30921011753b67bf3eba90` (`crates/eng-ik/src/math.rs`).

use glam::{DQuat, DVec3};

#[inline]
pub fn vec_len(v: DVec3) -> f64 {
    libm::sqrt(v.x * v.x + v.y * v.y + v.z * v.z)
}

#[inline]
pub fn try_normalize(v: DVec3) -> Option<DVec3> {
    let len_sq = v.x * v.x + v.y * v.y + v.z * v.z;
    if len_sq <= 1e-24 {
        return None;
    }
    let inv = 1.0 / libm::sqrt(len_sq);
    Some(DVec3::new(v.x * inv, v.y * inv, v.z * inv))
}

#[inline]
pub fn quat_normalize(q: DQuat) -> DQuat {
    let norm_sq = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
    if norm_sq <= 1e-24 {
        return DQuat::IDENTITY;
    }
    let inv = 1.0 / libm::sqrt(norm_sq);
    DQuat::from_xyzw(q.x * inv, q.y * inv, q.z * inv, q.w * inv)
}

#[inline]
pub fn quat_from_axis_angle(axis: DVec3, angle_rad: f64) -> DQuat {
    let Some(u) = try_normalize(axis) else { return DQuat::IDENTITY };
    let half = 0.5 * angle_rad;
    let (s, c) = (libm::sin(half), libm::cos(half));
    DQuat::from_xyzw(u.x * s, u.y * s, u.z * s, c)
}

#[inline]
pub(crate) fn quat_from_rotation_arc(from: DVec3, to: DVec3) -> DQuat {
    let (Some(a), Some(b)) = (try_normalize(from), try_normalize(to)) else { return DQuat::IDENTITY };
    let dot = a.dot(b);
    if dot >= 1.0 - 1e-12 {
        return DQuat::IDENTITY;
    }
    if dot <= -1.0 + 1e-12 {
        let axis = canonical_perpendicular(a);
        return DQuat::from_xyzw(axis.x, axis.y, axis.z, 0.0);
    }
    let c = a.cross(b);
    quat_normalize(DQuat::from_xyzw(c.x, c.y, c.z, 1.0 + dot))
}

#[inline]
pub(crate) fn canonical_perpendicular(v: DVec3) -> DVec3 {
    let candidate = if libm::fabs(v.x) < 0.9 { DVec3::X } else { DVec3::Z };
    try_normalize(v.cross(candidate)).unwrap_or(DVec3::Y)
}

/// Shepperd's branch-optimal orthonormal basis `(col_x, col_y, col_z)` -> unit quaternion.
#[inline]
pub(crate) fn quat_from_basis(cx: DVec3, cy: DVec3, cz: DVec3) -> DQuat {
    let (m00, m01, m02) = (cx.x, cy.x, cz.x);
    let (m10, m11, m12) = (cx.y, cy.y, cz.y);
    let (m20, m21, m22) = (cx.z, cy.z, cz.z);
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

#[inline]
pub(crate) fn quat_align_frames(bind_along: DVec3, bind_pole: DVec3, world_along: DVec3, world_pole: DVec3) -> DQuat {
    let q_bind = quat_from_basis(bind_along.cross(bind_pole), bind_along, bind_pole);
    let q_world = quat_from_basis(world_along.cross(world_pole), world_along, world_pole);
    quat_normalize(q_world * q_bind.conjugate())
}

#[inline]
pub fn quat_slerp(a: DQuat, b: DQuat, t: f64) -> DQuat {
    let t = clamp(t, 0.0, 1.0);
    let a = quat_normalize(a);
    let mut b = quat_normalize(b);
    let mut dot = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
    if dot < 0.0 {
        b = DQuat::from_xyzw(-b.x, -b.y, -b.z, -b.w);
        dot = -dot;
    }
    if dot > 1.0 - 1e-8 {
        let s = 1.0 - t;
        return quat_normalize(DQuat::from_xyzw(
            s * a.x + t * b.x,
            s * a.y + t * b.y,
            s * a.z + t * b.z,
            s * a.w + t * b.w,
        ));
    }
    let theta = libm::acos(clamp(dot, -1.0, 1.0));
    let inv_sin = 1.0 / libm::sin(theta);
    let (wa, wb) = (libm::sin((1.0 - t) * theta) * inv_sin, libm::sin(t * theta) * inv_sin);
    quat_normalize(DQuat::from_xyzw(wa * a.x + wb * b.x, wa * a.y + wb * b.y, wa * a.z + wb * b.z, wa * a.w + wb * b.w))
}

#[inline]
pub fn quat_angle_between(a: DQuat, b: DQuat) -> f64 {
    let rel = quat_normalize(a).conjugate() * quat_normalize(b);
    2.0 * libm::atan2(libm::sqrt(rel.x * rel.x + rel.y * rel.y + rel.z * rel.z), libm::fabs(rel.w))
}

/// Deterministic NaN-safe scalar clamp.
#[inline]
pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    if x.is_nan() || x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
pub(crate) fn smoothstep_quintic(t: f64) -> f64 {
    let u = clamp(t, 0.0, 1.0);
    u * u * u * (u * (u * 6.0 - 15.0) + 10.0)
}

#[inline]
pub(crate) fn swing_bell_c1(u: f64) -> f64 {
    let u = clamp(u, 0.0, 1.0);
    let v = 1.0 - u;
    16.0 * u * u * v * v
}

#[inline]
pub(crate) fn exp_smoothing_alpha(dt: f64, tau: f64) -> f64 {
    if dt <= 0.0 {
        0.0
    } else if tau <= 1e-9 {
        1.0
    } else {
        1.0 - libm::exp(-dt / tau)
    }
}

#[inline]
pub fn rotate_vec(q: DQuat, v: DVec3) -> DVec3 {
    let qv = DVec3::new(q.x, q.y, q.z);
    let t = 2.0 * qv.cross(v);
    v + q.w * t + qv.cross(t)
}

#[inline]
pub(crate) fn wrap_unit_phase(p: f64) -> f64 {
    let r = p - libm::floor(p);
    if !(0.0..1.0).contains(&r) { 0.0 } else { r }
}

#[inline]
pub(crate) fn canonical_zero(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x }
}

#[inline]
pub(crate) fn canonical_vec3(v: DVec3) -> DVec3 {
    DVec3::new(canonical_zero(v.x), canonical_zero(v.y), canonical_zero(v.z))
}

#[inline]
pub(crate) fn canonical_quat(q: DQuat) -> DQuat {
    let q = quat_normalize(q);
    DQuat::from_xyzw(canonical_zero(q.x), canonical_zero(q.y), canonical_zero(q.z), canonical_zero(q.w))
}

#[inline]
pub(crate) fn canonical_unit_quat(q: DQuat) -> DQuat {
    DQuat::from_xyzw(canonical_zero(q.x), canonical_zero(q.y), canonical_zero(q.z), canonical_zero(q.w))
}
