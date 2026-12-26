//! Adds up a hundred waves quickly, sixteen at a time. The same formula as in `gerstner.rs`, laid out so that
//! the compiler can use the processor's vector instructions on every system.

use crate::Wave;
use crate::gerstner::Particle;
use eng_core::DVec3;
use std::f64::consts::{FRAC_PI_2, TAU};

pub(crate) const LANES: usize = 16;
pub(crate) type Lanes = [f64; LANES];

/// Sixteen waves, the fastest number on x86-64 of 4, 8, 16 and 32. Angles count in turns, so the whole ones can be dropped without rounding.
#[derive(Clone, Copy, Debug, Default)]
struct Block {
    turns_x: Lanes,
    turns_z: Lanes,
    turns_t: Lanes,
    turns: Lanes,
    /// What each wave adds, times its cosine: sideways x and z, slope x and z, rising speed.
    cos: [Lanes; 5],
    /// Times its sine: height, squeeze xx, xz and zz, sideways speed x and z.
    sin: [Lanes; 6],
    /// Wavenumber, radians per metre.
    k: Lanes,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Many(Vec<Block>);

impl Many {
    pub fn new(waves: &[Wave]) -> Self {
        let block = |waves: &[Wave]| {
            let mut block = Block::default();
            for (i, w) in waves.iter().enumerate() {
                let heading = w.heading_deg.to_radians();
                let (dx, dz) = (libm::sin(heading), -libm::cos(heading));
                let (k, omega) = (w.wavenumber(), w.angular_frequency());
                let sideways = w.steepness * w.amplitude;
                block.k[i] = k;
                block.turns_x[i] = k * dx / TAU;
                block.turns_z[i] = k * dz / TAU;
                block.turns_t[i] = -omega / TAU;
                block.turns[i] = w.phase / TAU;
                let slope = w.amplitude * k;
                let cos = [sideways * dx, sideways * dz, slope * dx, slope * dz, -w.amplitude * omega];
                let squeeze = sideways * k;
                let along = sideways * omega;
                let sin =
                    [w.amplitude, squeeze * dx * dx, squeeze * dx * dz, squeeze * dz * dz, along * dx, along * dz];
                cos.iter().zip(&mut block.cos).for_each(|(v, lanes)| lanes[i] = *v);
                sin.iter().zip(&mut block.sin).for_each(|(v, lanes)| lanes[i] = *v);
            }
            block
        };
        Self(waves.chunks(LANES).map(block).collect())
    }

    /// As [`Many::particle`], but the mean between two depths, and how fast the waves' pressure grows upwards.
    /// The displacements and the height mean nothing here.
    pub fn below(&self, x: f64, z: f64, t: f64, from: f64, to: f64) -> (Particle, f64) {
        let (mut by_cos, mut by_sin, mut rising) = ([[0.0; LANES]; 5], [[0.0; LANES]; 6], [0.0; LANES]);
        let stretch = (to - from).max(1e-6);
        for b in &self.0 {
            let turns = std::array::from_fn(|i| b.turns_x[i] * x + b.turns_z[i] * z + b.turns_t[i] * t + b.turns[i]);
            let (sin, cos) = sin_cos(turns);
            let (top, bottom) = (fade(each(|i| b.k[i] * from)), fade(each(|i| b.k[i] * (from + stretch))));
            // The last block isn't always full. Its empty places have a `k` of 0 and add nothing.
            let left = each(|i| (top[i] - bottom[i]) / (b.k[i] * stretch).max(1e-300));
            let (sin, cos) = (each(|i| sin[i] * left[i]), each(|i| cos[i] * left[i]));
            for (sum, value) in by_cos.iter_mut().zip(&b.cos) {
                (0..LANES).for_each(|i| sum[i] += value[i] * cos[i]);
            }
            for (sum, value) in by_sin.iter_mut().zip(&b.sin) {
                (0..LANES).for_each(|i| sum[i] += value[i] * sin[i]);
            }
            (0..LANES).for_each(|i| rising[i] += b.sin[0][i] * b.k[i] * sin[i]);
        }
        let total = |lanes: Lanes| lanes.iter().sum::<f64>();
        (Particle::from_sums(by_cos.map(total), by_sin.map(total)), total(rising))
    }

