//! Haze by distance, in the color the sky has at the horizon in each direction. So far water and ships sink into
//! the sky behind them, without the hard line that haze of one color leaves. One pass, blended over the picture.
//!
//! It covers what is solid. Glass, spray and hair are drawn after it, over a background that has its haze already, because the
//! pass can't know how far they are. They have none themselves: our spray and wet film are only drawn within 300 m, where it
//! would be a tenth at most.

use super::join::{Joining, Shifting, join};
use crate::scene::CurrentFrame;
use bevy::{
    anti_alias::taa::temporal_anti_alias,
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        FullscreenShader,
        core_3d::{main_opaque_pass_3d, main_transparent_pass_3d},
        prepass::{DepthPrepass, ViewPrepassTextures},
        schedule::{Core2d, Core2dSystems, Core3d, Core3dSystems},
    },
    ecs::query::QueryData,
    pbr::main_transmissive_pass_3d,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        extract_component::{ComponentUniforms, DynamicUniformIndex, UniformComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_cube, texture_depth_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, ViewQuery},
        sync_component::{SyncComponent, SyncComponentPlugin},
        sync_world::RenderEntity,
        texture::GpuImage,
        view::{ExtractedView, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
};

/// On an HDR camera without multisampling.
#[derive(Component, Clone, Debug)]
#[require(DepthPrepass)]
pub struct Haze {
    /// A cubemap whose second level is the blurred sky.
    pub sky: Handle<Image>,
    pub rotation: Quat,
    /// cd/m² for a 1 in the sky.
    pub nits: f32,
    /// Metres after which only 5% of the contrast is left.
    pub visibility: f32,
    /// Metres that stay free of it.
    pub clear: f32,
    /// From 0 to 1.
    pub drizzle: f32,
}

#[derive(Component, ShaderType, Clone, Copy)]
pub struct HazeTerms {
    rotation: Vec4,
    nits: f32,
    density: f32,
    clear: f32,
    drizzle: f32,
    time: f32,
}

#[derive(Component)]
pub struct HazeSky(AssetId<Image>);

impl SyncComponent<RenderApp> for Haze {
    type Target = (HazeTerms, HazeSky, HazePipeline);
}

pub struct HazePlugin;

impl Plugin for HazePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "haze.wesl");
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
            )
            // Smoothing would rub out the drizzle, which falls too far between two pictures.
            .add_systems(Core3d, draw_drizzle.after(temporal_anti_alias).in_set(Core3dSystems::EarlyPostProcess))
            .add_systems(Core2d, draw_drizzle_on_joined.after(join).in_set(Core2dSystems::EarlyPostProcess));
    }
}

fn extract(
    mut commands: Commands,
    cameras: Extract<Query<(RenderEntity, &Haze)>>,
    now: Extract<Option<Res<CurrentFrame>>>,
) {
    let time = now.as_ref().map_or(0.0, |now| now.0.time.rem_euclid(600.0) as f32);
    for (entity, haze) in &cameras {
        let terms = HazeTerms {
            rotation: haze.rotation.inverse().into(),
            nits: haze.nits,
            density: -0.05f32.ln() / haze.visibility,
            clear: haze.clear,
            drizzle: haze.drizzle,
            time,
        };
        commands.entity(entity).insert((terms, HazeSky(haze.sky.id())));
    }
}

#[derive(Component)]
pub struct HazePipeline {
    haze: CachedRenderPipelineId,
    drizzle: CachedRenderPipelineId,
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
                ),
            ),
        );
        let pipeline = |name: &'static str| RenderPipelineDescriptor {
            label: Some(name.into()),
            layout: vec![layout.clone()],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: load_embedded_asset!(assets.as_ref(), "haze.wesl"),
                entry_point: Some(name.into()),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::COLOR,
                })],
                ..default()
            }),
            ..default()
        };
        let [haze, drizzle] = ["haze", "drizzle"].map(|name| pipelines.queue_render_pipeline(pipeline(name)));
        commands.entity(camera).insert(HazePipeline { haze, drizzle, format, layout });
    }
}

type HazeView = (
    &'static ViewTarget,
    &'static ViewPrepassTextures,
    &'static HazePipeline,
    &'static HazeSky,
    &'static ViewUniformOffset,
    &'static DynamicUniformIndex<HazeTerms>,
    &'static HazeTerms,
);

type Shared<'w> = (
    Res<'w, PipelineCache>,
    Res<'w, ViewUniforms>,
    Res<'w, ComponentUniforms<HazeTerms>>,
    Res<'w, RenderAssets<GpuImage>>,
);

fn draw(view: ViewQuery<HazeView>, shared: Shared, ctx: RenderContext) {
    let view = view.into_inner();
    draw_with(view.2.haze, "haze", view, shared, ctx);
}

fn draw_drizzle(view: ViewQuery<HazeView, Without<Shifting>>, shared: Shared, ctx: RenderContext) {
    let view = view.into_inner();
    if view.6.drizzle > 0.0 {
        draw_with(view.2.drizzle, "drizzle", view, shared, ctx);
    }
}

/// The scene's camera knows where the drops are, but the picture they fall in is the one built out of several.
fn draw_drizzle_on_joined(
    finished: ViewQuery<(&ViewTarget, &Joining)>,
    scenes: Query<HazeView>,
    shared: Shared,
    ctx: RenderContext,
) {
    let (target, joining) = finished.into_inner();
    if let Ok(mut view) = scenes.get(joining.scene)
        && view.6.drizzle > 0.0
    {
        view.0 = target;
        draw_with(view.2.drizzle, "drizzle", view, shared, ctx);
    }
}

fn draw_with(
    pipeline: CachedRenderPipelineId,
    name: &'static str,
    (target, prepass, haze, sky, view, index, _): <HazeView as QueryData>::Item<'_, '_>,
    (pipelines, views, terms, images): Shared,
    mut ctx: RenderContext,
) {
    let (Some(pipeline), Some(views), Some(terms), Some(depth), Some(sky)) = (
        pipelines.get_render_pipeline(pipeline),
        views.uniforms.binding(),
        terms.binding(),
        &prepass.depth,
        images.get(sky.0),
    ) else {
        return;
    };
    let bindings = ctx.render_device().create_bind_group(
        name,
        &pipelines.get_bind_group_layout(&haze.layout),
        &BindGroupEntries::sequential((views, terms, &depth.texture.default_view, &sky.texture_view, &sky.sampler)),
    );
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some(name),
        color_attachments: &[Some(target.get_unsampled_color_attachment())],
        ..default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bindings, &[view.offset, index.index()]);
    pass.draw(0..3, 0..1);
}
