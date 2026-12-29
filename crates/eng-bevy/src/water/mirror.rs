//! Draws ships upside down below the sea's middle level, for the water to reflect.
//!
//! It is an extra pass in the main camera's own schedule and not a second camera, because
//! `bevy_metalfx` refuses to work when it finds two of those. It reuses the main view's lights, sky and
//! shadow maps, so a mirrored ship is lit like the real one.

use super::{MirrorImage, Prepared, SeaOutOfSight, WaterMirror};
use crate::{
    scene::{Origin, SceneCamera, SceneData, to_render},
    shaders::DumpShaders,
    surface::SurfaceMaterial,
};
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    core_pipeline::{Core3d, Core3dSystems, core_3d::CORE_3D_DEPTH_FORMAT},
    mesh::{MeshVertexBufferLayoutRef, skinning::SkinnedMesh},
    pbr::{MeshPipeline, MeshPipelineKey, MeshPipelineSystems, MeshViewBindGroup, ViewKeyCache},
    prelude::*,
    render::{
        Extract, Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        mesh::{RenderMesh, RenderMeshBufferInfo, allocator::MeshAllocator},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::{FallbackImage, GpuImage, TextureCache},
        view::{ExtractedView, ViewTarget},
    },
    shader::Shader,
};
use eng_core::DVec3;
use std::sync::{Arc, Mutex};

pub struct MirrorPlugin;

/// What the mirror's last pass cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MirrorCost {
    pub triangles: u32,
    pub draws: u32,
    pub size: UVec2,
    /// Views that `bevy_metalfx` 0.5.0 would find, by the same query. It refuses to work with more than one.
    pub views: usize,
}

#[derive(Resource, Clone, Default)]
pub struct LastMirrorCost(pub Arc<Mutex<MirrorCost>>);

impl Plugin for MirrorPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "mirror.wesl");
        let cost = LastMirrorCost::default();
        app.insert_resource(cost.clone()).add_systems(Update, mark);
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .insert_resource(cost)
            .init_resource::<Seen>()
            .init_resource::<Ready>()
            .init_resource::<SpecializedMeshPipelines<MirrorPipeline>>()
            .add_systems(RenderStartup, start.after(MeshPipelineSystems))
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(Core3d, draw.after(Core3dSystems::Prepass).before(Core3dSystems::MainPass));
        #[cfg(test)]
        render.add_systems(ExtractSchedule, copy_resolution);
    }

    fn finish(&self, app: &mut App) {
        // The shader check only sees shaders that are used.
        if app.is_plugin_added::<DumpShaders>() {
            app.insert_resource(WaterMirror(true)).add_systems(Startup, sink_a_box);
        }
    }
}

/// Not the camera that only shows a finished picture in the window.
type SceneView = (With<Camera3d>, Without<crate::orbit::ShowsPicture>);

/// `bevy_metalfx` draws the scene smaller by putting this on the camera in the render world.
#[cfg(test)]
pub fn copy_resolution(
    mut commands: Commands,
    cameras: Extract<
        Query<(bevy::render::sync_world::RenderEntity, &bevy::camera::MainPassResolutionOverride), With<Camera3d>>,
    >,
) {
    for (camera, size) in &cameras {
        commands.entity(camera).insert(bevy::camera::MainPassResolutionOverride(**size));
    }
}

/// Something to mirror for the shader check, in scenes that have nothing else. It lies far below the sea, where
/// neither the camera nor the mirror shows it.
fn sink_a_box(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mirrored,
        Mesh3d(meshes.add(Cuboid::from_length(1.0))),
        MeshMaterial3d(materials.add(StandardMaterial::default())),
        Transform::from_xyz(0.0, -200.0, 0.0),
    ));
}

/// On every mesh the water should reflect.
#[derive(Component)]
struct Mirrored;

/// Everything the mirror can draw: Bevy's own material, and the one that [`crate::surface`] builds on it.
type Drawable = Or<(With<MeshMaterial3d<StandardMaterial>>, With<MeshMaterial3d<SurfaceMaterial>>)>;
type Look = AnyOf<(&'static MeshMaterial3d<StandardMaterial>, &'static MeshMaterial3d<SurfaceMaterial>)>;

