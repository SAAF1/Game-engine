//! Deterministic `f64` 3D math backed exclusively by `libm` (zero `std` transcendentals).
//!
//! Coordinate convention: right-handed Y-up (`+X` right, `+Y` up, `-Z` forward/north), SI metres and radians.

use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

use serde::{Deserialize, Serialize};

use crate::error::CameraError;

/// Three-dimensional `f64` vector for floating-origin world positions and velocities.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
    pub const X: Self = Self { x: 1.0, y: 0.0, z: 0.0 };
    pub const Y: Self = Self { x: 0.0, y: 1.0, z: 0.0 };
    pub const Z: Self = Self { x: 0.0, y: 0.0, z: 1.0 };
    pub const NEG_Z: Self = Self { x: 0.0, y: 0.0, z: -1.0 };

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub const fn splat(v: f64) -> Self {
        Self { x: v, y: v, z: v }
    }

    pub const fn to_array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }

    pub const fn to_bits(self) -> [u64; 3] {
        [self.x.to_bits(), self.y.to_bits(), self.z.to_bits()]
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn dot(self, rhs: Self) -> f64 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn cross(self, rhs: Self) -> Self {
        Self {
            x: self.y * rhs.z - self.z * rhs.y,
            y: self.z * rhs.x - self.x * rhs.z,
            z: self.x * rhs.y - self.y * rhs.x,
        }
    }

    pub fn length_squared(self) -> f64 {
        self.dot(self)
    }

    pub fn length(self) -> f64 {
        libm::sqrt(self.length_squared())
    }

    pub fn distance(self, other: Self) -> f64 {
        (self - other).length()
    }

    pub fn try_normalize(self) -> Option<Self> {
        let len_sq = self.length_squared();
        if !len_sq.is_finite() || len_sq <= 1e-24 {
            return None;
        }
        let inv = 1.0 / libm::sqrt(len_sq);
        Some(self * inv)
    }

    pub fn normalize_or(self, fallback: Self) -> Self {
        self.try_normalize().unwrap_or(fallback)
    }

    pub fn lerp(self, rhs: Self, t: f64) -> Self {
        self + (rhs - self) * t
    }

    pub fn clamp_length_max(self, max_len: f64) -> Self {
        let len_sq = self.length_squared();
        if len_sq > max_len * max_len && len_sq > 0.0 {
            self * (max_len / libm::sqrt(len_sq))
        } else {
            self
        }
    }

    pub const fn with_y(self, y: f64) -> Self {
        Self { x: self.x, y, z: self.z }
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl AddAssign for Vec3 {
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
        self.z += rhs.z;
    }
}

impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl SubAssign for Vec3 {
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.y -= rhs.y;
        self.z -= rhs.z;
    }
}

impl Mul<f64> for Vec3 {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

impl Mul<Vec3> for f64 {
    type Output = Vec3;
    fn mul(self, rhs: Vec3) -> Vec3 {
        Vec3::new(self * rhs.x, self * rhs.y, self * rhs.z)
    }
}

impl Div<f64> for Vec3 {
    type Output = Self;
    fn div(self, rhs: f64) -> Self {
        Self::new(self.x / rhs, self.y / rhs, self.z / rhs)
    }
}

impl Neg for Vec3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// Unit quaternion `(x, y, z, w)` for right-handed Y-up 3D rotations using `libm` only.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quat {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Default for Quat {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Quat {
    pub const IDENTITY: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    pub const fn new(x: f64, y: f64, z: f64, w: f64) -> Self {
        Self { x, y, z, w }
    }

    pub const fn to_array(self) -> [f64; 4] {
        [self.x, self.y, self.z, self.w]
    }

    pub const fn to_bits(self) -> [u64; 4] {
        [self.x.to_bits(), self.y.to_bits(), self.z.to_bits(), self.w.to_bits()]
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite() && self.w.is_finite()
    }

    pub fn length_squared(self) -> f64 {
        self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w
    }

    pub fn length(self) -> f64 {
        libm::sqrt(self.length_squared())
    }

    pub fn is_unit(self, tolerance: f64) -> bool {
        self.is_finite() && libm::fabs(self.length() - 1.0) <= tolerance
    }

