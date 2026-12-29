//! Draws the puffs into a picture of half the size, and lays that over the scene.

use super::{
    Puff, Puffs, STEPS, Shade, SmokeWork, Smokes, add_flashes,
    flashes::{List, send},
    gather, spread,
};
use crate::{
    cinema::{Air, CloudsNow, Haze, add_air},
    indoors::add_walls,
    play::Trails,
    scene::SceneSet,
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset, load_embedded_asset, uuid_handle},
    core_pipeline::{
        FullscreenShader,
        core_3d::main_transparent_pass_3d,
        schedule::{Core3d, Core3dSystems},
    },
    image::{CompressedImageFormats, ImageSampler, ImageSamplerDescriptor, ImageType},
    pbr::ViewTransmissionTexture,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{ComponentUniforms, DynamicUniformIndex, UniformComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{
                sampler, storage_buffer_read_only, texture_2d, texture_2d_array, texture_3d, texture_cube,
                texture_depth_2d, uniform_buffer,
            },
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        sync_component::{SyncComponent, SyncComponentPlugin},
        sync_world::RenderEntity,
        texture::{CachedTexture, FallbackImage, GpuImage, TextureCache},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
};

/// On an HDR camera without multisampling. Draws nothing while there is no smoke.
#[derive(Component, Clone, Debug)]
pub struct Smoky {
    /// A cubemap whose higher levels are ever more blurred.
    pub sky: Handle<Image>,
    pub rotation: Quat,
    /// cd/m² for a 1 in the sky.
    pub nits: f32,
    /// The way sunlight goes, and its lux. Zero without a sun.
    pub sunlight: Vec3,
    pub sun: Vec3,
}

#[derive(Component, ShaderType, Clone, Copy, Debug)]
pub struct SmokeTerms {
    air: Air,
    /// Turns a direction in the world into one in the sky.
    rotation: Vec4,
    to_sun: Vec3,
    nits: f32,
    /// Lux.
    sun: Vec3,
    /// How many keep light off others. All or none.
    clouds: u32,
    flashes: List,
    /// Those in the sky.
    above: Vec3,
    /// See `walls.wesl`.
    walls: Mat4,
}

/// On every camera that will show smoke once there is some. Its pipelines are made at once: a flame is gone after a few
/// pictures, and until they are ready nothing is drawn.
#[derive(Component)]
pub struct MaySmoke;

#[derive(Component)]
pub struct SmokePictures {
    sky: AssetId<Image>,
    rooms: Option<AssetId<Image>>,
}

impl SyncComponent<RenderApp> for Smoky {
    type Target = (MaySmoke, SmokeTerms, SmokePictures, SmokePipelines, Small);
}

/// Points along the side of a stored step.
const SIDE: usize = 256;
/// The two halves of the stored pictures, see `docs/research/round26/puffs/`.
const AHEAD: Handle<Image> = uuid_handle!("0d6a1d0c-52c5-4a53-8f0f-6a1a6f7a3e01");
const BEHIND: Handle<Image> = uuid_handle!("0d6a1d0c-52c5-4a53-8f0f-6a1a6f7a3e02");

/// One layer for each step, with smaller copies.
fn layers(file: &[u8]) -> Option<Image> {
    let kind = ImageType::Extension("webp");
    let usage = RenderAssetUsages::default();
    let read =
        Image::from_buffer(file, kind, CompressedImageFormats::NONE, false, ImageSampler::Default, usage).ok()?;
    let sheet = read.data?;
    let count = (STEPS[0] + STEPS[1]) as usize;
    let across = 8;
    if sheet.len() != count * SIDE * SIDE * 4 {
        return None;
    }
    let mut data = Vec::with_capacity(sheet.len() * 4 / 3 + count * 16);
    for step in 0..count {
        let mut level: Vec<u8> = Vec::with_capacity(SIDE * SIDE * 4);
        for row in 0..SIDE {
            let from = ((step / across * SIDE + row) * across * SIDE + step % across * SIDE) * 4;
            level.extend_from_slice(&sheet[from..from + SIDE * 4]);
        }
        let mut side = SIDE;
        while side > 1 {
            data.extend_from_slice(&level);
            let half = side / 2;
            let at = |x: usize, y: usize, c: usize| u16::from(level[(y * side + x) * 4 + c]);
            let less = (0..half * half * 4).map(|i| {
                let (x, y, c) = (i / 4 % half * 2, i / 4 / half * 2, i % 4);
                ((at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c) + 2) / 4) as u8
            });
            level = less.collect();
            side = half;
        }
        data.extend_from_slice(&level);
    }
    let size = Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: count as u32 };
    let mut image =
        Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = SIDE.ilog2() + 1;
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image.data = Some(data);
    Some(image)
}

