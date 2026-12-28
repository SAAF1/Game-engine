//! Draws the scene with fewer pixels and builds the full picture out of several, each shifted by part of a pixel.
//!
//! The scene's camera draws into a smaller image, so everything it does agrees about the size. A second camera sees no
//! objects. It gets the joined picture, and adds what belongs to the finished one: glare, tones, sharpness, grain.
//! Bevy has `MainPassResolutionOverride` for this, but its ambient occlusion doesn't know about it.

use super::{
    finish::Finish,
    last::{self, Glow, LastSteps, TakenGlow, Toned, TonesReady},
    rain::{RainInJoin, draw_rain},
};
use crate::scene::SceneCamera;
use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    camera::{CameraOutputMode, CameraUpdateSystems, RenderTarget, visibility::RenderLayers},
    core_pipeline::{
        FullscreenShader,
        core_2d::Opaque2d,
        prepass::{DepthPrepass, MotionVectorPrepass, ViewPrepassTextures},
        schedule::{Core2d, Core2dSystems},
        tonemapping::{DebandDither, Tonemapping},
    },
    diagnostic::FrameCount,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        camera::{MipBias, TemporalJitter},
        render_phase::ViewBinnedRenderPhases,
        render_resource::{
            binding_types::{sampler, texture_2d, texture_depth_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        sync_component::{SyncComponent, SyncComponentPlugin},
        sync_world::RenderEntity,
        texture::{CachedTexture, TextureCache},
        view::{ColorGrading, ExtractedView, ViewTarget},
    },
    window::PrimaryWindow,
};
use std::sync::atomic::{AtomicBool, Ordering};

/// On the camera of the finished picture.
#[derive(Component, Clone, Copy, Debug)]
pub struct Joined {
    /// The camera that draws the scene.
    pub scene: Entity,
    /// How wide and high its picture is, as a share of the finished one.
    pub share: f32,
    /// See [`SkipEmptyPass`].
    skip: bool,
    pub(super) steps: LastSteps,
    /// Start again, because the last pictures have nothing to do with the next one.
    pub fresh: bool,
}

/// The same in the render world.
#[derive(Component, Clone, Copy)]
pub struct Joining {
    pub(super) scene: Entity,
    skip: bool,
    pub(super) steps: LastSteps,
    pub(super) toned: Toned,
    pub(super) fresh: bool,
    work: JoinWork,
}

/// The second camera has no objects of its own, so Bevy's pass for them only writes an empty picture. This leaves it out.
/// Read when a [`SceneCamera`] appears.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct SkipEmptyPass(pub bool);

impl Default for SkipEmptyPass {
    fn default() -> Self {
        Self(true)
    }
}

/// How much work goes into building the finished picture. Anything but the default is only for measuring.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JoinWork {
    #[default]
    Joined,
    /// Looks at more of the pictures around each pixel, as it used to be.
    Wide,
    /// As in the first picture: nothing is kept from earlier ones.
    Afresh,
    /// Every pixel gets the nearest one of the small picture.
    Stretched,
}

/// How wide and high the scene is drawn, as a share of the finished picture. Below 1 the picture is built out of several
/// small ones. Only for a [`super::Cinema`] that smooths over frames, and read when a [`SceneCamera`] appears.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct DrawnShare(pub f32);

impl DrawnShare {
    /// Less leaves too little to build a picture from.
    pub const LEAST: f32 = 0.4;
    /// 44% of the pixels. In motion a little softer than all of them, which [`Self::sharpness`] mostly makes up for.
    pub const BUILT_UP: Self = Self(2.0 / 3.0);

    /// What the finished picture needs on top of its own sharpness. At two thirds, ropes and sea in motion then have
    /// about as much contrast as with every pixel drawn.
    pub(super) fn sharpness(self) -> f32 {
        2.0 * (1.0 - self.0)
    }
}

impl Default for DrawnShare {
    fn default() -> Self {
        Self(1.0)
    }
}

