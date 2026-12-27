//! Rain that falls in the world. Near drops are streaks as long as they fall while the shutter is open. Farther ones
//! run together into veils that hang and lean with the wind. Where drops land on something solid near the eye, they splash.
//! Drawn after smoothing over frames, which would erase it. The rings on water are in `drops.wesl`.
//!
//! No drop is stored. Each has a fixed place in one of three boxes that repeat through the whole world, so its place
//! follows from the time alone: the camera moves through the rain and never takes it along.

use super::{
    join::{HDR, Joined, Joining, NEAREST, Shifting, join},
    roofs::{self, MOST_NEAR, Roofs},
};
use crate::{
    models::CameraCut,
    scene::{CurrentFrame, Eye, Origin, SceneData, SceneSet, to_render},
    surface::HowWet,
    water::EyeInWater,
};
use bevy::{
    anti_alias::taa::temporal_anti_alias,
    asset::load_embedded_asset,
    camera::CameraUpdateSystems,
    core_pipeline::{
        FullscreenShader,
        schedule::{Core2d, Core2dSystems, Core3d, Core3dSystems},
    },
    ecs::{query::QueryData, system::SystemParam},
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        extract_component::{ComponentUniforms, DynamicUniformIndex, UniformComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{
                sampler, storage_buffer_read_only_sized, texture_2d, texture_2d_array, texture_cube, texture_depth_2d,
                uniform_buffer,
            },
            *,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        storage::{GpuShaderBuffer, ShaderBuffer},
        sync_component::{SyncComponent, SyncComponentPlugin},
        sync_world::RenderEntity,
        texture::{CachedTexture, GpuImage, TextureCache},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
    shader::load_shader_library,
};
use eng_core::DVec3;
use eng_ocean::SeaState;
use serde::Deserialize;
use std::ops::Range;

/// How hard it rains: 0 is dry, 0.2 a light drizzle, 0.5 a steady rain, 1 a heavy storm. A look sets at least its own.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Rain(pub f32);

impl Rain {
    pub(crate) fn share(self) -> f32 {
        if self.0.is_finite() { self.0.clamp(0.0, 1.0) } else { 0.0 }
    }

    /// Millimetres of water in an hour.
    fn millimetres(self) -> f32 {
        100.0 * self.share().powi(3)
    }

    /// How much of the light one metre of it takes away. Measured rain does about this.
    fn density(self) -> f32 {
        0.25e-3 * self.millimetres().powf(0.63)
    }

    /// Metres that an ordinary drop is wide. Harder rain has larger ones.
    fn drop_size(self) -> f32 {
        0.9e-3 * self.millimetres().max(0.05).powf(0.21)
    }
}

/// What a quality step pays for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum RainDetail {
    Off,
    /// A third of the drops, and no rings. Veils are plain, without the pass's costly noise.
    Few,
    Full,
}

impl RainDetail {
    /// Drops in the hardest rain.
    fn drops(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::Few => 32_000,
            Self::Full => 96_000,
        }
    }

    /// Splashes at a time in the hardest rain.
    fn splashes(self) -> u32 {
        self.drops() / 20
    }

    /// How much of what can drip does.
    fn drips(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Few => 0.3,
            Self::Full => 1.0,
        }
    }
}

/// On an HDR camera without multisampling. Draws nothing while [`Rain`] is 0.
#[derive(Component, Clone, Debug)]
pub struct Rainy {
    /// A cubemap whose higher levels are ever more blurred.
    pub sky: Handle<Image>,
    pub rotation: Quat,
    /// cd/m² for a 1 in the sky.
    pub nits: f32,
    /// The way sunlight goes, and its lux. Zero without a sun.
    pub sunlight: Vec3,
    pub sun: Vec3,
    pub detail: RainDetail,
    /// What of it is drawn, to measure each by itself.
    pub veil: bool,
    pub drops: bool,
    pub rings: bool,
}

/// How hard it rains for the rings on water and on wet things. They cost something in every pixel nearby, so only the full
/// rain has them.
pub(crate) fn rings(rain: Option<&Rain>, cameras: &Query<&Rainy>) -> f32 {
    let shown = cameras.iter().any(|rainy| rainy.rings && rainy.detail == RainDetail::Full);
    rain.filter(|_| shown).map_or(0.0, |rain| rain.share())
}

