//! The ocean's picture: the simulation's waves, drawn, and kept out of ships.

mod aboard;
mod aboard_surface;
pub mod beads;
mod blows;
mod breaker;
mod chop;
mod corners;
mod crossed;
mod film;
mod floors;
mod grid;
mod held;
mod hulls;
mod kept;
pub mod mirror;
mod once;
mod pools;
mod ripples;
mod rise;
mod sea;
mod shore;
mod splash;
mod spouts;
mod spray;
#[cfg(test)]
mod tests;
mod view_grid;
mod wake;
mod wet;

use crate::cinema::{Air, Rain, Rainy, falls_or_drips, rings};
use crate::look::{Look, Quality};
use crate::play::Trails;
use crate::scene::{CurrentFrame, LeftOut, Origin, SceneCamera, SceneData, SceneSet, Thing, place_things, to_render};
use crate::smoke::{FLASHES, add_flashes};
use crate::surface::HowWet;
use crate::walls::{Hides, Hulls, look_out};

use bevy::{
    asset::{AssetEventSystems, AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    camera::{
        primitives::{Frustum, Sphere},
        visibility::NoFrustumCulling,
    },
    core_pipeline::prepass::NormalPrepass,
    ecs::system::NonSendMarker,
    light::NotShadowCaster,
    mesh::{MeshTag, MeshVertexBufferLayoutRef},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        render_resource::{
            AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, RenderPipelineDescriptor, ShaderType,
            SpecializedMeshPipelineError,
        },
        storage::ShaderBuffer,
    },
    shader::{ShaderDefVal, ShaderRef},
    tasks::{ComputeTaskPool, Task, block_on},
    transform::TransformSystems,
};
use breaker::Square;
use corners::{CornerTerms, Straight};
use eng_assets::MaskMesh;
use eng_core::{DVec3, Pose};
use eng_ocean::{Chop, FlatWater, GerstnerOcean, HullFloat, WaterSurface};
use grid::{Rings, View};
use hulls::{HullTerm, MAX_HULLS, Patch};
use kept::Kept;
use once::Once;
use ripples::Ripples;
use sea::{MAX_WAVES, Swell, WaveTerm};
use shore::{Floor, ShoreTerm};
use spray::{BURSTS, Bow, Burst, SprayMaterial};
use std::collections::HashMap;
use std::sync::Arc;
use view_grid::{GridTerms, Spacings, TOO_ROUGH, ViewGrid};
use wake::WakeTerm;

pub use beads::{LooseTrail, LooseWater, Newer, Noted};
pub use blows::Moments;
pub use held::{Below, Down, Loose};
pub use pools::{Pour, Poured};
pub use splash::{NoSplashes, Toss, Tossed, WholeCards};

pub struct WaterPlugin;

/// Whether the camera is in the water that the picture shows. Only kept up to date while rain falls or drips.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct EyeInWater(pub bool);

/// What happens to the open sea while the camera is in a room from where nobody can see it, see
/// [`crate::walls::Hulls::shut_in`].
#[derive(Resource, clap::ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnseenSea {
    /// It isn't drawn, once that is known.
    #[default]
    LeftOut,
    /// The same, but the first picture waits until it is known. For those that are kept.
    Waiting,
    /// It is drawn behind the walls. To measure the difference.
    Drawn,
}

/// Whether the open sea is left out of this picture.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SeaOutOfSight(pub bool);

/// In the first so many pictures the sea is drawn anyway, so that its shaders are ready when it comes into sight.
const SHADERS_READY: u32 = 60;

/// Asks for this picture's camera, so nothing is late when it turns or walks out. Only in the interior of a ship, because
/// elsewhere the sea itself can be in the room.
fn look_for_sea(
    (how, checks, work): (Res<UnseenSea>, Res<WaterChecks>, Res<SeaWork>),
    (prepared, frame, origin): (Res<Prepared>, Res<CurrentFrame>, Res<Origin>),
    cameras: Query<(&Transform, &Projection), With<SceneCamera>>,
    ships: Query<(&Thing, &Hides, &Visibility), Without<LeftOut>>,
    hulls: Option<ResMut<Hulls>>,
    mut out: ResMut<SeaOutOfSight>,
) {
    let dry = !checks.ignore_hulls && work.without & SeaPiece::Hulls.bit() == 0;
    let shut_in = match (cameras.single(), hulls) {
        (Ok((eye, Projection::Perspective(lens))), Some(mut hulls)) if dry && *how != UnseenSea::Drawn => {
            let at = eye.translation.as_dvec3() + origin.0;
            let around = |(thing, hides, shown): (&Thing, _, &Visibility)| {
                let Thing::Object(name) = thing else { return None };
                let now = frame.0.objects.iter().find(|object| object.name == *name)?.value;
                let within = prepared.hulls.iter().any(|(ship, _)| ship == name)
                    && prepared.masks.get(name)?.contains(now.point_to_local(at).as_vec3());
                (within && *shown != Visibility::Hidden)
                    .then(|| (hides, to_render(now.position, &origin), now.rotation.as_quat()))
            };
            hulls.shut_in(ships.iter().filter_map(around), &(*eye).into(), lens, *how == UnseenSea::Waiting)
        }
        _ => false,
    };
    out.set_if_neq(SeaOutOfSight(shut_in));
}

/// Waves of the open sea don't reach over land, and there is no water inside ships.
fn in_water(prepared: &Prepared, frame: &CurrentFrame, eye: DVec3) -> bool {
    let depth = prepared.floor.as_ref().map_or(f32::MAX, |(floor, _)| floor.depth(eye.x, eye.z));
    // Near land, the shore's own low waves take the place of the simulation's.
    let Vec2 { x: deep, y: shallow } = shore::parts(prepared.swell.significant);
    let open = ((depth - shallow) / (deep - shallow)).clamp(0.0, 1.0) as f64;
    if depth <= 0.0 || eye.y >= prepared.ocean.sample(eye.x, eye.z, frame.0.time).height * open {
        return false;
    }
    !prepared.masks.iter().any(|(name, mask)| {
        let ship = frame.0.objects.iter().find(|o| o.name == *name);
        ship.is_some_and(|ship| mask.contains(ship.value.point_to_local(eye).as_vec3()))
    })
}

/// Changes how water is drawn, to measure it. The defaults give the normal picture.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaterChecks {
    /// Instead of a color, each water pixel holds its distance along the view direction, for
    /// [`water_depth`]. Needs an `Hdr` camera without tone mapping, bloom or anti-aliasing.
    pub show_depth: bool,
    /// Or how far its water has moved over the picture since the last one, as a share of the picture's size. Needs
    /// Bevy's `MotionVectorPrepass`.
    pub show_motion: bool,
    /// Also draws the water inside ships.
    pub ignore_hulls: bool,
}

/// While true, no pixel of the water is left out, so it shows inside ships. Only to measure what leaving them out costs.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeepEveryPixel(pub bool);

/// The first pictures follow a ray to the sea for each pixel, only to have the spyglass's shader ready. That took 1.5 s
/// on an M1 Pro, and is what was drawn when its graphics card hung. Only to compare, see [`Unseen`] for what is done now.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RaysFirst(pub bool);

