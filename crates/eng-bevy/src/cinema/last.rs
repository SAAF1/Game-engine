//! The end of the picture: glow, tones and sharpness. On a large screen most of what separate steps cost is storing the
//! whole picture and reading it again. So glow and tones can be worked out where [`super::join`] builds the picture up, for
//! each pixel once. The glow is then that of the picture before, moved along with everything else. `tones.wesl` has the
//! same numbers as Bevy's own steps, which still do it for a camera without [`Joined`](super::join::Joined).

use super::{
    finish::FinishPipeline,
    join::{HDR, Histories, Joining, join},
};
use bevy::{
    asset::embedded_asset,
    camera::CameraUpdateSystems,
    core_pipeline::{
        FullscreenShader,
        schedule::{Core2d, Core2dSystems},
        tonemapping::{Tonemapping, TonemappingLuts, ViewTonemappingPipeline, get_lut_bindings, tonemapping},
        upscaling::ViewUpscalingPipeline,
    },
    image::ToExtents,
    math::ops::{exp2, powf},
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_2d, texture_3d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::{FallbackImage, GpuImage},
        view::{ColorGrading, ColorGradingSection, ColorGradingUniform, ExtractedView},
    },
    shader::ShaderDefVal,
};
use std::sync::atomic::{AtomicBool, Ordering};

/// How many steps over the whole picture come after building it up. Only for a picture that is built up out of smaller
/// ones, with sharpness and grain. Read when a [`SceneCamera`](crate::scene::SceneCamera) appears.
#[derive(Resource, clap::ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LastSteps {
    /// Four: glow, tones, sharpness and grain, and a copy to the screen.
    #[default]
    Apart,
    /// Two: sharpness and grain, and the copy. Glow and tones are done while building the picture up.
    InJoin,
    /// One: sharpness and grain straight to the screen. Whatever else is drawn on the same camera would be lost.
    ToScreen,
}

/// Whether the picture has its tones as soon as it is built up, and which.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Toned {
    #[default]
    Later,
    Neutral,
    Film,
}

impl Toned {
    /// `tones.wesl` only knows the grades that `mod.rs` makes. Without the grain dark tones would show steps.
    pub(super) fn of(steps: LastSteps, tones: Option<&Tonemapping>, grade: Option<&ColorGrading>, grain: bool) -> Self {
        let simple = grade.is_none_or(|ColorGrading { global, shadows, midtones, highlights }| {
            let plain = |part: &ColorGradingSection| (part.saturation, part.contrast, part.lift) == (1.0, 1.0, 0.0);
            global.hue == 0.0 && shadows == midtones && midtones == highlights && plain(shadows)
        });
        match tones {
            _ if steps == LastSteps::Apart || !simple || !grain => Self::Later,
            Some(Tonemapping::TonyMcMapface) => Self::Neutral,
            Some(Tonemapping::AgX) => Self::Film,
            _ => Self::Later,
        }
    }

    /// What the joined picture is stored in. With its tones it needs no more than a screen, half as much as its light.
    pub(super) fn format(self) -> TextureFormat {
        if self == Self::Later { HDR } else { TextureFormat::Rgba8UnormSrgb }
    }

    pub(super) fn defs(self) -> Vec<ShaderDefVal> {
        match self {
            Self::Later => vec![],
            Self::Neutral => vec!["TONES".into()],
            Self::Film => vec!["TONES".into(), "FILM".into()],
        }
    }
}

pub struct LastPlugin;

impl Plugin for LastPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "tones.wesl");
        app.init_resource::<LastSteps>();
        app.add_systems(PostUpdate, fit_glow.after(CameraUpdateSystems).run_if(resource_exists::<RenderDevice>));
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .add_systems(
                Render,
                (
                    take_glow.after(RenderSystems::ExtractCommands).before(RenderSystems::PrepareAssets),
                    prepare_glow.in_set(RenderSystems::PrepareResources),
                    bind_tones.in_set(RenderSystems::PrepareBindGroups),
                    skip_other_steps.after(RenderSystems::Prepare).before(RenderSystems::Render),
                ),
            )
            .add_systems(Core2d, spread.after(join).before(tonemapping).in_set(Core2dSystems::PostProcess));
    }
}

