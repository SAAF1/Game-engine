//! Encodes HDR colors as BC6H, one byte per pixel. Only the four modes with a single pair of end colors:
//! skies are smooth, so the modes that split a block in two would gain little.

use glam::{IVec3, Vec3};
use half::f16;

/// Mode number, bits of the first color, bits of the difference to the second one (0: stored whole).
const MODES: [(u32, u32, u32); 4] = [(0x03, 10, 0), (0x07, 11, 9), (0x0b, 12, 8), (0x0f, 16, 4)];
const WEIGHTS: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

/// The number a decoder blends before it turns it into a half float.
fn wide(value: f32) -> f32 {
    f16::from_f32(value.clamp(0.0, 65504.0)).to_bits() as f32 * 64.0 / 31.0
}

fn unquantize(q: i32, bits: u32) -> i32 {
    match q {
        _ if bits >= 15 => q,
        0 => 0,
        q if q == (1 << bits) - 1 => 0xffff,
        q => ((q << 16) + 0x8000) >> bits,
    }
}

fn quantize(value: f32, bits: u32) -> i32 {
    let most = (1i32 << bits) - 1;
    let near = (value / 65536.0 * (1i32 << bits) as f32) as i32;
    (near - 1..=near + 1)
        .map(|q| q.clamp(0, most))
        .min_by(|a, b| {
            let miss = |q: i32| (unquantize(q, bits) as f32 - value).abs();
            miss(*a).total_cmp(&miss(*b))
        })
        .unwrap_or(0)
}

fn blend(a: IVec3, b: IVec3, weight: i32) -> Vec3 {
    let sum: IVec3 = a * (64 - weight) + b * weight + 32;
    IVec3::from_array(sum.to_array().map(|v| v >> 6)).as_vec3()
}

struct Try {
    error: f32,
    mode: usize,
    ends: [IVec3; 2],
    picks: [usize; 16],
}

fn attempt(pixels: &[Vec3; 16], ends: [Vec3; 2], mode: usize) -> Option<Try> {
    let (_, bits, delta) = MODES[mode];
    let quantized = ends.map(|e| IVec3::from_array(e.to_array().map(|v| quantize(v, bits))));
    let reach = if delta == 0 { i32::MAX } else { (1 << (delta - 1)) - 1 };
    if (quantized[1] - quantized[0]).abs().max_element() > reach {
        return None;
    }
    let [a, b] = quantized.map(|q| IVec3::from_array(q.to_array().map(|v| unquantize(v, bits))));
    let palette = WEIGHTS.map(|w| blend(a, b, w));
    let mut picks = [0; 16];
    let mut error = 0.0;
    for (pixel, pick) in pixels.iter().zip(&mut picks) {
        let (best, miss) = (palette.iter().map(|p| p.distance_squared(*pixel)).enumerate())
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .expect("16 colors");
        *pick = best;
        error += miss;
    }
    Some(Try { error, mode, ends: quantized, picks })
}

/// The end colors that fit best, given how far along the line each pixel is.
fn refit(pixels: &[Vec3; 16], picks: &[usize; 16]) -> Option<[Vec3; 2]> {
    let (mut aa, mut ab, mut bb, mut a, mut b) = (0.0, 0.0, 0.0, Vec3::ZERO, Vec3::ZERO);
    for (pixel, pick) in pixels.iter().zip(picks) {
        let t = WEIGHTS[*pick] as f32 / 64.0;
        let s = 1.0 - t;
        (aa, ab, bb) = (aa + s * s, ab + s * t, bb + t * t);
        a += *pixel * s;
        b += *pixel * t;
    }
    let det = aa * bb - ab * ab;
    let inside = |v: Vec3| v.clamp(Vec3::ZERO, Vec3::splat(65535.0));
    (det > 1e-4).then(|| [inside((a * bb - b * ab) / det), inside((b * aa - a * ab) / det)])
}