/// Picks a model's coarsest detail level, and everything that has only one.
#[allow(clippy::type_complexity)]
fn mark(
    mut commands: Commands,
    data: Option<Res<SceneData>>,
    new: Query<Entity, (Added<Mesh3d>, Drawable, Without<SkinnedMesh>)>,
    above: Query<(Option<&Name>, Option<&ChildOf>)>,
) {
    let Some(data) = data else { return };
    let levels = |name: &str| {
        let lods = || data.models.values().map(|m| &m.lods);
        let last = lods().filter_map(|l| l.last()).any(|l| l.nodes.iter().any(|n| n == name));
        let any = lods().flatten().any(|l| l.nodes.iter().any(|n| n == name));
        any.then_some(last)
    };
    for mesh in &new {
        let (mut entity, mut wanted) = (mesh, None);
        while let Ok((name, parent)) = above.get(entity) {
            wanted = wanted.or(name.and_then(|n| levels(n.as_str())));
            let Some(parent) = parent else { break };
            entity = parent.parent();
        }
        if wanted.unwrap_or(true) {
            commands.entity(mesh).insert(Mirrored);
        }
    }
}

struct Caster {
    mesh: AssetId<Mesh>,
    world_from_local: Mat4,
    color: Vec4,
    emissive: Vec4,
    roughness: f32,
    metallic: f32,
    texture: Option<AssetId<Image>>,
    cutoff: f32,
}

/// What the main world wants mirrored in this frame.
#[derive(Resource, Default)]
struct Seen {
    image: Option<AssetId<Image>>,
    level: f32,
    wave_height: f32,
    casters: Vec<Caster>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn extract(
    mut seen: ResMut<Seen>,
    (on, out_of_sight): (Extract<Res<WaterMirror>>, Extract<Res<SeaOutOfSight>>),
    image: Extract<Option<Res<MirrorImage>>>,
    prepared: Extract<Option<Res<Prepared>>>,
    origin: Extract<Res<Origin>>,
    casters: Extract<Query<(&Mesh3d, Look, &GlobalTransform), With<Mirrored>>>,
    (materials, surfaces): (Extract<Res<Assets<StandardMaterial>>>, Extract<Option<Res<Assets<SurfaceMaterial>>>>),
    camera: Extract<Query<&Transform, With<SceneCamera>>>,
) {
    seen.casters.clear();
    seen.image = None;
    let (Some(image), Some(prepared), Ok(eye)) = (image.as_ref(), prepared.as_ref(), camera.single()) else { return };
    seen.level = to_render(DVec3::ZERO, &origin).y;
    seen.wave_height = prepared.swell.height;
    if !on.0 || out_of_sight.0 || eye.translation.y <= seen.level {
        return;
    }
    seen.image = Some(image.0.id());
    // Everything below the lowest trough is never seen in the mirror, nor is anything very far away.
    let near = casters.iter().filter(|(_, _, at)| at.translation().distance(eye.translation) < 3_000.0);
    let found = near.filter_map(|(mesh, material, at)| {
        // Wear and dirt are too fine to see in moving water.
        let material = match material {
            (Some(plain), _) => materials.get(&plain.0)?,
            (_, Some(surface)) => &surfaces.as_ref()?.get(&surface.0)?.base,
            _ => return None,
        };
        Some(Caster {
            mesh: mesh.0.id(),
            world_from_local: at.to_matrix(),
            color: material.base_color.to_linear().to_vec4(),
            emissive: material.emissive.to_vec4(),
            roughness: material.perceptual_roughness,
            metallic: material.metallic,
            texture: material.base_color_texture.as_ref().map(|t| t.id()),
            cutoff: if let AlphaMode::Mask(cutoff) = material.alpha_mode { cutoff } else { 0.0 },
        })
    });
    seen.casters.extend(found);
}

/// One mesh, as the shader sees it.
#[derive(ShaderType, Clone, Copy)]
struct DrawTerm {
    world_from_local: Mat4,
    normal_from_local: Mat3,
    color: Vec4,
    emissive: Vec4,
    level: f32,
    /// Nothing below this height is drawn.
    lowest: f32,
    roughness: f32,
    metallic: f32,
    cutoff: f32,
}

#[derive(Resource)]
struct MirrorPipeline {
    mesh: MeshPipeline,
    shader: Handle<Shader>,
    layout: BindGroupLayoutDescriptor,
    texture_layout: BindGroupLayoutDescriptor,
}

fn start(mut commands: Commands, mesh: Res<MeshPipeline>, assets: Res<AssetServer>) {
    let path = AssetPath::from_path_buf(embedded_path!("mirror.wesl")).with_source("embedded");
    commands.insert_resource(MirrorPipeline {
        mesh: mesh.clone(),
        shader: assets.load(path),
        layout: BindGroupLayoutDescriptor::new(
            "water_mirror",
            &BindGroupLayoutEntries::single(ShaderStages::VERTEX_FRAGMENT, uniform_buffer::<DrawTerm>(true)),
        ),
        texture_layout: BindGroupLayoutDescriptor::new(
            "water_mirror_texture",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (texture_2d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering)),
            ),
        ),
    });
}

