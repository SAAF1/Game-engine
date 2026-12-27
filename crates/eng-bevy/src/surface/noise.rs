//! The lumps behind wear and dirt, filled into a block once instead of worked out many times in every pixel.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Lumps along each edge of the block. It repeats after that, which nobody sees: every surface mixes several sizes of
/// lumps, and each repeats elsewhere.
const SIZE: u32 = 128;

/// The block, which all surfaces share. One byte per lump, 2 MB.
#[derive(Resource)]
pub(super) struct Block(pub Handle<Image>);

impl FromWorld for Block {
    fn from_world(world: &mut World) -> Self {
        // Without graphics, as in tests, there is nowhere to put it and nothing that reads it.
        Self(world.get_resource_mut::<Assets<Image>>().map(|mut images| images.add(fill())).unwrap_or_default())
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
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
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
}