/// Changes how much work the open sea is, only to measure it. The defaults are the normal way.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeaWork {
    /// Every pixel follows its ray to the water once more, although the depth prepass already did.
    pub traced_twice: bool,
    /// The waves aren't worked out again for each picture. They stand still.
    pub frozen: bool,
    /// All waves are added up again for every point of every picture, instead of kept as [`kept`] does.
    pub added_up: bool,
    /// On the mesh, every pixel adds up all waves for its light, instead of reading them from [`view_grid`].
    pub added_up_per_pixel: bool,
    /// Every pixel of an open sea in a wind follows its ray to it, instead of only finding it on the mesh. On an M1 Pro
    /// that took 120 ms of each picture, and 250 ms through a spyglass in a storm.
    pub rays: bool,
    /// Where the prepass isn't right to a hair, rays aren't followed once more.
    pub without_second_look: bool,
    /// On the mesh, triangles give the water its color, instead of one look at what the depth prepass found, see [`once`].
    /// Many are about a pixel big, so most pixels are then worked out several times.
    pub color_on_mesh: bool,
    /// Where something fixed stands in the sea and makes a shore, the coarse mesh is drawn, with a finer patch around
    /// each ship. Every corner adds up all waves, and all of the sea is worked out as if the ground could show through.
    pub coarse_shore: bool,
    /// Every pixel near a wake looks at the whole of it, instead of only at the pieces that matter there.
    pub whole_wakes: bool,
    /// The triangles of the mesh go around in whole rings, instead of in strips of [`grid::STRIP`].
    pub whole_rings: bool,
    /// Where the ground shows through the water, the mesh is drawn in the depth pass too, which leaves out all of it.
    pub beach_twice: bool,
    /// Points beyond [`view_grid`]'s nearest part are as close together in a wide view as through a spyglass.
    pub fine_points: bool,
    /// Every corner of the mesh looks for shallow water around it, instead of only those near some.
    pub shore_everywhere: bool,
    /// What isn't worked out for the water's pixels, as bits of [`SeaPiece`].
    pub without: u32,
}

/// What makes up the color of a pixel of water, to measure each by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeaPiece {
    /// Whether it lies inside a ship, and how far the next hull is.
    Hulls,
    /// What ships leave behind.
    Wakes,
    /// Small waves and streaks from pictures.
    Ripples,
    /// Gusts and ragged foam along hulls.
    Noise,
    Foam,
    /// The ships mirrored in it.
    Mirror,
    /// Sunlight through the tops of waves.
    Shine,
    /// Shadows on the water.
    Shadows,
    /// The sky mirrored in it.
    Sky,
    /// All light, also [`Self::Sky`] and [`Self::Shadows`].
    Light,
    Shore,
    /// Bevy's fog and whatever else comes after light.
    Air,
    /// Everything: one color.
    Color,
    /// Its place in the depth prepass, only on [`corners`]' mesh.
    Depth,
    /// Torn lace behind crests and grey streaks along the wind. Without them all foam of the open sea is of one age.
    Ages,
    /// The shortest ripples, only near the eye.
    Finest,
    /// Water at a shore that is too deep for the ground to show is colored by [`once`] too. Without it all of that water
    /// is drawn over the ground, with triangles.
    DeepShore,
    /// Waves of the shore's own are worked out only as far as they matter, and not twice for a pixel.
    SwashOnce,
    /// Near the camera only water where a wave falls over just now is drawn over the ground, if the ground doesn't show.
    CalmNear,
    /// How the shore's own waves slope where the ground shows through, from the pixels beside each one. Without it two more
    /// places are worked out for each pixel.
    BeachSlopes,
    /// The pixels of water that is drawn over the ground. Its triangles are still worked out.
    BeachPixels,
    /// Like [`Self::Color`], but only the open sea where [`once`] colors it.
    OpenColor,
    /// The water with waves of the shore's own, only on [`corners`]' mesh.
    Beach,
    /// The sun in single points, and all of its path on far water.
    Glints,
}

impl SeaPiece {
    pub const fn bit(self) -> u32 {
        1 << self as u32
    }

    /// Their names in the shader. `None` for what Bevy's own shader does.
    const NAMES: [(Self, &str); 14] = [
        (Self::Hulls, "SEA_NO_HULLS"),
        (Self::Wakes, "SEA_NO_WAKES"),
        (Self::Ripples, "SEA_NO_RIPPLES"),
        (Self::Noise, "SEA_NO_NOISE"),
        (Self::Foam, "SEA_NO_FOAM"),
        (Self::Ages, "SEA_NO_AGES"),
        (Self::Mirror, "SEA_NO_MIRROR"),
        (Self::Shine, "SEA_NO_SHINE"),
        (Self::Shadows, "SEA_NO_SHADOWS"),
        (Self::Light, "SEA_NO_LIGHT"),
        (Self::Shore, "SEA_NO_SHORE"),
        (Self::Color, "SEA_FLAT"),
        (Self::Finest, "SEA_NO_FINEST"),
        (Self::Glints, "SEA_NO_GLINTS"),
    ];
    /// The same for the mesh's corners.
    const CORNERS: [(Self, &str); 7] = [
        (Self::Depth, "SEA_NO_DEPTH"),
        (Self::Beach, "SEA_NO_BEACH"),
        (Self::DeepShore, "SEA_BEACH_OVER"),
        (Self::SwashOnce, "SEA_SWASH_AGAIN"),
        (Self::CalmNear, "SEA_NEAR_OVER"),
        (Self::BeachSlopes, "SEA_SLOPES_AGAIN"),
        (Self::BeachPixels, "SEA_BEACH_UNSEEN"),
    ];
    /// Bevy's names for what only its own shader does.
    const BEVYS: [(Self, &str); 2] = [(Self::Sky, "ENVIRONMENT_MAP"), (Self::Air, "DISTANCE_FOG")];
}

/// What is drawn over other things. Each is a mesh of its own.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    /// Water that runs down planks outside, near the sea.
    Film,
    /// Water that came aboard. Whatever draws it carries this, so that its cost can be measured.
    Aboard,
    Spray,
}

/// Reads one `[red, green, blue, alpha]` pixel of a [`WaterChecks::show_depth`] picture: metres from
/// the camera, measured along the view direction. `None` if it isn't water.
pub fn water_depth([coarse, middle, fine, marker]: [f32; 4]) -> Option<f64> {
    // Half floats only hold 11 bits, so the distance is split over three of them.
    (marker == WATER_MARKER).then(|| (coarse as f64 + (middle as f64 + fine as f64) / 32.0) * 32.0)
}

/// An alpha value nothing else ever writes. The same number is in the shader.
const WATER_MARKER: f32 = 100.0;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
#[bind_group_data(WaterKey)]
struct WaterMaterial {
    /// See [`KeepEveryPixel`].
    keep_every_pixel: bool,
    /// See [`SeaWork`].
    traced_twice: bool,
    added_up_per_pixel: bool,
    without_second_look: bool,
    without: u32,
    corners: bool,
    /// See [`once`]. Of the two parts, this one is only drawn into the depth prepass, except where the ground shows
    /// through.
    only_depth: bool,
    /// And this one only after it.
    from_depth: bool,
    /// Of those, the one for water with waves of the shore's own.
    ashore: bool,
    #[uniform(0)]
    sea: SeaTerms,
    /// Every ship's interior, see [`hulls`].
    #[storage(1, read_only)]
    interiors: Handle<ShaderBuffer>,
    /// Ships drawn upside down, see [`mirror`].
    #[texture(2)]
    #[sampler(3)]
    mirror: Handle<Image>,
    /// Slopes of the ripples of a wind's sea, see [`ripples`].
    #[texture(4)]
    #[sampler(5)]
    ripples_0: Handle<Image>,
    #[texture(6)]
    ripples_1: Handle<Image>,
    #[texture(7)]
    ripples_2: Handle<Image>,
    #[texture(8)]
    ripples_3: Handle<Image>,
    /// Where foam gathers.
    #[texture(12)]
    streaks: Handle<Image>,
    /// See [`chop`].
    #[texture(13, dimension = "2d_array")]
    #[sampler(14)]
    shape: Handle<Image>,
    /// The pattern of foam, see [`ripples::lace`].
    #[texture(17)]
    lace: Handle<Image>,
    /// A wind's sea, worked out for this view, see [`view_grid`].
    #[uniform(9)]
    grid: GridTerms,
    #[storage(10, read_only)]
    points: Handle<ShaderBuffer>,
    #[storage(11, read_only)]
    climbs: Handle<ShaderBuffer>,
    #[storage(16, read_only)]
    motions: Handle<ShaderBuffer>,
    /// See [`FLASHES`].
    #[storage(120, read_only)]
    flashes: Handle<ShaderBuffer>,
}

