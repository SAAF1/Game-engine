//! Exact Order-2 (9-coefficient, `L0 + L1 + L2`) real RGB Spherical Harmonics.
//!
//! Basis convention follows Ramamoorthi & Hanrahan (2001), *"An Efficient Representation for
//! Irradiance Environment Maps"* (SIGGRAPH 2001, Eq. 3), using positive real orthonormal SH
//! basis functions on the unit sphere $S^2$:
//!
//! | Index | $(l, m)$ | Basis $Y_{l,m}(x, y, z)$ |
//! |---|---|---|
//! | 0 | $(0, 0)$ | $\frac{1}{2}\sqrt{1/\pi}$ |
//! | 1 | $(1, -1)$ | $\frac{1}{2}\sqrt{3/\pi}\, y$ |
//! | 2 | $(1, 0)$ | $\frac{1}{2}\sqrt{3/\pi}\, z$ |
//! | 3 | $(1, 1)$ | $\frac{1}{2}\sqrt{3/\pi}\, x$ |
//! | 4 | $(2, -2)$ | $\frac{1}{2}\sqrt{15/\pi}\, xy$ |
//! | 5 | $(2, -1)$ | $\frac{1}{2}\sqrt{15/\pi}\, yz$ |
//! | 6 | $(2, 0)$ | $\frac{1}{4}\sqrt{5/\pi}\, (3z^2 - 1)$ |
//! | 7 | $(2, 1)$ | $\frac{1}{2}\sqrt{15/\pi}\, xz$ |
//! | 8 | $(2, 2)$ | $\frac{1}{4}\sqrt{15/\pi}\, (x^2 - y^2)$ |
//!
//! Coordinate convention is right-handed Y-up (`+Y` zenith, `-Z` north, `+X` east). All
//! transcendental operations use `libm` for bit-exact cross-platform determinism.

use crate::error::{IrradianceError, validate_vec3_finite};
use crate::math::{fibonacci_sphere_dir, normalize_or};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;
use std::ops::{Add, AddAssign, Mul};

/// Number of real Spherical Harmonic coefficients for Order 2 (`L0 + L1 + L2`).
pub const SH9_COUNT: usize = 9;

/// Exact clamped-cosine irradiance convolution factor for band `l = 0` ($\hat{A}_0 = \pi$).
pub const COSINE_L0: f64 = PI;
/// Exact clamped-cosine irradiance convolution factor for band `l = 1` ($\hat{A}_1 = 2\pi / 3$).
pub const COSINE_L1: f64 = 2.0 * PI / 3.0;
/// Exact clamped-cosine irradiance convolution factor for band `l = 2` ($\hat{A}_2 = \pi / 4$).
pub const COSINE_L2: f64 = PI / 4.0;

// Exact SH9 normalization constants (Ramamoorthi & Hanrahan 2001, Eq. 3):
/// $\frac{1}{2}\sqrt{1 / \pi}$
pub(crate) const K0: f64 = 0.282_094_791_773_878_14;
/// $\frac{1}{2}\sqrt{3 / \pi}$
pub(crate) const K1: f64 = 0.488_602_511_902_919_9;
/// $\frac{1}{2}\sqrt{15 / \pi}$
pub(crate) const K2_0: f64 = 1.092_548_430_592_079_2;
/// $\frac{1}{4}\sqrt{5 / \pi}$
pub(crate) const K2_1: f64 = 0.315_391_565_252_520_05;
/// $\frac{1}{4}\sqrt{15 / \pi}$
pub(crate) const K2_2: f64 = 0.546_274_215_296_039_6;

// Exact Gaunt triple-product constants $\Gamma_{ijk} = \int_{S^2} Y_i Y_j Y_k \, d\omega$:
/// $\frac{1}{2}\sqrt{3 / (5\pi)}$
const G112: f64 = 0.218_509_686_118_415_84;
/// $1 / \sqrt{5\pi}$
const G116_DIAG: f64 = 0.252_313_252_202_016;
/// $-1 / (2\sqrt{5\pi})$
const G116_OFF: f64 = -0.126_156_626_101_008;
/// $\frac{1}{7}\sqrt{5 / \pi}$
const G222: f64 = 0.180_223_751_572_868_58;
/// $\frac{1}{14}\sqrt{5 / \pi}$
const G222_HALF: f64 = 0.090_111_875_786_434_29;
/// $\frac{1}{14}\sqrt{15 / \pi}$
const G222_SQRT3_HALF: f64 = 0.156_078_347_227_439_87;

