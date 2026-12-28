//! Everything that is done to the picture after [`super::join`], in one step that writes straight to the screen: glow,
//! tones, sharpness, darker corners and grain. On a large screen most of what the separate steps cost is storing the whole
//! picture and reading it again. What each step does is the same as in Bevy's bloom and tone mapping and in `finish.rs`,
//! which still do it for a camera without [`Joined`](super::join::Joined).

use super::{
    finish::{FinishPipeline, FinishTerms},
    join::Joining,
};
use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    camera::CameraUpdateSystems,
    core_pipeline::{
        FullscreenShader,
        schedule::{Core2d, Core2dSystems},
        tonemapping::{
            DebandDither, Tonemapping, TonemappingLuts, ViewTonemappingPipeline, get_lut_bind_group_layout_entries,
            get_lut_bindings,
        },
        upscaling::ViewUpscalingPipeline,
    },
    image::ToExtents,
    math::ops::powf,
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::{CachedTexture, FallbackImage, GpuImage, TextureCache},
        view::{ExtractedView, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
    shader::ShaderDefVal,
};

/// Whether the end of the picture is one step, or one each for glow, tones and sharpness. One step takes the graphics
/// card less time by its own marks, but on an M1 Pro whole pictures took 0.5 to 1.4 ms longer in all six scenes. Read
/// when a [`SceneCamera`](crate::scene::SceneCamera) appears.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OneLastStep(pub bool);

pub struct LastPlugin;

impl Plugin for LastPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "last.wesl");
        app.init_resource::<OneLastStep>();
        app.add_systems(PostUpdate, fit_glow.after(CameraUpdateSystems).run_if(resource_exists::<RenderDevice>));
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .add_systems(
                Render,
                (
                    take_glow.after(RenderSystems::ExtractCommands).before(RenderSystems::PrepareAssets),
                    (prepare_glow, prepare).in_set(RenderSystems::PrepareResources),
                    skip_other_steps.after(RenderSystems::Prepare).before(RenderSystems::Render),
                ),
            )
            .add_systems(Core2d, draw.in_set(Core2dSystems::PostProcess));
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
struct Glow(Bloom);

fn take_glow(mut commands: Commands, cameras: Query<(Entity, &Joining, Option<&Bloom>)>) {
    for (camera, joining, glow) in &cameras {
        let mut camera = commands.entity(camera);
        match glow.filter(|_| joining.one_step) {
            Some(glow) => _ = camera.insert(Glow(glow.clone())).remove::<Bloom>(),
            None => _ = camera.remove::<Glow>(),
        }
    }
}

