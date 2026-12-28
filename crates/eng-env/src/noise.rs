//! Smooth noise without a visible repeat: random values on an endless grid, blended between corners.

/// Mean of a blended value's variance, as a share of its corners' variance. One factor per dimension:
/// the integral of (1 - f)^2 + f^2 over a cell, for the fade f below.
const KEPT_PER_AXIS: f64 = 0.783_549_783_549_783_5;

pub fn mix(mut h: u64) -> u64 {
    h ^= h >> 32;
    h = h.wrapping_mul(0xd6e8_feb8_6659_fd93);
    h ^= h >> 32;
    h = h.wrapping_mul(0xd6e8_feb8_6659_fd93);
    h ^ (h >> 32)
}

pub fn seed_of(seed: u64, a: i64, b: i64) -> u64 {
    mix(mix(seed ^ 0x9e37_79b9_7f4a_7c15).wrapping_add(a as u64)).wrapping_add(mix(b as u64 ^ 0x5851_f42d_4c95_7f2d))
}

/// A number from 0 to 1 for each `n`.
pub fn unit(seed: u64, n: u64) -> f64 {
    (mix(seed.wrapping_add(n.wrapping_mul(0xa076_1d64_78bd_642f))) >> 11) as f64 / (1u64 << 53) as f64
}

/// 0 to 1 with no jump in slope or curvature at either end.
pub fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn cell(x: f64) -> (i64, f64) {
    // Infinity is a caller's mistake and gives not-a-number. Anything else this far out only has to stay countable.
    let x = if x.is_finite() { x.clamp(-1e15, 1e15) } else { f64::NAN };
    let mut i = x as i64;
    if x < i as f64 {
        i -= 1;
    }
    (i, fade(x - i as f64))
}

const AXES: [u64; 3] = [0x9e37_79b9_7f4a_7c15, 0xc2b2_ae3d_27d4_eb4f, 0x1656_67b1_9e37_79f9];

/// Three independent values with mean 0 and variance 1, at a place counted in cells.
pub fn noise3(seed: u64, at: [f64; 3]) -> [f64; 3] {
    // Each corner value is a sum of two 10-bit numbers, so it is triangular from -1 to 1 with variance 1/6.
    const MIDDLE: i32 = 1023;
    const SCALE: f64 = 2.449_489_742_783_178 / (MIDDLE as f64);
    let (x, fx) = cell(at[0]);
    let (y, fy) = cell(at[1]);
    let (z, fz) = cell(at[2]);
    let hx = [0, 1].map(|d| (x.wrapping_add(d) as u64).wrapping_mul(AXES[0]).wrapping_add(seed));
    let hy = [0, 1].map(|d| (y.wrapping_add(d) as u64).wrapping_mul(AXES[1]));
    let hz = [0, 1].map(|d| (z.wrapping_add(d) as u64).wrapping_mul(AXES[2]));
    let (wx, wy, wz) = ([1.0 - fx, fx], [1.0 - fy, fy], [1.0 - fz, fz]);
    let mut sum = [0.0; 3];
    for i in 0..2 {
        for j in 0..2 {
            for k in 0..2 {
                let h = mix(hx[i].wrapping_add(hy[j]).wrapping_add(hz[k]));
                let weight = wx[i] * wy[j] * wz[k];
                let pair = |shift: u32| {
                    let bits = (h >> shift) as i32;
                    f64::from((bits & 1023) + ((bits >> 10) & 1023) - MIDDLE)
                };
                sum[0] += weight * pair(0);
                sum[1] += weight * pair(21);
                sum[2] += weight * pair(42);
            }
        }
    }
    // 1 / sqrt(KEPT_PER_AXIS^3)
    const EVEN: f64 = 1.441_783_687_416_573;
    debug_assert!((EVEN * EVEN * KEPT_PER_AXIS * KEPT_PER_AXIS * KEPT_PER_AXIS - 1.0).abs() < 1e-9);
    sum.map(|s| s * SCALE * EVEN)
}

/// Two independent values with mean 0 and variance about 1, at a place counted in cells.
pub fn noise2(seed: u64, at: [f64; 2]) -> [f64; 2] {
    let (x, fx) = cell(at[0]);
    let (y, fy) = cell(at[1]);
    let mut sum = [0.0; 2];
    for (dx, wx) in [(0, 1.0 - fx), (1, fx)] {
        for (dy, wy) in [(0, 1.0 - fy), (1, fy)] {
            let column = (x.wrapping_add(dx) as u64).wrapping_mul(AXES[0]);
            let row = (y.wrapping_add(dy) as u64).wrapping_mul(AXES[1]);
            let h = mix(seed.wrapping_add(column).wrapping_add(row));
            sum[0] += wx * wy * ((h & 0xffff_ffff) as f64 / 2_147_483_647.5 - 1.0);
            sum[1] += wx * wy * ((h >> 32) as f64 / 2_147_483_647.5 - 1.0);
        }
    }
    // sqrt(3) / KEPT_PER_AXIS
    sum.map(|s| s * 2.210_519_7)
}

/// Squeezes any number smoothly into -1 to 1. Ordinary values of noise come out at about half their size.
pub fn bounded(x: f64) -> f64 {
    let x = 0.7 * x;
    x / (1.0 + x * x).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_has_mean_0_and_variance_1() {
        const N: u64 = 200_000;
        let (mut mean, mut square, mut cross) = ([0.0; 3], [0.0; 3], 0.0);
        for n in 0..N {
            let v = noise3(7, [0, 1, 2].map(|axis| (unit(axis, n) - 0.5) * 1e6));
            for c in 0..3 {
                mean[c] += v[c] / N as f64;
                square[c] += v[c] * v[c] / N as f64;
            }
            cross += v[0] * v[1] / N as f64;
        }
        assert!(mean.iter().all(|m| m.abs() < 0.01), "{mean:?}");
        assert!(square.iter().all(|s| (s - 1.0).abs() < 0.02), "{square:?}");
        assert!(cross.abs() < 0.01, "{cross}");
    }

    #[test]
    fn flat_noise_has_mean_0_and_variance_1() {
        const N: u64 = 200_000;
        let (mut mean, mut square) = ([0.0; 2], [0.0; 2]);
        for n in 0..N {
            let v = noise2(3, [(unit(1, n) - 0.5) * 1e6, (unit(2, n) - 0.5) * 1e6]);
            assert!(v.iter().all(|v| bounded(*v * 1e3).abs() <= 1.0));
            for c in 0..2 {
                mean[c] += v[c] / N as f64;
                square[c] += v[c] * v[c] / N as f64;
            }
        }
        assert!(mean.iter().all(|m| m.abs() < 0.01), "{mean:?}");
        assert!(square.iter().all(|s| (s - 1.0).abs() < 0.02), "{square:?}");
    }
}
