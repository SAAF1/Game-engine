//! Haze by distance, in the color the sky has at the horizon in each direction. So far water and ships sink into
//! the sky behind them, without the hard line that haze of one color leaves. One pass, blended over the picture.
//!
//! It covers what is solid, and the sea. Glass, spray and hair are drawn after it, over a background that has its haze already,
//! because the pass can't know how far they are. Spray and the wet film on hulls work out their own, with `through_air.wesl`.
//! Glass and hair have none.

use super::{
    Rainy,
    clouds::{Breeze, CloudsNow, FASTER},
    fog::{FogNow, FogTerms, Foggy},
    gleam::Gleam,
    lightning::FlashNow,
    replaced,
};
use crate::{
    indoors::seen::OnShelf,
    scene::{CurrentFrame, Origin, SceneSet},
    smoke::Smoky,
};
use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        FullscreenShader,
        core_3d::{main_opaque_pass_3d, main_transparent_pass_3d},
        schedule::{Core3d, Core3dSystems},
    },
    math::{DVec2, DVec3},
    pbr::main_transmissive_pass_3d,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        extract_component::{ComponentUniforms, DynamicUniformIndex, UniformComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_2d, texture_cube, texture_depth_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, ViewQuery},
        sync_component::{SyncComponent, SyncComponentPlugin},
        sync_world::RenderEntity,
        texture::{FallbackImage, GpuImage},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
    shader::load_shader_library,
};

/// On an HDR camera without multisampling.
#[derive(Component, Clone, Debug)]
pub struct Haze {
    /// A cubemap whose second level is the blurred sky.
    pub sky: Handle<Image>,
    pub rotation: Quat,
    /// cd/m² for a 1 in the sky.
    pub nits: f32,
    /// Metres after which only 2% of the contrast is left, as in `eng-env`. The one number for how thick it is: what is much nearer stays clear.
    pub visibility: f32,
    /// Metres that stay free of it altogether.
    pub clear: f32,
    /// Toward the sun.
    pub sun: Vec3,
    /// cd/m² that sunlight adds to thick haze, averaged over all directions.
    pub glow: Vec3,
    /// Its color is that of the sky at the horizon times this.
    pub tint: Vec3,
    /// Radians above the horizon up to which it covers the sky.
    pub band: f32,
    /// Patches of it that drift over the land, from 0 to 1. 0 costs nothing.
    pub mist: f32,
    /// Small clouds low over the horizon, from 0 to 1. 0 costs nothing.
    pub low_clouds: f32,
    /// Works it out for every pixel, also where there is too little to see. Only to measure what leaving those out saves.
    pub everywhere: bool,
    /// The sharp sky, a cubemap. This pass draws it anew where its clouds drift.
    pub background: Handle<Image>,
    /// Metres up to those clouds. With 0 the sky stands still, which costs nothing.
    pub sky_height: f32,
    /// How much of that is left, from 0 to 1.
    pub drifts: f32,
}

/// How haze thickens with the distance. All zeros is clear air. The same as in `air.wesl`.
#[derive(Resource, ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    sun: Vec3,
    density: f32,
    glow: Vec3,
    clear: f32,
    tint: Vec3,
    /// Sine of the angle.
    band: f32,
}

impl From<&Haze> for Air {
    fn from(haze: &Haze) -> Self {
        Self {
            sun: haze.sun,
            density: 50f32.ln().cbrt() / (haze.visibility - haze.clear).max(1.0),
            glow: haze.glow,
            clear: haze.clear,
            tint: haze.tint,
            band: haze.band.sin(),
        }
    }
}

#[derive(Component, ShaderType, Clone, Copy)]
pub struct HazeTerms {
    air: Air,
    fog: FogTerms,
    rotation: Vec4,
    nits: f32,
    mist: f32,
    /// Where Bevy's (0, 0, 0) lies in the mist, in metres, see [`mist_origin`].
    mist_origin: Vec3,
    low_clouds: f32,
    least: f32,
    clouds: Vec3,
    /// Whether there is a box of air to read, see [`super::fog`].
    boxed: u32,
    drift: Drift,
    /// Toward lightning, and how strong it is now.
    flash: Vec4,
}

/// How far the clouds of a scanned sky have drifted, in heights, along x and z. A picture has nothing to show beyond its own
/// horizon, so they can't go on for ever: a second picture, set back, fades in before the first has gone too far.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct Drift {
    first: Vec2,
    second: Vec2,
    /// How much of the second one there is.
    fade: f32,
    moving: u32,
}

impl Drift {
    /// Heights that one picture goes before the next has taken over.
    const FAR: f64 = 0.8;
    /// The share of that way on which two are seen at once.
    const FADES: f64 = 0.25;

