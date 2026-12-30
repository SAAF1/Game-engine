//! The materials and their settings. Each extends Bevy's own, so every light in the scene works.

use super::{
    Extended,
    kinds::{AllDyes, Dyes},
};
use crate::smoke::FLASHES;
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_path},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    material::AlphaMode,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureDimension, TextureFormat,
    },
    render::storage::ShaderBuffer,
    shader::{Shader, ShaderRef},
};

macro_rules! values {
    ($($(#[$doc:meta])* $name:ident = $value:literal),* $(,)?) => {
        /// The numbers that make up a man's surfaces, for all men at once. Change them while he is on screen to
        /// tune him. 0 turns an effect off, and what it cost with it.
        #[derive(Resource, Clone, Copy, Debug, PartialEq)]
        pub struct CharacterLook { $($(#[$doc])* pub $name: f32),* }

        impl Default for CharacterLook {
            fn default() -> Self {
                Self { $($name: $value),* }
            }
        }

        impl CharacterLook {
            pub const NAMES: &[&str] = &[$(stringify!($name)),*];

            /// Changes one by name. False if there is none with that name.
            pub fn set(&mut self, name: &str, value: f32) -> bool {
                match name {
                    $(stringify!($name) => self.$name = value,)*
                    _ => return false,
                }
                true
            }
        }
    };
}

values! {
    /// Depth of the repeating pores.
    pores = 0.5,
    /// Strength of skin's second, sharper shine.
    grease = 0.13,
    /// Skin's roughness, times what his own picture says.
    skin_rough = 1.0,
    /// Light that sinks into skin and comes out beside.
    sink = 1.0,
    /// How deep the iris lies behind the clear front.
    eye_depth = 1.0,
    /// The white shine along hair.
    hair_shine = 0.45,
    /// The coloured shine along hair.
    hair_glow = 0.8,
    /// Light coming through hair from behind.
    hair_through = 1.0,
    /// Depth of the threads in cloth.
    threads = 1.0,
    /// Fuzz at the edges of cloth, times what the cloth's own file says.
    fuzz = 1.0,
    /// Light through thin cloth, times what the cloth's own file says.
    thin = 1.0,
    /// How wet men are, from 0 to 1. Kept as wet as everything else in the scene.
    wet = 0.0,
}

macro_rules! shader {
    ($file:literal) => {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!($file)).with_source("embedded"))
    };
}

/// Keeps the files the others import from alive.
#[derive(Resource)]
pub struct Common(#[allow(dead_code)] [Handle<Shader>; 5]);

pub fn load_common(mut commands: Commands, server: Res<AssetServer>) {
    let files = [
        embedded_path!("common.wesl"),
        embedded_path!("dyes.wesl"),
        embedded_path!("strands.wesl"),
        embedded_path!("shine.wesl"),
        embedded_path!("ribbon.wesl"),
    ];
    commands
        .insert_resource(Common(files.map(|file| server.load(AssetPath::from_path_buf(file).with_source("embedded")))));
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Skin {
    /// x: pore tiles across the sheet. y: strength of pores. z: 1 for the full version. w: light that sinks in.
    #[uniform(100)]
    settings: Vec4,
    #[texture(101)]
    #[sampler(102)]
    pores: Handle<Image>,
    #[uniform(103)]
    pub dyes: Dyes,
    /// Of the hair that is painted on his scalp.
    #[uniform(104)]
    pub painted: Dyes,
    /// See [`FLASHES`].
    #[storage(120, read_only)]
    flashes: Handle<ShaderBuffer>,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Eye {
    /// Middle of the iris, its radius, and how deep it lies: 0 is flat.
    #[uniform(100)]
    iris: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Hair {
    /// x: 1 for the full version. y: white shine. z: coloured shine. w: light from behind.
    #[uniform(100)]
    settings: Vec4,
    #[uniform(103)]
    pub dyes: Dyes,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Strand {
    /// As for [`Hair`].
    #[uniform(100)]
    settings: Vec4,
    #[uniform(103)]
    pub dyes: Dyes,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Cloth {
    /// x: threads across the sheet. y: sheen. z: depth of the threads. w: how wet it is.
    #[uniform(100)]
    settings: Vec4,
    #[uniform(103)]
    pub dyes: Dyes,
    /// See [`FLASHES`].
    #[storage(120, read_only)]
    flashes: Handle<ShaderBuffer>,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Small {
    /// x: sheen of cloth.
    #[uniform(100)]
    settings: Vec4,
    #[uniform(103)]
    pub dyes: AllDyes,
    /// See [`FLASHES`].
    #[storage(120, read_only)]
    flashes: Handle<ShaderBuffer>,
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
    fn prepass_fragment_shader() -> ShaderRef {
        shader!("hair_depth.wesl")
    }
}
impl MaterialExtension for Strand {
    fn vertex_shader() -> ShaderRef {
        shader!("strand.wesl")
    }
    fn fragment_shader() -> ShaderRef {
        shader!("strand.wesl")
    }
    fn prepass_vertex_shader() -> ShaderRef {
        shader!("strand_depth.wesl")
    }
    fn prepass_fragment_shader() -> ShaderRef {
        shader!("strand_depth.wesl")
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Bevy leaves directions out of shadows, but a ribbon can't be drawn without them.
        if descriptor.label.as_deref().is_some_and(|name| name.contains("prepass")) {
            let mut wanted = vec![
                Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
                Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
                Mesh::ATTRIBUTE_NORMAL.at_shader_location(3),
                Mesh::ATTRIBUTE_TANGENT.at_shader_location(4),
                Mesh::ATTRIBUTE_COLOR.at_shader_location(7),
            ];
            if layout.0.contains(Mesh::ATTRIBUTE_JOINT_INDEX) {
                wanted.push(Mesh::ATTRIBUTE_JOINT_INDEX.at_shader_location(5));
                wanted.push(Mesh::ATTRIBUTE_JOINT_WEIGHT.at_shader_location(6));
            }
            descriptor.vertex.buffers = vec![layout.0.get_layout(&wanted)?];
        }
        Ok(())
    }
}
impl MaterialExtension for Cloth {
    fn fragment_shader() -> ShaderRef {
        shader!("cloth.wesl")
    }
}
impl MaterialExtension for Small {
    fn fragment_shader() -> ShaderRef {
        shader!("small.wesl")
    }
}

/// Millimetres one pore tile covers.
const PORE_TILE_MM: f32 = 14.0;

pub fn skin(
    mut base: StandardMaterial,
    sheet_mm: f32,
    pores: Handle<Image>,
    [dyes, painted]: [Dyes; 2],
    look: &CharacterLook,
    high: bool,
) -> Extended<Skin> {
    // The sheet's blue channel holds how thin he is there; the shader takes it out again.
    base.metallic = 1.0;
    // Skin reflects a little less than Bevy's 4%.
    base.reflectance = 0.42;
    base.perceptual_roughness *= look.skin_rough * (1.0 - 0.3 * look.wet);
    if high {
        // The second, sharper shine: grease. Its roughness follows the first in the shader.
        base.clearcoat = look.grease;
        base.clearcoat_perceptual_roughness = 0.3;
    }
    let settings = Vec4::new(sheet_mm / PORE_TILE_MM, look.pores, f32::from(high), look.sink);
    Extended { base, extension: Skin { settings, pores, dyes, painted, flashes: FLASHES } }
}

pub fn eye(mut base: StandardMaterial, [u, v, radius]: [f32; 3], look: &CharacterLook, high: bool) -> Extended<Eye> {
    base.reflectance = 0.45;
    Extended { base, extension: Eye { iris: Vec4::new(u, v, radius, f32::from(high) * look.eye_depth) } }
}

pub fn hair(base: StandardMaterial, dyes: Dyes, look: &CharacterLook, high: bool) -> Extended<Hair> {
    let (base, settings) = any_hair(base, look, high);
    Extended { base, extension: Hair { settings, dyes } }
}

pub fn strand(base: StandardMaterial, dyes: Dyes, look: &CharacterLook, high: bool) -> Extended<Strand> {
    let (mut base, settings) = any_hair(base, look, high);
    // Truly see-through, unlike cards: random dots would speckle. All hairs of a man look alike, so it hardly matters
    // which of them is drawn first.
    base.alpha_mode = AlphaMode::Blend;
    Extended { base, extension: Strand { settings, dyes } }
}

fn any_hair(mut base: StandardMaterial, look: &CharacterLook, high: bool) -> (StandardMaterial, Vec4) {
    // Tells Bevy that parts are cut out. Which parts, `strands.wesl` decides.
    base.alpha_mode = AlphaMode::Mask(0.5);
    base.double_sided = false;
    base.cull_mode = None;
    base.perceptual_roughness = 0.7;
    // Wet hair is darker.
    let left = 1.0 - 0.4 * look.wet;
    let color = base.base_color.to_linear();
    base.base_color = (color * left).with_alpha(color.alpha).into();
    // The shader adds hair's own shine.
    base.reflectance = 0.12;
    let settings = Vec4::new(f32::from(high), look.hair_shine, look.hair_glow, look.hair_through);
    (base, settings)
}

pub fn cloth(
    mut base: StandardMaterial,
    sheen: f32,
    threads: f32,
    thin: f32,
    dyes: Dyes,
    look: &CharacterLook,
    high: bool,
) -> Extended<Cloth> {
    base.reflectance = 0.3;
    if high {
        base.diffuse_transmission = thin * look.thin;
        base.thickness = 0.002;
    }
    let settings = Vec4::new(threads, sheen * look.fuzz, f32::from(high) * look.threads, look.wet);
    Extended { base, extension: Cloth { settings, dyes, flashes: FLASHES } }
}

/// The wet line along the lids: nothing but shine.
pub fn tears(material: &mut StandardMaterial) {
    material.alpha_mode = AlphaMode::Premultiplied;
    material.base_color = Color::linear_rgba(0.0, 0.0, 0.0, 0.0);
    material.perceptual_roughness = 0.08;
    material.reflectance = 0.5;
}

/// A whole man who is small in the picture. Without the light through his shirt he would turn grey when he walks away.
pub fn small(
    mut base: StandardMaterial,
    sheen: f32,
    thin: f32,
    dyes: AllDyes,
    look: &CharacterLook,
    high: bool,
) -> Extended<Small> {
    if high {
        base.diffuse_transmission = thin * look.thin;
        base.thickness = 0.002;
    }
    Extended {
        base,
        extension: Small { settings: Vec4::new(sheen * look.fuzz, 0.0, 0.0, 0.0), dyes, flashes: FLASHES },
    }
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
    super::mips::add(&mut image, false);
    image
}