/// Whether the water reflects ships. Off by default; `--mirror` of `cargo xtask shot` and `view` turns it on.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct WaterMirror(pub bool);

/// The mirror's picture, half as wide and high as the camera's, or tiny while there is no mirror.
#[derive(Resource)]
pub(crate) struct MirrorImage(pub(crate) Handle<Image>);

fn mirror_image(size: UVec2) -> Image {
    let half = (size / 2).max(UVec2::ONE);
    let mut image = Image::new_target_texture(half.x, half.y, mirror::MIRROR_FORMAT, None);
    image.sampler = bevy::image::ImageSampler::linear();
    // The tests read it back.
    #[cfg(test)]
    {
        image.texture_descriptor.usage |= bevy::render::render_resource::TextureUsages::COPY_SRC;
    }
    image
}

fn fit_mirror(
    camera: Query<&Camera, With<SceneCamera>>,
    mirror: Option<Res<MirrorImage>>,
    on: Res<WaterMirror>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(mirror), Some(size)) = (mirror, camera.iter().next().and_then(|c| c.physical_target_size())) else {
        return;
    };
    let wanted = mirror_image(if on.0 { size } else { UVec2::splat(2) });
    if images.get(&mirror.0).is_some_and(|image| image.size() != wanted.size()) {
        let _ = images.insert(&mirror.0, wanted);
    }
}

/// Chooses between versions of the shader.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct WaterKey {
    /// See [`SeaPiece`].
    without: u32,
    /// Without `discard`.
    keep_every_pixel: bool,
    traced_twice: bool,
    without_second_look: bool,
    /// Each pixel follows its own ray to the water, as through a spyglass. A normal lens doesn't pay for it.
    traced: bool,
    /// Pixels read the water from [`view_grid`].
    grid: bool,
    /// So do the mesh's corners, see [`corners`].
    corners: bool,
    /// Water has its color from what the depth prepass found, see [`once`].
    from_depth: bool,
    ashore: bool,
    /// Only where there is a shore is water see-through.
    shore: bool,
    /// Everything else is already drawn.
    only_shore: bool,
}

impl From<&WaterMaterial> for WaterKey {
    fn from(material: &WaterMaterial) -> Self {
        Self {
            without: material.without,
            keep_every_pixel: material.keep_every_pixel,
            traced_twice: material.traced_twice,
            without_second_look: material.without_second_look,
            traced: material.sea.pixel > 0.0,
            grid: material.grid.exists() && !material.added_up_per_pixel,
            corners: material.corners && !material.from_depth,
            from_depth: material.from_depth,
            ashore: material.ashore,
            // Blending would mix up what the checks measure.
            shore: material.sea.shore.exists() && material.sea.show_depth == 0 && !material.from_depth,
            only_shore: material.sea.shore.exists() && material.only_depth && !material.from_depth,
        }
    }
}

#[derive(ShaderType, Clone)]
struct SeaTerms {
    waves: [WaveTerm; MAX_WAVES],
    hulls: [HullTerm; MAX_HULLS],
    patches: [Patch; MAX_HULLS],
    rings: Rings,
    /// Where each tile of ripples lies, see [`ripples::Ripples::places`].
    tiles: [Vec4; 5],
    /// World position of the render origin, wrapped so the foam pattern stays exact.
    noise_origin: Vec2,
    /// Bevy's height of the sea's middle level.
    level: f32,
    /// See [`Swell`]: where the real waves end, then the distant ones, then the ripples.
    real_end: u32,
    distant_end: u32,
    ripple_end: u32,
    hull_count: u32,
    patch_count: u32,
    wake_count: u32,
    show_depth: u32,
    show_mirror: u32,
    roughness: f32,
    whitecaps: f32,
    time: f32,
    /// See `drops.wesl`.
    rain: f32,
    steepest: f32,
    /// 0 without [`Swell::ripples`]. A light wind has them, but no waves that move ships. 2 also draws the finest near the eye.
    windy: u32,
    /// Turns metres into points on the foam pattern's larger copy, row by row, see [`foam_grid`].
    foam_grid: Vec4,
    /// Of the nearest ships whose wakes are in view. Not in the order of the patches.
    wakes: [WakeTerm; MAX_HULLS],
    shore: ShoreTerm,
    bursts: [Burst; BURSTS],
    bows: [Bow; MAX_HULLS],
    /// The camera, for spray around it.
    eye: Vec3,
    /// How steep long waves and chop are together, at most.
    steep_shape: f32,
    /// For [`Traced`] water, see [`Swell`]. `pixel` is the angle one covers, or 0 if the water isn't traced.
    top: f32,
    pixel: f32,
    /// Standard deviation of how much the chop squeezes the water, which decides with the long waves where
    /// crests break. Shorter waves change so fast that foam would flicker.
    bunching: f32,
    /// Metres per second.
    wind: f32,
    /// Up to where the two tiles of chop have a shape, in metres. Further out it would be less than a pixel.
    chop_ends: Vec2,
    mark_count: u32,
    /// Seconds since the last picture, for motion vectors.
    since: f32,
    /// What fell into the sea lately. Has to start at a multiple of 16 bytes.
    marks: [splash::Mark; splash::MARKS],
    /// The real waves' phases when the last picture was drawn, for motion vectors.
    phases_before: [Vec4; MAX_WAVES / 4],
    air: Air,
}

