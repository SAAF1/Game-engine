//! The four materials and their settings. Each extends Bevy's own, so every light in the scene works.

use super::Extended;
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_path},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    material::AlphaMode,
    pbr::MaterialExtension,
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::{Shader, ShaderRef},
};

/// Below this, a hair's edge is empty.
pub const HAIR_CUTOFF: f32 = 0.4;

macro_rules! shader {
    ($file:literal) => {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!($file)).with_source("embedded"))
    };
}

/// Keeps the file the others import from alive.
#[derive(Resource)]
pub struct Common(#[allow(dead_code)] Handle<Shader>);

pub fn load_common(mut commands: Commands, server: Res<AssetServer>) {
    let path = AssetPath::from_path_buf(embedded_path!("common.wesl")).with_source("embedded");
    commands.insert_resource(Common(server.load(path)));
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Skin {
    /// x: pore tiles across the sheet. y: strength of pores. z: 1 for the full version. w: unused.
    #[uniform(100)]
    settings: Vec4,
    #[texture(101)]
    #[sampler(102)]
    pores: Handle<Image>,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Eye {
    /// Middle of the iris, its radius, and 1 for the full version.
    #[uniform(100)]
    iris: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Hair {
    /// x: 1 for the full version. The rest is unused.
    #[uniform(100)]
    settings: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Cloth {
    /// x: threads across the sheet. y: sheen. z: 1 for the full version. w: unused.
    #[uniform(100)]
    settings: Vec4,
}

impl MaterialExtension for Skin {
    fn fragment_shader() -> ShaderRef {
        shader!("skin.wesl")
    }
}
impl MaterialExtension for Eye {
    fn fragment_shader() -> ShaderRef {
        shader!("eye.wesl")
    }
}
impl MaterialExtension for Hair {
    fn fragment_shader() -> ShaderRef {
        shader!("hair.wesl")
    }
}
impl MaterialExtension for Cloth {
    fn fragment_shader() -> ShaderRef {
        shader!("cloth.wesl")
    }
}

/// Millimetres one pore tile covers.
const PORE_TILE_MM: f32 = 14.0;

pub fn skin(mut base: StandardMaterial, sheet_mm: f32, pores: Handle<Image>, high: bool) -> Extended<Skin> {
    // The sheet's blue channel holds how thin he is there; the shader takes it out again.
    base.metallic = 1.0;
    // Skin reflects a little less than Bevy's 4%.
    base.reflectance = 0.42;
    if high {
        // The second, sharper shine: grease. Its roughness follows the first in the shader.
        base.clearcoat = 0.24;
        base.clearcoat_perceptual_roughness = 0.3;
    }
    let settings = Vec4::new(sheet_mm / PORE_TILE_MM, 0.5, f32::from(high), 0.0);
    Extended { base, extension: Skin { settings, pores } }
}

pub fn eye(mut base: StandardMaterial, [u, v, radius]: [f32; 3], high: bool) -> Extended<Eye> {
    base.reflectance = 0.45;
    Extended { base, extension: Eye { iris: Vec4::new(u, v, radius, f32::from(high)) } }
}

pub fn hair(mut base: StandardMaterial, high: bool) -> Extended<Hair> {
    base.alpha_mode = if high { AlphaMode::AlphaToCoverage } else { AlphaMode::Mask(HAIR_CUTOFF) };
    base.double_sided = false;
    base.cull_mode = None;
    base.perceptual_roughness = 0.7;
    // The shader adds hair's own shine.
    base.reflectance = 0.12;
    Extended { base, extension: Hair { settings: Vec4::new(f32::from(high), 0.0, 0.0, 0.0) } }
}

pub fn cloth(mut base: StandardMaterial, sheen: f32, threads: f32, thin: f32, high: bool) -> Extended<Cloth> {
    base.reflectance = 0.3;
    if high {
        base.diffuse_transmission = thin;
        base.thickness = 0.002;
    }
    Extended { base, extension: Cloth { settings: Vec4::new(threads, sheen, f32::from(high), 0.0) } }
}

/// The wet line along the lids: nothing but shine.
pub fn tears(material: &mut StandardMaterial) {
    material.alpha_mode = AlphaMode::Premultiplied;
    material.base_color = Color::linear_rgba(0.0, 0.0, 0.0, 0.0);
    material.perceptual_roughness = 0.08;
    material.reflectance = 0.5;
}

/// A repeating picture of pores and the fine lines between them: slopes in red and green, depth in blue.
/// Made here from numbers.
pub fn pores() -> Image {
    const N: usize = 256;
    const CELLS: i32 = 15;
    // A pore every millimetre or so, each a little off its place, with a pit and creases to its neighbours.
    let random = |x: i32, y: i32, salt: u32| {
        let (x, y) = (x.rem_euclid(CELLS) as u32, y.rem_euclid(CELLS) as u32);
        let mut n = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ salt.wrapping_mul(2_246_822_519);
        n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.
    };
    let height = |px: usize, py: usize| {
        let (x, y) = (px as f32 / N as f32 * CELLS as f32, py as f32 / N as f32 * CELLS as f32);
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        let (mut near, mut second, mut size) = (9f32, 9f32, 0f32);
        for j in -1..=1 {
            for i in -1..=1 {
                let (a, b) = (cx + i, cy + j);
                let p = Vec2::new(a as f32 + 0.15 + 0.7 * random(a, b, 1), b as f32 + 0.15 + 0.7 * random(a, b, 2));
                let d = p.distance(Vec2::new(x, y));
                if d < near {
                    (second, near, size) = (near, d, random(a, b, 3));
                } else {
                    second = second.min(d);
                }
            }
        }
        let pit = -(-(near / (0.10 + 0.14 * size)).powi(2)).exp() * (0.35 + 0.65 * size);
        let crease = -0.45 * (1. - ((second - near) / 0.16).min(1.)).powi(2);
        pit + crease
    };
    let field: Vec<f32> = (0..N * N).map(|i| height(i % N, i / N)).collect();
    let at = |x: usize, y: usize| field[(y % N) * N + x % N];
    let mut data = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let slope = |a: f32, b: f32| (((a - b) * 1.6).clamp(-1., 1.) * 127. + 128.) as u8;
            let depth = ((at(x, y) + 1.5) / 1.5).clamp(0., 1.);
            data.extend_from_slice(&[
                slope(at(x + 1, y), at(x + N - 1, y)),
                slope(at(x, y + 1), at(x, y + N - 1)),
                (depth * 255.) as u8,
                255,
            ]);
        }
    }
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
    let mut image =
        Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::default());
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    super::mips::add(&mut image, None);
    image
}