/// Metres along the sides of the boxes of drops.
const BOXES: [f64; 3] = [7.0, 22.0, 70.0];
/// Drops of the same speed. Each falls a little differently.
const FLOCKS: usize = 8;
/// How far ahead of the eye the middle of a box is, as a share of its side. What is behind isn't seen.
const AHEAD: f64 = 0.42;
/// Seconds that the shutter is open.
const SHUTTER: f32 = 1.0 / 50.0;
/// Metres to the three shells in which the veils show their folds, and the size of a fold and of a wisp in each.
const SHELLS: [[f64; 3]; 3] = [[28.0, 11.0, 0.45], [95.0, 36.0, 1.5], [340.0, 130.0, 5.0]];
/// The same for the curtains of heavy showers far off: metres to them, and the size of one.
const CURTAINS: [f64; 2] = [1000.0, 330.0];
/// Noise repeats after this many folds. The same as in the shader.
const REPEAT: f64 = 256.0;
/// A wisp is this many times longer than wide.
const WISP: f64 = 30.0;
/// Lines of the small picture that shows how thick the veils are. Even the thinnest wisp is then a few pixels wide in it.
const FOLDS: u32 = 288;
/// Seconds that a splash takes.
const SPLASH: f64 = 0.2;

#[derive(Component, ShaderType, Clone, Copy, Debug)]
pub struct RainTerms {
    /// Where each flock stands in each box, as a share of it.
    flocks: [Vec4; BOXES.len() * FLOCKS],
    /// Metres per second, and how large the drops are compared with ordinary ones.
    falls: [Vec4; FLOCKS],
    /// From the eye to the middle of each box, and its side.
    boxes: [Vec4; 3],
    /// Where the eye is in the noise of each shell: folds across, then wisps across.
    folds: [Vec4; 3],
    /// How far the wisps have fallen, the metres to the shell, and the sizes of a fold and a wisp.
    shells: [Vec4; 3],
    /// Where the eye is in the noise of the curtains, then [`CURTAINS`].
    curtains: Vec4,
    /// From the world to a roof's own box, where x and z go from 0 to 1.
    roofs: [Mat4; MOST_NEAR],
    /// And back.
    on_roofs: [Mat4; MOST_NEAR],
    /// Turns a direction in the world into one in the sky.
    rotation: Vec4,
    /// How far the rain is carried sideways for each metre it falls.
    lean: Vec2,
    nits: f32,
    density: f32,
    /// Towards the sun.
    to_sun: Vec3,
    /// Metres.
    drop_size: f32,
    /// Lux, after what the rain above takes away.
    sun: Vec3,
    shutter: f32,
    /// How the camera moves, in metres per second.
    eye_speed: Vec3,
    /// Whether the veils have folds.
    folded: u32,
    drops: u32,
    /// How much darker the veils are than the sky. Thick clouds come with hard rain.
    gloom: f32,
    splashes: u32,
    /// How many splashes there have been one after the other in each place, and how far the latest is.
    splash: u32,
    splashed: f32,
    /// How high the calm sea lies, as Bevy has it.
    sea: f32,
    /// The way the wind blows, in metres per second, and how much of what can drip does.
    dripping: Vec4,
    /// How the eye moves past each roof, in metres per second.
    passing: [Vec4; MOST_NEAR],
    /// How many pixels of the finished picture lie beside each other in one that the camera drew.
    finer: Vec2,
    time: f32,
}

/// An hour. Whatever repeats in the shader does so a whole number of times in it.
const HOUR: f64 = 3600.0;

#[derive(Component)]
pub struct RainPictures {
    sky: AssetId<Image>,
    roofs: AssetId<Image>,
    drips: AssetId<ShaderBuffer>,
    dripping: Vec<Range<u32>>,
    veil: bool,
}

/// What the camera has on it for the moment being drawn.
#[derive(Component)]
struct Falling(RainTerms, Handle<Image>, Handle<ShaderBuffer>, Vec<Range<u32>>);

impl SyncComponent<RenderApp> for Rainy {
    type Target = (RainTerms, RainPictures, RainPipeline, RainFolds);
}

pub struct RainPlugin;