impl Material for WaterMaterial {
    fn vertex_shader() -> ShaderRef {
        shader()
    }
    fn fragment_shader() -> ShaderRef {
        shader()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        shader()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        // Tells Bevy that the shader leaves pixels out. The number isn't used.
        // What the depth prepass found has to be there before see-through water is drawn over it.
        if self.keep_every_pixel || self.from_depth { AlphaMode::Opaque } else { AlphaMode::Mask(0.5) }
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.keep_every_pixel
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("KEEP_EVERY_PIXEL".into());
        }
        if key.bind_group_data.traced_twice
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("TRACED_TWICE".into());
        }
        if key.bind_group_data.without_second_look
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("WITHOUT_SECOND_LOOK".into());
        }
        // The ground shows through nothing there. A card keeps room for the longest way through a shader, also where it
        // takes a short one.
        if !key.bind_group_data.shore
            && !key.bind_group_data.ashore
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("SEA_NO_SHORE".into());
        }
        let without = key.bind_group_data.without;
        if let Some(fragment) = descriptor.fragment.as_mut().filter(|_| without != 0) {
            let gone = |piece: SeaPiece| without & piece.bit() != 0;
            fragment
                .shader_defs
                .extend(SeaPiece::NAMES.iter().filter(|(p, _)| gone(*p)).map(|(_, name)| (*name).into()));
            for (_, name) in SeaPiece::BEVYS.iter().filter(|(p, _)| gone(*p)) {
                fragment.shader_defs.retain(|def| *def != ShaderDefVal::from(*name));
            }
        }
        let gone = SeaPiece::CORNERS.iter().filter(|(piece, _)| without & piece.bit() != 0);
        for (_, name) in gone {
            descriptor.vertex.shader_defs.push((*name).into());
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.push((*name).into());
            }
        }
        // The surface can be seen from below too.
        descriptor.primitive.cull_mode = None;
        // Shallow water lets the ground shine through. Bevy draws materials with holes after all solid ones, so
        // the ground is already there.
        if key.bind_group_data.shore
            && let Some(Some(target)) = descriptor.fragment.as_mut().and_then(|f| f.targets.first_mut())
            && !descriptor.label.as_ref().is_some_and(|label| label.contains("prepass"))
        {
            // Alpha above 1 tells smoothing over frames to keep less history, because ripples run across the water.
            // Adding it up gives solid water 2, like `fragment` writes without blending.
            let alpha = BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            };
            target.blend = Some(BlendState { alpha, ..BlendState::PREMULTIPLIED_ALPHA_BLENDING });
        }
        let WaterKey { traced, grid, corners, from_depth, ashore, only_shore, .. } = key.bind_group_data;
        let colored = !descriptor.label.as_ref().is_some_and(|label| label.contains("prepass"));
        let flat = from_depth && !ashore && without & SeaPiece::OpenColor.bit() != 0;
        if let Some(fragment) = descriptor.fragment.as_mut().filter(|_| colored && flat) {
            fragment.shader_defs.push("SEA_FLAT".into());
        }
        if from_depth && colored {
            once::over_everything(descriptor);
        }
        let ways = [
            ("TRACED", traced && !from_depth),
            ("GRID", grid),
            ("CORNERS", corners),
            ("FROM_DEPTH", from_depth),
            ("FROM_DEPTH_ASHORE", ashore),
            ("ONLY_SHORE", only_shore && colored),
        ];
        for (name, _) in ways.iter().filter(|(_, wanted)| *wanted) {
            descriptor.vertex.shader_defs.push((*name).into());
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.push((*name).into());
            }
        }
        Ok(())
    }
}

fn shader() -> ShaderRef {
    ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("water.wesl")).with_source("embedded"))
}

/// The sea is number 0, the patches count from 1, and [`breaker`] has numbers of its own. The shader reads the number from the `MeshTag`.
#[derive(Component)]
struct Water(u32);

type Surface = (
    Entity,
    &'static Water,
    Option<&'static Square>,
    &'static mut Visibility,
    &'static mut MeshMaterial3d<WaterMaterial>,
    &'static mut Mesh3d,
);

/// The meshes that the open sea can use.
#[derive(Resource)]
struct SeaMeshes {
    /// See [`Rings`]. Also a ball around the eye for traced water.
    rings: Handle<Mesh>,
    /// For [`corners`], by how many rings and spokes they have, and how wide the strips are. The one used last comes
    /// last.
    corners: Vec<((UVec2, u32), Handle<Mesh>)>,
}

/// Meshes that aren't used now are kept up to this many corners in all, at 48 bytes each. A new one takes a moment.
const CORNERS_KEPT: u32 = 6_000_000;

impl SeaMeshes {
    /// One with at least this many rings and spokes. They grow in steps, so that new ones are rare.
    fn corners(&mut self, terms: &CornerTerms, strip: u32, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        let size = UVec2::new(terms.rings, terms.spokes).map(|n| 1.2f32.powf((n as f32).log(1.2).ceil()).ceil() as u32);
        let used = match self.corners.iter().position(|(other, _)| *other == (size, strip)) {
            Some(place) => self.corners.remove(place),
            None => ((size, strip), meshes.add(grid::corner_mesh(size.x, size.y, strip))),
        };
        while self.corners.iter().map(|((size, _), _)| size.element_product()).sum::<u32>() > CORNERS_KEPT {
            self.corners.remove(0);
        }
        self.corners.push(used.clone());
        used.1
    }
}

/// What stays the same while a scene plays.
#[derive(Resource)]
struct Prepared {
    swell: Swell,
    spacings: Spacings,
    straight: Straight,
    /// See [`grid::radii`].
    radii: [Vec4; grid::RINGS / 4],
    /// Interiors by object name.
    hulls: Vec<(String, HullTerm)>,
    /// Lowest and highest corner of everything that floats, by object name.
    floating: Vec<(String, [Vec3; 2])>,
    /// Where the water touches each of them, see [`film`].
    sides: HashMap<String, film::Sides>,
    /// Interiors as the models have them, by object name.
    masks: HashMap<String, MaskMesh>,
    /// The simulation's sea.
    ocean: Box<dyn WaterSurface>,
    /// The same sea for looks at other moments than the picture's. It only remembers the last moment it worked out.
    past: Box<dyn WaterSurface>,
    /// The sea floor and where it starts in the buffer.
    floor: Option<(Floor, u32)>,
    /// Names of everything that makes up the ground, if there is a shore.
    ground: Vec<(String, Pose)>,
}

/// Every ship's interior, see [`hulls`].
#[derive(Resource)]
struct Interiors(Handle<ShaderBuffer>);

impl Prepared {
    /// Every ship with an interior, where it is now.
    fn hulls_now(&self, frame: &eng_sim::Frame, origin: &Origin) -> Vec<HullTerm> {
        let place = |(name, hull): &(String, HullTerm)| {
            let object = frame.objects.iter().find(|o| o.name == *name)?;
            let inverse = object.value.rotation.inverse();
            let offset = inverse * (origin.0 - object.value.position);
            let ship_from_render = Mat4::from_rotation_translation(inverse.as_quat(), offset.as_vec3());
            let mut hull = *hull;
            hull.ship_from_render = ship_from_render;
            Some(hull)
        };
        self.hulls.iter().filter_map(place).collect()
    }
}

/// Corners of a hull known only by its float columns, which are upright boxes of unknown width.
fn column_bounds(float: &HullFloat) -> Option<[Vec3; 2]> {
    let ends: Vec<Vec3> = (float.columns.iter())
        .flat_map(|c| {
            let reach = DVec3::new(c.area.sqrt() / 2.0, 0.0, c.area.sqrt() / 2.0);
            [c.bottom - reach, c.bottom + reach + DVec3::Y * c.height]
        })
        .map(|end| end.as_vec3())
        .collect();
    hulls::bounds(&ends).map(|(low, high)| [low, high])
}

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        bevy::shader::load_shader_library!(app, "breaker.wesl");
        bevy::shader::load_shader_library!(app, "rise.wesl");
        bevy::shader::load_shader_library!(app, "swash.wesl");
        bevy::shader::load_shader_library!(app, "lamplight.wesl");
        crate::character::load_lamps(app);
        embedded_asset!(app, "water.wesl");
        crate::drops::add(app);
        add_flashes(app);
        app.add_plugins((MaterialPlugin::<WaterMaterial>::default(), MaterialPlugin::<SprayMaterial>::default()))
            .init_resource::<film::Bursts>()
            .init_resource::<WaterChecks>()
            .init_resource::<KeepEveryPixel>()
            .init_resource::<RaysFirst>()
            .init_resource::<SeaWork>()
            .init_resource::<SeaDrawn>()
            .init_resource::<EyeInWater>()
            .init_resource::<UnseenSea>()
            .init_resource::<SeaOutOfSight>()
            .init_resource::<WaterMirror>()
            .init_resource::<Trails>()
            .add_plugins((
                mirror::MirrorPlugin,
                once::OncePlugin,
                film::FilmPlugin,
                splash::SplashPlugin,
                wet::WetPlugin,
                view_grid::ViewGridPlugin,
            ))
            .add_systems(Update, fit_mirror)
            .add_systems(Startup, spawn.run_if(resource_exists::<SceneData>))
            .init_resource::<SmallWaves>()
            .add_systems(PostUpdate, show_small_waves.after(TransformSystems::Propagate).before(AssetEventSystems))
            .add_systems(
                Update,
                update
                    .after(film::Soak)
                    .after(splash::Throw)
                    .in_set(aboard_surface::Refreshed)
                    .in_set(SceneSet::Draw)
                    .run_if(resource_exists::<Prepared>),
            )
            .add_systems(
                Update,
                look_for_sea
                    .after(place_things)
                    .after(look_out)
                    .before(update)
                    .in_set(SceneSet::Draw)
                    .run_if(resource_exists::<Prepared>),
            )
            .add_systems(Update, rise::stand.after(update).in_set(SceneSet::Draw).run_if(resource_exists::<Prepared>));
    }
}