pub const MIRROR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

impl SpecializedMeshPipeline for MirrorPipeline {
    type Key = MeshPipelineKey;

    fn specialize(
        &self,
        key: Self::Key,
        layout: &MeshVertexBufferLayoutRef,
    ) -> Result<RenderPipelineDescriptor, SpecializedMeshPipelineError> {
        // Bevy's own pipeline has the switches and layouts that fit the main view.
        let mut wanted = self.mesh.specialize(key, layout)?;
        wanted.label = Some("water_mirror".into());
        wanted.layout.truncate(2);
        wanted.layout.push(self.layout.clone());
        wanted.layout.push(self.texture_layout.clone());
        wanted.vertex.shader = self.shader.clone();
        // Mirrored triangles face the other way. Without culling, open sails work too.
        wanted.primitive.cull_mode = None;
        wanted.multisample = MultisampleState::default();
        let fragment = wanted.fragment.as_mut().expect("the mesh pipeline has one");
        fragment.shader = self.shader.clone();
        fragment.targets =
            vec![Some(ColorTargetState { format: MIRROR_FORMAT, blend: None, write_mask: ColorWrites::ALL })];
        let depth = wanted.depth_stencil.as_mut().expect("the mesh pipeline has one");
        depth.depth_write_enabled = Some(true);
        depth.depth_compare = Some(CompareFunction::Greater);
        Ok(wanted)
    }
}

struct DrawCall {
    pipeline: CachedRenderPipelineId,
    mesh: AssetId<Mesh>,
    offset: u32,
    texture: BindGroup,
}

/// Everything the pass needs, for the one view that shows water.
#[derive(Resource, Default)]
struct Ready {
    draws: Vec<DrawCall>,
    bind_group: Option<BindGroup>,
    target: Option<(TextureView, TextureView)>,
    terms: DynamicUniformBuffer<DrawTerm>,
}

