//! Deterministic pure-Rust PRNG (SplitMix64 + Xoshiro256++) so every seed produces bit-exact scenes.

use eng_core::{DQuat, DVec3, Vec3};

#[derive(Clone, Debug)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    pub fn from_seed(seed: u64) -> Self {
        let mut z = seed;
        let mut next_sm = || {
            z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut x = z;
            x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            x ^ (x >> 31)
        };
        Self { s: [next_sm(), next_sm(), next_sm(), next_sm()] }
    }

    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    /// Uniform in `[0.0, 1.0)`.
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / ((1u64 << 53) as f64))
    }

    pub fn range_f64(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64()
    }

    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        self.range_f64(f64::from(lo), f64::from(hi)) as f32
    }

    /// Log-uniform in `[lo, hi]` for positive bounds.
    pub fn log_range_f64(&mut self, lo: f64, hi: f64) -> f64 {
        let a = libm::log(lo);
        let b = libm::log(hi);
        libm::exp(self.range_f64(a, b))
    }

    pub fn range_usize(&mut self, lo: usize, hi_exclusive: usize) -> usize {
        if hi_exclusive <= lo {
            return lo;
        }
        lo + (self.next_u64() as usize) % (hi_exclusive - lo)
    }

    pub fn range_u32(&mut self, lo: u32, hi_exclusive: u32) -> u32 {
        self.range_usize(lo as usize, hi_exclusive as usize) as u32
    }

    pub fn bool(&mut self, p: f64) -> bool {
        self.f64() < p
    }

    pub fn choose<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        let idx = self.range_usize(0, slice.len());
        &slice[idx]
    }

    /// Random unit quaternion using Shoemake's uniform method with `libm`.
    pub fn unit_quat(&mut self) -> DQuat {
        let u1 = self.f64();
        let u2 = self.f64() * std::f64::consts::TAU;
        let u3 = self.f64() * std::f64::consts::TAU;
        let r1 = libm::sqrt(1.0 - u1);
        let r2 = libm::sqrt(u1);
        let (s2, c2) = libm::sincos(u2);
        let (s3, c3) = libm::sincos(u3);
        DQuat::from_xyzw(r1 * s2, r1 * c2, r2 * s3, r2 * c3).normalize()
    }

    /// Small tilt quaternion around X and Z up to `max_rad`.
    pub fn small_tilt(&mut self, max_rad: f64) -> DQuat {
        let rx = self.range_f64(-max_rad, max_rad);
        let rz = self.range_f64(-max_rad, max_rad);
        let ry = self.range_f64(-std::f64::consts::PI, std::f64::consts::PI);
        DQuat::from_rotation_y(ry) * DQuat::from_rotation_x(rx) * DQuat::from_rotation_z(rz)
    }

    pub fn vec3_range(&mut self, lo: f32, hi: f32) -> Vec3 {
        Vec3::new(self.range_f32(lo, hi), self.range_f32(lo, hi), self.range_f32(lo, hi))
    }

    pub fn dvec3_range(&mut self, lo: f64, hi: f64) -> DVec3 {
        DVec3::new(self.range_f64(lo, hi), self.range_f64(lo, hi), self.range_f64(lo, hi))
    }

    /// Hostile floats covering edge cases: NaN, +/-Inf, subnormals, zero, huge, negative.
    pub fn hostile_f64(&mut self) -> f64 {
        const TABLE: &[f64] = &[
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            0.0,
            -0.0,
            -1.0,
            -1e-12,
            1e-308,
            f64::MIN_POSITIVE,
            1e-9,
            1e-6,
            1e6,
            1e12,
            1e30,
            1e100,
            -1e100,
            f64::MAX,
            f64::MIN,
        ];
        *self.choose(TABLE)
    }

    /// Hostile float formatted as RON text.
    pub fn hostile_ron_float(&mut self) -> &'static str {
        const TABLE: &[&str] = &[
            "NaN",
            "inf",
            "-inf",
            "0.0",
            "-0.0",
            "-1.0",
            "-0.0001",
            "1e-30",
            "1e-308",
            "1e12",
            "1e38",
            "1e300",
            "-1e300",
            "999999999.0",
            "-999999999.0",
        ];
        self.choose(TABLE)
    }
}