/// On the camera that draws the scene for a [`Joined`], with what it would draw into otherwise.
#[derive(Component, Clone)]
pub struct Shifted(pub RenderTarget);

/// The same in the render world.
#[derive(Component, Clone, Copy)]
pub struct Shifting {
    pub(super) toned: Toned,
}

impl SyncComponent<RenderApp> for Joined {
    type Target = (Joining, Histories, TakenGlow, Glow, TonesReady);
}

impl SyncComponent<RenderApp> for Shifted {
    type Target = Shifting;
}

pub struct JoinPlugin;

impl Plugin for JoinPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "join.wesl");
        app.add_plugins((SyncComponentPlugin::<Joined>::default(), SyncComponentPlugin::<Shifted>::default()))
            .init_resource::<DrawnShare>()
            .init_resource::<SkipEmptyPass>()
            .init_resource::<JoinWork>()
            .add_systems(First, (begin, fit).chain())
            // Also for a camera that was made since then, or it would draw its first picture tiny.
            .add_systems(PostUpdate, fit.before(CameraUpdateSystems))
            // In the same frame, or its last picture would be black.
            .add_systems(Last, close);
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .add_systems(ExtractSchedule, extract)
            .add_systems(
                Render,
                (
                    (shift, skip_empty_pass).in_set(RenderSystems::PrepareViews),
                    prepare.in_set(RenderSystems::PrepareResources).run_if(any_with_component::<Joining>),
                ),
            )
            .add_systems(Core2d, join.in_set(Core2dSystems::EarlyPostProcess));
    }
}