impl Plugin for RainPlugin {
    fn build(&self, app: &mut App) {
        // `join.wesl` needs it too.
        load_shader_library!(app, "rain.wesl");
        app.init_resource::<Rain>()
            .init_resource::<Roofs>()
            .add_plugins((SyncComponentPlugin::<Rainy>::default(), UniformComponentPlugin::<RainTerms>::default()))
            .init_resource::<EyeInWater>()
            .init_resource::<Jumped>()
            .add_systems(Update, remember_jumps.in_set(SceneSet::Draw))
            .add_systems(
                PostUpdate,
                ((roofs::measure, roofs::follow).chain().run_if(it_rains), let_it_fall)
                    .chain()
                    .after(TransformSystems::Propagate)
                    .after(CameraUpdateSystems)
                    .run_if(any_with_component::<Rainy>),
            );
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, (prepare, prepare_folds).in_set(RenderSystems::Prepare))
            .add_systems(Core3d, draw.after(temporal_anti_alias).in_set(Core3dSystems::EarlyPostProcess))
            .add_systems(Core2d, draw_on_joined.after(join).in_set(Core2dSystems::EarlyPostProcess));
    }
}

/// Or everything still drips from it.
fn it_rains(rain: Res<Rain>, wet: Option<Res<HowWet>>) -> bool {
    rain.share() > 0.0 || wet.is_some_and(|wet| wet.dripping() > 0.0)
}

/// Whether the camera jumped since rain was last drawn. [`CameraCut`] is over by then.
#[derive(Resource, Default)]
struct Jumped(bool);

fn remember_jumps(cut: Option<Res<CameraCut>>, mut jumped: ResMut<Jumped>) {
    jumped.0 |= cut.is_some_and(|cut| cut.0);
}

/// The wind that rain falls through, in metres per second. Hand-written seas say nothing about it.
fn wind(sea: Option<&SeaState>) -> DVec3 {
    match sea.and_then(|sea| sea.wind.as_ref()) {
        Some(wind) => {
            let heading = wind.heading_deg.to_radians();
            DVec3::new(heading.sin(), 0.0, -heading.cos()) * wind.wind_speed_10m * 0.8
        }
        None => DVec3::new(1.5, 0.0, 1.0),
    }
}

/// How each flock falls, and how large its drops are. Large drops fall faster and lean less.
fn falls(rain: Rain, wind: DVec3) -> [(DVec3, f32); FLOCKS] {
    let ordinary = 3.0 + 3.8 * f64::from(rain.share()).sqrt();
    std::array::from_fn(|i| {
        let share = i as f64 / (FLOCKS - 1) as f64;
        // Gusts carry some farther and some aside.
        let turn = [0.03, -0.12, 0.09, -0.04, 0.14, -0.08, 0.05, -0.01][i];
        let carried = eng_core::DQuat::from_rotation_y(turn) * wind * (1.08 - 0.2 * share);
        (carried - DVec3::Y * ordinary * (0.72 + 0.56 * share), (0.6 + 0.9 * share) as f32)
    })
}

/// What only a moving camera changes: its place, and how fast it goes.
#[derive(Default)]
struct Before {
    at: DVec3,
    time: f64,
}

fn eye_speed(before: &mut Option<Before>, eye: DVec3, time: f64, cut: bool) -> Vec3 {
    let now = Before { at: eye, time };
    let Some(before) = before.replace(now) else { return Vec3::ZERO };
    let passed = time - before.time;
    if cut || !(1e-3..=0.2).contains(&passed) {
        return Vec3::ZERO;
    }
    let speed = ((eye - before.at) / passed).as_vec3();
    // Faster than this it was a jump that nobody announced.
    if speed.length() < 40.0 { speed } else { Vec3::ZERO }
}

/// How far everything has come since the scene began. It adds up from picture to picture: with speed times time, a change
/// of the rain after an hour would throw all drops far away.
#[derive(Clone, Copy, Debug)]
struct Fallen {
    time: f64,
    flocks: [DVec3; FLOCKS],
    /// Showers drift with the wind, a little slower.
    showers: DVec3,
}

impl Fallen {
    /// As if it had always rained like this, so that a scene looks the same whenever its clock is set to this time.
    fn at(time: f64, rain: Rain, wind: DVec3) -> Self {
        let begin = Self { time: 0.0, flocks: [DVec3::ZERO; FLOCKS], showers: DVec3::ZERO };
        begin.moved(time, rain, wind)
    }

    fn moved(mut self, time: f64, rain: Rain, wind: DVec3) -> Self {
        let passed = time - self.time;
        for (place, (fall, _)) in self.flocks.iter_mut().zip(falls(rain, wind)) {
            *place += fall * passed;
        }
        self.showers += wind * 0.9 * passed;
        self.time = time;
        self
    }