/// Glow is worked out in a picture of a fixed height, so in a wide and very low window that picture would get wider than
/// graphics cards allow, which ends the program. Bevy's own step has the same limit.
fn fit_glow(device: Res<RenderDevice>, mut cameras: Query<(&Camera, &mut Bloom)>) {
    for (camera, mut glow) in &mut cameras {
        let Some(size) = camera.physical_viewport_size() else { continue };
        let height = glow_height(size, device.limits().max_texture_dimension_2d);
        if glow.max_mip_dimension != height {
            glow.max_mip_dimension = height;
        }
    }
}

fn glow_height(picture: UVec2, widest: u32) -> u32 {
    // A little less, because a picture drawn smaller and built up isn't of quite the same shape.
    let fits = 0.9 * widest as f32 * picture.y as f32 / picture.x.max(1) as f32;
    (fits as u32).clamp(8, Bloom::NATURAL.max_mip_dimension)
}

/// The glow that Bevy would add in a step of its own.
#[derive(Component)]
pub struct TakenGlow(Bloom);

fn take_glow(mut commands: Commands, cameras: Query<(Entity, &Joining, Option<&Bloom>)>) {
    for (camera, joining, glow) in &cameras {
        let mut camera = commands.entity(camera);
        match glow.filter(|_| joining.toned != Toned::Later) {
            Some(glow) => _ = camera.insert(TakenGlow(glow.clone())).remove::<Bloom>(),
            None => _ = camera.remove::<(TakenGlow, Glow)>(),
        }
        if joining.toned == Toned::Later {
            camera.remove::<TonesReady>();
        }
    }
}

/// They only run for a camera that has their pipelines.
fn skip_other_steps(
    mut commands: Commands,
    pipelines: Res<PipelineCache>,
    cameras: Query<(Entity, &Joining, Option<&FinishPipeline>)>,
) {
    for (camera, _, finish) in cameras.iter().filter(|(_, joining, _)| joining.toned != Toned::Later) {
        let mut camera = commands.entity(camera);
        camera.remove::<ViewTonemappingPipeline>();
        if finish.is_some_and(|finish| finish.reaches_screen(&pipelines)) {
            camera.remove::<ViewUpscalingPipeline>();
        }
    }
}

/// As in Bevy's `bloom.wesl`.
#[derive(ShaderType, Clone, Copy)]
struct GlowTerms {
    threshold: Vec4,
    viewport: Vec4,
    scale: Vec2,
    aspect: f32,
}

/// As in Bevy, which has room for everything but the finest glow in few bits.
const GLOW: TextureFormat = TextureFormat::Rg11b10Ufloat;

/// The glow of the last picture, for the next one.
#[derive(Component)]
pub struct Glow {
    /// Ever smaller pictures.
    levels: Vec<TextureView>,
    /// The largest of them again, smooth enough to be spread over the whole picture with one read a pixel.
    soft: TextureView,
    size: UVec2,
    /// Whether the last picture left some that belongs to this one.
    usable: bool,
    /// Whether this frame wrote something. Only known once it is drawn.
    drawn: AtomicBool,
}

#[derive(Resource)]
struct GlowPipelines {
    first: CachedRenderPipelineId,
    down: CachedRenderPipelineId,
    up: CachedRenderPipelineId,
    soft: CachedRenderPipelineId,
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
}

/// How much of a level comes from the next coarser one. The same as Bevy's own function, which is private.
fn share_of(glow: &Bloom, level: u32, levels: u32) -> f32 {
    let at = level as f32 / (levels - 1) as f32;
    let boost = (1.0 - powf(1.0 - at, 1.0 / (1.0 - glow.low_frequency_boost_curvature))) * glow.low_frequency_boost;
    let pass = 1.0 - ((at - glow.high_pass_frequency) / glow.high_pass_frequency).clamp(0.0, 1.0);
    (glow.intensity + boost * (1.0 - glow.intensity)) * pass
}

