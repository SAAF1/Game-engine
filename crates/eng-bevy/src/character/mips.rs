//! Smaller copies of a picture for when it is seen from afar. Bevy makes none for PNG and JPEG, and
//! without them hair and cloth sparkle. Files from `tools/cooker` bring their own and are left alone.

use bevy::{
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::TextureFormat,
};

/// Whether this is a picture [`add`] can help.
pub fn missing(image: &Image) -> bool {
    let whole = |data: &Vec<u8>| data.len() == image.width() as usize * image.height() as usize * 4;
    alone(image) && image.data.as_ref().is_some_and(whole)
}

/// Whether [`add`] could have helped, but the picture has left main memory.
pub fn too_late(image: &Image) -> bool {
    alone(image) && image.data.is_none()
}

fn alone(image: &Image) -> bool {
    let known = matches!(image.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm);
    known && image.texture_descriptor.mip_level_count == 1 && image.width().max(image.height()) > 1
}

/// Returns whether it changed anything. `cutout`: hair and the like, where alpha says how much of a place is covered.
pub fn add(image: &mut Image, cutout: bool) -> bool {
    if !missing(image) {
        return false;
    }
    let srgb = image.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
    let (mut w, mut h) = (image.width() as usize, image.height() as usize);
    let data = image.data.as_mut().expect("just checked");
    let light: Vec<f32> = (0..256).map(|v| if srgb { to_light(v as f32 / 255.) } else { v as f32 / 255. }).collect();
    let mut level: Vec<[f32; 4]> = data
        .chunks_exact(4)
        .map(|p| [light[p[0] as usize], light[p[1] as usize], light[p[2] as usize], p[3] as f32 / 255.])
        .collect();
    let mut count = 1;
    while w.max(h) > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = Vec::with_capacity(nw * nh);
        for y in 0..nh {
            for x in 0..nw {
                let mut sum = [0f32; 4];
                let mut weight = 0f32;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = level[(y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)];
                    // Colour counts by how solid it is.
                    let a = if cutout { p[3] + 1e-3 } else { 1.0 };
                    for c in 0..3 {
                        sum[c] += p[c] * a;
                    }
                    sum[3] += p[3];
                    weight += a;
                }
                next.push([sum[0] / weight, sum[1] / weight, sum[2] / weight, sum[3] / 4.]);
            }
        }
        (level, w, h) = (next, nw, nh);
        for p in &level {
            let color = |v: f32| ((if srgb { to_srgb(v) } else { v }) * 255. + 0.5) as u8;
            let alpha = (p[3] * 255. + 0.5) as u8;
            data.extend_from_slice(&[color(p[0]), color(p[1]), color(p[2]), alpha]);
        }
        count += 1;
    }
    image.texture_descriptor.mip_level_count = count;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        // Cut-outs hold several strips side by side. Smaller copies than this would run them together.
        lod_max_clamp: if cutout { 4.0 } else { 32.0 },
        ..match &image.sampler {
            ImageSampler::Descriptor(now) => now.clone(),
            ImageSampler::Default => ImageSamplerDescriptor::linear(),
        }
    });
    true
}

fn to_light(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension},
    };

    fn picture(size: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Image {
        let data = (0..size * size).flat_map(|i| pixel(i % size, i / size)).collect();
        let extent = Extent3d { width: size, height: size, depth_or_array_layers: 1 };
        Image::new(extent, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
    }

    #[test]
    fn averages_as_light() {
        let mut image = picture(2, |x, _| if x == 0 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
        add(&mut image, false);
        assert_eq!(image.texture_descriptor.mip_level_count, 2);
        // Half the light is 188 in sRGB, not 128.
        assert_eq!(image.data.unwrap()[16..], [188, 188, 188, 255]);
    }

    #[test]
    fn notices_a_picture_that_left_main_memory() {
        let mut image = picture(2, |_, _| [0, 0, 0, 255]);
        assert!(missing(&image) && !too_late(&image));
        image.data = None;
        assert!(!missing(&image) && too_late(&image));
    }

    #[test]
    fn hair_stays_as_dense() {
        // Every fourth column is a hair.
        let mut image = picture(64, |x, _| [120, 90, 60, if x % 4 == 0 { 255 } else { 0 }]);
        add(&mut image, true);
        let data = image.data.unwrap();
        let half = &data[64 * 64 * 4..][..32 * 32 * 4];
        let covered = |part: &[u8]| part.chunks_exact(4).map(|p| p[3] as f32).sum::<f32>() / (part.len() / 4) as f32;
        assert!((covered(half) - 255. / 4.).abs() < 1.);
        // Empty places don't darken the hair.
        assert!(half.chunks_exact(4).all(|p| p[0].abs_diff(120) <= 1));
    }

    #[test]
    fn leaves_cooked_pictures_alone() {
        let mut image = picture(4, |_, _| [1, 2, 3, 255]);
        image.texture_descriptor.mip_level_count = 3;
        let before = image.data.clone();
        add(&mut image, false);
        assert_eq!(image.data, before);
    }
}