    fn go_on(&mut self, time: f64, rain: Rain, wind: DVec3) {
        // A second is more than any picture takes. The clock was set.
        *self = if (0.0..1.0).contains(&(time - self.time)) {
            self.moved(time, rain, wind)
        } else {
            Self::at(time, rain, wind)
        };
    }
}

#[allow(clippy::too_many_arguments)]
fn let_it_fall(
    mut commands: Commands,
    rain: Res<Rain>,
    (eye, origin, frame, in_water): (Res<Eye>, Res<Origin>, Res<CurrentFrame>, Res<EyeInWater>),
    mut jumped: ResMut<Jumped>,
    data: Option<Res<SceneData>>,
    (mut roofs, wet): (ResMut<Roofs>, Option<Res<HowWet>>),
    cameras: Query<(Entity, &Rainy, &Camera, Has<Falling>)>,
    finished: Query<(&Joined, &Camera)>,
    mut before: Local<Option<Before>>,
    mut fallen: Local<Option<Fallen>>,
) {
    let time = frame.0.time;
    let speed = eye_speed(&mut before, eye.position, time, std::mem::take(&mut jumped.0));
    let wind = wind(data.as_ref().and_then(|data| data.sea.as_ref()));
    let dripping = wet.map_or(0.0, |wet| wet.dripping()).max(rain.share());
    let dry = dripping == 0.0 || cameras.is_empty();
    // Rain that begins, or that nothing drew for a while, has no places to keep.
    let fallen = if dry {
        *fallen = None;
        Fallen::at(time, *rain, wind)
    } else {
        let fallen = fallen.get_or_insert_with(|| Fallen::at(time, *rain, wind));
        fallen.go_on(time, *rain, wind);
        *fallen
    };
    for (camera, rainy, drawn, falling) in &cameras {
        if dry || in_water.0 || rainy.detail == RainDetail::Off {
            if falling {
                commands.entity(camera).remove::<Falling>();
            }
            continue;
        }
        let mut terms = terms(*rain, wind, &eye, &fallen, rainy);
        terms.eye_speed = speed;
        let finished = finished.iter().find(|(joined, _)| joined.scene == camera);
        let full = finished.and_then(|(_, camera)| camera.physical_viewport_size());
        if let Some((full, small)) = full.zip(drawn.physical_viewport_size()) {
            terms.finer = full.as_vec2() / small.as_vec2();
        }
        terms.sea = -origin.0.y as f32;
        // Sails and hulls keep half of the wind off.
        terms.dripping = (0.5 * wind).as_vec3().extend(dripping);
        terms.time = time.rem_euclid(HOUR) as f32;
        let mut drips = Vec::new();
        for (i, near) in roofs.near(to_render(eye.position, &origin), time).into_iter().enumerate() {
            let roof = near.into;
            terms.roofs[i] = roof;
            terms.passing[i] = near.eye_speed.extend(0.0);
            let count = (near.drips.len() as f32 * rainy.detail.drips()) as u32;
            drips.push(near.drips.start..near.drips.start + count);
            // The last number isn't part of the way there.
            terms.on_roofs[i] =
                Mat4::from_cols(roof.x_axis, roof.y_axis, roof.z_axis, roof.w_axis.with_w(1.0)).inverse();
        }
        commands.entity(camera).insert(Falling(terms, roofs.picture(), roofs.drips(), drips));
    }
}

