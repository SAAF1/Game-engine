//! Exact Order-2 (9-coefficient, `L0 + L1 + L2`) real RGB Spherical Harmonics
//! following Ramamoorthi & Hanrahan (2001) Eq. 3 & Eq. 7-8 (right-handed Y-up, `libm` math).

use crate::error::{IrradianceError, validate_vec3_finite};
use crate::math::{fibonacci_sphere_dir, normalize_or};
use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;
use std::ops::{Add, AddAssign, Mul};

pub const SH9_COUNT: usize = 9;
pub const COSINE_L0: f64 = PI;
pub const COSINE_L1: f64 = 2.0 * PI / 3.0;
pub const COSINE_L2: f64 = PI / 4.0;

pub(crate) const K0: f64 = 0.282_094_791_773_878_14;
pub(crate) const K1: f64 = 0.488_602_511_902_919_9;
pub(crate) const K2_0: f64 = 1.092_548_430_592_079_2;
pub(crate) const K2_1: f64 = 0.315_391_565_252_520_05;
pub(crate) const K2_2: f64 = 0.546_274_215_296_039_6;

const G112: f64 = 0.218_509_686_118_415_84;
const G116_DIAG: f64 = 0.252_313_252_202_016;
const G116_OFF: f64 = -0.126_156_626_101_008;
const G222: f64 = 0.180_223_751_572_868_58;
const G222_HALF: f64 = 0.090_111_875_786_434_29;
const G222_S3H: f64 = 0.156_078_347_227_439_87;

const GAUNT_AAA: [(usize, f64); 2] = [(0, K0), (6, G222)];
const GAUNT_AAB: [(usize, usize, f64); 19] = [
    (1, 0, K0),
    (2, 0, K0),
    (3, 0, K0),
    (4, 0, K0),
    (5, 0, K0),
    (6, 0, K0),
    (7, 0, K0),
    (8, 0, K0),
    (2, 6, G116_DIAG),
    (1, 6, G116_OFF),
    (3, 6, G116_OFF),
    (3, 8, G112),
    (1, 8, -G112),
    (4, 6, -G222),
    (5, 6, G222_HALF),
    (7, 6, G222_HALF),
    (8, 6, -G222),
    (7, 8, G222_S3H),
    (5, 8, -G222_S3H),
];
const GAUNT_ABC: [(usize, usize, usize, f64); 4] =
    [(3, 1, 4, G112), (1, 2, 5, G112), (3, 2, 7, G112), (4, 5, 7, G222_S3H)];

pub type ShBasis = [f64; SH9_COUNT];

#[inline]
pub fn eval_sh9(dir: DVec3) -> ShBasis {
    eval_sh9_unit(normalize_or(dir, DVec3::Y))
}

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

#[inline]
fn gaunt_product<T: Copy + Default + Add<Output = T> + AddAssign + Mul<f64, Output = T>>(
    a: &[T; SH9_COUNT],
    b: &ShBasis,
) -> [T; SH9_COUNT] {
    let mut c = [T::default(); SH9_COUNT];
    for &(i, g) in &GAUNT_AAA {
        c[i] += a[i] * (g * b[i]);
    }
    for &(i, k, g) in &GAUNT_AAB {
        c[k] += a[i] * (g * b[i]);
        c[i] += (a[i] * b[k] + a[k] * b[i]) * g;
    }
    for &(i, j, k, g) in &GAUNT_ABC {
        c[k] += (a[i] * b[j] + a[j] * b[i]) * g;
        c[j] += (a[i] * b[k] + a[k] * b[i]) * g;
        c[i] += (a[j] * b[k] + a[k] * b[j]) * g;
    }
    c
}

/// Exact Order-2 SH product $c_k = \sum_{i,j} \Gamma_{ijk} a_i b_j$ of two scalar SH functions.
#[inline]
pub fn project_scalar_product(a: &ShBasis, b: &ShBasis) -> ShBasis {
    gaunt_product(a, b)
}

/// Order-2 (9-coefficient) RGB Spherical Harmonics container (radiance or cosine-convolved irradiance).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sh9 {
    pub coeffs: [DVec3; SH9_COUNT],
}

impl Sh9 {
    pub const ZERO: Self = Self { coeffs: [DVec3::ZERO; SH9_COUNT] };