/// They only run for a camera that has their pipelines.
fn skip_other_steps(mut commands: Commands, cameras: Query<(Entity, &Joining)>) {
    for (camera, _) in cameras.iter().filter(|(_, joining)| joining.one_step) {
        commands.entity(camera).remove::<(ViewTonemappingPipeline, FinishPipeline, ViewUpscalingPipeline)>();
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

#[derive(Component)]
struct GlowPicture {
    whole: CachedTexture,
    levels: u32,
}

impl GlowPicture {
    fn level(&self, level: u32) -> TextureView {
        self.whole.texture.create_view(&TextureViewDescriptor {
            base_mip_level: level,
            mip_level_count: Some(1),
            ..default()
        })
    }
}

#[derive(Resource)]
struct GlowPipelines {
    first: CachedRenderPipelineId,
    down: CachedRenderPipelineId,
    up: CachedRenderPipelineId,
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

#[allow(clippy::too_many_arguments)]
fn prepare_glow(
    mut commands: Commands,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    device: Res<RenderDevice>,
    mut textures: ResMut<TextureCache>,
    ready: Option<Res<GlowPipelines>>,
    cameras: Query<(Entity, &ViewTarget, &Glow)>,
) {
    if ready.is_none() && !cameras.is_empty() {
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
        let pipeline = |entry: &'static str, defs: Vec<ShaderDefVal>, blend| {
            pipelines.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(format!("glow_{entry}").into()),
                layout: vec![layout.clone()],
                vertex: whole_picture.to_vertex_state(),
                fragment: Some(FragmentState {
                    shader: shader.clone(),
                    shader_defs: defs,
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
        commands.insert_resource(GlowPipelines {
            first: pipeline("downsample_first", vec!["FIRST_DOWNSAMPLE".into(), "UNIFORM_SCALE".into()], None),
            down: pipeline("downsample", vec!["UNIFORM_SCALE".into()], None),
            up: pipeline("upsample", vec![], Some(mixed)),
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..default()
            }),
            layout,
        });
    }
    for (camera, target, Glow(glow)) in &cameras {
        let full = target.main_texture().size();
        let levels = glow.max_mip_dimension.ilog2().max(2) - 1;
        let share = glow.max_mip_dimension as f32 / full.height as f32;
        let size = (Vec2::new(full.width as f32, full.height as f32) * share).round().as_uvec2().max(UVec2::ONE);
        let picture = TextureDescriptor {
            label: Some("glow"),
            size: size.to_extents(),
            mip_level_count: levels,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: GLOW,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        commands.entity(camera).insert(GlowPicture { whole: textures.get(&device, picture), levels });
    }
}

#[derive(ShaderType, Clone, Copy, Default)]
struct Terms {
    grain: f32,
    corners: f32,
    sharpness: f32,
    frame: u32,
    /// How much of the finished picture is glow.
    glow: f32,
}

/// What else the shader depends on.
#[derive(Clone, Copy, PartialEq)]
struct Kind {
    format: TextureFormat,
    tones: Tonemapping,
    dither: bool,
    hue: bool,
    white: bool,
    sections: bool,
}

#[derive(Component)]
struct LastPipeline {
    id: CachedRenderPipelineId,
    kind: Kind,
}

#[derive(Resource)]
struct LastLayout {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
}

type LastView = (
    Entity,
    &'static Joining,
    &'static ViewTarget,
    &'static ExtractedView,
    Option<&'static Tonemapping>,
    Option<&'static DebandDither>,
    Option<&'static LastPipeline>,
);

/// The shader is only loaded once a camera needs it.
fn prepare(
    mut commands: Commands,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    device: Res<RenderDevice>,
    shared: Option<Res<LastLayout>>,
    cameras: Query<LastView>,
) {
    let made = LastLayout {
        layout: BindGroupLayoutDescriptor::new(
            "last",
            &DynamicBindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    uniform_buffer::<ViewUniform>(true),
                    uniform_buffer::<Terms>(false),
                    texture_2d(TextureSampleType::Float { filterable: false }),
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                ),
            )
            .extend_sequential(<(_, _)>::from(get_lut_bind_group_layout_entries())),
        ),
        sampler: match &shared {
            Some(shared) => shared.sampler.clone(),
            None => device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..default()
            }),
        },
    };
    for (camera, joining, target, view, tones, dither, old) in &cameras {
        let Some(format) = target.out_texture_view_format().filter(|_| joining.one_step) else { continue };
        let grade = &view.color_grading;
        let tones = tones.copied().unwrap_or(Tonemapping::None);
        let kind = Kind {
            format,
            tones,
            dither: tones.is_enabled() && dither == Some(&DebandDither::Enabled),
            hue: grade.global.hue != 0.0,
            white: grade.global.temperature != 0.0 || grade.global.tint != 0.0,
            sections: grade.all_sections().any(|section| *section != default()),
        };
        if old.is_some_and(|old| old.kind == kind) {
            continue;
        }
        let mut defs = vec![
            ShaderDefVal::UInt("TONEMAPPING_LUT_TEXTURE_BINDING_INDEX".into(), 5),
            ShaderDefVal::UInt("TONEMAPPING_LUT_SAMPLER_BINDING_INDEX".into(), 6),
            match tones {
                Tonemapping::AgX => "TONEMAP_METHOD_AGX",
                Tonemapping::TonyMcMapface => "TONEMAP_METHOD_TONY_MC_MAPFACE",
                _ => "TONEMAP_METHOD_LINEAR",
            }
            .into(),
        ];
        let when = [
            (tones.is_enabled(), "TONES"),
            (kind.dither, "DEBAND_DITHER"),
            (kind.hue, "HUE_ROTATE"),
            (kind.white, "WHITE_BALANCE"),
            (kind.sections, "SECTIONAL_COLOR_GRADING"),
        ];
        defs.extend(when.into_iter().filter(|(on, _)| *on).map(|(_, name)| name.into()));
        let id = pipelines.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("last".into()),
            layout: vec![made.layout.clone()],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: load_embedded_asset!(assets.as_ref(), "last.wesl"),
                shader_defs: defs,
                targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        });
        commands.entity(camera).insert(LastPipeline { id, kind });
    }
    if shared.is_none() {
        commands.insert_resource(made);
    }
}