fn terms(rain: Rain, wind: DVec3, eye: &Eye, fallen: &Fallen, rainy: &Rainy) -> RainTerms {
    let ahead = eye.rotation * DVec3::NEG_Z;
    let falls = falls(rain, wind);
    let middle = falls[FLOCKS / 2].0;
    let mut flocks = [Vec4::ZERO; BOXES.len() * FLOCKS];
    for (b, side) in BOXES.into_iter().enumerate() {
        let corner = eye.position + (ahead * AHEAD - 0.5) * side;
        for (k, place) in fallen.flocks.iter().enumerate() {
            let shift = (*place - corner) / side;
            flocks[b * FLOCKS + k] = shift.map(|part| part.rem_euclid(1.0)).as_vec3().extend(0.0);
        }
    }
    // Veils stand along the way the rain falls, so what counts is where that line meets the height 0.
    let lean = DVec3::new(middle.x, 0.0, middle.z) / -middle.y;
    let foot = eye.position + lean * eye.position.y;
    let drifted = foot - fallen.showers;
    let noise = |at: f64, size: f64| (at / size).rem_euclid(REPEAT) as f32;
    let density = rain.density();
    RainTerms {
        flocks,
        falls: falls.map(|(fall, size)| fall.as_vec3().extend(size)),
        boxes: BOXES.map(|side| (ahead * AHEAD * side).as_vec3().extend(side as f32)),
        folds: SHELLS.map(|[_, fold, wisp]| {
            let [a, b] = [drifted.x, drifted.z].map(|at| noise(at, fold));
            let [c, d] = [drifted.x, drifted.z].map(|at| noise(at, wisp));
            Vec4::new(a, b, c, d)
        }),
        shells: SHELLS.map(|[away, fold, wisp]| {
            let fallen = noise(eye.position.y - fallen.flocks[FLOCKS / 2].y, wisp * WISP);
            Vec4::new(fallen, away as f32, fold as f32, wisp as f32)
        }),
        curtains: Vec4::new(
            noise(drifted.x, CURTAINS[1]),
            noise(drifted.z, CURTAINS[1]),
            CURTAINS[0] as f32,
            CURTAINS[1] as f32,
        ),
        roofs: [Mat4::ZERO; MOST_NEAR],
        on_roofs: [Mat4::ZERO; MOST_NEAR],
        rotation: rainy.rotation.inverse().into(),
        lean: Vec2::new(lean.x as f32, lean.z as f32),
        nits: rainy.nits,
        density,
        to_sun: -rainy.sunlight.normalize_or(Vec3::NEG_Y),
        drop_size: rain.drop_size(),
        sun: rainy.sun * (-density * 600.0).exp(),
        shutter: SHUTTER,
        eye_speed: Vec3::ZERO,
        folded: u32::from(rainy.detail == RainDetail::Full),
        drops: (f32::from(rainy.drops) * rainy.detail.drops() as f32 * rain.share().powf(1.2)) as u32,
        gloom: 0.4 * rain.share(),
        splashes: (f32::from(rainy.drops) * rainy.detail.splashes() as f32 * rain.share().powf(0.8)) as u32,
        splash: (fallen.time / SPLASH).rem_euclid(65_536.0) as u32,
        splashed: (fallen.time / SPLASH).rem_euclid(1.0) as f32,
        sea: 0.0,
        dripping: Vec4::ZERO,
        passing: [Vec4::ZERO; MOST_NEAR],
        finer: Vec2::ONE,
        time: 0.0,
    }
}

fn extract(mut commands: Commands, cameras: Extract<Query<(RenderEntity, &Rainy, Option<&Falling>)>>) {
    for (entity, rainy, falling) in &cameras {
        let mut entity = commands.entity(entity);
        match falling {
            Some(Falling(terms, roofs, drips, dripping)) => {
                let (sky, roofs, drips) = (rainy.sky.id(), roofs.id(), drips.id());
                entity
                    .insert((*terms, RainPictures { sky, roofs, drips, dripping: dripping.clone(), veil: rainy.veil }));
            }
            None => {
                entity.remove::<(RainTerms, RainPictures)>();
            }
        }
    }
}

#[derive(Component)]
pub struct RainPipeline {
    folds: CachedRenderPipelineId,
    veil: CachedRenderPipelineId,
    drops: CachedRenderPipelineId,
    splashes: CachedRenderPipelineId,
    drips: CachedRenderPipelineId,
    format: TextureFormat,
    /// Whether it is drawn while the picture is joined, together with what is kept for the next one.
    joining: bool,
    layout: BindGroupLayoutDescriptor,
    folds_layout: BindGroupLayoutDescriptor,
}

/// How thick the veils are in every direction the camera sees.
#[derive(Component)]
pub struct RainFolds(CachedTexture);