/// Only once there is smoke.
fn load(smokes: Res<Smokes>, mut images: ResMut<Assets<Image>>, mut done: Local<bool>) {
    if *done || smokes.0.values().all(Vec::is_empty) {
        return;
    }
    *done = true;
    for (handle, file) in [(AHEAD, &include_bytes!("ahead.webp")[..]), (BEHIND, include_bytes!("behind.webp"))] {
        match layers(file) {
            Some(image) => images.insert(&handle, image).expect("no other picture has this number"),
            None => error!("the stored steps of smoke can't be read, so there is no smoke"),
        }
    }
}

pub(crate) struct SmokePlugin;

impl Plugin for SmokePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "smoke.wesl");
        add_air(app);
        add_flashes(app);
        add_walls(app);
        app.init_resource::<Smokes>()
            .init_resource::<SmokeWork>()
            .init_resource::<Puffs>()
            .add_plugins((SyncComponentPlugin::<Smoky>::default(), UniformComponentPlugin::<SmokeTerms>::default()))
            .add_systems(
                Update,
                (gather.run_if(resource_exists::<Trails>), load, spread, send).chain().in_set(SceneSet::Draw),
            );
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .init_resource::<PuffBuffer>()
            .add_systems(RenderStartup, corners)
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, prepare.in_set(RenderSystems::Prepare))
            // Over glass and spray too: most of both is behind it.
            .add_systems(Core3d, draw.after(main_transparent_pass_3d).in_set(Core3dSystems::MainPass));
    }
}

#[derive(Resource, Default)]
struct PuffBuffer {
    puffs: StorageBuffer<Vec<Puff>>,
    clouds: StorageBuffer<Vec<Shade>>,
    shades: StorageBuffer<Vec<Shade>>,
}

/// The corners of a card's triangles: four by four squares between five by five points, so that the shadow of other puffs
/// can fall on a part of it. Its points are worked out once each.
#[derive(Resource)]
struct Corners(Buffer);

fn corners(mut commands: Commands, device: Res<RenderDevice>) {
    let square = |i: u16| {
        let first = i / 4 * 5 + i % 4;
        [first, first + 1, first + 5, first + 5, first + 1, first + 6]
    };
    let all: Vec<u8> = (0..16).flat_map(square).flat_map(u16::to_le_bytes).collect();
    commands.insert_resource(Corners(device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("smoke_corners"),
        contents: &all,
        usage: BufferUsages::INDEX,
    })));
}

fn extract(
    mut commands: Commands,
    cameras: Extract<Query<(RenderEntity, &Smoky, Option<&Haze>)>>,
    (puffs, work): (Extract<Res<Puffs>>, Extract<Res<SmokeWork>>),
    above: Extract<Option<Res<CloudsNow>>>,
    mut buffer: ResMut<PuffBuffer>,
) {
    let some = !puffs.puffs.is_empty();
    if some {
        buffer.puffs.set(puffs.puffs.clone());
        buffer.clouds.set(puffs.clouds.clone());
        buffer.shades.set(puffs.shades.clone());
    }
    let flashes = List::from(&puffs.flashes[..]);
    let above = above.as_ref().map_or(CloudsNow::default(), |above| **above).0;
    for (entity, smoky, haze) in &cameras {
        commands.entity(entity).insert(MaySmoke);
        if !some {
            commands.entity(entity).remove::<(SmokeTerms, SmokePictures)>();
            continue;
        }
        let terms = SmokeTerms {
            air: haze.map(Air::from).unwrap_or_default(),
            rotation: smoky.rotation.inverse().into(),
            to_sun: -smoky.sunlight.normalize_or(Vec3::NEG_Y),
            nits: smoky.nits,
            sun: smoky.sun,
            clouds: if work.no_shadows { 0 } else { puffs.clouds.len() as u32 },
            flashes,
            above,
            walls: puffs.walls.as_ref().map_or(Mat4::IDENTITY, |walls| walls.from_world),
        };
        let rooms = puffs.walls.as_ref().map(|walls| walls.rooms.id());
        commands.entity(entity).insert((terms, SmokePictures { sky: smoky.sky.id(), rooms }));
    }
}