    fn new(wind: DVec2, time: f64, height: f32) -> Self {
        if height <= 0.0 {
            return Self::default();
        }
        let part = (wind.length() * time / f64::from(height) / Self::FAR).rem_euclid(1.0);
        let way = wind.normalize_or_zero() * Self::FAR;
        Self {
            first: (way * (part - 0.5)).as_vec2(),
            second: (way * (part - 1.5)).as_vec2(),
            fade: ((part - 1.0) / Self::FADES + 1.0).max(0.0) as f32,
            moving: 1,
        }
    }

    /// Only `part` as far.
    fn slowed(self, part: f32) -> Self {
        Self { first: self.first * part, second: self.second * part, ..self }
    }
}

/// Less cover than this isn't drawn. The brightest haze over pure black is half a step out of 255 then. It spares most of
/// the sky, and everything nearer than about a twenty-fifth of the visibility.
const LEAST: f32 = 2e-4;

#[derive(Component)]
pub struct HazeSky(AssetId<Image>, AssetId<Image>);

impl SyncComponent<RenderApp> for Haze {
    type Target = (HazeTerms, HazeSky, HazePipeline);
}

/// Clear air until a look fills it, and the shaders for whatever is drawn in it.
pub(crate) fn add_air(app: &mut App) {
    if app.world().contains_resource::<Air>() {
        return;
    }
    app.init_resource::<Air>();
    // There is none without graphics, as in tests.
    if app.get_sub_app(RenderApp).is_some() {
        load_shader_library!(app, "air.wesl");
        super::clouds::load(app);
        load_shader_library!(app, "through_air.wesl");
    }
}

pub struct HazePlugin;

impl Plugin for HazePlugin {
    fn build(&self, app: &mut App) {
        add_air(app);
        embedded_asset!(app, "haze.wesl");
        replaced::try_out(app, "eng_bevy/cinema/haze.wesl");
        app.add_observer(let_read_depth).add_systems(Update, fill_the_air.before(SceneSet::Draw));
        app.add_plugins((SyncComponentPlugin::<Haze>::default(), UniformComponentPlugin::<HazeTerms>::default()));
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, prepare.in_set(RenderSystems::Prepare))
            // Before anything see-through, and so before smoothing over frames too.
            .add_systems(
                Core3d,
                draw.after(main_opaque_pass_3d)
                    .before(main_transmissive_pass_3d)
                    .before(main_transparent_pass_3d)
                    .in_set(Core3dSystems::MainPass),
            );
    }
}

/// For materials that are drawn after the pass.
/// They take the haze's color from the light of the sky. Without that it would be black, so then they get none.
fn fill_the_air(cameras: Query<&Haze, With<EnvironmentMapLight>>, mut air: ResMut<Air>) {
    air.set_if_neq(cameras.iter().next().map(Air::from).unwrap_or_default());
}

type ReadsDepth = Or<(With<Haze>, With<Rainy>, With<Gleam>, With<Smoky>)>;

/// The passes read how far everything is. At once, or the first picture of a new camera would ask for a depth it can't read.
#[allow(clippy::type_complexity)]
fn let_read_depth(
    new: On<Insert<(Haze, Rainy, Gleam, Smoky, Camera3d)>>,
    mut cameras: Query<&mut Camera3d, ReadsDepth>,
) {
    if let Ok(mut camera) = cameras.get_mut(new.entity) {
        camera.depth_texture_usages.0 |= TextureUsages::TEXTURE_BINDING.bits();
    }
}

/// Metres to the side after which the mist repeats: 256 patches of 64.
const MIST_PERIOD: f64 = 16384.0;

/// The mist stays where it is in the world when the render origin moves, but for the wind. Wrapped, so it stays exact.
fn mist_origin(origin: DVec3, blown: DVec2) -> Vec3 {
    let wrap = |place: f64| place.rem_euclid(MIST_PERIOD);
    DVec3::new(wrap(origin.x - blown.x), origin.y, wrap(origin.z - blown.y)).as_vec3()
}

#[allow(clippy::type_complexity)]
fn extract(
    mut commands: Commands,
    cameras: Extract<Query<(RenderEntity, &Haze, Has<Foggy>)>>,
    now: Extract<Option<Res<CurrentFrame>>>,
    origin: Extract<Option<Res<Origin>>>,
    (clouds, breeze): (Extract<Option<Res<CloudsNow>>>, Extract<Option<Res<Breeze>>>),
    fog: Extract<Option<Res<FogNow>>>,
    flash: Extract<Option<Res<FlashNow>>>,
) {
    let flash = flash.as_ref().map_or(FlashNow::default(), |flash| **flash);
    let clouds = clouds.as_ref().map_or(CloudsNow::default(), |clouds| **clouds).0;
    let now = now.as_ref().map_or(0.0, |now| now.0.time);
    let wind = breeze.as_ref().map_or(Breeze::default(), |breeze| **breeze).0;
    let origin = origin.as_ref().map_or(DVec3::ZERO, |origin| origin.0);
    let mist_origin = mist_origin(origin, wind * now);
    let fog = fog.as_ref().map_or(FogTerms::default(), |fog| fog.terms(origin));
    for (entity, haze, foggy) in &cameras {
        let terms = HazeTerms {
            air: haze.into(),
            fog,
            rotation: haze.rotation.inverse().into(),
            nits: haze.nits,
            mist: haze.mist,
            mist_origin,
            low_clouds: haze.low_clouds,
            least: if haze.everywhere { -1.0 } else { LEAST },
            clouds,
            drift: Drift::new(wind * FASTER, now, haze.sky_height).slowed(haze.drifts),
            boxed: foggy.into(),
            flash: flash.towards.extend(flash.much),
        };
        commands.entity(entity).insert((terms, HazeSky(haze.sky.id(), haze.background.id())));
    }
}