fn prepare_folds(
    mut commands: Commands,
    device: Res<RenderDevice>,
    mut textures: ResMut<TextureCache>,
    cameras: Query<(Entity, &ExtractedView), With<RainTerms>>,
) {
    for (camera, view) in &cameras {
        let (width, height) = (view.viewport.z.max(1), view.viewport.w.max(1));
        let lines = height.min(FOLDS);
        let size = Extent3d { width: (width * lines / height).max(1), height: lines, depth_or_array_layers: 1 };
        let picture = TextureDescriptor {
            label: Some("rain_folds"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        commands.entity(camera).insert(RainFolds(textures.get(&device, picture)));
    }
}

type PipelineView = (Entity, &'static ExtractedView, Option<&'static RainPipeline>, Option<&'static Shifting>);

/// The shader is only loaded once it rains.
fn prepare(
    mut commands: Commands,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    cameras: Query<PipelineView, With<RainTerms>>,
) {
    for (camera, view, old, shifting) in &cameras {
        let format = view.target_format;
        let joining = shifting.is_some_and(|shifting| shifting.with_rain);
        if old.is_some_and(|old| (old.format, old.joining) == (format, joining)) {
            continue;
        }
        let layout = layout();
        let folds_layout = BindGroupLayoutDescriptor::new(
            "rain_folds",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (uniform_buffer::<ViewUniform>(true), uniform_buffer::<RainTerms>(true)),
            ),
        );
        let shader: Handle<Shader> = load_embedded_asset!(assets.as_ref(), "rain.wesl");
        let mut targets = vec![Some(ColorTargetState {
            format,
            blend: Some(BlendState::ALPHA_BLENDING),
            write_mask: ColorWrites::COLOR,
        })];
        if joining {
            let left_alone = |format| Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::empty() });
            targets.extend([left_alone(HDR), left_alone(NEAREST)]);
        }
        let pipeline = |name: &'static str, vertex: VertexState| RenderPipelineDescriptor {
            label: Some(name.into()),
            layout: vec![layout.clone()],
            vertex,
            fragment: Some(FragmentState {
                shader: shader.clone(),
                entry_point: Some(name.into()),
                targets: targets.clone(),
                ..default()
            }),
            ..default()
        };
        let folds = RenderPipelineDescriptor {
            label: Some("rain_folds".into()),
            layout: vec![folds_layout.clone()],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: shader.clone(),
                entry_point: Some("rain_folds".into()),
                targets: vec![Some(TextureFormat::Rgba16Float.into())],
                ..default()
            }),
            ..default()
        };
        let streak = VertexState { shader: shader.clone(), entry_point: Some("streak".into()), ..default() };
        let drip = VertexState { shader: shader.clone(), entry_point: Some("drip".into()), ..default() };
        let splash = VertexState { shader: shader.clone(), entry_point: Some("splash".into()), ..default() };
        commands.entity(camera).insert(RainPipeline {
            folds: pipelines.queue_render_pipeline(folds),
            veil: pipelines.queue_render_pipeline(pipeline("rain_veil", whole_picture.to_vertex_state())),
            drops: pipelines.queue_render_pipeline(pipeline("rain_drops", streak)),
            splashes: pipelines.queue_render_pipeline(pipeline("rain_splashes", splash)),
            drips: pipelines.queue_render_pipeline(pipeline("rain_drops", drip)),
            format,
            joining,
            layout,
            folds_layout,
        });
    }
}

type RainView = (
    &'static ViewTarget,
    &'static ViewDepthStencilTexture,
    &'static RainPipeline,
    &'static RainPictures,
    &'static RainFolds,
    &'static ViewUniformOffset,
    &'static DynamicUniformIndex<RainTerms>,
    &'static RainTerms,
);

type Shared<'w> = (
    Res<'w, PipelineCache>,
    Res<'w, ViewUniforms>,
    Res<'w, ComponentUniforms<RainTerms>>,
    Res<'w, RenderAssets<GpuImage>>,
    Res<'w, RenderAssets<GpuShaderBuffer>>,
);

fn draw(view: ViewQuery<RainView, Without<Shifting>>, shared: Shared, ctx: RenderContext) {
    draw_on(view.into_inner(), shared, ctx);
}

/// The scene's camera knows where the drops are, but the picture they fall in is the one built out of several.
fn draw_on_joined(
    finished: ViewQuery<(&ViewTarget, &Joining)>,
    scenes: Query<RainView>,
    shared: Shared,
    ctx: RenderContext,
) {
    let (target, joining) = finished.into_inner();
    if !joining.one_step
        && let Ok(mut view) = scenes.get(joining.scene)
    {
        view.0 = target;
        draw_on(view, shared, ctx);
    }
}

/// What [`join`] needs to let the rain fall in the picture before that is stored.
#[derive(SystemParam)]
pub(super) struct RainInJoin<'w, 's> {
    scenes: Query<'w, 's, RainView>,
    shared: Shared<'w>,
}

impl RainInJoin<'_, '_> {
    pub(super) fn ready(&self, scene: Entity, ctx: &mut RenderContext) -> Option<RainReady<'_>> {
        ready(self.scenes.get(scene).ok().filter(|view| view.2.joining)?, &self.shared, ctx)
    }
}

