//! What stands on a wet floor is mirrored in it. The floor's own shader only knows the sky, and a deck that mirrors nothing else
//! looks like gray paint. One pass over the picture, that stops at once wherever nothing is wet. Only runs while something is.
//!
//! Small things are only mirrored where the picture shows them. Large flat ones, such as sails, are in a list, see `flats.rs`.
//! Elsewhere the sky stays.

use super::flats::{self, FlatsNear, Listed, add_flats};
use crate::surface::{HowWet, WetPlaces};
use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        FullscreenShader,
        core_3d::main_opaque_pass_3d,
        prepass::{DepthPrepass, ViewPrepassTextures},
        schedule::{Core3d, Core3dSystems},
    },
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
        texture::GpuImage,
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
};

/// Drier than this, nothing shines enough.
const DAMP: f32 = 0.25;

/// On an HDR camera without multisampling.
#[derive(Component, Clone, Debug)]
#[require(DepthPrepass)]
pub struct Gleam {
    /// A cubemap whose higher levels are ever more blurred. The one the surfaces mirror.
    pub sky: Handle<Image>,
    pub rotation: Quat,
    /// cd/m² for a 1 in the sky.
    pub nits: f32,
    /// The way sunlight goes, and its lux. Zero without a sun.
    pub sunlight: Vec3,
    pub sun: Vec3,
    /// One ray a pixel where pictures are smoothed over time, another in each. Otherwise three, as in single pictures.
    pub one_ray: bool,
}

#[derive(Component, ShaderType, Clone, Copy)]
pub struct GleamTerms {
    /// Turns a direction in the world into one in the sky.
    rotation: Vec4,
    nits: f32,
    one_ray: u32,
    large: FlatsNear,
}

#[derive(Component)]
pub struct GleamSky(AssetId<Image>);

impl SyncComponent<RenderApp> for Gleam {
    type Target = (GleamTerms, GleamSky, GleamPipeline);
}

pub struct GleamPlugin;

impl Plugin for GleamPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "gleam.wesl");
        app.add_plugins((SyncComponentPlugin::<Gleam>::default(), UniformComponentPlugin::<GleamTerms>::default()));
        add_flats(app);
        // Only looked for once something is wet.
        app.add_systems(
            PostUpdate,
            (flats::find.run_if(any_with_component::<Gleam>).run_if(anything_wet), flats::list)
                .chain()
                .in_set(Listed)
                .after(TransformSystems::Propagate),
        );
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, prepare.in_set(RenderSystems::Prepare))
            // Before the haze, which then lies over reflections as well.
            .add_systems(
                Core3d,
                draw.after(main_opaque_pass_3d).before(super::haze::draw).in_set(Core3dSystems::MainPass),
            );
    }
}

fn anything_wet(everywhere: Option<Res<HowWet>>, places: Option<Res<WetPlaces>>) -> bool {
    let splashed = places.map_or(0.0, |places| places.wettest());
    everywhere.map_or(0.0, |wet| wet.get()).max(splashed) > DAMP
}

fn extract(
    mut commands: Commands,
    cameras: Extract<Query<(RenderEntity, &Gleam)>>,
    large: Extract<Res<FlatsNear>>,
    everywhere: Extract<Option<Res<HowWet>>>,
    places: Extract<Option<Res<WetPlaces>>>,
) {
    let splashed = places.as_ref().map_or(0.0, |places| places.wettest());
    let wet = everywhere.as_ref().map_or(0.0, |wet| wet.get()).max(splashed) > DAMP;
    for (entity, gleam) in &cameras {
        let mut entity = commands.entity(entity);
        if wet {
            let terms = GleamTerms {
                rotation: gleam.rotation.inverse().into(),
                nits: gleam.nits,
                one_ray: gleam.one_ray as u32,
                large: **large,
            };
            entity.insert((terms, GleamSky(gleam.sky.id())));
        } else {
            entity.remove::<(GleamTerms, GleamSky)>();
        }
    }
}

#[derive(Component)]
pub struct GleamPipeline {
    id: CachedRenderPipelineId,
    format: TextureFormat,
    layout: BindGroupLayoutDescriptor,
}

/// The shader is only loaded once something is wet.
fn prepare(
    mut commands: Commands,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    cameras: Query<(Entity, &ExtractedView, Option<&GleamPipeline>), With<GleamTerms>>,
) {
    for (camera, view, old) in &cameras {
        let format = view.target_format;
        if old.is_some_and(|old| old.format == format) {
            continue;
        }
        let layout = BindGroupLayoutDescriptor::new(
            "gleam",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    uniform_buffer::<ViewUniform>(true),
                    uniform_buffer::<GleamTerms>(true),
                    texture_2d(TextureSampleType::Float { filterable: false }),
                    texture_depth_2d(),
                    texture_cube(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    texture_depth_2d(),
                ),
            ),
        );
        let id = pipelines.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("gleam".into()),
            layout: vec![layout.clone()],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: load_embedded_asset!(assets.as_ref(), "gleam.wesl"),
                entry_point: Some("mirror".into()),
                targets: vec![Some(format.into())],
                ..default()
            }),
            ..default()
        });
        commands.entity(camera).insert(GleamPipeline { id, format, layout });
    }
}

type GleamView = (
    &'static ViewTarget,
    &'static ViewDepthStencilTexture,
    &'static ViewPrepassTextures,
    &'static GleamPipeline,
    &'static GleamSky,
    &'static ViewUniformOffset,
    &'static DynamicUniformIndex<GleamTerms>,
);

fn draw(
    view: ViewQuery<GleamView>,
    pipelines: Res<PipelineCache>,
    views: Res<ViewUniforms>,
    terms: Res<ComponentUniforms<GleamTerms>>,
    images: Res<RenderAssets<GpuImage>>,
    mut ctx: RenderContext,
) {
    let (target, finished, prepass, gleam, sky, view, index) = view.into_inner();
    let (Some(pipeline), Some(views), Some(terms), Some(depth), Some(finished), Some(sky)) = (
        pipelines.get_render_pipeline(gleam.id),
        views.uniforms.binding(),
        terms.binding(),
        &prepass.depth,
        finished.attachment.depth_stencil_views().depth_only_view(),
        images.get(sky.0),
    ) else {
        return;
    };
    let pictures = target.post_process_write();
    let bindings = ctx.render_device().create_bind_group(
        "gleam",
        &pipelines.get_bind_group_layout(&gleam.layout),
        &BindGroupEntries::sequential((
            views,
            terms,
            pictures.source,
            &depth.texture.default_view,
            &sky.texture_view,
            &sky.sampler,
            finished,
        )),
    );
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("gleam"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: pictures.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        ..default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bindings, &[view.offset, index.index()]);
    pass.draw(0..3, 0..1);
}
