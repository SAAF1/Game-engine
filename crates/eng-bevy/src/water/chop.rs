//! The wind's waves from 10 to 2 m for the GPU. `eng-ocean` works them out, the same for ships and pictures.
//!
//! One picture holds their shape, as the strengths of the curves between the points, like `eng_ocean::Chop`
//! reads them. The others hold their slopes with smaller copies for the distance, like those in [`ripples`].

use super::ripples::with_smaller_copies;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
};
use eng_ocean::{CHOP_SIDE, Chop, ChopPoint, ChopTile};
use half::f16;

/// The shape of both tiles, one after the other: height, then sideways along x and z. Then how fast those change,
/// again for both.
pub fn shape(chop: &Chop, t: f64) -> Vec<u8> {
    let points = chop.points(t);
    let shapes = points.iter().flatten().map(|p| [p[0], p[1], p[2], 0.0]);
    let speeds = points.iter().flatten().map(|p| [p[4], p[3], p[5], 0.0]);
    shapes.chain(speeds).flatten().flat_map(|v| f16::from_f32(v).to_le_bytes()).collect()
}

/// A sea without a wind never looks at it.
pub fn shape_image(chop: Option<&Chop>) -> Image {
    let (side, data) = chop.map_or((1, vec![0; 32]), |chop| (CHOP_SIDE as u32, shape(chop, 0.0)));
    let size = Extent3d { width: side, height: side, depth_or_array_layers: 4 };
    let usage = RenderAssetUsages::default();
    let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba16Float, usage);
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// For each tile, at each of its points: slope along world x and z, its square, and how much the water is squeezed.
pub fn slopes(chop: &Chop, t: f64) -> Vec<Vec<u8>> {
    let points = chop.points(t);
    let each = |(tile, points): (&ChopTile, &Vec<ChopPoint>)| with_smaller_copies(tile_slopes(tile, points), CHOP_SIDE);
    chop.tiles.iter().zip(points.iter()).map(each).collect()
}

fn tile_slopes(tile: &ChopTile, points: &[ChopPoint]) -> Vec<[f32; 4]> {
    let (sin, cos) = (tile.turn.0 as f32, tile.turn.1 as f32);
    let per_metre = CHOP_SIDE as f32 / tile.metres as f32;
    let at = |i: usize, j: usize| &points[(j % CHOP_SIDE) * CHOP_SIDE + i % CHOP_SIDE];
    let (all, back) = (CHOP_SIDE, CHOP_SIDE - 1);
    (0..all * all)
        .map(|n| {
            let (i, j) = (n % all, n / all);
            // The slope of the curves right at a point: across it, averaged as they do it along the other way.
            let along = |value: usize| {
                let u = |j: usize| at(i + 1, j)[value] - at(i + back, j)[value];
                let v = |i: usize| at(i, j + 1)[value] - at(i, j + back)[value];
                let (u, v) =
                    ((u(j + back) + 4.0 * u(j) + u(j + 1)) / 12.0, (v(i + back) + 4.0 * v(i) + v(i + 1)) / 12.0);
                [(cos * u - sin * v) * per_metre, (sin * u + cos * v) * per_metre]
            };
            let ([x, z], [xx, _], [_, zz]) = (along(0), along(1), along(2));
            [x, z, x * x + z * z, -xx - zz]
        })
        .collect()
}

/// Largest height of the chop at `t`, above or below the middle. The curves never leave the range of their points.
pub fn highest(chop: &Chop, t: f64) -> f32 {
    chop.points(t).iter().map(|tile| tile.iter().map(|p| p[0].abs()).fold(0.0, f32::max)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_ocean::{GerstnerOcean, SeaState, WaterSurface};

    /// The slopes that light the water against the sea that ships feel.
    #[test]
    fn slopes_are_those_of_the_sea() {
        let mut sea = SeaState::from_ron(include_str!("../../../../scenarios/m2.sea.ron")).unwrap();
        // Without sideways motion, the water at a place is the water that rests there.
        sea.wind.as_mut().unwrap().sharpness = 0.0;
        let whole = GerstnerOcean::new(sea).unwrap();
        let long = whole.clone().without_chop();
        let chop = whole.chop().unwrap();
        let points = chop.points(7.0);
        let slopes: Vec<_> = chop.tiles.iter().zip(points.iter()).map(|(tile, p)| tile_slopes(tile, p)).collect();
        // Only at the corner does a point of the second tile lie on one of the first.
        let slope = |ocean: &GerstnerOcean| {
            let normal = ocean.sample(0.0, 0.0, 7.0).normal;
            [-normal.x / normal.y, -normal.z / normal.y]
        };
        let (with, without) = (slope(&whole), slope(&long));
        for c in [0, 1] {
            let (got, expected) = (f64::from(slopes[0][0][c] + slopes[1][0][c]), with[c] - without[c]);
            assert!((got - expected).abs() < 1e-5 && expected.abs() > 1e-3, "{got}, not {expected}");
        }
    }
}