pub(super) struct RainReady<'a> {
    /// The veil, drops, splashes and drips.
    pipelines: [&'a RenderPipeline; 4],
    bindings: BindGroup,
    offsets: [u32; 2],
    terms: &'a RainTerms,
    pictures: &'a RainPictures,
}

fn draw_on(view: <RainView as QueryData>::Item<'_, '_>, shared: Shared, mut ctx: RenderContext) {
    let target = view.0;
    let Some(rain) = ready(view, &shared, &mut ctx) else { return };
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("rain"),
        color_attachments: &[Some(target.get_unsampled_color_attachment())],
        ..default()
    });
    draw_rain(&rain, true, &mut pass);
}

/// Draws the folds of the veils, which the rest reads.
fn ready<'a>(
    (_, depth, rain, pictures, folded, view, index, terms): <RainView as QueryData>::Item<'a, '_>,
    (pipelines, views, uniforms, images, buffers): &'a Shared,
    ctx: &mut RenderContext,
) -> Option<RainReady<'a>> {
    let (Some(folds), Some(veil), Some(drops), Some(splashes), Some(drips)) = (
        pipelines.get_render_pipeline(rain.folds),
        pipelines.get_render_pipeline(rain.veil),
        pipelines.get_render_pipeline(rain.drops),
        pipelines.get_render_pipeline(rain.splashes),
        pipelines.get_render_pipeline(rain.drips),
    ) else {
        return None;
    };
    let (Some(views), Some(uniforms), Some(sky), Some(roofs), Some(places)) = (
        views.uniforms.binding(),
        uniforms.binding(),
        images.get(pictures.sky),
        images.get(pictures.roofs),
        buffers.get(pictures.drips),
    ) else {
        return None;
    };
    let offsets = [view.offset, index.index()];
    if terms.density > 0.0 && terms.folded != 0 && pictures.veil {
        let bindings = ctx.render_device().create_bind_group(
            "rain_folds",
            &pipelines.get_bind_group_layout(&rain.folds_layout),
            &BindGroupEntries::sequential((views.clone(), uniforms.clone())),
        );
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("rain_folds"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &folded.0.default_view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Clear(default()), store: StoreOp::Store },
            })],
            ..default()
        });
        pass.set_pipeline(folds);
        pass.set_bind_group(0, &bindings, &offsets);
        pass.draw(0..3, 0..1);
    }
    let bindings = ctx.render_device().create_bind_group(
        "rain",
        &pipelines.get_bind_group_layout(&rain.layout),
        &BindGroupEntries::sequential((
            views,
            uniforms,
            &depth.texture().create_view(&default()),
            &sky.texture_view,
            &sky.sampler,
            &roofs.texture_view,
            places.buffer.as_entire_binding(),
            &folded.0.default_view,
        )),
    );
    Some(RainReady { pipelines: [veil, drops, splashes, drips], bindings, offsets, terms, pictures })
}

/// Of what every step of the rain reads.
pub(super) fn layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "rain",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<RainTerms>(true),
                texture_depth_2d(),
                texture_cube(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_2d_array(TextureSampleType::Float { filterable: false }),
                storage_buffer_read_only_sized(false, None),
                texture_2d(TextureSampleType::Float { filterable: true }),
            ),
        ),
    )
}

impl RainReady<'_> {
    /// Whether there are drops too far away to see one by one.
    pub(super) fn veils(&self) -> bool {
        self.terms.density > 0.0 && self.pictures.veil
    }

    pub(super) fn bind(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(0, &self.bindings, &self.offsets);
    }
}

