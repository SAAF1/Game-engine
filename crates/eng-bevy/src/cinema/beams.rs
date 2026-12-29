//! Sunbeams between sails and masts, through hatches and windows, the glow around lamps, and specks of dust in both: see
//! `beams.wesl`. The haze has the air far away.

use super::{fog::BoxTerms, haze, replaced};
use crate::scene::{CurrentFrame, Origin};
use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        FullscreenShader,
        core_3d::main_transparent_pass_3d,
        schedule::{Core3d, Core3dSystems},
    },
    pbr::{
        ExtractedPointLight, GlobalClusterableObjectMeta, MeshPipeline, MeshPipelineSystems, MeshPipelineViewLayouts,
        MeshViewBindGroup, ViewKeyCache,
    },
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{ComponentUniforms, DynamicUniformIndex, UniformComponentPlugin},
        render_resource::{
            binding_types::{texture_2d, texture_depth_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        sync_component::{SyncComponent, SyncComponentPlugin},
        sync_world::RenderEntity,
        texture::{CachedTexture, TextureCache},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
};

/// On a camera with [`super::Haze`].
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Beams {
    /// Metres after which the air has sent on two thirds of the light.
    pub clear: f32,
    /// How much it hangs in wisps, from 0 to 1.
    pub uneven: f32,
    /// Without one only lamps shine in it.
    pub sun: bool,
}

/// Specks of dust that hang in the air of a room and go where it goes. Outdoors the wind has taken them.
#[derive(Resource, Clone, Copy, Default)]
pub struct Dust {
    /// How much of it one sees, from 0 to 1.
    pub much: f32,
    /// From Bevy's space to that of the room.
    pub rides: Mat4,
}

#[derive(Component, ShaderType, Clone, Copy)]
pub struct BeamTerms {
    thick: f32,
    uneven: f32,
    origin: Vec3,
    sun: u32,
    /// Where Bevy keeps the lamps that light up most of the air, and how many there are.
    lamps: UVec4,
    count: u32,
    dust: f32,
    rides: Mat4,
}

impl SyncComponent<RenderApp> for Beams {
    type Target = (BeamTerms, BeamPipelines, Small);
}

pub struct BeamsPlugin;

impl Plugin for BeamsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dust>();
        embedded_asset!(app, "beams.wesl");
        replaced::try_out(app, "eng_bevy/cinema/beams.wesl");
        app.add_plugins((SyncComponentPlugin::<Beams>::default(), UniformComponentPlugin::<BeamTerms>::default()));
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .add_systems(ExtractSchedule, extract)
            .add_systems(RenderStartup, start.after(MeshPipelineSystems))
            .add_systems(Render, find_lamps.in_set(RenderSystems::Queue))
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            // Smoke, spray and glass are drawn over them.
            .add_systems(
                Core3d,
                draw.after(haze::draw).before(main_transparent_pass_3d).in_set(Core3dSystems::MainPass),
            );
    }
}

/// Metres after which the wisps repeat, for exact numbers far out.
const PERIOD: f64 = 4096.0;

fn extract(
    mut commands: Commands,
    cameras: Extract<Query<(RenderEntity, &Beams)>>,
    now: Extract<Option<Res<CurrentFrame>>>,
    origin: Extract<Option<Res<Origin>>>,
    dust: Extract<Res<Dust>>,
) {
    let now = now.as_ref().map_or(0.0, |now| now.0.time);
    let origin = origin.as_ref().map_or(default(), |origin| origin.0);
    let origin = Vec3::new(
        (origin.x - 0.8 * now).rem_euclid(PERIOD) as f32,
        (origin.y - 0.1 * now).rem_euclid(PERIOD) as f32,
        origin.z.rem_euclid(PERIOD) as f32,
    );
    for (entity, beams) in &cameras {
        commands.entity(entity).insert(BeamTerms {
            thick: 1.0 / beams.clear,
            uneven: beams.uneven,
            origin,
            sun: beams.sun.into(),
            lamps: UVec4::ZERO,
            count: 0,
            dust: dust.much,
            rides: dust.rides,
        });
    }
}

/// The four that look brightest from the camera. Bevy has just numbered them for this picture.
fn find_lamps(
    lamps: Query<(Entity, &ExtractedPointLight)>,
    numbers: Res<GlobalClusterableObjectMeta>,
    mut cameras: Query<(&ExtractedView, Option<&mut BeamTerms>, Option<&mut BoxTerms>)>,
) {
    for (view, mut beams, mut fog) in &mut cameras {
        if beams.is_none() && fog.is_none() {
            continue;
        }
        let eye = view.world_from_view.translation();
        let bright =
            |lamp: &ExtractedPointLight| lamp.intensity / lamp.transform.translation().distance_squared(eye).max(0.01);
        let mut found: Vec<_> = lamps
            .iter()
            .filter(|(_, lamp)| lamp.spot_light_angles.is_none())
            .filter_map(|(entity, lamp)| Some((bright(lamp), *numbers.entity_to_index.get(&entity)?)))
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        found.truncate(4);
        let count = found.len() as u32;
        let mut numbers = UVec4::ZERO;
        for (i, (_, number)) in found.into_iter().enumerate() {
            numbers[i] = number as u32;
        }
        if let Some(beams) = &mut beams {
            (beams.count, beams.lamps) = (count, numbers);
        }
        if let Some(fog) = &mut fog {
            (fog.count, fog.lamps) = (count, numbers);
        }
    }
}