/// Scalar Order-2 (9-element) Spherical Harmonic basis vector or scalar SH projection.
pub type ShBasis = [f64; SH9_COUNT];

/// Evaluates the 9 orthonormal real Order-2 SH basis functions at direction `dir`.
///
/// `dir` is normalized deterministically with `libm::sqrt`. If `dir` is near zero, falls back to
/// `+Y`.
#[inline]
pub fn eval_sh9(dir: DVec3) -> ShBasis {
    let d = normalize_or(dir, DVec3::Y);
    eval_sh9_unit(d)
}

/// Evaluates the 9 orthonormal real Order-2 SH basis functions assuming `d` is already unit length.
#[inline]
pub(crate) fn eval_sh9_unit(d: DVec3) -> ShBasis {
    let (x, y, z) = (d.x, d.y, d.z);
    [
        K0,
        K1 * y,
        K1 * z,
        K1 * x,
        K2_0 * x * y,
        K2_0 * y * z,
        K2_1 * (3.0 * z * z - 1.0),
        K2_0 * x * z,
        K2_2 * (x * x - y * y),
    ]
}

/// Computes the exact Order-2 SH projection of the product of two scalar SH functions:
/// $c_k = \sum_{i,j} \Gamma_{ijk} a_i b_j$, where $\Gamma_{ijk} = \int_{S^2} Y_i Y_j Y_k \, d\omega$.
pub fn project_scalar_product(a: &ShBasis, b: &ShBasis) -> ShBasis {
    let mut c = [0.0; SH9_COUNT];

    #[inline]
    fn triple_aaa(c: &mut ShBasis, a: &ShBasis, b: &ShBasis, i: usize, g: f64) {
        c[i] += g * a[i] * b[i];
    }

    #[inline]
    fn triple_aab(c: &mut ShBasis, a: &ShBasis, b: &ShBasis, i: usize, k: usize, g: f64) {
        c[k] += g * a[i] * b[i];
        c[i] += g * (a[i] * b[k] + a[k] * b[i]);
    }

    #[inline]
    fn triple_abc(c: &mut ShBasis, a: &ShBasis, b: &ShBasis, i: usize, j: usize, k: usize, g: f64) {
        c[k] += g * (a[i] * b[j] + a[j] * b[i]);
        c[j] += g * (a[i] * b[k] + a[k] * b[i]);
        c[i] += g * (a[j] * b[k] + a[k] * b[j]);
    }

    // (0, 0, 0) and (0, l, l)
    triple_aaa(&mut c, a, b, 0, K0);
    for i in 1..SH9_COUNT {
        triple_aab(&mut c, a, b, i, 0, K0);
    }

    // (1, 1, 2)
    triple_abc(&mut c, a, b, 3, 1, 4, G112);
    triple_abc(&mut c, a, b, 1, 2, 5, G112);
    triple_abc(&mut c, a, b, 3, 2, 7, G112);
    triple_aab(&mut c, a, b, 2, 6, G116_DIAG);
    triple_aab(&mut c, a, b, 1, 6, G116_OFF);
    triple_aab(&mut c, a, b, 3, 6, G116_OFF);
    triple_aab(&mut c, a, b, 3, 8, G112);
    triple_aab(&mut c, a, b, 1, 8, -G112);

    // (2, 2, 2)
    triple_abc(&mut c, a, b, 4, 5, 7, G222_SQRT3_HALF);
    triple_aaa(&mut c, a, b, 6, G222);
    triple_aab(&mut c, a, b, 4, 6, -G222);
    triple_aab(&mut c, a, b, 5, 6, G222_HALF);
    triple_aab(&mut c, a, b, 7, 6, G222_HALF);
    triple_aab(&mut c, a, b, 8, 6, -G222);
    triple_aab(&mut c, a, b, 7, 8, G222_SQRT3_HALF);
    triple_aab(&mut c, a, b, 5, 8, -G222_SQRT3_HALF);

    c
}

