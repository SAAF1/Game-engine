//! Smaller copies of a picture for when it is seen from afar. Bevy makes none for PNG and JPEG, and
//! without them hair and cloth sparkle. Files from `tools/cooker` bring their own and are left alone.

use bevy::{
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::TextureFormat,
};

/// `cutoff`: for cut-out pictures. Keeps as much of the picture solid in every copy, or hair thins out
/// with distance.
pub fn add(image: &mut Image, cutoff: Option<f32>) {
    let format = image.texture_descriptor.format;
    let srgb = match format {
        TextureFormat::Rgba8UnormSrgb => true,
        TextureFormat::Rgba8Unorm => false,
        _ => return,
    };
    let (mut w, mut h) = (image.width() as usize, image.height() as usize);
    let Some(data) = &mut image.data else { return };
    if image.texture_descriptor.mip_level_count > 1 || data.len() != w * h * 4 || w.max(h) < 2 {
        return;
    }
    let light: Vec<f32> = (0..256).map(|v| if srgb { to_light(v as f32 / 255.) } else { v as f32 / 255. }).collect();
    let mut level: Vec<[f32; 4]> = data
        .chunks_exact(4)
        .map(|p| [light[p[0] as usize], light[p[1] as usize], light[p[2] as usize], p[3] as f32 / 255.])
        .collect();
    let solid = cutoff.map(|c| (c, coverage(&level, c)));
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
                    let a = if cutoff.is_some() { p[3] + 1e-3 } else { 1.0 };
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
        let scale = solid.map_or(1.0, |(cutoff, wanted)| alpha_scale(&level, cutoff, wanted));
        for p in &level {
            let color = |v: f32| ((if srgb { to_srgb(v) } else { v }) * 255. + 0.5) as u8;
            let alpha = ((p[3] * scale).min(1.) * 255. + 0.5) as u8;
            data.extend_from_slice(&[color(p[0]), color(p[1]), color(p[2]), alpha]);
        }
        count += 1;
    }
    image.texture_descriptor.mip_level_count = count;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        // Cut-outs hold several strips side by side. Smaller copies than this would run them together.
        lod_max_clamp: if cutoff.is_some() { 3.0 } else { 32.0 },
        ..match &image.sampler {
            ImageSampler::Descriptor(now) => now.clone(),
            ImageSampler::Default => ImageSamplerDescriptor::linear(),
        }
    });
}

fn coverage(level: &[[f32; 4]], cutoff: f32) -> f32 {
    level.iter().filter(|p| p[3] >= cutoff).count() as f32 / level.len() as f32
}

fn alpha_scale(level: &[[f32; 4]], cutoff: f32, wanted: f32) -> f32 {
    let (mut low, mut high) = (0.5f32, 4.0f32);
    for _ in 0..10 {
        let middle = (low + high) / 2.;
        if coverage(level, cutoff / middle) < wanted { low = middle } else { high = middle }
    }
    (low + high) / 2.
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
        add(&mut image, None);
        assert_eq!(image.texture_descriptor.mip_level_count, 2);
        // Half the light is 188 in sRGB, not 128.
        assert_eq!(image.data.unwrap()[16..], [188, 188, 188, 255]);
    }

    #[test]
    fn hair_stays_as_dense() {
        // Every fourth column is a hair.
        let mut image = picture(64, |x, _| [120, 90, 60, if x % 4 == 0 { 255 } else { 0 }]);
        add(&mut image, Some(0.4));
        let data = image.data.unwrap();
        let half = &data[64 * 64 * 4..][..32 * 32 * 4];
        let solid = half.chunks_exact(4).filter(|p| p[3] as f32 / 255. >= 0.4).count();
        assert!(solid >= 32 * 32 / 4, "{solid} of 1024 left");
        // Empty places don't darken the hair.
        assert!(half.chunks_exact(4).all(|p| p[0].abs_diff(120) <= 1));
    }

    #[test]
    fn leaves_cooked_pictures_alone() {
        let mut image = picture(4, |_, _| [1, 2, 3, 255]);
        image.texture_descriptor.mip_level_count = 3;
        let before = image.data.clone();
        add(&mut image, None);
        assert_eq!(image.data, before);
    }
}