pub fn encode(block: &[Vec3; 16]) -> [u8; 16] {
    let pixels = block.map(|p| Vec3::from_array(p.to_array().map(wide)));
    let mean = pixels.iter().sum::<Vec3>() / 16.0;
    // The direction the colors spread in most.
    let mut axis = Vec3::ONE;
    for _ in 0..8 {
        let next: Vec3 = pixels.iter().map(|p| (*p - mean) * (*p - mean).dot(axis)).sum();
        axis = next.try_normalize().unwrap_or(axis);
    }
    let along = pixels.map(|p| (p - mean).dot(axis) / axis.length_squared());
    let (low, high) = along.iter().fold((0f32, 0f32), |(l, h), a| (l.min(*a), h.max(*a)));
    let first = [mean + axis * low, mean + axis * high].map(|e| e.clamp(Vec3::ZERO, Vec3::splat(65535.0)));

    let mut best: Option<Try> = None;
    for mode in 0..MODES.len() {
        let mut ends = first;
        for _ in 0..3 {
            let Some(found) = attempt(&pixels, ends, mode) else { break };
            let again = refit(&pixels, &found.picks);
            if best.as_ref().is_none_or(|b| found.error < b.error) {
                best = Some(found);
            }
            let Some(again) = again else { break };
            ends = again;
        }
    }
    pack(best.expect("the first mode always fits"))
}

struct Bits {
    all: u128,
    at: u32,
}

impl Bits {
    fn push(&mut self, value: u32, count: u32) {
        self.all |= ((value & ((1 << count) - 1)) as u128) << self.at;
        self.at += count;
    }
}

fn pack(mut found: Try) -> [u8; 16] {
    let (number, bits, delta) = MODES[found.mode];
    // The first pixel's top bit isn't stored, so it must be 0.
    if found.picks[0] >= 8 {
        found.ends.swap(0, 1);
        found.picks = found.picks.map(|p| 15 - p);
    }
    let [a, b] = found.ends.map(|e| e.to_array());
    let mut out = Bits { all: 0, at: 0 };
    out.push(number, 5);
    a.iter().for_each(|v| out.push(*v as u32, 10));
    for (a, b) in a.iter().zip(b) {
        if delta == 0 {
            out.push(b as u32, 10);
            continue;
        }
        out.push((b - a) as u32, delta);
        // The rest of the first color, highest bit first.
        (10..bits).rev().for_each(|bit| out.push(*a as u32 >> bit, 1));
    }
    for (i, pick) in found.picks.iter().enumerate() {
        out.push(*pick as u32, if i == 0 { 3 } else { 4 });
    }
    debug_assert_eq!(out.at, 128);
    out.all.to_le_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decoded(block: &[Vec3; 16]) -> [Vec3; 16] {
        let mut out = [0f32; 48];
        bcdec_rs::bc6h_float(&encode(block), &mut out, 12, false);
        std::array::from_fn(|i| Vec3::from_slice(&out[i * 3..]))
    }

    fn worst(block: &[Vec3; 16]) -> f32 {
        let pairs = block.iter().zip(decoded(block));
        pairs.map(|(a, b)| ((*a - b).abs() / a.max(Vec3::splat(1e-3))).max_element()).fold(0.0, f32::max)
    }

    #[test]
    fn another_decoder_reads_what_we_write() {
        // Even color, a clear sky's slow change, a cloud's edge, and beside the sun.
        for (block, most) in [
            ([Vec3::new(0.3, 0.5, 0.9); 16], 0.002),
            (std::array::from_fn(|i| Vec3::new(0.3, 0.5, 0.9) * (1.0 + i as f32 * 0.002)), 0.004),
            (std::array::from_fn(|i| Vec3::new(0.3, 0.5, 0.9).lerp(Vec3::splat(1.4), i as f32 / 15.0)), 0.07),
            (std::array::from_fn(|i| Vec3::new(1.0, 0.9, 0.6) * 1.5f32.powi(i as i32)), 0.1),
        ] {
            assert!(worst(&block) < most, "{} is off by {}", block[1], worst(&block));
        }
        assert_eq!(decoded(&[Vec3::ZERO; 16]), [Vec3::ZERO; 16]);
        assert!(worst(&[Vec3::splat(1e9); 16].map(|v| v.min(Vec3::splat(65504.0)))) < 0.02);
    }
}