fn prepare_glow(
    mut commands: Commands,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    device: Res<RenderDevice>,
    ready: Option<Res<GlowPipelines>>,
    mut cameras: Query<(Entity, &ExtractedView, &Joining, &TakenGlow, Option<&mut Glow>)>,
) {
    if ready.is_none() && !cameras.is_empty() {
        commands.insert_resource(glow_pipelines(&pipelines, &whole_picture, &assets, &device));
    }
    for (camera, view, joining, TakenGlow(glow), old) in &mut cameras {
        let full = view.viewport.zw().max(UVec2::ONE);
        let levels = glow.max_mip_dimension.ilog2().max(2) - 1;
        let share = glow.max_mip_dimension as f32 / full.y as f32;
        let size = (full.as_vec2() * share).round().as_uvec2().max(UVec2::ONE);
        if let Some(mut old) = old.filter(|old| (old.size, old.levels.len()) == (size, levels as usize)) {
            old.usable = std::mem::take(old.drawn.get_mut()) && !joining.fresh;
            continue;
        }
        let picture = |label, mip_level_count| {
            device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: size.to_extents(),
                mip_level_count,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: GLOW,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let whole = picture("glow", levels);
        let level = |level| {
            whole.create_view(&TextureViewDescriptor { base_mip_level: level, mip_level_count: Some(1), ..default() })
        };
        commands.entity(camera).insert(Glow {
            levels: (0..levels).map(level).collect(),
            soft: picture("soft glow", 1).create_view(&default()),
            size,
            usable: false,
            drawn: default(),
        });
    }
}

fn glow_pipelines(
    pipelines: &PipelineCache,
    whole_picture: &FullscreenShader,
    assets: &AssetServer,
    device: &RenderDevice,
) -> GlowPipelines {
    let layout = BindGroupLayoutDescriptor::new(
        "glow",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer::<GlowTerms>(false),
            ),
        ),
    );
    let shader: Handle<Shader> = assets.load("embedded://bevy_post_process/bloom/bloom.wesl");
    let pipeline = |entry: &'static str, defs: &[&'static str], blend| {
        pipelines.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some(format!("glow_{entry}").into()),
            layout: vec![layout.clone()],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: shader.clone(),
                shader_defs: defs.iter().map(|&name| name.into()).collect(),
                entry_point: Some(entry.into()),
                targets: vec![Some(ColorTargetState { format: GLOW, blend, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        })
    };
    let mixed = BlendComponent {
        src_factor: BlendFactor::Constant,
        dst_factor: BlendFactor::OneMinusConstant,
        operation: BlendOperation::Add,
    };
    let mixed = BlendState { color: mixed, alpha: mixed };
    GlowPipelines {
        // From what `join.wesl` keeps, because the picture itself has its tones already.
        first: pipeline("downsample_first", &["FIRST_DOWNSAMPLE", "UNIFORM_SCALE", "DIMMED"], None),
        down: pipeline("downsample", &["UNIFORM_SCALE"], None),
        up: pipeline("upsample", &[], Some(mixed)),
        soft: pipeline("upsample", &[], None),
        sampler: device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
        layout,
    }
}

/// As in `tones.wesl`.
#[derive(ShaderType, Clone, Copy)]
struct Tones {
    white: Mat3,
    gain: f32,
    power: f32,
    saturation: f32,
    glow: f32,
}

impl Tones {
    fn of(grade: &ColorGrading, glow: f32) -> Self {
        let power = 1.0 / grade.midtones.gamma;
        Self {
            white: ColorGradingUniform::from(grade.clone()).balance,
            gain: grade.midtones.gain * exp2(grade.global.exposure / power),
            power,
            saturation: grade.global.post_saturation,
            glow,
        }
    }
}

/// What `tones.wesl` reads. The rain needs it too, because it falls before a picture that has its tones.
#[derive(Component)]
pub struct TonesReady(pub(super) BindGroup);

pub(super) fn layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "tones",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                uniform_buffer::<Tones>(false),
                texture_3d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_2d(TextureSampleType::Float { filterable: true }),
            ),
        ),
    )
}

type TonedView = (Entity, &'static Joining, &'static ExtractedView, Option<(&'static TakenGlow, &'static Glow)>);