/// Order-2 (9-coefficient) RGB Spherical Harmonics container.
///
/// Can represent either an incident radiance environment $L(\omega)$ (`W / (m^2 sr)`) or a
/// cosine-convolved diffuse irradiance field $E(\mathbf{n})$ (`W / m^2`). Use
/// [`Sh9::convolve_cosine`] to transform radiance SH into irradiance SH, or
/// [`Sh9::evaluate_irradiance`] to evaluate diffuse irradiance directly from radiance SH.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sh9 {
    /// RGB coefficients `[c_0, ..., c_8]` matching [`eval_sh9`].
    pub coeffs: [DVec3; SH9_COUNT],
}

impl Sh9 {
    /// All-zero SH9 probe.
    pub const ZERO: Self = Self { coeffs: [DVec3::ZERO; SH9_COUNT] };

    /// Creates an `Sh9` from 9 RGB coefficients.
    #[inline]
    pub const fn from_coeffs(coeffs: [DVec3; SH9_COUNT]) -> Self {
        Self { coeffs }
    }

    /// Returns a slice reference to the 9 RGB coefficients.
    #[inline]
    pub const fn coeffs(&self) -> &[DVec3; SH9_COUNT] {
        &self.coeffs
    }

    /// Returns a mutable reference to the 9 RGB coefficients.
    #[inline]
    pub fn coeffs_mut(&mut self) -> &mut [DVec3; SH9_COUNT] {
        &mut self.coeffs
    }

    /// Validates that all 27 scalar components are finite.
    pub fn validate(&self) -> Result<(), IrradianceError> {
        for c in &self.coeffs {
            validate_vec3_finite("sh9.coeffs", *c)?;
        }
        Ok(())
    }

    /// Projects a directional light (Dirac delta radiance $L(\omega) = E_0 \delta(\omega - \hat{d})$)
    /// of normal-incidence irradiance `irradiance_rgb` (`W/m^2`) arriving from direction `dir`
    /// (pointing *toward* the light source) into radiance SH9.
    ///
    /// Convolving the result with [`Sh9::convolve_cosine`] produces the exact Order-2
    /// Ramamoorthi-Hanrahan irradiance response for that directional light.
    #[inline]
    pub fn project_directional(dir: DVec3, irradiance_rgb: DVec3) -> Self {
        let b = eval_sh9(dir);
        Self { coeffs: core::array::from_fn(|i| irradiance_rgb * b[i]) }
    }

    /// Projects a smooth non-negative `L0 + L1` directional irradiance lobe aligned with `dir`
    /// whose value is `0.5 * (1 + dir · n) * peak_irradiance_rgb`.
    ///
    /// Useful for representing soft directional bounced light or bent-normal sky irradiance
    /// without Order-2 ringing artifacts.
    #[inline]
    pub fn project_soft_lobe(dir: DVec3, peak_irradiance_rgb: DVec3) -> Self {
        let d = normalize_or(dir, DVec3::Y);
        let mut coeffs = [DVec3::ZERO; SH9_COUNT];
        // f(n) = 0.5 * peak * (1 + d · n)
        // c0 * K0 = 0.5 * peak => c0 = 0.5 / K0 * peak
        // c1 * K1 * ny + c2 * K1 * nz + c3 * K1 * nx = 0.5 * peak * (d · n)
        // => c1 = 0.5 / K1 * d.y * peak, etc.
        let scale0 = 0.5 / K0;
        let scale1 = 0.5 / K1;
        coeffs[0] = peak_irradiance_rgb * scale0;
        coeffs[1] = peak_irradiance_rgb * (scale1 * d.y);
        coeffs[2] = peak_irradiance_rgb * (scale1 * d.z);
        coeffs[3] = peak_irradiance_rgb * (scale1 * d.x);
        Self { coeffs }
    }

