//! Sharpness, darker corners and grain, in one pass over the finished picture.
//! With an upscaler this must run after it, at the size of the screen: before, grain would be blown up or
//! mistaken for detail.

use super::{
    join::{Histories, Joining},
    last::{LastSteps, Toned},
};
use crate::scene::CurrentFrame;
use bevy::{
    anti_alias::smaa::smaa,
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        FullscreenShader,
        schedule::{Core2d, Core2dSystems, Core3d, Core3dSystems},
        tonemapping::tonemapping,
        upscaling::ViewUpscalingPipeline,
    },
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        extract_component::{ComponentUniforms, DynamicUniformIndex, UniformComponentPlugin},
        render_resource::{
            binding_types::{texture_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, ViewQuery},
        sync_component::{SyncComponent, SyncComponentPlugin},
        sync_world::RenderEntity,
        view::{ExtractedView, ViewTarget},
    },
};

/// On a camera with tone mapping. The numbers are those of [`super::Film`].
#[derive(Component, Clone, Copy, Debug)]
pub struct Finish {
    pub grain: f32,
    pub corners: f32,
    pub sharpness: f32,
}

/// The same for the shader, plus which film frame it is. Film runs at 24 a second.
#[derive(Component, ShaderType, Clone, Copy)]
pub struct FinishTerms {
    grain: f32,
    corners: f32,
    sharpness: f32,
    frame: u32,
}

impl SyncComponent<RenderApp> for Finish {
    type Target = (FinishTerms, FinishPipeline);
}

pub struct FinishPlugin;

impl Plugin for FinishPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "finish.wesl");
        app.add_plugins((SyncComponentPlugin::<Finish>::default(), UniformComponentPlugin::<FinishTerms>::default()));
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(Core3d, draw.after(tonemapping).after(smaa).in_set(Core3dSystems::PostProcess))
            .add_systems(Core2d, draw.after(tonemapping).after(smaa).in_set(Core2dSystems::PostProcess));
    }
}

fn extract(
    mut commands: Commands,
    cameras: Extract<Query<(RenderEntity, &Finish)>>,
    now: Extract<Option<Res<CurrentFrame>>>,
) {
    // The scene's own clock, so that the same moment always gets the same grain.
    let frame = now.as_ref().map_or(0, |now| (now.0.time * 24.0) as u32);
    for (entity, &Finish { grain, corners, sharpness }) in &cameras {
        commands.entity(entity).insert(FinishTerms { grain, corners, sharpness, frame });
    }
}

#[derive(Component)]
pub struct FinishPipeline {
    id: CachedRenderPipelineId,
    format: TextureFormat,
    /// See [`LastSteps::ToScreen`].
    to_screen: bool,
    layout: BindGroupLayoutDescriptor,
}

impl FinishPipeline {
    /// Whether it writes to the screen itself, so that nothing has to be copied there.
    pub(super) fn reaches_screen(&self, pipelines: &PipelineCache) -> bool {
        self.to_screen && pipelines.get_render_pipeline(self.id).is_some()
    }
}

type FinishView =
    (Entity, &'static ExtractedView, &'static ViewTarget, Option<&'static Joining>, Option<&'static FinishPipeline>);

/// The shader is only loaded once a camera needs it.
fn prepare(
    mut commands: Commands,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    cameras: Query<FinishView, With<FinishTerms>>,
) {
    for (camera, view, target, joining, old) in &cameras {
        let last = joining.is_some_and(|joining| joining.steps == LastSteps::ToScreen && joining.toned != Toned::Later);
        let screen = target.out_texture_view_format().filter(|_| last);
        let (format, to_screen) = (screen.unwrap_or(view.target_format), screen.is_some());
        if old.is_some_and(|old| (old.format, old.to_screen) == (format, to_screen)) {
            continue;
        }
        let layout = BindGroupLayoutDescriptor::new(
            "finish",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (texture_2d(TextureSampleType::Float { filterable: false }), uniform_buffer::<FinishTerms>(true)),
            ),
        );
        let id = pipelines.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("finish".into()),
            layout: vec![layout.clone()],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: load_embedded_asset!(assets.as_ref(), "finish.wesl"),
                targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        });
        commands.entity(camera).insert(FinishPipeline { id, format, to_screen, layout });
    }
}

type FinishedView = (
    &'static ViewTarget,
    &'static FinishPipeline,
    &'static DynamicUniformIndex<FinishTerms>,
    Has<ViewUpscalingPipeline>,
    Option<&'static Histories>,
);

fn draw(
    view: ViewQuery<FinishedView>,
    pipelines: Res<PipelineCache>,
    terms: Res<ComponentUniforms<FinishTerms>>,
    mut ctx: RenderContext,
) {
    let (target, finish, index, copied, joined) = view.into_inner();
    let joined = joined.and_then(Histories::toned);
    let (Some(pipeline), Some(terms)) = (pipelines.get_render_pipeline(finish.id), terms.binding()) else { return };
    let (picture, attachment) = if finish.to_screen {
        // It was only just made, and the copy would write over it.
        if copied {
            return;
        }
        // A screen that nothing was drawn on shows whatever was in its memory.
        let Some(screen) = target.out_texture_color_attachment(Some(LinearRgba::BLACK)) else { return };
        (joined.unwrap_or(target.main_texture_view()), screen)
    } else {
        let picture = target.post_process_write();
        let ops = Operations::default();
        (
            joined.unwrap_or(picture.source),
            RenderPassColorAttachment { view: picture.destination, depth_slice: None, resolve_target: None, ops },
        )
    };
    let bindings = ctx.render_device().create_bind_group(
        "finish",
        &pipelines.get_bind_group_layout(&finish.layout),
        &BindGroupEntries::sequential((picture, terms)),
    );
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("finish"),
        color_attachments: &[Some(attachment)],
        ..default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bindings, &[index.index()]);
    pass.draw(0..3, 0..1);
}