fn bind_tones(
    mut commands: Commands,
    pipelines: Res<PipelineCache>,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    (images, tables, fallback): (Res<RenderAssets<GpuImage>>, Res<TonemappingLuts>, Res<FallbackImage>),
    cameras: Query<TonedView>,
) {
    for (camera, joining, view, glow) in &cameras {
        let tones = match joining.toned {
            Toned::Later => continue,
            Toned::Neutral => Tonemapping::TonyMcMapface,
            Toned::Film => Tonemapping::AgX,
        };
        let glow = glow.filter(|(_, glow)| glow.usable);
        let share = glow.map_or(0.0, |(TakenGlow(terms), glow)| share_of(terms, 0, glow.levels.len() as u32));
        let mut terms = UniformBuffer::from(Tones::of(&view.color_grading, share));
        terms.write_buffer(&device, &queue);
        let (table, table_sampler) = get_lut_bindings(&images, &tables, &tones, &fallback);
        let bindings = device.create_bind_group(
            "tones",
            &pipelines.get_bind_group_layout(&layout()),
            &BindGroupEntries::sequential((
                &terms,
                table,
                table_sampler,
                glow.map_or(&fallback.d2.texture_view, |(_, glow)| &glow.soft),
            )),
        );
        commands.entity(camera).insert(TonesReady(bindings));
    }
}

/// Makes ever smaller pictures of the light, and adds them up again from the smallest to the largest.
fn spread(
    view: ViewQuery<(&Histories, &TakenGlow, &Glow)>,
    glows: Option<Res<GlowPipelines>>,
    pipelines: Res<PipelineCache>,
    queue: Res<RenderQueue>,
    mut ctx: RenderContext,
) {
    let (histories, TakenGlow(glow), small) = view.into_inner();
    let (Some(glows), Some(picture)) = (glows, histories.written()) else { return };
    let ready = [glows.first, glows.down, glows.up, glows.soft].map(|id| pipelines.get_render_pipeline(id));
    let [Some(first), Some(down), Some(up), Some(soft)] = ready else { return };
    let mut terms = UniformBuffer::from(GlowTerms {
        threshold: Vec4::ZERO,
        viewport: Vec4::new(0.0, 0.0, 1.0, 1.0),
        scale: Vec2::ONE,
        aspect: small.size.x as f32 / small.size.y as f32,
    });
    terms.write_buffer(ctx.render_device(), &queue);
    let layout = pipelines.get_bind_group_layout(&glows.layout);
    let mut step = |from: &TextureView, to: &TextureView, pipeline: &RenderPipeline, share: Option<f32>| {
        let entries = BindGroupEntries::sequential((from, &glows.sampler, &terms));
        let bindings = ctx.render_device().create_bind_group("glow", &layout, &entries);
        let load = if share.is_some() { LoadOp::Load } else { LoadOp::Clear(default()) };
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("glow"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: to,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load, store: StoreOp::Store },
            })],
            ..default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        if let Some(share) = share {
            pass.set_blend_constant(LinearRgba::gray(share).into());
        }
        pass.draw(0..3, 0..1);
    };
    step(picture, &small.levels[0], first, None);
    for pair in small.levels.windows(2) {
        step(&pair[0], &pair[1], down, None);
    }
    for (level, pair) in small.levels.windows(2).enumerate().rev() {
        step(&pair[1], &pair[0], up, Some(share_of(glow, level as u32 + 1, small.levels.len() as u32)));
    }
    step(&small.levels[0], &small.soft, soft, None);
    small.drawn.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glow_fits_the_graphics_card_in_a_window_of_any_shape() {
        assert_eq!(glow_height(UVec2::new(2560, 1440), 16384), 512);
        assert_eq!(glow_height(UVec2::new(1200, 3000), 8192), 512);
        for (x, y) in [(1920, 115), (1920, 55), (3840, 60), (7680, 120), (5120, 20)] {
            for widest in [8192, 16384] {
                let height = glow_height(UVec2::new(x, y), widest);
                assert!(height >= 8 && x * height / y < widest, "{x} by {y}: {height} on {widest}");
            }
        }
    }
}