#[derive(Component)]
pub struct SmokePipelines {
    puffs: CachedRenderPipelineId,
    join: CachedRenderPipelineId,
    format: TextureFormat,
    layout: BindGroupLayoutDescriptor,
    join_layout: BindGroupLayoutDescriptor,
}

/// The smoke alone, with half as many pixels each way.
#[derive(Component)]
pub struct Small(CachedTexture);

type PipelineView = (Entity, &'static ExtractedView, Option<&'static SmokePipelines>, Has<SmokeTerms>);

fn prepare(
    mut commands: Commands,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    (mut textures, mut buffer): (ResMut<TextureCache>, ResMut<PuffBuffer>),
    cameras: Query<PipelineView, With<MaySmoke>>,
) {
    if cameras.is_empty() {
        return;
    }
    if cameras.iter().any(|(.., some)| some) {
        buffer.puffs.write_buffer(&device, &queue);
        buffer.clouds.write_buffer(&device, &queue);
        buffer.shades.write_buffer(&device, &queue);
    }
    for (camera, view, old, some) in &cameras {
        let size = Extent3d {
            width: view.viewport.z.div_ceil(2).max(1),
            height: view.viewport.w.div_ceil(2).max(1),
            depth_or_array_layers: 1,
        };
        let picture = TextureDescriptor {
            label: Some("smoke"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        if some {
            commands.entity(camera).insert(Small(textures.get(&device, picture)));
        }
        let format = view.target_format;
        if old.is_some_and(|old| old.format == format) {
            continue;
        }
        let float = TextureSampleType::Float { filterable: true };
        let layout = BindGroupLayoutDescriptor::new(
            "smoke",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::VERTEX_FRAGMENT,
                (
                    uniform_buffer::<ViewUniform>(true),
                    uniform_buffer::<SmokeTerms>(true),
                    texture_depth_2d(),
                    storage_buffer_read_only::<Vec<Puff>>(false),
                    texture_cube(float),
                    sampler(SamplerBindingType::Filtering),
                    texture_2d_array(float),
                    texture_2d_array(float),
                    sampler(SamplerBindingType::Filtering),
                    storage_buffer_read_only::<Vec<Shade>>(false),
                    storage_buffer_read_only::<Vec<Shade>>(false),
                    texture_2d(float),
                    texture_3d(float),
                ),
            ),
        );
        let join_layout = BindGroupLayoutDescriptor::new(
            "smoke_join",
            &BindGroupLayoutEntries::with_indices(
                ShaderStages::FRAGMENT,
                ((0, uniform_buffer::<ViewUniform>(true)), (2, texture_depth_2d()), (13, texture_2d(float))),
            ),
        );
        let shader: Handle<Shader> = load_embedded_asset!(assets.as_ref(), "smoke.wesl");
        let over = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let puffs = RenderPipelineDescriptor {
            label: Some("smoke".into()),
            layout: vec![layout.clone()],
            vertex: VertexState { shader: shader.clone(), entry_point: Some("card".into()), ..default() },
            fragment: Some(FragmentState {
                shader: shader.clone(),
                entry_point: Some("puff".into()),
                targets: vec![Some(ColorTargetState {
                    format: TextureFormat::Rgba16Float,
                    blend: over,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        };
        let join = RenderPipelineDescriptor {
            label: Some("smoke_join".into()),
            layout: vec![join_layout.clone()],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader,
                entry_point: Some("join".into()),
                // Alpha also says how much smoke is before the scene, see `join.wesl` of the cinema.
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: over.map(|over| BlendState {
                        alpha: BlendComponent {
                            src_factor: BlendFactor::Constant,
                            dst_factor: BlendFactor::One,
                            operation: BlendOperation::Add,
                        },
                        ..over
                    }),
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        };
        commands.entity(camera).insert(SmokePipelines {
            puffs: pipelines.queue_render_pipeline(puffs),
            join: pipelines.queue_render_pipeline(join),
            format,
            layout,
            join_layout,
        });
    }
}

type SmokeView = (
    &'static ViewTarget,
    &'static ViewDepthStencilTexture,
    &'static SmokePipelines,
    &'static SmokePictures,
    &'static Small,
    &'static ViewUniformOffset,
    &'static DynamicUniformIndex<SmokeTerms>,
    Option<&'static ViewTransmissionTexture>,
);

fn draw(
    view: ViewQuery<SmokeView>,
    pipelines: Res<PipelineCache>,
    (views, uniforms): (Res<ViewUniforms>, Res<ComponentUniforms<SmokeTerms>>),
    (images, none): (Res<RenderAssets<GpuImage>>, Res<FallbackImage>),
    (buffer, corners): (Res<PuffBuffer>, Res<Corners>),
    mut ctx: RenderContext,
) {
    let (target, depth, own, pictures, small, view, index, fog) = view.into_inner();
    let count = buffer.puffs.get().len() as u32;
    let (Some(puffs), Some(join)) = (pipelines.get_render_pipeline(own.puffs), pipelines.get_render_pipeline(own.join))
    else {
        return;
    };
    let (
        Some(views),
        Some(uniforms),
        Some(depth),
        Some(puff_list),
        Some(clouds),
        Some(shades),
        Some(sky),
        Some(ahead),
        Some(behind),
    ) = (
        views.uniforms.binding(),
        uniforms.binding(),
        depth.attachment.depth_stencil_views().depth_only_view(),
        buffer.puffs.binding(),
        buffer.clouds.binding(),
        buffer.shades.binding(),
        images.get(pictures.sky),
        images.get(&AHEAD),
        images.get(&BEHIND),
    )
    else {
        return;
    };
    let bindings = ctx.render_device().create_bind_group(
        "smoke",
        &pipelines.get_bind_group_layout(&own.layout),
        &BindGroupEntries::sequential((
            views.clone(),
            uniforms,
            depth,
            puff_list,
            &sky.texture_view,
            &sky.sampler,
            &ahead.texture_view,
            &behind.texture_view,
            &ahead.sampler,
            clouds,
            shades,
            fog.map_or(&none.d2.texture_view, |fog| &fog.view),
            pictures
                .rooms
                .and_then(|rooms| images.get(rooms))
                .map_or(&none.d3.texture_view, |rooms| &rooms.texture_view),
        )),
    );
    let join_bindings = ctx.render_device().create_bind_group(
        "smoke_join",
        &pipelines.get_bind_group_layout(&own.join_layout),
        &BindGroupEntries::with_indices(((0, views), (2, depth), (13, &small.0.default_view))),
    );
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("smoke"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: &small.0.default_view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations { load: LoadOp::Clear(default()), store: StoreOp::Store },
        })],
        ..default()
    });
    pass.set_pipeline(puffs);
    pass.set_bind_group(0, &bindings, &[view.offset, index.index()]);
    pass.set_index_buffer(*corners.0.slice(..), IndexFormat::Uint16);
    pass.draw_indexed(0..96, 0, 0..count);
    drop(pass);
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("smoke_join"),
        color_attachments: &[Some(target.get_unsampled_color_attachment())],
        ..default()
    });
    pass.set_pipeline(join);
    // `BEHIND_SMOKE` in `join.wesl` of the cinema.
    pass.set_blend_constant(LinearRgba::new(0.0, 0.0, 0.0, 0.4).into());
    pass.set_bind_group(0, &join_bindings, &[view.offset]);
    pass.draw(0..3, 0..1);
}
