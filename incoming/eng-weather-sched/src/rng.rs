//! Deterministic cross-platform SplitMix64 + PCG-XSH-RR PRNG (`libm` only, fully serializable).

use serde::{Deserialize, Serialize};

/// SplitMix64 state-mixing step (Steele, Lea, Flood 2014) used to seed streams deterministically.
#[inline]
pub fn splitmix64(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Serializable PCG32 (XSH-RR 64/32) generator with bit-exact cross-platform output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeterministicRng {
    state: u64,
    inc: u64,
}

impl DeterministicRng {
    /// Seeds an independent deterministic stream from `(seed, stream_id)` via SplitMix64.
    pub fn from_seed(seed: u64, stream_id: u64) -> Self {
        let mut sm = seed ^ stream_id.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let init_state = splitmix64(&mut sm);
        let init_seq = splitmix64(&mut sm);
        let mut rng = Self { state: 0, inc: (init_seq << 1) | 1 };
        let _ = rng.next_u32();
        rng.state = rng.state.wrapping_add(init_state);
        let _ = rng.next_u32();
        rng
    }

    /// Validates that the PCG increment is odd (required for full $2^{64}$ period).
    pub fn is_valid(&self) -> bool {
        (self.inc & 1) == 1
    }

    /// Generates the next uniform `u32`.
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Generates the next uniform `u64` from two PCG32 steps.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let hi = u64::from(self.next_u32());
        let lo = u64::from(self.next_u32());
        (hi << 32) | lo
    }

    /// Uniform `f64` in `[0.0, 1.0)` with 53 bits of precision.
    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        const INV_2_53: f64 = 1.0 / ((1u64 << 53) as f64);
        ((self.next_u64() >> 11) as f64) * INV_2_53
    }

    /// Uniform `f64` strictly in `(0.0, 1.0)` — safe for `libm::log`.
    #[inline]
    pub fn next_f64_open01(&mut self) -> f64 {
        const INV_2_53: f64 = 1.0 / ((1u64 << 53) as f64);
        let v = (self.next_u64() >> 11).max(1);
        (v as f64) * INV_2_53
    }

    /// Uniform `f64` in `[min, max]`.
    #[inline]
    pub fn range_f64(&mut self, min: f64, max: f64) -> f64 {
        min + (max - min) * self.next_f64()
    }

    /// Unit-rate exponential random variate `Exp(1) = -ln(U)` via `libm::log`.
    #[inline]
    pub fn next_exp1(&mut self) -> f64 {
        -libm::log(self.next_f64_open01())
    }
}
