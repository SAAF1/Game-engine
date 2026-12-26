//! Exact closed-form analytical damped harmonic oscillator springs (zero explicit-Euler instability).
//!
//! Solves $\ddot{e} + 2\zeta\omega_0 \dot{e} + \omega_0^2 e = 0$ analytically via `libm::exp`, `libm::sin`,
//! `libm::cos`, and `libm::sqrt` across underdamped ($\zeta < 1$), critically damped ($\zeta = 1$), and
//! overdamped ($\zeta > 1$) regimes. Unconditionally stable for any $\Delta t > 0$ and sub-step invariant.

use serde::{Deserialize, Serialize};

use crate::error::CameraError;
use crate::math::Vec3;

/// Validated parameters of a second-order damped harmonic oscillator.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpringParams {
    /// Undamped natural angular frequency $\omega_0$ in rad/s (strictly positive).
    pub omega: f64,
    /// Damping ratio $\zeta \ge 0$ (`1.0` = critically damped, `< 1.0` = underdamped, `> 1.0` = overdamped).
    pub damping_ratio: f64,
}

impl SpringParams {
    pub const fn critically_damped(omega: f64) -> Self {
        Self { omega, damping_ratio: 1.0 }
    }

    pub const fn new(omega: f64, damping_ratio: f64) -> Self {
        Self { omega, damping_ratio }
    }

    pub fn validate(&self, field: &str) -> Result<(), CameraError> {
        if !self.omega.is_finite() {
            return Err(CameraError::non_finite(format!("{field}.omega")));
        }
        if !self.damping_ratio.is_finite() {
            return Err(CameraError::non_finite(format!("{field}.damping_ratio")));
        }
        if self.omega <= 0.0 || self.omega > 1_000.0 {
            return Err(CameraError::out_of_range(format!("{field}.omega"), "must be in (0, 1000] rad/s"));
        }
        if self.damping_ratio < 0.0 || self.damping_ratio > 100.0 {
            return Err(CameraError::out_of_range(format!("{field}.damping_ratio"), "must be in [0, 100]"));
        }
        Ok(())
    }

    /// Computes the exact 2x2 state transition matrix coefficients for time step `dt > 0`.
    ///
    /// Maps `(e, v)` to `(a*e + b*v, c*e + d*v)` where `e = x - target`.
    pub fn coeffs(self, dt: f64) -> SpringCoeffs {
        let w = self.omega;
        let z = self.damping_ratio;

        let (a, b, c, d) = if libm::fabs(z - 1.0) < 1e-6 {
            // Critically damped: exact closed form.
            let e = libm::exp(-w * dt);
            let wt = w * dt;
            (e * (1.0 + wt), e * dt, -e * w * wt, e * (1.0 - wt))
        } else if z < 1.0 {
            // Underdamped: decaying sinusoid.
            let wd = w * libm::sqrt(1.0 - z * z);
            let e = libm::exp(-z * w * dt);
            let angle = wd * dt;
            let cos_a = libm::cos(angle);
            let sin_a = libm::sin(angle);
            let zw_over_wd = (z * w) / wd;
            (
                e * (cos_a + zw_over_wd * sin_a),
                e * (sin_a / wd),
                -e * ((w * w) / wd) * sin_a,
                e * (cos_a - zw_over_wd * sin_a),
            )
        } else {
            // Overdamped: pure decaying exponentials (r1, r2 < 0 -> zero overflow for arbitrarily large dt).
            let gamma = w * libm::sqrt(z * z - 1.0);
            let r1 = -z * w + gamma;
            let r2 = -z * w - gamma;
            let inv_diff = 1.0 / (r1 - r2);
            let e1 = libm::exp(r1 * dt);
            let e2 = libm::exp(r2 * dt);
            (
                (r1 * e2 - r2 * e1) * inv_diff,
                (e1 - e2) * inv_diff,
                (r1 * r2 * (e2 - e1)) * inv_diff,
                (r1 * e1 - r2 * e2) * inv_diff,
            )
        };

        SpringCoeffs { dt, omega: w, damping_ratio: z, a, b, c, d }
    }
}

/// Cached closed-form state transition coefficients for constant-timestep fast path.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringCoeffs {
    dt: f64,
    omega: f64,
    damping_ratio: f64,
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
}

impl SpringCoeffs {
    #[inline]
    fn matches(&self, params: SpringParams, dt: f64) -> bool {
        self.dt == dt && self.omega == params.omega && self.damping_ratio == params.damping_ratio && self.dt > 0.0
    }
}

/// Exact analytical 1D scalar spring with cached fixed-`dt` coefficients.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalarSpring {
    pub value: f64,
    pub velocity: f64,
    #[serde(skip)]
    cache: SpringCoeffs,
}

impl ScalarSpring {
    pub const fn new(value: f64) -> Self {
        Self { value, velocity: 0.0, cache: SpringCoeffs { dt: 0.0, omega: 0.0, damping_ratio: 0.0, a: 0.0, b: 0.0, c: 0.0, d: 0.0 } }
    }

    pub fn snap(&mut self, value: f64) {
        self.value = value;
        self.velocity = 0.0;
    }

    #[inline]
    pub fn step(&mut self, target: f64, params: SpringParams, dt: f64) -> f64 {
        if !self.cache.matches(params, dt) {
            self.cache = params.coeffs(dt);
        }
        let e = self.value - target;
        let v = self.velocity;
        let next_e = self.cache.a * e + self.cache.b * v;
        let next_v = self.cache.c * e + self.cache.d * v;
        self.value = target + next_e;
        self.velocity = next_v;
        self.value
    }
}

/// Exact analytical 3D vector spring (integrates relative error `value - target` for floating-origin precision).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vec3Spring {
    pub value: Vec3,
    pub velocity: Vec3,
    #[serde(skip)]
    cache: SpringCoeffs,
}

impl Vec3Spring {
    pub const fn new(value: Vec3) -> Self {
        Self { value, velocity: Vec3::ZERO, cache: SpringCoeffs { dt: 0.0, omega: 0.0, damping_ratio: 0.0, a: 0.0, b: 0.0, c: 0.0, d: 0.0 } }
    }

    pub fn snap(&mut self, value: Vec3) {
        self.value = value;
        self.velocity = Vec3::ZERO;
    }

    #[inline]
    pub fn step(&mut self, target: Vec3, params: SpringParams, dt: f64) -> Vec3 {
        if !self.cache.matches(params, dt) {
            self.cache = params.coeffs(dt);
        }
        let e = self.value - target;
        let v = self.velocity;
        let a = self.cache.a;
        let b = self.cache.b;
        let c = self.cache.c;
        let d = self.cache.d;
        let next_e = Vec3::new(a * e.x + b * v.x, a * e.y + b * v.y, a * e.z + b * v.z);
        let next_v = Vec3::new(c * e.x + d * v.x, c * e.y + d * v.y, c * e.z + d * v.z);
        self.value = target + next_e;
        self.velocity = next_v;
        self.value
    }
}