    pub fn particle(&self, x: f64, z: f64, t: f64) -> Particle {
        let (mut by_cos, mut by_sin) = ([[0.0; LANES]; 5], [[0.0; LANES]; 6]);
        for b in &self.0 {
            let turns = std::array::from_fn(|i| b.turns_x[i] * x + b.turns_z[i] * z + b.turns_t[i] * t + b.turns[i]);
            let (sin, cos) = sin_cos(turns);
            for (sum, value) in by_cos.iter_mut().zip(&b.cos) {
                (0..LANES).for_each(|i| sum[i] += value[i] * cos[i]);
            }
            for (sum, value) in by_sin.iter_mut().zip(&b.sin) {
                (0..LANES).for_each(|i| sum[i] += value[i] * sin[i]);
            }
        }
        let total = |lanes: Lanes| lanes.iter().sum::<f64>();
        Particle::from_sums(by_cos.map(total), by_sin.map(total))
    }
}

impl Particle {
    /// In the order of `Block::cos` and `Block::sin`.
    fn from_sums(by_cos: [f64; 5], by_sin: [f64; 6]) -> Self {
        let [x, z, height_dx, height_dz, rising] = by_cos;
        let [height, squeeze_xx, squeeze_xz, squeeze_zz, along_x, along_z] = by_sin;
        let velocity = DVec3::new(along_x, rising, along_z);
        Self { x, z, height, height_dx, height_dz, squeeze_xx, squeeze_xz, squeeze_zz, velocity }
    }
}

/// `exp(-x)` for `x` from 0, to about 1e-13. Only plain arithmetic, so all systems agree.
#[inline(always)]
fn fade(x: Lanes) -> Lanes {
    /// Taylor series, for values up to a quarter.
    const EXP: [f64; 11] = [
        1.0,
        -1.0,
        1.0 / 2.0,
        -1.0 / 6.0,
        1.0 / 24.0,
        -1.0 / 120.0,
        1.0 / 720.0,
        -1.0 / 5040.0,
        1.0 / 40_320.0,
        -1.0 / 362_880.0,
        1.0 / 3_628_800.0,
    ];
    // Beyond 32 nothing is left. Seven squarings undo the division by 128.
    let small = each(|i| x[i].min(32.0) / 128.0);
    let mut out = series(&small, EXP);
    for _ in 0..7 {
        out = each(|i| out[i] * out[i]);
    }
    out
}

/// The same small sum on all lanes. One step at a time, because the compiler only finds the vector
/// instructions when each step is its own loop.
#[inline(always)]
fn each(f: impl Fn(usize) -> f64) -> Lanes {
    std::array::from_fn(f)
}

/// `terms[0] + x * (terms[1] + x * (...))`
#[inline(always)]
fn series<const N: usize>(x: &Lanes, terms: [f64; N]) -> Lanes {
    let mut sum = [terms[N - 1]; LANES];
    for term in terms[..N - 1].iter().rev() {
        sum = each(|i| sum[i] * x[i] + term);
    }
    sum
}

/// Sine and cosine of an angle in turns, to about 1e-15. Only plain arithmetic, so all systems agree.
#[inline(always)]
pub(crate) fn sin_cos(turns: Lanes) -> (Lanes, Lanes) {
    /// Adding this rounds to a whole number, which ends up in the lowest bits.
    const ROUND: f64 = 6_755_399_441_055_744.0;
    /// Taylor series. At an eighth of a turn, the first term left out is about 1e-15.
    const SIN: [f64; 8] = [
        1.0,
        -1.0 / 6.0,
        1.0 / 120.0,
        -1.0 / 5040.0,
        1.0 / 362_880.0,
        -1.0 / 39_916_800.0,
        1.0 / 6_227_020_800.0,
        -1.0 / 1_307_674_368_000.0,
    ];
    const COS: [f64; 8] = [
        1.0,
        -0.5,
        1.0 / 24.0,
        -1.0 / 720.0,
        1.0 / 40_320.0,
        -1.0 / 3_628_800.0,
        1.0 / 479_001_600.0,
        -1.0 / 87_178_291_200.0,
    ];
    let quarters = each(|i| turns[i] * 4.0);
    let shifted = each(|i| quarters[i] + ROUND);
    let whole = each(|i| shifted[i] - ROUND);
    let angle = each(|i| (quarters[i] - whole[i]) * FRAC_PI_2);
    let square = each(|i| angle[i] * angle[i]);
    let s = series(&square, SIN);
    let s = each(|i| s[i] * angle[i]);
    let c = series(&square, COS);
    // Odd quarters swap the two, and half of the quarters flip the sign.
    let quarter: [u64; LANES] = std::array::from_fn(|i| shifted[i].to_bits());
    let swap: [u64; LANES] = std::array::from_fn(|i| 0u64.wrapping_sub(quarter[i] & 1));
    let pick = |a: &Lanes, b: &Lanes, turn: u64| -> Lanes {
        let mixed: [u64; LANES] = std::array::from_fn(|i| (a[i].to_bits() & !swap[i]) | (b[i].to_bits() & swap[i]));
        let sign: [u64; LANES] = std::array::from_fn(|i| (quarter[i].wrapping_add(turn) & 2) << 62);
        std::array::from_fn(|i| f64::from_bits(mixed[i] ^ sign[i]))
    };
    (pick(&s, &c, 0), pick(&c, &s, 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fading_is_right_everywhere() {
        for i in 0..4000 {
            let x = f64::from(i) * 0.01;
            let expected = (-x.min(32.0)).exp();
            assert!((fade([x; LANES])[3] - expected).abs() < 1e-13, "{x}");
        }
    }

    #[test]
    fn sines_are_right_everywhere() {
        for i in -40_000..40_000 {
            let turns = f64::from(i) * 0.000_37 + f64::from(i % 7) * 1000.0;
            let (sin, cos) = sin_cos([turns; LANES]);
            let expected = ((turns % 1.0) * TAU).sin_cos();
            assert!((sin[1] - expected.0).abs() < 4e-15 && (cos[1] - expected.1).abs() < 4e-15, "{turns}");
        }
    }
}