fn spawn(
    mut commands: Commands,
    data: Res<SceneData>,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut materials, mut wets): (ResMut<Assets<WaterMaterial>>, ResMut<Assets<wet::WetMaterial>>),
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut images: ResMut<Assets<Image>>,
    mut sprays: ResMut<Assets<SprayMaterial>>,
) {
    let Some(sea) = &data.sea else { return };
    let mut interiors = Vec::new();
    let mut hulls = Vec::new();
    let mut floating = Vec::new();
    let mut sides = HashMap::new();
    for object in &data.scenario.objects {
        let model = data.models.get(&object.name);
        let mask = model.and_then(|m| m.interior_mask.as_ref());
        let float = object.float.as_ref().or(model.and_then(|m| m.float.as_ref()));
        let corners = mask.and_then(|m| hulls::bounds(&m.vertices)).map(|(low, high)| [low, high]);
        if let Some(corners) = corners.or(float.and_then(column_bounds)).filter(|c| c.iter().all(|c| c.is_finite())) {
            floating.push((object.name.clone(), corners));
            let waterline = float.and_then(|f| f.waterline(object.body.mass)).map(|y| y as f32);
            let waterline = waterline.unwrap_or((corners[0].y + corners[1].y) / 2.0);
            let outline = mask.map(|m| hulls::outline(m, waterline)).unwrap_or_default();
            sides.insert(object.name.clone(), film::sides(&outline, waterline, corners));
        }
        let Some(mask) = mask else { continue };
        let waterline = float.and_then(|f| f.waterline(object.body.mass)).map(|y| y as f32);
        match hulls::pack(mask, waterline, &mut interiors) {
            Ok(hull) => {
                let wrong = hulls::parts_facing_wrong(mask);
                if wrong > 0 {
                    warn!(
                        "water may show inside `{}`: {wrong} part(s) of its interior mask face the other way",
                        object.name
                    );
                }
                hulls.push((object.name.clone(), hull));
            }
            Err(problem) => {
                error!("water will show inside `{}`, its interior mask is unusable: {problem}", object.name)
            }
        }
    }
    let swell = Swell::new(sea);
    let floor = Floor::new(&data).map(|floor| {
        let first = interiors.len() as u32;
        interiors.extend(floor.packed());
        interiors.extend(floor.far_from(shore::parts(swell.significant).x));
        (floor, first)
    });
    if interiors.is_empty() {
        interiors.push(Vec4::ZERO); // The GPU refuses an empty buffer.
    }
    let ocean = || -> Box<dyn WaterSurface> {
        match GerstnerOcean::new(sea.clone()) {
            Ok(ocean) => Box::new(ocean),
            Err(_) => Box::new(FlatWater::default()),
        }
    };
    let masks =
        (data.models.iter()).filter_map(|(name, model)| Some((name.clone(), model.interior_mask.clone()?))).collect();
    let prepared = Prepared {
        masks,
        straight: Straight::new(&*ocean()),
        radii: grid::radii(&swell),
        spacings: Spacings::new(&swell),
        swell,
        hulls,
        floating,
        sides,
        ocean: ocean(),
        past: ocean(),
        ground: if floor.is_some() { shore::ground(&data) } else { Vec::new() },
        floor,
    };
    let view = View::new(&Transform::default(), &Projection::default(), 0.0);
    let ripples = prepared.swell.ripples.as_ref().zip(prepared.swell.chop.as_ref());
    let mut tiles = ripples.map(|(ripples, chop)| ripples.images(chop)).unwrap_or_default().into_iter();
    let shape = images.add(chop::shape_image(prepared.swell.chop.as_deref()));
    let lace = images.add(ripples::lace());
    let [ripples_0, ripples_1, ripples_2, ripples_3, streaks] =
        std::array::from_fn(|_| images.add(tiles.next().unwrap_or_else(ripples::no_image)));
    let mirror = images.add(mirror_image(UVec2::splat(2)));
    commands.insert_resource(MirrorImage(mirror.clone()));
    if prepared.swell.ripples.is_some() && GridTerms::too_rough(&prepared.swell, &prepared.spacings) > TOO_ROUGH {
        warn!("this sea is so rough that far water may be more than a pixel off through a strong spyglass");
    }
    commands.insert_resource(Kept::new(&prepared.swell));
    let view_grid = ViewGrid::new(prepared.swell.ripples.is_some(), &mut buffers);
    let interiors = buffers.add(ShaderBuffer::new(interiors, RenderAssetUsages::RENDER_WORLD));
    commands.insert_resource(Interiors(interiors.clone()));
    if prepared.floor.is_some() {
        commands.insert_resource(wet::Shore::new(&mut wets, interiors.clone()));
    }
    let material = materials.add(WaterMaterial {
        grid: view_grid.place,
        points: view_grid.points.clone(),
        climbs: view_grid.climbs.clone(),
        motions: view_grid.motions.clone(),
        flashes: FLASHES,
        keep_every_pixel: false,
        traced_twice: false,
        without_second_look: false,
        without: 0,
        corners: false,
        only_depth: false,
        from_depth: false,
        ashore: false,
        added_up_per_pixel: false,
        mirror,
        ripples_0,
        ripples_1,
        ripples_2,
        ripples_3,
        streaks,
        shape,
        lace: lace.clone(),
        interiors: interiors.clone(),
        sea: sea_terms(
            &prepared,
            &CurrentFrame::default(),
            &Origin::default(),
            0.0,
            &Trails::default(),
            WaterChecks::default(),
            &view,
            None,
        ),
    });
    let sea = materials.get(&material).expect("just added").sea.clone();
    commands.spawn(spray::spray(&mut meshes, &mut sprays, sea, interiors, lace));
    let (sea, patch) = (meshes.add(grid::sea_mesh()), meshes.add(grid::patch_mesh()));
    let through_spyglass = materials.get(&material).expect("just added").clone();
    for ashore in [false, true].into_iter().take(1 + prepared.floor.is_some() as usize) {
        let seen = WaterMaterial { from_depth: true, ashore, ..through_spyglass.clone() };
        once::spawn(&mut commands, &mut meshes, materials.add(seen), ashore);
    }
    commands.spawn((
        Unseen,
        MeshTag::new(UNSEEN),
        Mesh3d(meshes.add(grid::one_triangle())),
        MeshMaterial3d(materials.add(through_spyglass)),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
    ));
    commands.insert_resource(SeaMeshes { rings: sea.clone(), corners: default() });
    for number in 0..=prepared.floating.len().min(MAX_HULLS) as u32 {
        commands.spawn((
            Water(number),
            MeshTag::new(number),
            Mesh3d(if number == 0 { sea.clone() } else { patch.clone() }),
            MeshMaterial3d(material.clone()),
            // The shader moves the mesh, so Bevy can't know where it is.
            NoFrustumCulling,
            NotShadowCaster,
        ));
    }
    let breaking = prepared.floor.as_ref().map(|(floor, _)| {
        let height = prepared.swell.significant;
        Square::all(floor, shore::parts(height).y, 0.2 * height)
    });
    let square = meshes.add(grid::square_mesh());
    for one in breaking.into_iter().flatten() {
        commands.spawn((
            (Water(one.tag()), one, Visibility::Hidden),
            MeshTag::new(one.tag()),
            Mesh3d(square.clone()),
            MeshMaterial3d(material.clone()),
            NoFrustumCulling,
            NotShadowCaster,
        ));
    }
    commands.insert_resource(view_grid);
    commands.insert_resource(prepared);
}