    #[inline]
    pub const fn from_coeffs(coeffs: [DVec3; SH9_COUNT]) -> Self {
        Self { coeffs }
    }

    pub fn validate(&self) -> Result<(), IrradianceError> {
        self.coeffs.iter().try_for_each(|&c| validate_vec3_finite("sh9.coeffs", c).map(|_| ()))
    }

    #[inline]
    pub fn project_directional(dir: DVec3, irradiance_rgb: DVec3) -> Self {
        let b = eval_sh9(dir);
        Self { coeffs: core::array::from_fn(|i| irradiance_rgb * b[i]) }
    }

    #[inline]
    pub fn project_soft_lobe(dir: DVec3, peak_rgb: DVec3) -> Self {
        let d = normalize_or(dir, DVec3::Y);
        let mut coeffs = [DVec3::ZERO; SH9_COUNT];
        coeffs[0] = peak_rgb * (0.5 / K0);
        let s1 = 0.5 / K1;
        (coeffs[1], coeffs[2], coeffs[3]) = (peak_rgb * (s1 * d.y), peak_rgb * (s1 * d.z), peak_rgb * (s1 * d.x));
        Self { coeffs }
    }

    /// Analytically projects a Y-up linear-gradient upper sky + uniform lower ground into radiance SH9.
    pub fn project_hemisphere_sky(zenith: DVec3, horizon: DVec3, ground: DVec3) -> Self {
        let (m0, m1, m2) = (
            (zenith + horizon) * 0.5 + ground,
            (zenith * 2.0 + horizon - ground * 3.0) / 6.0,
            (horizon - zenith) * 0.25,
        );
        let mut coeffs = [DVec3::ZERO; SH9_COUNT];
        (coeffs[0], coeffs[1], coeffs[6], coeffs[8]) =
            (m0 * (2.0 * PI * K0), m1 * (2.0 * PI * K1), m2 * (PI * K2_1), m2 * (PI * K2_2));
        Self { coeffs }
    }

    #[inline]
    pub fn convolve_cosine(&self) -> Self {
        let w = [COSINE_L0, COSINE_L1, COSINE_L1, COSINE_L1, COSINE_L2, COSINE_L2, COSINE_L2, COSINE_L2, COSINE_L2];
        Self { coeffs: core::array::from_fn(|i| self.coeffs[i] * w[i]) }
    }

    #[inline]
    pub fn evaluate(&self, dir: DVec3) -> DVec3 {
        self.evaluate_unit(normalize_or(dir, DVec3::Y))
    }

    #[inline]
    fn evaluate_unit(&self, unit_dir: DVec3) -> DVec3 {
        let b = eval_sh9_unit(unit_dir);
        (0..SH9_COUNT).fold(DVec3::ZERO, |acc, i| acc + self.coeffs[i] * b[i])
    }

    #[inline]
    pub fn evaluate_clamped(&self, dir: DVec3) -> DVec3 {
        self.evaluate(dir).max(DVec3::ZERO)
    }

    #[inline]
    pub(crate) fn evaluate_unit_clamped(&self, unit_dir: DVec3) -> DVec3 {
        self.evaluate_unit(unit_dir).max(DVec3::ZERO)
    }

    #[inline]
    pub fn evaluate_irradiance(&self, normal: DVec3) -> DVec3 {
        self.convolve_cosine().evaluate_clamped(normal)
    }