#[derive(Component)]
pub struct HazePipeline {
    haze: CachedRenderPipelineId,
    format: TextureFormat,
    layout: BindGroupLayoutDescriptor,
}

/// The shader is only loaded once a camera needs it.
fn prepare(
    mut commands: Commands,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    cameras: Query<(Entity, &ExtractedView, Option<&HazePipeline>), With<HazeTerms>>,
) {
    for (camera, view, old) in &cameras {
        let format = view.target_format;
        if old.is_some_and(|old| old.format == format) {
            continue;
        }
        let layout = BindGroupLayoutDescriptor::new(
            "haze",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    uniform_buffer::<ViewUniform>(true),
                    uniform_buffer::<HazeTerms>(true),
                    texture_depth_2d(),
                    texture_cube(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    texture_cube(TextureSampleType::Float { filterable: true }),
                    texture_2d(TextureSampleType::Float { filterable: true }),
                ),
            ),
        );
        let pipeline = RenderPipelineDescriptor {
            label: Some("haze".into()),
            layout: vec![layout.clone()],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: load_embedded_asset!(assets.as_ref(), "haze.wesl"),
                entry_point: Some("haze".into()),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::COLOR,
                })],
                ..default()
            }),
            ..default()
        };
        let haze = pipelines.queue_render_pipeline(pipeline);
        commands.entity(camera).insert(HazePipeline { haze, format, layout });
    }
}

type HazeView = (
    &'static ViewTarget,
    &'static ViewDepthStencilTexture,
    &'static HazePipeline,
    &'static HazeSky,
    &'static ViewUniformOffset,
    &'static DynamicUniformIndex<HazeTerms>,
    Option<&'static OnShelf>,
);

pub fn draw(
    view: ViewQuery<HazeView>,
    pipelines: Res<PipelineCache>,
    views: Res<ViewUniforms>,
    terms: Res<ComponentUniforms<HazeTerms>>,
    images: Res<RenderAssets<GpuImage>>,
    none: Res<FallbackImage>,
    mut ctx: RenderContext,
) {
    let (target, depth, haze, sky, view, index, air) = view.into_inner();
    let (Some(pipeline), Some(views), Some(terms), Some(depth), Some(sky), Some(sharp)) = (
        pipelines.get_render_pipeline(haze.haze),
        views.uniforms.binding(),
        terms.binding(),
        depth.attachment.depth_stencil_views().depth_only_view(),
        images.get(sky.0),
        images.get(sky.1),
    ) else {
        return;
    };
    let air = air.map_or(&none.d2.texture_view, |air| air.view());
    let bindings = ctx.render_device().create_bind_group(
        "haze",
        &pipelines.get_bind_group_layout(&haze.layout),
        &BindGroupEntries::sequential((views, terms, depth, &sky.texture_view, &sky.sampler, &sharp.texture_view, air)),
    );
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("haze"),
        color_attachments: &[Some(target.get_unsampled_color_attachment())],
        ..default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bindings, &[view.offset, index.index()]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_drifts_without_a_jump() {
        // Where the clouds are that one sees, by how much there is of each picture.
        let at = |time: f64| Drift::new(DVec2::new(0.6, -0.8), time, 2500.0);
        let steps: Vec<_> = (0..4000).map(|i| at(f64::from(i))).collect();
        for pair in steps.windows(2) {
            let [before, after] = [pair[0], pair[1]];
            // The second one has become the first.
            let same = after.first.distance(before.first) < 1e-3 && (after.fade - before.fade).abs() < 0.01;
            let swapped = before.fade > 0.99 && after.fade < 0.01 && after.first.distance(before.second) < 1e-3;
            assert!(same || swapped, "{before:?}, then {after:?}");
            assert!(before.first.length() < 0.41 && before.fade * before.second.length() < 0.6);
        }
        assert_eq!(Drift::new(DVec2::ONE, 1e5, 0.0).moving, 0);
    }
}