type Drawn = (
    &'static Joining,
    &'static ViewTarget,
    &'static LastPipeline,
    &'static ViewUniformOffset,
    Option<&'static FinishTerms>,
    Option<(&'static Glow, &'static GlowPicture)>,
);

type Shared<'w> = (
    Res<'w, PipelineCache>,
    Res<'w, RenderQueue>,
    Res<'w, ViewUniforms>,
    Res<'w, RenderAssets<GpuImage>>,
    Res<'w, TonemappingLuts>,
    Res<'w, FallbackImage>,
);

fn draw(
    view: ViewQuery<Drawn>,
    (pipelines, queue, views, images, luts, fallback): Shared,
    shared: Option<Res<LastLayout>>,
    glows: Option<Res<GlowPipelines>>,
    mut ctx: RenderContext,
) {
    let (joining, target, last, offset, finish, glow) = view.into_inner();
    if !joining.one_step {
        return;
    }
    let picture = target.main_texture_view();
    let glowing = glow.zip(glows).and_then(|((Glow(glow), small), glows)| {
        let share = share_of(glow, 0, small.levels);
        spread(glow, small, &glows, picture, &pipelines, &queue, &mut ctx).then(|| (small.level(0), share))
    });
    // A screen that nothing was drawn on shows whatever was in its memory.
    let Some(attachment) = target.out_texture_color_attachment(Some(LinearRgba::BLACK)) else { return };
    let ready = pipelines.get_render_pipeline(last.id).zip(shared).zip(views.uniforms.binding());
    let bindings = ready.map(|((pipeline, shared), views)| {
        let mut terms = Terms { glow: glowing.as_ref().map_or(0.0, |(_, share)| *share), ..default() };
        if let Some(finish) = finish {
            (terms.grain, terms.corners) = (finish.grain, finish.corners);
            (terms.sharpness, terms.frame) = (finish.sharpness, finish.frame);
        }
        let mut terms = UniformBuffer::from(terms);
        terms.write_buffer(ctx.render_device(), &queue);
        let (lut, lut_sampler) = get_lut_bindings(&images, &luts, &last.kind.tones, &fallback);
        let bindings = ctx.render_device().create_bind_group(
            "last",
            &pipelines.get_bind_group_layout(&shared.layout),
            &BindGroupEntries::sequential((
                views,
                &terms,
                picture,
                glowing.as_ref().map_or(&fallback.d2.texture_view, |(view, _)| view),
                &shared.sampler,
                lut,
                lut_sampler,
            )),
        );
        (pipeline, bindings)
    });
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("last"),
        color_attachments: &[Some(attachment)],
        ..default()
    });
    if let Some((pipeline, bindings)) = &bindings {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bindings, &[offset.offset]);
        pass.draw(0..3, 0..1);
    }
}

/// Makes ever smaller pictures of the bright parts, and adds them up again from the smallest to the largest.
fn spread(
    glow: &Bloom,
    small: &GlowPicture,
    glows: &GlowPipelines,
    picture: &TextureView,
    pipelines: &PipelineCache,
    queue: &RenderQueue,
    ctx: &mut RenderContext,
) -> bool {
    let ready = [glows.first, glows.down, glows.up].map(|id| pipelines.get_render_pipeline(id));
    let [Some(first), Some(down), Some(up)] = ready else { return false };
    let mut terms = UniformBuffer::from(GlowTerms {
        threshold: Vec4::ZERO,
        viewport: Vec4::new(0.0, 0.0, 1.0, 1.0),
        scale: Vec2::ONE,
        aspect: small.whole.texture.width() as f32 / small.whole.texture.height() as f32,
    });
    terms.write_buffer(ctx.render_device(), queue);
    let layout = pipelines.get_bind_group_layout(&glows.layout);
    let views: Vec<_> = (0..small.levels).map(|level| small.level(level)).collect();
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
    step(picture, &views[0], first, None);
    for pair in views.windows(2) {
        step(&pair[0], &pair[1], down, None);
    }
    for (level, pair) in views.windows(2).enumerate().rev() {
        step(&pair[1], &pair[0], up, Some(share_of(glow, level as u32 + 1, small.levels)));
    }
    true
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