/// The foam pattern repeats after this many metres. The same number is in the shader.
const NOISE_PERIOD: f64 = 1024.0;

/// The foam pattern's larger copy lies crosswise and four times as large as the small one, 8 m wide. A wind blowing
/// toward `heading` draws it out into streaks.
fn foam_grid(heading: Option<f64>) -> Vec4 {
    let Some((sin, cos)) = heading.map(f64::sin_cos) else {
        return Vec4::new(0.0, 0.125, 0.125, 0.0);
    };
    const WIDE: f64 = 5.0;
    const LONG: f64 = 20.0;
    // Repeats with the noise, or it would jump where the origin's place starts again at 0.
    let whole = |per_metre: f64| ((per_metre * NOISE_PERIOD).round() / NOISE_PERIOD) as f32;
    Vec4::new(whole(cos / WIDE), whole(sin / WIDE), whole(sin / LONG), whole(-cos / LONG))
}

/// In how many pictures at the start [`Unseen`] exists.
pub(crate) const SPYGLASS_FIRST: u32 = 10;

/// How the latest picture's sea is drawn, in words. Speeds only compare between seas that are drawn alike.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct SeaDrawn(pub &'static str);

/// What [`update`] remembers from one picture to the next.
#[derive(Default)]
struct Drawn {
    pictures: u32,
    since_start: u32,
    /// Pictures with the sea in them, and the quality it had in them, which changes its shaders.
    ready: (u32, Quality),
    /// The simulated time that the ripples were worked out for.
    ripples_at: Option<f64>,
}

/// Lets Bevy see that the camera and the water are never the same entity.
type CameraOnly = (With<SceneCamera>, Without<Water>);

/// A triangle outside of every picture, drawn with the spyglass's shader. So that is ready before anyone zooms in.
#[derive(Component)]
struct Unseen;
/// The shader knows it by this number.
const UNSEEN: u32 = u32::MAX;

type UnseenOnly = (With<Unseen>, Without<once::WholePicture>, Without<Water>);
type ToUnseen = (&'static mut Visibility, &'static MeshMaterial3d<WaterMaterial>);

type Weather<'w> = (Option<Res<'w, Rain>>, Option<Res<'w, HowWet>>);