    /// Analytically projects an azimuthally symmetric Y-up sky + ground environment into radiance
    /// SH9 (`W / (m^2 sr)`).
    ///
    /// Radiance model as a function of elevation $y = \omega_y \in [-1, 1]$:
    /// - Upper hemisphere ($y \ge 0$): linear gradient from `horizon_rgb` ($y = 0$) to `zenith_rgb` ($y = 1$).
    /// - Lower hemisphere ($y < 0$): uniform `ground_rgb`.
    ///
    /// Closed-form spherical integrals over $S^2$ are exact to `f64` machine precision:
    /// - When `zenith_rgb == horizon_rgb == ground_rgb == L`, yields exact uniform radiance $L$
    ///   and convolved irradiance $\pi L$ for any surface normal.
    /// - When `zenith_rgb == horizon_rgb == L` and `ground_rgb == 0`, yields exact irradiance
    ///   $E(+Y) = \pi L$ and $E(-Y) = 0$.
    pub fn project_hemisphere_sky(zenith_rgb: DVec3, horizon_rgb: DVec3, ground_rgb: DVec3) -> Self {
        // Exact 1D elevation moments over y in [-1, 1]:
        // M0 = \int_{-1}^1 L(y) dy = (Z + H)/2 + G
        // M1 = \int_{-1}^1 L(y) y dy = (2Z + H - 3G)/6
        // M2 = \int_{-1}^1 L(y) (1 - 3y^2) dy = (H - Z)/4
        let m0 = (zenith_rgb + horizon_rgb) * 0.5 + ground_rgb;
        let m1 = (zenith_rgb * 2.0 + horizon_rgb - ground_rgb * 3.0) / 6.0;
        let m2 = (horizon_rgb - zenith_rgb) * 0.25;

        let mut coeffs = [DVec3::ZERO; SH9_COUNT];
        coeffs[0] = m0 * (2.0 * PI * K0);
        coeffs[1] = m1 * (2.0 * PI * K1);
        coeffs[6] = m2 * (PI * K2_1);
        coeffs[8] = m2 * (PI * K2_2);
        Self { coeffs }
    }

    /// Convolves a radiance `Sh9` with the Lambertian clamped-cosine transfer kernel $\max(0, \omega \cdot \mathbf{n})$
    /// using the exact Ramamoorthi & Hanrahan (2001) zonal factors:
    /// - Band 0: $\hat{A}_0 = \pi$
    /// - Band 1: $\hat{A}_1 = 2\pi / 3$
    /// - Band 2: $\hat{A}_2 = \pi / 4$
    #[inline]
    pub fn convolve_cosine(&self) -> Self {
        let mut coeffs = [DVec3::ZERO; SH9_COUNT];
        coeffs[0] = self.coeffs[0] * COSINE_L0;
        coeffs[1] = self.coeffs[1] * COSINE_L1;
        coeffs[2] = self.coeffs[2] * COSINE_L1;
        coeffs[3] = self.coeffs[3] * COSINE_L1;
        coeffs[4] = self.coeffs[4] * COSINE_L2;
        coeffs[5] = self.coeffs[5] * COSINE_L2;
        coeffs[6] = self.coeffs[6] * COSINE_L2;
        coeffs[7] = self.coeffs[7] * COSINE_L2;
        coeffs[8] = self.coeffs[8] * COSINE_L2;
        Self { coeffs }
    }

    /// Evaluates the raw (unclamped) SH function $\sum_{i=0}^{8} \mathbf{c}_i Y_i(\hat{d})$ at direction `dir`.
    #[inline]
    pub fn evaluate(&self, dir: DVec3) -> DVec3 {
        let b = eval_sh9(dir);
        let mut out = DVec3::ZERO;
        for (&c, &w) in self.coeffs.iter().zip(&b) {
            out += c * w;
        }
        out
    }

    /// Evaluates the SH function at `dir` and clamps each RGB channel to `>= 0.0`.
    ///
    /// Use this when `self` already stores cosine-convolved irradiance SH (such as probes returned
    /// by [`crate::relight_sample`] or [`crate::LitProbeGrid`]).
    #[inline]
    pub fn evaluate_clamped(&self, dir: DVec3) -> DVec3 {
        self.evaluate(dir).max(DVec3::ZERO)
    }