    pub fn try_normalize(self) -> Option<Self> {
        let len_sq = self.length_squared();
        if !len_sq.is_finite() || len_sq <= 1e-24 {
            return None;
        }
        let inv = 1.0 / libm::sqrt(len_sq);
        Some(Self::new(self.x * inv, self.y * inv, self.z * inv, self.w * inv))
    }

    pub fn conjugate(self) -> Self {
        Self::new(-self.x, -self.y, -self.z, self.w)
    }

    pub fn dot(self, rhs: Self) -> f64 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z + self.w * rhs.w
    }

    pub fn from_axis_angle(axis: Vec3, angle_rad: f64) -> Self {
        let Some(unit) = axis.try_normalize() else {
            return Self::IDENTITY;
        };
        let half = 0.5 * angle_rad;
        let s = libm::sin(half);
        let c = libm::cos(half);
        Self::new(unit.x * s, unit.y * s, unit.z * s, c)
    }

    pub fn from_rotation_x(rad: f64) -> Self {
        let half = 0.5 * rad;
        Self::new(libm::sin(half), 0.0, 0.0, libm::cos(half))
    }

    pub fn from_rotation_y(rad: f64) -> Self {
        let half = 0.5 * rad;
        Self::new(0.0, libm::sin(half), 0.0, libm::cos(half))
    }

    pub fn from_rotation_z(rad: f64) -> Self {
        let half = 0.5 * rad;
        Self::new(0.0, 0.0, libm::sin(half), libm::cos(half))
    }

    /// Intrinsic Y-X-Z Euler composition: yaw about `+Y`, pitch about local `+X`, roll about local `+Z`.
    pub fn from_yaw_pitch_roll(yaw: f64, pitch: f64, roll: f64) -> Self {
        Self::from_rotation_y(yaw).mul_quat(Self::from_rotation_x(pitch)).mul_quat(Self::from_rotation_z(roll))
    }

    /// Extracts intrinsic Y-X-Z `(yaw, pitch, roll)` in radians.
    ///
    /// Convention: identity looks along `-Z` with `+Y` up and `+X` right.
    /// Positive yaw turns left (counter-clockwise about `+Y`), positive pitch looks up, positive roll tilts left.
    pub fn to_yaw_pitch_roll(self) -> (f64, f64, f64) {
        let q = self.try_normalize().unwrap_or(Self::IDENTITY);
        let fwd = q.mul_vec3(Vec3::NEG_Z);
        let right = q.mul_vec3(Vec3::X);
        let up = q.mul_vec3(Vec3::Y);

        let sin_pitch = fwd.y.clamp(-1.0, 1.0);
        let pitch = libm::asin(sin_pitch);
        let horiz = libm::sqrt((fwd.x * fwd.x + fwd.z * fwd.z).max(0.0));
        if horiz > 1e-6 {
            let yaw = libm::atan2(-fwd.x, -fwd.z);
            // Reference level right vector for this yaw: `(+cos(yaw), 0, -sin(yaw))`
            let ref_right = Vec3::new(-fwd.z / horiz, 0.0, fwd.x / horiz);
            let ref_up = ref_right.cross(fwd);
            let roll = libm::atan2(right.dot(ref_up), right.dot(ref_right));
            (yaw, pitch, roll)
        } else {
            // Gimbal pole (looking straight up/down): assign rotation to yaw, roll = 0.
            let yaw = libm::atan2(-up.x, -up.z);
            (yaw, pitch, 0.0)
        }
    }

    /// Builds a right-handed camera rotation whose local `-Z` points along `forward` and local `+Y` aligns with `up`.
    pub fn look_rotation(forward: Vec3, up_hint: Vec3) -> Self {
        let f = forward.normalize_or(Vec3::NEG_Z);
        let back = -f; // local +Z
        let mut right = f.cross(up_hint);
        if right.length_squared() <= 1e-12 {
            let alt = if libm::fabs(f.y) < 0.9 { Vec3::Y } else { Vec3::X };
            right = f.cross(alt);
        }
        let r = right.normalize_or(Vec3::X);
        let u = back.cross(r).normalize_or(Vec3::Y);

        // Rotation matrix columns are [r, u, back] -> Shepperd's quaternion extraction.
        let m00 = r.x;
        let m01 = u.x;
        let m02 = back.x;
        let m10 = r.y;
        let m11 = u.y;
        let m12 = back.y;
        let m20 = r.z;
        let m21 = u.z;
        let m22 = back.z;

        let trace = m00 + m11 + m22;
        let q = if trace > 0.0 {
            let s = 2.0 * libm::sqrt(trace + 1.0);
            Self::new((m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s)
        } else if m00 > m11 && m00 > m22 {
            let s = 2.0 * libm::sqrt((1.0 + m00 - m11 - m22).max(1e-24));
            Self::new(0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s)
        } else if m11 > m22 {
            let s = 2.0 * libm::sqrt((1.0 + m11 - m00 - m22).max(1e-24));
            Self::new((m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s)
        } else {
            let s = 2.0 * libm::sqrt((1.0 + m22 - m00 - m11).max(1e-24));
            Self::new((m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s)
        };
        q.try_normalize().unwrap_or(Self::IDENTITY)
    }

    pub fn mul_quat(self, rhs: Self) -> Self {
        Self::new(
            self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
            self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
        )
    }

    pub fn mul_vec3(self, v: Vec3) -> Vec3 {
        let u = Vec3::new(self.x, self.y, self.z);
        let t = 2.0 * u.cross(v);
        v + t * self.w + u.cross(t)
    }

    pub fn forward(self) -> Vec3 {
        self.mul_vec3(Vec3::NEG_Z)
    }

    pub fn right(self) -> Vec3 {
        self.mul_vec3(Vec3::X)
    }

    pub fn up(self) -> Vec3 {
        self.mul_vec3(Vec3::Y)
    }

    /// Shortest-arc angle between two unit quaternions, in `[0, pi]` radians.
    pub fn angle_between(self, rhs: Self) -> f64 {
        let d = libm::fabs(self.dot(rhs)).clamp(0.0, 1.0);
        2.0 * libm::acos(d)
    }

    /// Shortest-arc spherical linear interpolation using `libm`.
    pub fn slerp(self, rhs: Self, t: f64) -> Self {
        let mut dot = self.dot(rhs);
        let b = if dot < 0.0 {
            dot = -dot;
            Self::new(-rhs.x, -rhs.y, -rhs.z, -rhs.w)
        } else {
            rhs
        };
        if dot > 0.999_999 {
            return Self::new(
                self.x + (b.x - self.x) * t,
                self.y + (b.y - self.y) * t,
                self.z + (b.z - self.z) * t,
                self.w + (b.w - self.w) * t,
            )
            .try_normalize()
            .unwrap_or(self);
        }
        let theta = libm::acos(dot.clamp(-1.0, 1.0));
        let sin_theta = libm::sin(theta);
        let w0 = libm::sin((1.0 - t) * theta) / sin_theta;
        let w1 = libm::sin(t * theta) / sin_theta;
        Self::new(
            self.x * w0 + b.x * w1,
            self.y * w0 + b.y * w1,
            self.z * w0 + b.z * w1,
            self.w * w0 + b.w * w1,
        )
        .try_normalize()
        .unwrap_or(self)
    }
}

/// Rigid transform in `f64` world space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    pub position: Vec3,
    pub rotation: Quat,
}

impl Pose {
    pub const IDENTITY: Self = Self { position: Vec3::ZERO, rotation: Quat::IDENTITY };

    pub fn validate(&self, prefix: &str) -> Result<(), CameraError> {
        if !self.position.is_finite() {
            return Err(CameraError::non_finite(format!("{prefix}.position")));
        }
        if !self.rotation.is_unit(1e-3) {
            return Err(CameraError::not_unit_quat(format!("{prefix}.rotation")));
        }
        Ok(())
    }

    pub fn transform_point(self, local: Vec3) -> Vec3 {
        self.position + self.rotation.mul_vec3(local)
    }

    pub fn inverse_transform_point(self, world: Vec3) -> Vec3 {
        self.rotation.conjugate().mul_vec3(world - self.position)
    }
}

/// $C^2$ quintic smootherstep: $s(u) = 6u^5 - 15u^4 + 10u^3$ with zero 1st and 2nd derivatives at endpoints.
pub fn smootherstep_c2(u: f64) -> f64 {
    let t = u.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Wraps an angle in radians to `[-pi, pi]`.
pub fn wrap_angle_rad(angle: f64) -> f64 {
    const TAU: f64 = std::f64::consts::TAU;
    let wrapped = angle - TAU * libm::floor((angle + std::f64::consts::PI) / TAU);
    wrapped.clamp(-std::f64::consts::PI, std::f64::consts::PI)
}