#[allow(clippy::too_many_arguments)]
fn update(
    (prepared, mut drawn): (Res<Prepared>, Local<Drawn>),
    frame: Res<CurrentFrame>,
    (origin, trails): (Res<Origin>, Res<Trails>),
    ((rain, wet), rainy, mut eye_in_water): (Weather, Query<&Rainy>, ResMut<EyeInWater>),
    (checks, mirror, look): (Res<WaterChecks>, Res<WaterMirror>, Option<Res<Look>>),
    (keep_every_pixel, work, rays_first): (Res<KeepEveryPixel>, Res<SeaWork>, Res<RaysFirst>),
    (unseen_sea, mut out_of_sight): (Res<UnseenSea>, ResMut<SeaOutOfSight>),
    camera: Query<(&Transform, &Projection, &Camera, Has<NormalPrepass>, &Msaa), CameraOnly>,
    (mut water, mut whole, mut unseen): (
        Query<Surface>,
        Query<once::Whole, once::WholeOnly>,
        Query<ToUnseen, UnseenOnly>,
    ),
    mut once: ResMut<Once>,
    (mut materials, mut small_waves): (ResMut<Assets<WaterMaterial>>, ResMut<SmallWaves>),
    (mut view_grid, mut kept, mut sprays): (ResMut<ViewGrid>, ResMut<Kept>, ResMut<Assets<SprayMaterial>>),
    (bursts, marks, air, off): (Res<film::Bursts>, Res<splash::Marks>, Res<Air>, Res<NoSplashes>),
    (mut sea_meshes, mut meshes, mut told): (ResMut<SeaMeshes>, ResMut<Assets<Mesh>>, ResMut<SeaDrawn>),
    mut last: Local<Option<f64>>,
) {
    let _time = crate::stats::time(2);
    let before = last.replace(frame.0.time).unwrap_or(frame.0.time);
    let Some((place, lens, camera, knows_water, msaa)) = camera.iter().next() else { return };
    let mut view = View::new(place, lens, to_render(DVec3::ZERO, &origin).y);
    let frustum = lens.compute_frustum(&GlobalTransform::from(*place));
    let mut terms = sea_terms(&prepared, &frame, &origin, before, &trails, *checks, &view, Some(&frustum));
    let shore_in_view = terms.shore.in_view(view.sea_level, &frustum);
    if shore_in_view {
        view.shore_waves = terms.shore.highest();
    }
    if work.whole_wakes {
        terms.wakes.iter_mut().for_each(WakeTerm::forget_order);
    }
    let windy = prepared.swell.ripples.is_some();
    // The points don't know the shore's waves, so no ray finds those. The mesh of `corners` adds them.
    let open = windy && prepared.floor.is_none();
    let fine = open || (windy && !work.coarse_shore);
    let traced = if fine { open && work.rays } else { terms.pixel > 0.0 };
    // The sky's light arrives after a few pictures and needs another version of the spyglass's shader. A wind's sea
    // doesn't use that shader, except to compare.
    let rays_wanted = (!fine && prepared.swell.traceable) || (open && (work.rays || rays_first.0));
    let early = drawn.pictures < SPYGLASS_FIRST && rays_wanted;
    drawn.pictures += early as u32;
    let first = early && rays_first.0;
    terms.pixel = if traced || first { view.pixel } else { 0.0 };
    let meshed = !(open && work.rays);
    let cornered = fine && terms.pixel == 0.0 && !work.added_up_per_pixel;
    // The prepass of the normals says what is water. Whatever asks for it here asks for the depth too.
    let once_each =
        knows_water && *msaa == Msaa::Off && !work.color_on_mesh && work.without & SeaPiece::Depth.bit() == 0;
    let from_depth = once_each && fine && !work.added_up_per_pixel && !work.rays && (cornered || first);
    let kind = match () {
        _ if first => told.0,
        _ if terms.pixel > 0.0 => "a ray for each pixel",
        _ if from_depth => "a mesh of points worked out for each picture, colored once for each pixel",
        _ if cornered => "a mesh of points worked out for each picture",
        _ if prepared.floor.is_some() => "the coarse mesh, because something fixed stands in it and makes a shore",
        _ => "the coarse mesh",
    };
    if told.0 != kind {
        info!("the sea is drawn as: {kind}");
        told.0 = kind;
    }
    let missed = view_grid.missed();
    if missed || work.added_up {
        kept.forget();
    }
    let quality = look.map(|look| look.quality).unwrap_or_default();
    if drawn.ready.1 != quality {
        drawn.ready = (0, quality);
    }
    if early || (drawn.ready.0 < SHADERS_READY && *unseen_sea != UnseenSea::Waiting) {
        out_of_sight.set_if_neq(SeaOutOfSight(false));
    }
    let out_of_sight = out_of_sight.0;
    if out_of_sight {
        // The next plan would build on one that never was.
        kept.forget();
    } else {
        drawn.ready.0 = drawn.ready.0.saturating_add(1);
    }
    // Rays and the mesh need different things from it, in the same buffers.
    let there = !missed && view_grid.is_for(terms.pixel > 0.0, cornered);
    view_grid.traced = terms.pixel > 0.0;
    view_grid.worked_out = out_of_sight || !windy || (work.frozen && there) || (work.added_up_per_pixel && meshed);
    if !view_grid.worked_out {
        let lines = camera.physical_target_size().map_or(1080.0, |size| size.y as f32);
        view_grid.place = GridTerms::new(&view, &prepared.swell, &prepared.spacings, lines, work.fine_points);
        view_grid.place.rises = rise::RiseTerms::new(&trails.3, frame.0.time, |name| {
            let object = frame.0.objects.iter().find(|object| object.name == name)?.value;
            let inverse = object.rotation.inverse();
            let offset = inverse * (origin.0 - object.position);
            let far = to_render(object.position, &origin).distance(view.eye);
            Some((Mat4::from_rotation_translation(inverse.as_quat(), offset.as_vec3()), far))
        });
        if cornered {
            let (corners, rings) = CornerTerms::new(
                &view_grid.place,
                &view,
                &prepared.straight,
                &terms.patches[..terms.patch_count as usize],
            );
            (view_grid.place.corners, view_grid.corners) = (corners, Arc::new(rings));
            let corners = &mut view_grid.place.corners;
            (corners.twice, corners.searched) = (work.beach_twice as u32, work.shore_everywhere as u32);
        }
        let eye = view.eye.as_dvec3() + origin.0;
        let water = prepared.ocean.sample(eye.x, eye.z, frame.0.time).height;
        view_grid
            .place
            .see(eye.y >= water, prepared.swell.chop.as_ref().map_or(0.0, |c| chop::highest(c, frame.0.time)));
        view_grid.waves = terms.waves;
        let plan = || view_grid.place.plan(&mut kept, origin.0, &terms.waves, frame.0.time, view.pixel * 1080.0);
        view_grid.plan = (!work.added_up).then(plan).flatten().map(Arc::new);
    }
    // From below the sea's middle level no mirror is drawn, and an old picture would be wrong.
    terms.show_mirror = (mirror.0 && view.eye.y > view.sea_level) as u32;
    if terms.shore.exists() && terms.pixel == 0.0 {
        terms.shore.curls = breaker::reach(quality);
    }
    if terms.windy != 0 && quality == Quality::Low {
        terms.windy = 1;
    }
    (terms.bursts, terms.bows) = (bursts.bursts, bursts.bows);
    (terms.marks, terms.mark_count) = (marks.0, marks.1);
    terms.rain = rings(rain.as_deref(), &rainy);
    eye_in_water.0 = falls_or_drips(rain.as_deref(), wet.as_deref()) > 0.0
        && in_water(&prepared, &frame, view.eye.as_dvec3() + origin.0);
    terms.air = *air;
    for (_, spray) in sprays.iter_mut() {
        spray.sea = terms.clone();
        // Mist in front of the water would hide what is measured.
        spray.crest_cards = spray::crest_cards(quality, off.0 || terms.show_depth != 0);
    }
    // Traced water is exact everywhere, and that of `corners` around ships, so they need no patches. The mirror still asks them
    // where ships are.
    let drawn_patches = if terms.pixel > 0.0 || cornered { 0 } else { terms.patch_count };
    // A new material, because one that is already drawn keeps its shader.
    let current = water.iter().next().and_then(|(.., material, _)| materials.get(&material.0));
    let per_pixel = work.added_up_per_pixel && meshed;
    let look = (work.traced_twice, work.without_second_look);
    let only_depth = from_depth && cornered;
    let wanted = (keep_every_pixel.0, look, per_pixel, work.without, (cornered, only_depth));
    let now = |of: &WaterMaterial| {
        let look = (of.traced_twice, of.without_second_look);
        (of.keep_every_pixel, look, of.added_up_per_pixel, of.without, (of.corners, of.only_depth))
    };
    if let Some(mut other) = current.filter(|current| now(current) != wanted).cloned() {
        (
            other.keep_every_pixel,
            (other.traced_twice, other.without_second_look),
            other.added_up_per_pixel,
            other.without,
            (other.corners, other.only_depth),
        ) = wanted;
        for (_, part, _, mut material) in &mut whole {
            material.0 = materials.add(WaterMaterial { from_depth: true, ashore: part.ashore, ..other.clone() });
        }
        let other = materials.add(other);
        water.iter_mut().for_each(|(.., mut material, _)| material.0 = other.clone());
    }
    *once = Once::default();
    drawn.since_start = drawn.since_start.saturating_add(1);
    let deep_shore = only_depth && work.without & (SeaPiece::DeepShore.bit() | SeaPiece::Beach.bit()) == 0;
    // At first also where no shore is in view, so that its shader is ready.
    let ashore = deep_shore && (shore_in_view || drawn.since_start < SPYGLASS_FIRST);
    for (entity, part, mut visibility, material) in &mut whole {
        let shown = !out_of_sight && if part.ashore { ashore } else { from_depth };
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        once.color[part.ashore as usize] = Some(entity);
        if shown && let Some(mut material) = materials.get_mut(&material.0) {
            material.sea = terms.clone();
            material.grid = view_grid.place;
        }
    }
    for (mut visibility, material) in &mut unseen {
        visibility.set_if_neq(if early { Visibility::Inherited } else { Visibility::Hidden });
        if early && let Some(mut material) = materials.get_mut(&material.0) {
            material.sea = SeaTerms { pixel: view.pixel, ..terms.clone() };
            material.grid = view_grid.place;
        }
    }
    let shore = &terms.shore;
    for (entity, water, square, mut visibility, material, mut mesh) in &mut water {
        if water.0 == 0 {
            once.depth = (only_depth && !shore_in_view).then_some(entity);
            let corners = &view_grid.place.corners;
            let strip = if work.whole_rings { u32::MAX } else { grid::STRIP };
            let wanted =
                if cornered { sea_meshes.corners(corners, strip, &mut meshes) } else { sea_meshes.rings.clone() };
            mesh.set_if_neq(Mesh3d(wanted));
        }
        let shown = match square {
            Some(square) => square.in_view(shore.low, view.sea_level, view.eye, shore.curls, &frustum),
            None => water.0 <= drawn_patches,
        };
        let shown = shown && !out_of_sight;
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        // All of them share one material. Water on decks and drops read it too, so it goes on while nobody sees the sea.
        if water.0 == 0
            && let Some(mut material) = materials.get_mut(&material.0)
        {
            material.sea = terms.clone();
            material.grid = view_grid.place;
            // Half a megabyte for the GPU, so not again while the game is paused.
            let t = frame.0.time;
            if let Some((ripples, chop)) = prepared.swell.ripples.as_ref().zip(prepared.swell.chop.as_ref())
                && drawn.ripples_at.replace(t) != Some(t)
            {
                let WaterMaterial { ripples_0, ripples_1, ripples_2, ripples_3, shape, .. } = &*material;
                let mut work = |picture: &Handle<Image>, make: fn(&Chop, &Ripples, f64) -> Vec<u8>| {
                    let (chop, ripples) = (chop.clone(), ripples.clone());
                    let data = ComputeTaskPool::get_or_init(default).spawn(async move { make(&chop, &ripples, t) });
                    small_waves.0.push((picture.clone(), data));
                };
                work(ripples_0, |chop, _, t| chop::slopes(chop, 0, t));
                work(ripples_1, |chop, _, t| chop::slopes(chop, 1, t));
                work(ripples_2, |_, ripples, t| ripples.picture(0, t));
                work(ripples_3, |_, ripples, t| ripples.picture(1, t));
                work(shape, |chop, _, t| chop::shape(chop, t));
            }
        }
    }
}