#[derive(Resource)]
struct Layouts {
    view: MeshPipelineViewLayouts,
    own: BindGroupLayoutDescriptor,
}

fn start(mut commands: Commands, mesh: Res<MeshPipeline>) {
    let own = BindGroupLayoutDescriptor::new(
        "beams",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                uniform_buffer::<BeamTerms>(true),
                texture_depth_2d(),
                texture_2d(TextureSampleType::Float { filterable: true }),
            ),
        ),
    );
    commands.insert_resource(Layouts { view: mesh.view_layouts.clone(), own });
}

#[derive(Component)]
pub struct BeamPipelines {
    shine: CachedRenderPipelineId,
    join: CachedRenderPipelineId,
    format: TextureFormat,
    key: bevy::pbr::MeshPipelineViewLayoutKey,
}

/// The beams alone, with half as many dots each way, and one black dot to read while they are drawn.
#[derive(Component)]
pub struct Small(CachedTexture, CachedTexture);

const FORMAT: TextureFormat = TextureFormat::Rg11b10Ufloat;

type NewView = (Entity, &'static ExtractedView, Option<&'static BeamPipelines>);

#[allow(clippy::too_many_arguments)]
fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    (layouts, keys): (Res<Layouts>, Res<ViewKeyCache>),
    mut textures: ResMut<TextureCache>,
    cameras: Query<NewView, With<BeamTerms>>,
) {
    for (camera, view, old) in &cameras {
        let Some(key) = keys.get(&view.retained_view_entity) else { continue };
        let key = bevy::pbr::MeshPipelineViewLayoutKey::from(*key);
        let mut picture = |width: u32, height: u32| {
            let descriptor = TextureDescriptor {
                label: Some("beams"),
                size: Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            };
            textures.get(&device, descriptor)
        };
        let small = Small(picture(view.viewport.z.div_ceil(2), view.viewport.w.div_ceil(2)), picture(1, 1));
        commands.entity(camera).insert(small);
        let format = view.target_format;
        if old.is_some_and(|old| old.format == format && old.key == key) {
            continue;
        }
        let pipeline = |entry: &'static str, format, blend| {
            pipelines.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(format!("beams_{entry}").into()),
                layout: vec![layouts.view.get_view_layout(key).main_layout, layouts.own.clone()],
                vertex: whole_picture.to_vertex_state(),
                fragment: Some(FragmentState {
                    shader: load_embedded_asset!(assets.as_ref(), "beams.wesl"),
                    entry_point: Some(entry.into()),
                    shader_defs: vec!["SHADOW_FILTER_METHOD_HARDWARE_2X2".into()],
                    targets: vec![Some(ColorTargetState { format, blend, write_mask: ColorWrites::COLOR })],
                    ..default()
                }),
                ..default()
            })
        };
        let add = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };
        commands.entity(camera).insert(BeamPipelines {
            shine: pipeline("shine", FORMAT, None),
            join: pipeline("join", format, Some(BlendState { color: add, alpha: add })),
            format,
            key,
        });
    }
}

type BeamView = (
    &'static ViewTarget,
    &'static ViewDepthStencilTexture,
    &'static BeamPipelines,
    &'static Small,
    &'static MeshViewBindGroup,
    &'static DynamicUniformIndex<BeamTerms>,
);

fn draw(
    view: ViewQuery<BeamView>,
    pipelines: Res<PipelineCache>,
    layouts: Res<Layouts>,
    terms: Res<ComponentUniforms<BeamTerms>>,
    mut ctx: RenderContext,
) {
    let (target, depth, own, small, group, index) = view.into_inner();
    let (Some(shine), Some(join), Some(terms), Some(depth)) = (
        pipelines.get_render_pipeline(own.shine),
        pipelines.get_render_pipeline(own.join),
        terms.binding(),
        depth.attachment.depth_stencil_views().depth_only_view(),
    ) else {
        return;
    };
    let layout = pipelines.get_bind_group_layout(&layouts.own);
    let binding = |ctx: &RenderContext, picture: &CachedTexture| {
        let entries = BindGroupEntries::sequential((terms.clone(), depth, &picture.default_view));
        ctx.render_device().create_bind_group("beams", &layout, &entries)
    };
    let (first, second) = (binding(&ctx, &small.1), binding(&ctx, &small.0));
    let onto_small = RenderPassColorAttachment {
        view: &small.0.default_view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations { load: LoadOp::Clear(default()), store: StoreOp::Store },
    };
    for (label, pipeline, own, onto) in
        [("beams", shine, &first, onto_small), ("beams_join", join, &second, target.get_unsampled_color_attachment())]
    {
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(onto)],
            ..default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group.main, &group.main_offsets);
        pass.set_bind_group(1, own, &[index.index()]);
        pass.draw(0..3, 0..1);
    }
}
