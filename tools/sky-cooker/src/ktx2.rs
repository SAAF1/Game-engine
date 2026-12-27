//! Writes cubemaps as KTX2 files, compressed with zstd.

use crate::{bc6h, cube::Cube};
use glam::Vec3;

#[derive(Clone, Copy, PartialEq)]
pub enum Format {
    /// One byte per pixel, in blocks of 4 x 4.
    Bc6h,
    /// Four bytes per pixel, for small maps.
    Rgb9e5,
}

fn rgb9e5(color: Vec3) -> u32 {
    let color = color.clamp(Vec3::ZERO, Vec3::splat(65408.0));
    let most = color.max_element().max(1e-9);
    let mut exponent = (most.log2().floor() as i32 + 1 + 15).clamp(0, 31);
    if (most / f32::powi(2.0, exponent - 24)).round() as u32 > 511 {
        exponent += 1;
    }
    let part = |v: f32| (v / f32::powi(2.0, exponent - 24)).round() as u32;
    part(color.x) | part(color.y) << 9 | part(color.z) << 18 | (exponent as u32) << 27
}

fn face_bytes(face: &[Vec3], size: usize, format: Format) -> Vec<u8> {
    match format {
        Format::Rgb9e5 => face.iter().flat_map(|c| rgb9e5(*c).to_le_bytes()).collect(),
        Format::Bc6h => {
            let blocks = size.div_ceil(4);
            let block = |i: usize| {
                let (x, y) = (i % blocks * 4, i / blocks * 4);
                let at = |i: usize| face[(y + i / 4).min(size - 1) * size + (x + i % 4).min(size - 1)];
                bc6h::encode(&std::array::from_fn(at))
            };
            (0..blocks * blocks).flat_map(block).collect()
        }
    }
}

/// `levels` are the mip levels, largest first.
pub fn write(levels: &[Cube], format: Format) -> Vec<u8> {
    let packed: Vec<(Vec<u8>, usize)> = std::thread::scope(|scope| {
        let level = |cube: &Cube| {
            let faces: Vec<Vec<u8>> = std::thread::scope(|scope| {
                let faces: Vec<_> =
                    (cube.faces.iter()).map(|face| scope.spawn(|| face_bytes(face, cube.size, format))).collect();
                faces.into_iter().map(|face| face.join().expect("no panic")).collect()
            });
            let raw = faces.concat();
            let size = raw.len();
            (zstd::bulk::compress(&raw, 19).expect("enough memory"), size)
        };
        let levels: Vec<_> = levels.iter().map(|cube| scope.spawn(move || level(cube))).collect();
        levels.into_iter().map(|level| level.join().expect("no panic")).collect()
    });

    // VK_FORMAT_BC6H_UFLOAT_BLOCK and VK_FORMAT_E5B9G9R9_UFLOAT_PACK32
    let (number, type_size) = match format {
        Format::Bc6h => (143u32, 1u32),
        Format::Rgb9e5 => (123, 4),
    };
    let about = descriptor(format);
    let size = levels[0].size as u32;
    let about_at = 80 + 24 * levels.len();
    let mut out = b"\xabKTX 20\xbb\r\n\x1a\n".to_vec();
    let mut put = |numbers: &[u32]| numbers.iter().for_each(|n| out.extend(n.to_le_bytes()));
    put(&[number, type_size, size, size, 0, 0, 6, levels.len() as u32, 2]);
    put(&[about_at as u32, about.len() as u32, 0, 0, 0, 0, 0, 0]);
    // The smallest level comes first in the file.
    let mut at = about_at + about.len();
    let mut places = vec![0; levels.len()];
    for (i, (data, _)) in packed.iter().enumerate().rev() {
        places[i] = at;
        at += data.len();
    }
    for ((data, raw), place) in packed.iter().zip(places) {
        [place, data.len(), *raw].iter().for_each(|n| out.extend((*n as u64).to_le_bytes()));
    }
    out.extend(about);
    packed.iter().rev().for_each(|(data, _)| out.extend(data));
    out
}

/// The part of a KTX2 file that says what a pixel is made of.
fn descriptor(format: Format) -> Vec<u8> {
    const LINEAR: u32 = 1;
    const BT709: u32 = 1;
    let one = 1f32.to_bits();
    // Color model, block size, bytes per block, and what each part means.
    let (model, block, bytes, samples) = match format {
        Format::Bc6h => (131, 0x0303, 16, vec![[0x8000_0000 | 127 << 16, 0, 0, one]]),
        Format::Rgb9e5 => {
            let part =
                |i: u32| [[8 << 16 | i << 24 | (i * 9), 0, 0, 256], [0x2000_0000 | 4 << 16 | i << 24 | 27, 0, 15, 31]];
            (1, 0, 4, (0..3).flat_map(part).collect())
        }
    };
    let length = 24 + 16 * samples.len() as u32;
    let head = [length + 4, 0, 2 | length << 16, model | BT709 << 8 | LINEAR << 16, block, bytes, 0];
    head.into_iter().chain(samples.into_iter().flatten()).flat_map(u32::to_le_bytes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_exponent() {
        for color in [Vec3::ZERO, Vec3::new(1.0, 0.5, 0.25), Vec3::new(511.9, 3.0, 0.1), Vec3::splat(60000.0)] {
            let bits = rgb9e5(color);
            let scale = f32::powi(2.0, (bits >> 27) as i32 - 24);
            let back = Vec3::new((bits & 511) as f32, (bits >> 9 & 511) as f32, (bits >> 18 & 511) as f32) * scale;
            assert!((back - color).abs().max_element() <= color.max_element() / 500.0, "{color} became {back}");
        }
    }
}