    /// Evaluates and clamps the SH function assuming `unit_dir` is already unit length.
    #[inline]
    pub(crate) fn evaluate_unit_clamped(&self, unit_dir: DVec3) -> DVec3 {
        let b = eval_sh9_unit(unit_dir);
        let mut out = DVec3::ZERO;
        for (&c, &w) in self.coeffs.iter().zip(&b) {
            out += c * w;
        }
        out.max(DVec3::ZERO)
    }

    /// Evaluates Lambertian diffuse irradiance $E(\mathbf{n})$ (`W/m^2`) from a **radiance** `Sh9`
    /// by convolving with the clamped-cosine kernel and evaluating at `normal`, clamped to `>= 0.0`.
    #[inline]
    pub fn evaluate_irradiance(&self, normal: DVec3) -> DVec3 {
        self.convolve_cosine().evaluate_clamped(normal)
    }

    /// Exact rotation of the spherical function around the `+Y` axis by `angle_rad` radians
    /// (right-handed, counter-clockwise looking down `-Y`).
    ///
    /// Satisfies `sh.rotate_y(theta).evaluate(R_y(theta) * n) == sh.evaluate(n)`.
    pub fn rotate_y(&self, angle_rad: f64) -> Self {
        let s = libm::sin(angle_rad);
        let c = libm::cos(angle_rad);
        // Right-handed rotation matrix around +Y:
        // x' =  c*x + s*z
        // y' =  y
        // z' = -s*x + c*z
        let r = [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]];
        self.rotate_mat3(&r)
    }

    /// Exact arbitrary 3D rotation of the Order-2 SH coefficients by unit quaternion `rotation`.
    ///
    /// Satisfies `sh.rotate(q).evaluate(q * n) == sh.evaluate(n)` to `f64` machine precision
    /// across all 9 bands (zero gimbal lock, using exact $SO(3)$ vector rotation for `L1` and
    /// symmetric traceless tensor similarity transform $R M R^T$ for `L2`).
    pub fn rotate(&self, rotation: DQuat) -> Self {
        let len_sq =
            rotation.x * rotation.x + rotation.y * rotation.y + rotation.z * rotation.z + rotation.w * rotation.w;
        if len_sq <= 1e-24 {
            return *self;
        }
        let inv_len = 1.0 / libm::sqrt(len_sq);
        let x = rotation.x * inv_len;
        let y = rotation.y * inv_len;
        let z = rotation.z * inv_len;
        let w = rotation.w * inv_len;

        let xx = x * x;
        let yy = y * y;
        let zz = z * z;
        let xy = x * y;
        let xz = x * z;
        let yz = y * z;
        let wx = w * x;
        let wy = w * y;
        let wz = w * z;

        let r = [
            [1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy)],
            [2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx)],
            [2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy)],
        ];
        self.rotate_mat3(&r)
    }

    /// Internal exact rotation using an orthogonal 3x3 rotation matrix `r` (row-major).
    fn rotate_mat3(&self, r: &[[f64; 3]; 3]) -> Self {
        let mut out = [DVec3::ZERO; SH9_COUNT];
        // Band 0 is rotationally invariant.
        out[0] = self.coeffs[0];

        // Band 1: (c3, c1, c2) transforms as a 3D Euclidean vector (x, y, z).
        for ch in 0..3 {
            let v = [channel_get(self.coeffs[3], ch), channel_get(self.coeffs[1], ch), channel_get(self.coeffs[2], ch)];
            let rv0 = r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2];
            let rv1 = r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2];
            let rv2 = r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2];
            channel_set(&mut out[3], ch, rv0);
            channel_set(&mut out[1], ch, rv1);
            channel_set(&mut out[2], ch, rv2);

            // Band 2: symmetric traceless tensor M where f2(w) = w^T M w, transformed as M' = R M R^T.
            let c4 = channel_get(self.coeffs[4], ch);
            let c5 = channel_get(self.coeffs[5], ch);
            let c6 = channel_get(self.coeffs[6], ch);
            let c7 = channel_get(self.coeffs[7], ch);
            let c8 = channel_get(self.coeffs[8], ch);

            let m = [
                [-K2_1 * c6 + K2_2 * c8, 0.5 * K2_0 * c4, 0.5 * K2_0 * c7],
                [0.5 * K2_0 * c4, -K2_1 * c6 - K2_2 * c8, 0.5 * K2_0 * c5],
                [0.5 * K2_0 * c7, 0.5 * K2_0 * c5, 2.0 * K2_1 * c6],
            ];

            // T = R * M
            let mut t = [[0.0; 3]; 3];
            for i in 0..3 {
                for j in 0..3 {
                    t[i][j] = r[i][0] * m[0][j] + r[i][1] * m[1][j] + r[i][2] * m[2][j];
                }
            }
            // M' = T * R^T (only need upper triangle + diagonal)
            let m00 = t[0][0] * r[0][0] + t[0][1] * r[0][1] + t[0][2] * r[0][2];
            let m01 = t[0][0] * r[1][0] + t[0][1] * r[1][1] + t[0][2] * r[1][2];
            let m02 = t[0][0] * r[2][0] + t[0][1] * r[2][1] + t[0][2] * r[2][2];
            let m11 = t[1][0] * r[1][0] + t[1][1] * r[1][1] + t[1][2] * r[1][2];
            let m12 = t[1][0] * r[2][0] + t[1][1] * r[2][1] + t[1][2] * r[2][2];
            let m22 = t[2][0] * r[2][0] + t[2][1] * r[2][1] + t[2][2] * r[2][2];

            channel_set(&mut out[4], ch, (2.0 / K2_0) * m01);
            channel_set(&mut out[5], ch, (2.0 / K2_0) * m12);
            channel_set(&mut out[6], ch, (0.5 / K2_1) * m22);
            channel_set(&mut out[7], ch, (2.0 / K2_0) * m02);
            channel_set(&mut out[8], ch, (0.5 / K2_2) * (m00 - m11));
        }

        Self { coeffs: out }
    }

    /// Applies explicit per-band window weights `(w0, w1, w2)` to bands `L0`, `L1`, `L2`.
    #[inline]
    pub fn window_bands(&self, w0: f64, w1: f64, w2: f64) -> Self {
        let mut coeffs = [DVec3::ZERO; SH9_COUNT];
        coeffs[0] = self.coeffs[0] * w0;
        coeffs[1] = self.coeffs[1] * w1;
        coeffs[2] = self.coeffs[2] * w1;
        coeffs[3] = self.coeffs[3] * w1;
        coeffs[4] = self.coeffs[4] * w2;
        coeffs[5] = self.coeffs[5] * w2;
        coeffs[6] = self.coeffs[6] * w2;
        coeffs[7] = self.coeffs[7] * w2;
        coeffs[8] = self.coeffs[8] * w2;
        Self { coeffs }
    }

    /// Applies a Sloan (2008) Hanning window of width `width` (`width > 2.0`):
    /// $W_l = \frac{1 + \cos(\pi l / w)}{2}$.
    ///
    /// Larger `width` preserves more directional sharpness; smaller `width` suppresses ringing.
    pub fn window(&self, width: f64) -> Self {
        let w = width.max(2.000_001);
        let w1 = 0.5 * (1.0 + libm::cos(PI / w));
        let w2 = 0.5 * (1.0 + libm::cos(2.0 * PI / w));
        self.window_bands(1.0, w1, w2)
    }

    /// Computes the approximate per-channel minimum value over the unit sphere using a deterministic
    /// 128-direction Fibonacci lattice (plus the opposite of each channel's dominant `L1` axis).
    pub fn min_channel_on_sphere(&self) -> DVec3 {
        let mut min_val = DVec3::splat(f64::INFINITY);
        const SAMPLES: usize = 128;
        for i in 0..SAMPLES {
            let d = fibonacci_sphere_dir(i, SAMPLES);
            let v = self.evaluate(d);
            min_val = min_val.min(v);
        }
        // Also probe the exact opposite of each channel's band-1 dominant vector (common minimum).
        for ch in 0..3 {
            let l1 = DVec3::new(
                channel_get(self.coeffs[3], ch),
                channel_get(self.coeffs[1], ch),
                channel_get(self.coeffs[2], ch),
            );
            let d = normalize_or(-l1, DVec3::NEG_Y);
            min_val = min_val.min(self.evaluate(d));
        }
        min_val
    }

    /// Suppresses Gibbs ringing by finding the minimal per-channel band damping $s \in [0, 1]$
    /// (`w1 = 1 - s`, `w2 = (1 - s)^2`) such that the SH function is non-negative across the
    /// sphere while preserving 100% of DC (`L0`) energy.
    ///
    /// Channels with negative or zero `L0` DC energy are zeroed cleanly.
    pub fn dering_non_negative(&self) -> Self {
        const SAMPLES: usize = 96;
        let mut bases = [[0.0; SH9_COUNT]; SAMPLES];
        for (i, slot) in bases.iter_mut().enumerate() {
            *slot = eval_sh9_unit(fibonacci_sphere_dir(i, SAMPLES));
        }

        let mut out = *self;
        for ch in 0..3 {
            let c0 = channel_get(self.coeffs[0], ch);
            if c0 <= 0.0 {
                for coeff in &mut out.coeffs {
                    channel_set(coeff, ch, 0.0);
                }
                continue;
            }

            let ch_c: [f64; SH9_COUNT] = core::array::from_fn(|i| channel_get(self.coeffs[i], ch));

            let eval_min = |s: f64| -> f64 {
                let w1 = 1.0 - s;
                let w2 = w1 * w1;
                let mut m = f64::INFINITY;
                for b in &bases {
                    let v = ch_c[0] * b[0]
                        + w1 * (ch_c[1] * b[1] + ch_c[2] * b[2] + ch_c[3] * b[3])
                        + w2 * (ch_c[4] * b[4] + ch_c[5] * b[5] + ch_c[6] * b[6] + ch_c[7] * b[7] + ch_c[8] * b[8]);
                    if v < m {
                        m = v;
                    }
                }
                // Check opposite of L1 vector as well
                let neg_l1 = normalize_or(DVec3::new(-ch_c[3], -ch_c[1], -ch_c[2]), DVec3::NEG_Y);
                let b = eval_sh9_unit(neg_l1);
                let v = ch_c[0] * b[0]
                    + w1 * (ch_c[1] * b[1] + ch_c[2] * b[2] + ch_c[3] * b[3])
                    + w2 * (ch_c[4] * b[4] + ch_c[5] * b[5] + ch_c[6] * b[6] + ch_c[7] * b[7] + ch_c[8] * b[8]);
                m.min(v)
            };

            if eval_min(0.0) >= 0.0 {
                continue;
            }

            let mut lo = 0.0;
            let mut hi = 1.0;
            for _ in 0..14 {
                let mid = 0.5 * (lo + hi);
                if eval_min(mid) >= 0.0 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            let w1 = 1.0 - hi;
            let w2 = w1 * w1;
            for (dst, &src) in out.coeffs[1..=3].iter_mut().zip(&ch_c[1..=3]) {
                channel_set(dst, ch, src * w1);
            }
            for (dst, &src) in out.coeffs[4..].iter_mut().zip(&ch_c[4..]) {
                channel_set(dst, ch, src * w2);
            }
        }
        out
    }

    /// Multiplies this RGB `Sh9` by a scalar `ShBasis` (e.g. a visibility mask $V(\omega)$) using
    /// the exact Order-2 SH triple-product tensor $\Gamma_{ijk}$.
    #[inline]
    pub fn mul_scalar_sh(&self, b: &ShBasis) -> Self {
        let a = &self.coeffs;
        let mut c = [DVec3::ZERO; SH9_COUNT];

        #[inline]
        fn triple_aaa(c: &mut [DVec3; SH9_COUNT], a: &[DVec3; SH9_COUNT], b: &ShBasis, i: usize, g: f64) {
            c[i] += a[i] * (g * b[i]);
        }

        #[inline]
        fn triple_aab(c: &mut [DVec3; SH9_COUNT], a: &[DVec3; SH9_COUNT], b: &ShBasis, i: usize, k: usize, g: f64) {
            c[k] += a[i] * (g * b[i]);
            c[i] += (a[i] * b[k] + a[k] * b[i]) * g;
        }

        #[inline]
        fn triple_abc(
            c: &mut [DVec3; SH9_COUNT],
            a: &[DVec3; SH9_COUNT],
            b: &ShBasis,
            i: usize,
            j: usize,
            k: usize,
            g: f64,
        ) {
            c[k] += (a[i] * b[j] + a[j] * b[i]) * g;
            c[j] += (a[i] * b[k] + a[k] * b[i]) * g;
            c[i] += (a[j] * b[k] + a[k] * b[j]) * g;
        }

        // (0, 0, 0) and (0, l, l)
        triple_aaa(&mut c, a, b, 0, K0);
        for i in 1..SH9_COUNT {
            triple_aab(&mut c, a, b, i, 0, K0);
        }

        // (1, 1, 2)
        triple_abc(&mut c, a, b, 3, 1, 4, G112);
        triple_abc(&mut c, a, b, 1, 2, 5, G112);
        triple_abc(&mut c, a, b, 3, 2, 7, G112);
        triple_aab(&mut c, a, b, 2, 6, G116_DIAG);
        triple_aab(&mut c, a, b, 1, 6, G116_OFF);
        triple_aab(&mut c, a, b, 3, 6, G116_OFF);
        triple_aab(&mut c, a, b, 3, 8, G112);
        triple_aab(&mut c, a, b, 1, 8, -G112);

        // (2, 2, 2)
        triple_abc(&mut c, a, b, 4, 5, 7, G222_SQRT3_HALF);
        triple_aaa(&mut c, a, b, 6, G222);
        triple_aab(&mut c, a, b, 4, 6, -G222);
        triple_aab(&mut c, a, b, 5, 6, G222_HALF);
        triple_aab(&mut c, a, b, 7, 6, G222_HALF);
        triple_aab(&mut c, a, b, 8, 6, -G222);
        triple_aab(&mut c, a, b, 7, 8, G222_SQRT3_HALF);
        triple_aab(&mut c, a, b, 5, 8, -G222_SQRT3_HALF);

        Self { coeffs: c }
    }

    /// Scales all 9 RGB coefficients by a uniform scalar.
    #[inline]
    pub fn scale(&self, factor: f64) -> Self {
        Self { coeffs: core::array::from_fn(|i| self.coeffs[i] * factor) }
    }

    /// Scales all 9 RGB coefficients component-wise by `rgb`.
    #[inline]
    pub fn scale_rgb(&self, rgb: DVec3) -> Self {
        Self { coeffs: core::array::from_fn(|i| self.coeffs[i] * rgb) }
    }

    /// Linearly interpolates between `self` (`t = 0`) and `other` (`t = 1`).
    #[inline]
    pub fn lerp(&self, other: &Self, t: f64) -> Self {
        let u = 1.0 - t;
        Self { coeffs: core::array::from_fn(|i| self.coeffs[i] * u + other.coeffs[i] * t) }
    }

    /// Packs the 9 RGB coefficients into `[[f32; 4]; 9]` (`xyz = RGB`, `w = 0.0`) suitable for
    /// 16-byte-aligned WGSL uniform or storage buffers.
    #[inline]
    pub fn to_gpu_f32(&self) -> [[f32; 4]; SH9_COUNT] {
        core::array::from_fn(|i| [self.coeffs[i].x as f32, self.coeffs[i].y as f32, self.coeffs[i].z as f32, 0.0])
    }
}

impl Add for Sh9 {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self::Output {
        Self { coeffs: core::array::from_fn(|i| self.coeffs[i] + rhs.coeffs[i]) }
    }
}

impl AddAssign for Sh9 {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        for i in 0..SH9_COUNT {
            self.coeffs[i] += rhs.coeffs[i];
        }
    }
}

impl Mul<f64> for Sh9 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: f64) -> Self::Output {
        self.scale(rhs)
    }
}

#[inline]
fn channel_get(v: DVec3, ch: usize) -> f64 {
    match ch {
        0 => v.x,
        1 => v.y,
        _ => v.z,
    }
}

#[inline]
fn channel_set(v: &mut DVec3, ch: usize, val: f64) {
    match ch {
        0 => v.x = val,
        1 => v.y = val,
        _ => v.z = val,
    }
}