/// `veil` is false if that was drawn already.
pub(super) fn draw_rain(rain: &RainReady, veil: bool, pass: &mut wgpu::RenderPass) {
    rain.bind(pass);
    let with_veil = veil && rain.veils();
    let RainReady { pipelines: [veil, drops, splashes, drips], terms, pictures, .. } = rain;
    if terms.density > 0.0 {
        if with_veil {
            pass.set_pipeline(veil);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(drops);
        pass.draw(0..6, 0..terms.drops);
        pass.set_pipeline(splashes);
        pass.draw(0..6, 0..terms.splashes);
    }
    pass.set_pipeline(drips);
    for places in &pictures.dripping {
        pass.draw(0..6, places.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rainy() -> Rainy {
        Rainy {
            sky: Handle::default(),
            rotation: Quat::IDENTITY,
            nits: 1.0,
            sunlight: Vec3::ZERO,
            sun: Vec3::ZERO,
            detail: RainDetail::Full,
            veil: true,
            drops: true,
            rings: true,
        }
    }

    /// Where the shader puts a drop of a flock, in the world.
    fn place(terms: &RainTerms, eye: &Eye, b: usize, flock: usize, own: Vec3) -> DVec3 {
        let shift = terms.flocks[b * FLOCKS + flock].truncate();
        let side = terms.boxes[b].w;
        let inside = (own + shift).fract() - 0.5;
        eye.position + (terms.boxes[b].truncate() + inside * side).as_dvec3()
    }

    #[test]
    fn a_moving_camera_takes_no_drop_along() {
        let at = |x: f64, turn: f64| Eye {
            position: DVec3::new(9000.0 + x, 3.0, -4000.0),
            rotation: eng_core::DQuat::from_rotation_y(turn),
            fov_deg: 50.0,
        };
        let (rain, wind) = (Rain(0.7), DVec3::new(6.0, 0.0, 3.0));
        for (b, side) in BOXES.into_iter().enumerate() {
            for flock in 0..FLOCKS {
                let own = Vec3::new(0.3, 0.7, 0.1 * flock as f32);
                let places = [at(0.0, 0.0), at(0.4, 0.3)].map(|eye| {
                    place(&terms(rain, wind, &eye, &Fallen::at(500.0, rain, wind), &rainy()), &eye, b, flock, own)
                });
                // The same drop, or the one that stands a whole box beside it.
                let apart = (places[1] - places[0]) / side;
                assert!((apart - apart.round()).length() * side < 0.002, "box {b}, flock {flock}: {apart}");
            }
        }
    }

    #[test]
    fn drops_fall_as_fast_as_their_streaks_say() {
        let eye = Eye::default();
        let (rain, wind) = (Rain(0.5), DVec3::X * 5.0);
        let now = |time| terms(rain, wind, &eye, &Fallen::at(time, rain, wind), &rainy());
        let (one, two) = (now(100.0), now(100.01));
        let moved = place(&two, &eye, 1, 3, Vec3::splat(0.5)) - place(&one, &eye, 1, 3, Vec3::splat(0.5));
        let moved = moved - (moved / BOXES[1]).round() * BOXES[1];
        assert!((moved / 0.01).distance(one.falls[3].truncate().as_dvec3()) < 0.01, "{moved}");
    }

    #[test]
    fn drops_do_not_jump_when_the_rain_changes() {
        let wind = DVec3::X * 5.0;
        let mut fallen = Fallen::at(3600.0, Rain(0.4), wind);
        let before = fallen;
        fallen.go_on(3600.02, Rain(0.9), wind);
        for (one, two) in before.flocks.iter().zip(&fallen.flocks) {
            assert!(one.distance(*two) < 0.4, "{}", one.distance(*two));
        }
        // A clock that is set shows what it always shows at that time.
        fallen.go_on(30.0, Rain(0.9), wind);
        assert_eq!(fallen.flocks, Fallen::at(30.0, Rain(0.9), wind).flocks);
    }

    #[test]
    fn harder_rain_is_thicker_and_faster() {
        let hard = [0.0, 0.2, 0.5, 1.0].map(Rain);
        assert!(hard.windows(2).all(|r| r[0].density() < r[1].density() && r[0].drop_size() < r[1].drop_size()));
        // The hardest hides what is 700 m away. Drizzle hides nothing within 10 km.
        let visibility = |rain: Rain| -0.05_f32.ln() / rain.density();
        assert!((500.0..900.0).contains(&visibility(hard[3])) && visibility(hard[1]) > 10_000.0);
        assert_eq!([-1.0, f32::NAN, 3.0].map(|r| Rain(r).share()), [0.0, 0.0, 1.0]);
        let speed = |rain: Rain| falls(rain, DVec3::ZERO)[FLOCKS / 2].0.y;
        assert!(speed(hard[3]) < speed(hard[1]) && speed(hard[1]) < -3.0);
    }

    #[test]
    fn a_jump_leaves_no_long_streaks() {
        let mut before = None;
        let mut speed = |x: f64, time: f64, cut: bool| eye_speed(&mut before, DVec3::X * x, time, cut).x;
        assert_eq!(speed(0.0, 0.0, false), 0.0);
        assert!((speed(0.1, 0.02, false) - 5.0).abs() < 1e-4);
        assert_eq!(speed(900.0, 0.04, false), 0.0);
        assert_eq!(speed(900.1, 0.06, true), 0.0);
        assert_eq!(speed(900.2, 9.0, false), 0.0);
    }
}