/// Splits the scene's camera in two. Returns the second one, which takes over the target.
pub fn split(
    commands: &mut Commands,
    scene: Entity,
    target: Option<&RenderTarget>,
    order: isize,
    share: f32,
    (SkipEmptyPass(skip), steps): (SkipEmptyPass, LastSteps),
) -> Entity {
    let target = target.cloned().unwrap_or_default();
    commands.entity(scene).insert((
        Shifted(target.clone()),
        // Its picture stays in the texture it was drawn in, where the second camera finds it. Without a target Bevy
        // only draws at all if nothing has to be cleared, and the sky covers everything.
        RenderTarget::None { size: UVec2::splat(SMALLEST) },
        Camera {
            order: order - 1,
            output_mode: CameraOutputMode::Skip,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        DepthPrepass,
        MotionVectorPrepass,
        TemporalJitter::default(),
        Tonemapping::None,
        DebandDither::Disabled,
        // Textures are as sharp as the finished picture needs them.
        MipBias(share.log2() - 1.0),
    ));
    commands
        .spawn((
            Joined { scene, share, skip, steps, fresh: true },
            Camera2d,
            Camera {
                order,
                // The first pass that asks clears the picture. Without the empty one that would be glare, too late.
                clear_color: if skip { ClearColorConfig::None } else { ClearColorConfig::Default },
                ..default()
            },
            target,
            RenderLayers::layer(31),
            Msaa::Off,
            DebandDither::Enabled,
        ))
        .id()
}

/// Whoever puts the scene's camera away doesn't know that there are two.
fn close(mut commands: Commands, cameras: Query<(Entity, &Joined)>, scenes: Query<(), With<SceneCamera>>) {
    for (camera, joined) in &cameras {
        if !scenes.contains(joined.scene) {
            commands.entity(camera).despawn();
        }
    }
}

/// Bevy's ambient occlusion stops the graphics card below 16.
const SMALLEST: u32 = 16;

fn small(full: UVec2, share: f32) -> UVec2 {
    (full.as_vec2() * share).round().as_uvec2().max(UVec2::splat(SMALLEST))
}

fn begin(mut cameras: Query<&mut Joined>) {
    cameras.iter_mut().for_each(|mut joined| joined.fresh = false);
}

/// Keeps the small picture at its share of the full one.
fn fit(
    mut cameras: Query<(&mut Joined, &RenderTarget)>,
    mut scenes: Query<&mut RenderTarget, Without<Joined>>,
    windows: Query<(Option<&PrimaryWindow>, &Window)>,
    images: Res<Assets<Image>>,
) {
    for (mut joined, target) in &mut cameras {
        let full = match target {
            RenderTarget::Image(image) => images.get(&image.handle).map(|image| image.size()),
            RenderTarget::Window(_) => {
                windows.iter().find(|(primary, _)| primary.is_some()).map(|(_, window)| window.physical_size())
            }
            _ => None,
        };
        let (Some(full), Ok(mut target)) = (full, scenes.get_mut(joined.scene)) else { continue };
        let wanted = small(full, joined.share);
        if !matches!(&*target, RenderTarget::None { size } if *size == wanted) {
            *target = RenderTarget::None { size: wanted };
            joined.fresh = true;
        }
    }
}

type Finished =
    (RenderEntity, &'static Joined, Option<&'static Tonemapping>, Option<&'static ColorGrading>, Has<Finish>);

fn extract(
    mut commands: Commands,
    cameras: Extract<Query<Finished>>,
    scenes: Extract<Query<RenderEntity, With<Shifted>>>,
    work: Extract<Res<JoinWork>>,
) {
    for (camera, joined, tones, grade, grain) in &cameras {
        let Ok(scene) = scenes.get(joined.scene) else { continue };
        let toned = Toned::of(joined.steps, tones, grade, grain);
        commands.entity(camera).insert(Joining {
            scene,
            skip: joined.skip,
            steps: joined.steps,
            toned,
            fresh: joined.fresh,
            work: **work,
        });
        commands.entity(scene).insert(Shifting { toned });
    }
}

/// As many different shifts as the smallest share needs.
const SHIFTS: u32 = 32;

/// Points that fill a square evenly, however many are taken.
fn shift_of(frame: u32) -> Vec2 {
    let part = |base: u32| {
        let (mut i, mut share, mut sum) = (frame % SHIFTS + 1, 1.0, 0.0);
        while i > 0 {
            share /= base as f32;
            sum += share * (i % base) as f32;
            i /= base;
        }
        sum - 0.5
    };
    Vec2::new(part(2), part(3))
}

fn shift(frame: Res<FrameCount>, mut cameras: Query<&mut TemporalJitter, With<Shifting>>) {
    cameras.iter_mut().for_each(|mut jitter| jitter.offset = shift_of(frame.0));
}

fn skip_empty_pass(cameras: Query<(&ExtractedView, &Joining)>, mut phases: ResMut<ViewBinnedRenderPhases<Opaque2d>>) {
    for (view, _) in cameras.iter().filter(|(_, joining)| joining.skip) {
        phases.remove(&view.retained_view_entity);
    }
}

#[derive(ShaderType, Clone, Copy)]
struct Terms {
    jitter: Vec2,
    small: Vec2,
    full: Vec2,
    fresh: f32,
    stretched: f32,
}

/// What was joined so far, and what was nearest at each pixel. Two of each: one is read, the other written.
#[derive(Component)]
pub struct Histories {
    pictures: [CachedTexture; 2],
    nearest: [CachedTexture; 2],
    /// The picture itself, if it has its tones already.
    toned: Option<CachedTexture>,
    size: Extent3d,
    /// Which one to write next.
    turn: usize,
    /// Whether the last frame left nothing in the other one.
    empty: bool,
    /// Whether this frame wrote something. Only known once it is drawn: a pipeline or a picture can be missing until then.
    drawn: AtomicBool,
}

impl Histories {
    /// The picture that this frame built up, if it has its tones already.
    pub(super) fn toned(&self) -> Option<&TextureView> {
        self.toned.as_ref().map(|picture| &picture.default_view)
    }

    /// The light of the picture that this frame built up, dimmed as in `join.wesl`.
    pub(super) fn written(&self) -> Option<&TextureView> {
        self.drawn.load(Ordering::Relaxed).then(|| &self.pictures[self.turn].default_view)
    }
}

#[derive(Resource)]
pub(super) struct Pipeline {
    /// Without rain, and with the grey of far rain before everything.
    made: Vec<((Toned, bool), [CachedRenderPipelineId; 2])>,
    shader: Handle<Shader>,
    /// What `join.wesl` imports. They have to stay loaded.
    _imported: [Handle<Shader>; 2],
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    depth_sampler: Sampler,
}

/// The shader is only loaded once a camera needs it.
#[allow(clippy::too_many_arguments)]
fn prepare(
    mut commands: Commands,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    device: Res<RenderDevice>,
    mut textures: ResMut<TextureCache>,
    mut pipeline: Option<ResMut<Pipeline>>,
    mut cameras: Query<(Entity, &Joining, &ViewTarget, Option<&mut Histories>)>,
) {
    if pipeline.is_none() {
        let picture = |filterable| texture_2d(TextureSampleType::Float { filterable });
        let layout = BindGroupLayoutDescriptor::new(
            "join",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    uniform_buffer::<Terms>(false),
                    picture(false),
                    texture_depth_2d(),
                    picture(false),
                    picture(true),
                    picture(false),
                    sampler(SamplerBindingType::Filtering),
                    sampler(SamplerBindingType::NonFiltering),
                ),
            ),
        );
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        });
        commands.insert_resource(Pipeline {
            made: vec![],
            shader: load_embedded_asset!(assets.as_ref(), "join.wesl"),
            _imported: [
                load_embedded_asset!(assets.as_ref(), "rain.wesl"),
                load_embedded_asset!(assets.as_ref(), "tones.wesl"),
            ],
            layout,
            sampler,
            depth_sampler: device.create_sampler(&SamplerDescriptor::default()),
        });
    }
    for (_, joining, ..) in &cameras {
        let Some(pipeline) = &mut pipeline else { break };
        let kind = (joining.toned, joining.work == JoinWork::Wide);
        if pipeline.of(kind).is_none() {
            let made =
                [false, true].map(|rain| pipelines.queue_render_pipeline(pipeline.with(kind, rain, &whole_picture)));
            pipeline.made.push((kind, made));
        }
    }
    for (camera, joining, target, old) in &mut cameras {
        let size = target.main_texture().size();
        let mut texture = |label, format| {
            textures.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                },
            )
        };
        // Asked for every frame, or the cache would give them to someone else.
        let pictures = [texture("joined 1", HDR), texture("joined 2", HDR)];
        let nearest = [texture("nearest 1", NEAREST), texture("nearest 2", NEAREST)];
        let toned = (joining.toned != Toned::Later).then(|| texture("joined, with its tones", joining.toned.format()));
        match old {
            Some(mut old) if old.size == size => {
                old.toned = toned;
                (old.pictures, old.nearest, old.turn) = (pictures, nearest, 1 - old.turn);
                old.empty = !std::mem::take(old.drawn.get_mut());
            }
            _ => {
                commands.entity(camera).insert(Histories {
                    pictures,
                    nearest,
                    toned,
                    size,
                    turn: 0,
                    empty: true,
                    drawn: default(),
                });
            }
        }
    }
}