    pub fn rotate_y(&self, angle_rad: f64) -> Self {
        let (s, c) = (libm::sin(angle_rad), libm::cos(angle_rad));
        self.rotate_mat3(&[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]])
    }

    pub fn rotate(&self, q: DQuat) -> Self {
        let len_sq = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
        if len_sq <= 1e-24 {
            return *self;
        }
        let inv = 1.0 / libm::sqrt(len_sq);
        let (x, y, z, w) = (q.x * inv, q.y * inv, q.z * inv, q.w * inv);
        self.rotate_mat3(&[
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
            [2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)],
            [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)],
        ])
    }

    fn rotate_mat3(&self, r: &[[f64; 3]; 3]) -> Self {
        let c = &self.coeffs;
        let v = [c[3], c[1], c[2]];
        let m = [
            [c[6] * -K2_1 + c[8] * K2_2, c[4] * (0.5 * K2_0), c[7] * (0.5 * K2_0)],
            [c[4] * (0.5 * K2_0), c[6] * -K2_1 - c[8] * K2_2, c[5] * (0.5 * K2_0)],
            [c[7] * (0.5 * K2_0), c[5] * (0.5 * K2_0), c[6] * (2.0 * K2_1)],
        ];
        let t: [[DVec3; 3]; 3] = core::array::from_fn(|i| {
            core::array::from_fn(|j| m[0][j] * r[i][0] + m[1][j] * r[i][1] + m[2][j] * r[i][2])
        });
        let d = |a: usize, b: usize| t[a][0] * r[b][0] + t[a][1] * r[b][1] + t[a][2] * r[b][2];
        let rv = |row: usize| v[0] * r[row][0] + v[1] * r[row][1] + v[2] * r[row][2];
        Self {
            coeffs: [
                c[0],
                rv(1),
                rv(2),
                rv(0),
                d(0, 1) * (2.0 / K2_0),
                d(1, 2) * (2.0 / K2_0),
                d(2, 2) * (0.5 / K2_1),
                d(0, 2) * (2.0 / K2_0),
                (d(0, 0) - d(1, 1)) * (0.5 / K2_2),
            ],
        }
    }

    pub fn min_channel_on_sphere(&self) -> DVec3 {
        let mut min_val =
            (0..128).fold(DVec3::splat(f64::INFINITY), |m, i| m.min(self.evaluate_unit(fibonacci_sphere_dir(i, 128))));
        for ch in 0..3 {
            min_val =
                min_val.min(self.evaluate(DVec3::new(-self.coeffs[3][ch], -self.coeffs[1][ch], -self.coeffs[2][ch])));
        }
        min_val
    }

    pub fn dering_non_negative(&self) -> Self {
        let bases: [ShBasis; 96] = core::array::from_fn(|i| eval_sh9_unit(fibonacci_sphere_dir(i, 96)));
        let mut out = *self;
        for ch in 0..3 {
            let c: ShBasis = core::array::from_fn(|i| self.coeffs[i][ch]);
            if c[0] <= 0.0 {
                out.coeffs.iter_mut().for_each(|s| s[ch] = 0.0);
                continue;
            }
            let neg_b = eval_sh9_unit(normalize_or(DVec3::new(-c[3], -c[1], -c[2]), DVec3::NEG_Y));
            let eval_b = |b: &ShBasis, w1: f64, w2: f64| {
                c[0] * b[0]
                    + w1 * (c[1] * b[1] + c[2] * b[2] + c[3] * b[3])
                    + w2 * (c[4] * b[4] + c[5] * b[5] + c[6] * b[6] + c[7] * b[7] + c[8] * b[8])
            };
            let eval_min = |s: f64| {
                let w1 = 1.0 - s;
                bases.iter().fold(eval_b(&neg_b, w1, w1 * w1), |m, b| m.min(eval_b(b, w1, w1 * w1)))
            };
            if eval_min(0.0) >= 0.0 {
                continue;
            }
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..14 {
                let mid = 0.5 * (lo + hi);
                if eval_min(mid) >= 0.0 { hi = mid } else { lo = mid }
            }
            let w1 = 1.0 - hi;
            (1..=3).for_each(|i| out.coeffs[i][ch] = c[i] * w1);
            (4..SH9_COUNT).for_each(|i| out.coeffs[i][ch] = c[i] * w1 * w1);
        }
        out
    }

    #[inline]
    pub fn mul_scalar_sh(&self, b: &ShBasis) -> Self {
        Self { coeffs: gaunt_product(&self.coeffs, b) }
    }

    #[inline]
    pub fn to_gpu_f32(&self) -> [[f32; 4]; SH9_COUNT] {
        core::array::from_fn(|i| [self.coeffs[i].x as f32, self.coeffs[i].y as f32, self.coeffs[i].z as f32, 0.0])
    }
}

impl Add for Sh9 {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self { coeffs: core::array::from_fn(|i| self.coeffs[i] + rhs.coeffs[i]) }
    }
}

impl AddAssign for Sh9 {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        (0..SH9_COUNT).for_each(|i| self.coeffs[i] += rhs.coeffs[i]);
    }
}

impl Mul<f64> for Sh9 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: f64) -> Self {
        Self { coeffs: core::array::from_fn(|i| self.coeffs[i] * rhs) }
    }
}