/// Pictures of the smallest waves that other threads work on while the rest of a picture is made ready.
#[derive(Resource, Default)]
struct SmallWaves(Vec<(Handle<Image>, Task<Vec<u8>>)>);

/// Runs in the main thread, so that waiting never holds up a thread that has the work to do.
fn show_small_waves(mut done: ResMut<SmallWaves>, mut images: ResMut<Assets<Image>>, _: NonSendMarker) {
    let _time = crate::stats::time(3);
    for (picture, data) in done.0.drain(..) {
        let data = block_on(data);
        if let Some(mut image) = images.get_mut(&picture) {
            image.data = Some(data);
        }
    }
}

/// `before` is the scene's time in the last picture, `frustum` what the camera can see.
#[allow(clippy::too_many_arguments)]
fn sea_terms(
    prepared: &Prepared,
    frame: &CurrentFrame,
    origin: &Origin,
    before: f64,
    trails: &Trails,
    checks: WaterChecks,
    view: &View,
    frustum: Option<&Frustum>,
) -> SeaTerms {
    let Prepared { swell, radii, floating, .. } = prepared;
    let out_of_view = |center: Vec3, radius: f32| {
        let sphere = Sphere { center: center.into(), radius };
        frustum.is_some_and(|frustum| !frustum.intersects_sphere(&sphere, false))
    };
    // Ships with whether they are out of view, and how far away.
    let mut ships: Vec<(bool, f32, HullTerm)> = Vec::new();
    if !checks.ignore_hulls {
        for hull in prepared.hulls_now(&frame.0, origin) {
            let center = hull.place();
            ships.push((out_of_view(center, hull.radius()), center.distance(view.eye), hull));
        }
        ships.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        if ships.get(MAX_HULLS).is_some_and(|(unseen, ..)| !unseen) {
            warn_once!("more than {MAX_HULLS} ships are in view, so water will show inside the furthest ones");
        }
        ships.truncate(MAX_HULLS);
    }
    let mut slots = [HullTerm::default(); MAX_HULLS];
    for (slot, (.., ship)) in slots.iter_mut().zip(&ships) {
        *slot = *ship;
    }
    let mut patches: Vec<(f32, Patch)> = Vec::new();
    let mut trailing: Vec<(f32, WakeTerm)> = Vec::new();
    for (name, corners) in floating {
        let Some(object) = frame.0.objects.iter().find(|o| o.name == *name) else { continue };
        let place = to_render(object.value.position, origin);
        let patch = Patch::around(*corners, place, object.value.rotation.as_quat());
        let center = Vec3::new(patch.center.x, view.sea_level, patch.center.y);
        let far = center.distance(view.eye);
        if !out_of_view(center, patch.half_size.length() + swell.height) {
            patches.push((far, patch));
        }
        // A wake is long, and stays in view when its ship has left it.
        let none = Default::default();
        let wake = WakeTerm::new(*corners, object.value, frame.0.time, trails.0.get(name).unwrap_or(&none), origin);
        if wake.exists() && !out_of_view(center, wake.radius() + swell.height) {
            trailing.push((far, wake));
        }
    }
    patches.sort_by(|a, b| a.0.total_cmp(&b.0));
    patches.truncate(MAX_HULLS);
    trailing.sort_by(|a, b| a.0.total_cmp(&b.0));
    trailing.truncate(MAX_HULLS);
    let mut patch_slots = [Patch::default(); MAX_HULLS];
    let mut wakes = [WakeTerm::default(); MAX_HULLS];
    for (slot, (_, patch)) in patch_slots.iter_mut().zip(&patches) {
        *slot = *patch;
    }
    for (slot, (_, wake)) in wakes.iter_mut().zip(&trailing) {
        *slot = *wake;
        slot.sort();
    }
    let t = frame.0.time;
    let chop_steep = swell.chop.as_ref().map_or(0.0, |chop| chop.variances()[1] as f32);
    SeaTerms {
        waves: swell.terms(origin.0, t),
        hulls: slots,
        patches: patch_slots,
        rings: Rings::new(view, radii),
        tiles: swell.ripples.as_ref().zip(swell.chop.as_ref()).map(|(r, c)| r.places(c, origin.0)).unwrap_or_default(),
        noise_origin: Vec2::new(origin.0.x.rem_euclid(NOISE_PERIOD) as f32, origin.0.z.rem_euclid(NOISE_PERIOD) as f32),
        level: view.sea_level,
        real_end: swell.real as u32,
        distant_end: swell.distant as u32,
        ripple_end: swell.count() as u32,
        hull_count: ships.len() as u32,
        patch_count: patches.len() as u32,
        wake_count: trailing.len() as u32,
        show_depth: if checks.show_motion { 2 } else { checks.show_depth as u32 },
        show_mirror: 0,
        roughness: swell.roughness,
        whitecaps: swell.whitecaps,
        time: (t % 3600.0) as f32,
        rain: 0.0,
        steepest: swell.steepest,
        windy: 2 * swell.ripples.is_some() as u32,
        foam_grid: foam_grid(swell.ripples.as_ref().map(|r| r.heading)),
        wakes,
        shore: prepared.floor.as_ref().map(|(floor, first)| floor.term(*first, swell, origin, t)).unwrap_or_default(),
        bursts: [Burst::default(); BURSTS],
        bows: [Bow::default(); MAX_HULLS],
        eye: view.eye,
        steep_shape: 1.2 * (swell.steepest.powi(2) + 3.5f32.powi(2) * chop_steep).sqrt(),
        top: swell.height,
        pixel: if view.traced() && swell.traceable { view.pixel } else { 0.0 },
        bunching: swell.chop.as_ref().map_or(0.0, |chop| chop.variances()[2].sqrt().max(1e-6) as f32),
        wind: swell.wind,
        chop_ends: swell.chop.as_ref().map_or(Vec2::ZERO, |chop| {
            let end = |i: usize| 4.5 * chop.tiles[i].variances()[0].sqrt() as f32 / (0.2 * view.pixel);
            Vec2::new(end(0), end(1))
        }),
        marks: default(),
        mark_count: 0,
        since: (t - before) as f32,
        phases_before: swell.real_phases(origin.0, before),
        air: Air::default(),
    }
}