impl Pipeline {
    fn of(&self, kind: (Toned, bool)) -> Option<[CachedRenderPipelineId; 2]> {
        self.made.iter().find(|(of, _)| *of == kind).map(|(_, made)| *made)
    }

    fn with(
        &self,
        (toned, wide): (Toned, bool),
        rain: bool,
        whole_picture: &FullscreenShader,
    ) -> RenderPipelineDescriptor {
        let target = |format| Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL });
        let mut layout = vec![if rain { super::rain::layout() } else { default() }, self.layout.clone()];
        layout.extend((toned != Toned::Later).then(last::layout));
        let mut shader_defs = toned.defs();
        shader_defs.extend(rain.then(|| "RAIN".into()));
        shader_defs.extend(wide.then(|| "WIDE".into()));
        RenderPipelineDescriptor {
            label: Some("join".into()),
            layout,
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs,
                targets: vec![target(toned.format()), target(HDR), target(NEAREST)],
                ..default()
            }),
            ..default()
        }
    }
}

pub(super) const HDR: TextureFormat = TextureFormat::Rgba16Float;
/// Two depths and nothing else, because this is as large as the finished picture. Half as many digits as a depth are enough
/// to tell whether something was as far away to 4%: they run out tens of kilometres from the eye.
pub(super) const NEAREST: TextureFormat = TextureFormat::Rg16Float;

