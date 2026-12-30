//! The lumps behind wear and dirt, filled into a block once instead of worked out many times in every pixel.

use bevy::{
    asset::RenderAssetUsages,
    asset::uuid_handle,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Lumps along each edge of the block. It repeats after that, which nobody sees: every surface mixes several sizes of
/// lumps, and each repeats elsewhere.
const SIZE: u32 = 128;

/// The largest lumps along each edge of the block of [`rough`] ones.
const LARGEST: u32 = 16;

/// The block of single lumps, one byte each. The water on ships and in the air reads it too, see `lumps.wesl`.
pub(crate) const LUMPS: Handle<Image> = uuid_handle!("5b0f9f0e-6a3c-4a52-9f43-0d7a5f2f8c11");

/// The blocks, which everything shares. A few MB.
#[derive(Resource)]
pub(crate) struct Blocks {
    pub rough: Handle<Image>,
}

impl FromWorld for Blocks {
    fn from_world(world: &mut World) -> Self {
        // Without graphics, as in tests, there is nowhere to put it and nothing that reads it.
        let Some(mut images) = world.get_resource_mut::<Assets<Image>>() else {
            return Self { rough: default() };
        };
        images.insert(&LUMPS, fill()).expect("a name of its own is always free");
        Self { rough: images.add(rough()) }
    }
}

/// A number from 0 to 1 for each corner. The same as `scramble` in `surface.wesl`.
fn lump(corner: IVec3) -> f32 {
    let at = corner.as_uvec3();
    let mut h = at.x.wrapping_mul(0x8da6_b343);
    h = h.wrapping_add(at.y.wrapping_mul(0xd816_3841)).wrapping_add(at.z.wrapping_mul(0xcb1a_b31f));
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_215.0
}

fn fill() -> Image {
    // The middle of a model is the middle of the block, so that near it the lumps are those that would be worked out.
    let signed = |i: u32| if i < SIZE / 2 { i as i32 } else { i as i32 - SIZE as i32 };
    let rows = (0..SIZE).flat_map(|z| (0..SIZE).map(move |y| (y, z)));
    let bytes = rows.flat_map(|(y, z)| (0..SIZE).map(move |x| IVec3::new(signed(x), signed(y), signed(z))));
    let bytes = bytes.map(|corner| (lump(corner) * 255.0).round() as u8).collect();
    let size = Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: SIZE };
    let mut image =
        Image::new(size, TextureDimension::D3, bytes, TextureFormat::R8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.sampler = repeating();
    image
}

/// Lumps with smaller and smaller ones on top, four sizes in all, and smaller copies of the block for places far away. So
/// one read gives what would take four.
fn rough() -> Image {
    let edge = SIZE as usize;
    let mut sum = vec![0.0_f32; edge.pow(3)];
    for size in 0..4 {
        let count = LARGEST << size;
        // Of one corner to the next, how far along each step of the block is.
        let steps: Vec<_> = (0..SIZE)
            .map(|i| {
                let along = i as f32 * count as f32 / SIZE as f32;
                let part = along.fract();
                (along as usize, (along as usize + 1) % count as usize, part * part * (3.0 - 2.0 * part))
            })
            .collect();
        let shift = IVec3::splat(200 * size);
        let corners =
            (0..count).flat_map(|z| (0..count).flat_map(move |y| (0..count).map(move |x| UVec3::new(x, y, z))));
        let corners: Vec<_> = corners.map(|corner| lump(corner.as_ivec3() + shift)).collect();
        let at = |x: usize, y: usize, z: usize| corners[x + count as usize * (y + count as usize * z)];
        let mix = |a: f32, b: f32, share: f32| a + (b - a) * share;
        let share = 0.5_f32.powi(size + 1) / 0.9375;
        let mut spots = sum.iter_mut();
        for &(z, next_z, up) in &steps {
            for &(y, next_y, deep) in &steps {
                let row = |x: usize| {
                    mix(
                        mix(at(x, y, z), at(x, next_y, z), deep),
                        mix(at(x, y, next_z), at(x, next_y, next_z), deep),
                        up,
                    )
                };
                let row: Vec<_> = (0..count as usize).map(row).collect();
                for &(x, next_x, wide) in &steps {
                    *spots.next().expect("as many as steps") += share * mix(row[x], row[next_x], wide);
                }
            }
        }
    }
    let mut bytes = Vec::with_capacity(sum.len() * 8 / 7 + 8);
    let (mut edge, mut level) = (edge, sum);
    loop {
        bytes.extend(level.iter().map(|spot| (spot * 255.0).round() as u8));
        if edge == 1 {
            break;
        }
        let half = edge / 2;
        let spot = |i: usize| {
            let (x, y, z) = (2 * (i % half), 2 * (i / half % half), 2 * (i / (half * half)));
            let eight = (0..8).map(|k| level[x + (k & 1) + edge * (y + (k >> 1 & 1) + edge * (z + (k >> 2)))]);
            eight.sum::<f32>() / 8.0
        };
        (level, edge) = ((0..half.pow(3)).map(spot).collect(), half);
    }
    let mut image = Image::default();
    image.texture_descriptor.size = Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: SIZE };
    image.texture_descriptor.dimension = TextureDimension::D3;
    image.texture_descriptor.format = TextureFormat::R8Unorm;
    image.texture_descriptor.mip_level_count = SIZE.ilog2() + 1;
    image.data = Some(bytes);
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    image.sampler = repeating();
    image
}

fn repeating() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_is_even_and_wraps_around_the_middle() {
        let image = fill();
        let bytes = image.data.as_ref().unwrap();
        let at = |x: usize, y: usize, z: usize| bytes[x + 128 * (y + 128 * z)] as f32 / 255.0;
        assert!((at(127, 0, 2) - lump(IVec3::new(-1, 0, 2))).abs() < 0.003);
        assert!((at(3, 126, 5) - lump(IVec3::new(3, -2, 5))).abs() < 0.003);
        let mean = bytes.iter().map(|&b| b as f64).sum::<f64>() / bytes.len() as f64 / 255.0;
        assert!((mean - 0.5).abs() < 0.002, "{mean}");
    }

    #[test]
    fn rough_lumps_are_even_and_fade_into_the_middle_further_away() {
        let bytes = rough().data.unwrap();
        let edge = |level: usize| 128_usize >> level;
        let starts: Vec<_> = (0..=8).map(|level| (0..level).map(|l| edge(l).pow(3)).sum::<usize>()).collect();
        assert_eq!(bytes.len(), starts[8]);
        let mut spread = 1.0;
        for level in 0..8 {
            let spots = bytes[starts[level]..starts[level + 1]].iter().map(|&b| b as f64 / 255.0);
            let count = spots.len() as f64;
            let mean = spots.clone().sum::<f64>() / count;
            let now = (spots.map(|spot| (spot - mean).powi(2)).sum::<f64>() / count).sqrt();
            assert!((mean - 0.5).abs() < 0.01, "level {level}: {mean}");
            assert!(now <= spread, "level {level}: {now} after {spread}");
            spread = now;
            // From `EVEN_GRAIN` on nothing is read any more: 38 lumps to the metre, 10 spots to the lump.
            let metres = 2.0_f64.powi(level as i32) / 380.0;
            assert!(metres < 0.16 || now < 0.01, "level {level}: {now}");
        }
        assert!(include_str!("surface.wesl").contains("const EVEN_GRAIN: f32 = 0.17;"));
    }
}