#[allow(clippy::too_many_arguments)]
fn prepare(
    seen: Res<Seen>,
    mut ready: ResMut<Ready>,
    pipeline: Res<MirrorPipeline>,
    mut pipelines: ResMut<SpecializedMeshPipelines<MirrorPipeline>>,
    cache: Res<PipelineCache>,
    (meshes, images, fallback): (Res<RenderAssets<RenderMesh>>, Res<RenderAssets<GpuImage>>, Res<FallbackImage>),
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    mut textures: ResMut<TextureCache>,
    views: Query<&ExtractedView, SceneView>,
    keys: Res<ViewKeyCache>,
    cost: Res<LastMirrorCost>,
    counted: Query<(&ExtractedCamera, &ViewTarget), SceneView>,
) {
    let ready = &mut *ready;
    ready.draws.clear();
    ready.terms.clear();
    (ready.bind_group, ready.target) = (None, None);
    let Some(image) = seen.image.and_then(|image| images.get(image)) else { return };
    let Some(view_key) = views.iter().next().and_then(|view| keys.get(&view.retained_view_entity)) else { return };

    let size = UVec2::new(image.size_2d().x, image.size_2d().y);
    let mut spent = MirrorCost { size, views: counted.iter().count(), ..default() };
    let texture_layout = cache.get_bind_group_layout(&pipeline.texture_layout);
    for caster in &seen.casters {
        let Some(mesh) = meshes.get(caster.mesh) else { continue };
        let key = *view_key | MeshPipelineKey::from_bits_retain(mesh.key_bits.bits());
        let id = match pipelines.specialize(&cache, &pipeline, key, &mesh.layout) {
            Ok(id) => id,
            Err(error) => {
                error_once!("the water can't mirror a mesh: {error}");
                continue;
            }
        };
        let offset = ready.terms.push(&DrawTerm {
            world_from_local: caster.world_from_local,
            normal_from_local: Mat3::from_mat4(caster.world_from_local).inverse().transpose(),
            color: caster.color,
            emissive: caster.emissive,
            level: seen.level,
            lowest: seen.level - seen.wave_height,
            roughness: caster.roughness,
            metallic: caster.metallic,
            cutoff: caster.cutoff,
        });
        let picture = caster.texture.and_then(|t| images.get(t)).unwrap_or(&fallback.d2);
        let texture = device.create_bind_group(
            "water_mirror_texture",
            &texture_layout,
            &BindGroupEntries::sequential((&picture.texture_view, &picture.sampler)),
        );
        ready.draws.push(DrawCall { pipeline: id, mesh: caster.mesh, offset, texture });
        spent.draws += 1;
        spent.triangles += match mesh.buffer_info {
            RenderMeshBufferInfo::Indexed { count, .. } => count,
            RenderMeshBufferInfo::NonIndexed => mesh.vertex_count,
        } / 3;
    }
    let before = std::mem::replace(&mut *cost.0.lock().unwrap(), spent);
    if before != spent {
        info!("water mirror: {spent:?}");
    }
    ready.terms.write_buffer(&device, &queue);
    ready.bind_group = ready.terms.binding().map(|terms| {
        let layout = cache.get_bind_group_layout(&pipeline.layout);
        device.create_bind_group("water_mirror", &layout, &BindGroupEntries::single(terms))
    });
    let depth = textures.get(
        &device,
        TextureDescriptor {
            label: Some("water_mirror_depth"),
            size: image.texture_descriptor.size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: CORE_3D_DEPTH_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        },
    );
    ready.target = Some((image.texture_view.clone(), depth.default_view));
}

fn draw(
    view: ViewQuery<&MeshViewBindGroup, SceneView>,
    ready: Res<Ready>,
    meshes: Res<RenderAssets<RenderMesh>>,
    allocator: Res<MeshAllocator>,
    cache: Res<PipelineCache>,
    mut context: RenderContext,
) {
    let Some((color, depth)) = &ready.target else { return };
    let view = view.into_inner();
    let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("water_mirror"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: None,
            // Where nothing is mirrored, the water keeps reflecting the sky.
            ops: Operations { load: LoadOp::Clear(LinearRgba::NONE.into()), store: StoreOp::Store },
        })],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Discard }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let Some(bind_group) = &ready.bind_group else { return };
    pass.set_bind_group(0, &view.main, &view.main_offsets);
    pass.set_bind_group(1, &view.binding_array, &[]);
    for call in &ready.draws {
        let (Some(pipeline), Some(mesh), Some(vertices)) =
            (cache.get_render_pipeline(call.pipeline), meshes.get(call.mesh), allocator.mesh_vertex_slice(&call.mesh))
        else {
            continue;
        };
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(2, bind_group, &[call.offset]);
        pass.set_bind_group(3, &call.texture, &[]);
        pass.set_vertex_buffer(0, vertices.buffer.slice(..));
        match &mesh.buffer_info {
            RenderMeshBufferInfo::Indexed { count, index_format } => {
                let Some(indices) = allocator.mesh_index_slice(&call.mesh) else { continue };
                pass.set_index_buffer(indices.buffer.slice(..), *index_format);
                let first = indices.range.start;
                pass.draw_indexed(first..first + count, vertices.range.start as i32, 0..1);
            }
            RenderMeshBufferInfo::NonIndexed => pass.draw(vertices.range.clone(), 0..1),
        }
    }
}