pub(super) fn join(
    view: ViewQuery<(&ViewTarget, &Joining, &Histories, Option<&TonesReady>)>,
    scenes: Query<(&ViewTarget, &ViewPrepassTextures, &TemporalJitter)>,
    pipeline: Option<Res<Pipeline>>,
    pipelines: Res<PipelineCache>,
    queue: Res<RenderQueue>,
    rain: RainInJoin,
    mut ctx: RenderContext,
) {
    let (target, joining, histories, tones) = view.into_inner();
    let Some((pipeline, [plain, with_rain])) =
        pipeline.and_then(|made| made.of((joining.toned, joining.work == JoinWork::Wide)).map(|ids| (made, ids)))
    else {
        return;
    };
    let tones = tones.filter(|_| joining.toned != Toned::Later).map(|TonesReady(tones)| tones);
    if joining.toned != Toned::Later && tones.is_none() {
        return;
    }
    let (Some(ready), Ok((scene, prepass, jitter))) = (pipelines.get_render_pipeline(plain), scenes.get(joining.scene))
    else {
        return;
    };
    let (Some(depth), Some(motion)) = (&prepass.depth, &prepass.motion_vectors) else { return };
    let size = |size: Extent3d| Vec2::new(size.width as f32, size.height as f32);
    let mut terms = UniformBuffer::from(Terms {
        jitter: jitter.offset,
        small: size(scene.main_texture().size()),
        full: size(histories.size),
        fresh: f32::from(joining.fresh || histories.empty || joining.work == JoinWork::Afresh),
        stretched: f32::from(joining.work == JoinWork::Stretched),
    });
    terms.write_buffer(ctx.render_device(), &queue);
    let (write, read) = (histories.turn, 1 - histories.turn);
    let bindings = ctx.render_device().create_bind_group(
        "join",
        &pipelines.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            &terms,
            scene.main_texture_view(),
            &depth.texture.default_view,
            &motion.texture.default_view,
            &histories.pictures[read].default_view,
            &histories.nearest[read].default_view,
            &pipeline.sampler,
            &pipeline.depth_sampler,
        )),
    );
    let attach = |view| {
        Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: Operations::default() })
    };
    let rain = rain.ready(joining.scene, &mut ctx);
    let veil = rain.as_ref().filter(|rain| rain.veils()).and(pipelines.get_render_pipeline(with_rain));
    let empty = ctx.render_device().create_bind_group(
        "join without rain",
        &pipelines.get_bind_group_layout(&BindGroupLayoutDescriptor::default()),
        &[],
    );
    let picture = histories.toned().unwrap_or_else(|| target.post_process_write().destination);
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("join"),
        color_attachments: &[
            attach(picture),
            attach(&histories.pictures[write].default_view),
            attach(&histories.nearest[write].default_view),
        ],
        ..default()
    });
    pass.set_pipeline(veil.unwrap_or(ready));
    match &rain {
        Some(rain) if veil.is_some() => rain.bind(&mut pass),
        _ => pass.set_bind_group(0, &empty, &[]),
    }
    pass.set_bind_group(1, &bindings, &[]);
    if let Some(tones) = tones {
        pass.set_bind_group(2, tones, &[]);
    }
    pass.draw(0..3, 0..1);
    histories.drawn.store(true, Ordering::Relaxed);
    if let Some(rain) = &rain {
        if tones.is_some() {
            pass.set_bind_group(1, &empty, &[]);
        }
        draw_rain(rain, veil.is_none(), &mut pass);
    }
}
