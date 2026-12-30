//! Draws ships upside down below the sea's middle level, for the water to reflect.
//!
//! It is an extra pass in the main camera's own schedule and not a second camera, because
//! `bevy_metalfx` refuses to work when it finds two of those. It reuses the main view's lights, sky and
//! shadow maps, so a mirrored ship is lit like the real one.

use super::{MirrorImage, Prepared, WaterMirror};
use crate::{
    scene::{Origin, SceneCamera, SceneData, to_render},
    shaders::DumpShaders,
    surface::SurfaceMaterial,
};
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    camera::{primitives::Aabb, visibility::NoFrustumCulling},
    core_pipeline::{Core3d, Core3dSystems, core_3d::CORE_3D_DEPTH_FORMAT},
    mesh::{MeshVertexBufferLayoutRef, skinning::SkinnedMesh},
    pbr::{MeshPipeline, MeshPipelineKey, MeshPipelineSystems, MeshViewBindGroup, ViewKeyCache},
    platform::collections::{HashMap, HashSet},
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
type Around = (Option<&'static Aabb>, Has<NoFrustumCulling>);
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
    /// The box around it, in its own space. None if it must always be drawn.
    around: Option<Aabb>,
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
    on: Extract<Res<WaterMirror>>,
    image: Extract<Option<Res<MirrorImage>>>,
    prepared: Extract<Option<Res<Prepared>>>,
    origin: Extract<Res<Origin>>,
    casters: Extract<Query<(&Mesh3d, Look, &GlobalTransform, Around), With<Mirrored>>>,
    (materials, surfaces): (Extract<Res<Assets<StandardMaterial>>>, Extract<Option<Res<Assets<SurfaceMaterial>>>>),
    camera: Extract<Query<&Transform, With<SceneCamera>>>,
) {
    seen.casters.clear();
    seen.image = None;
    let (Some(image), Some(prepared), Ok(eye)) = (image.as_ref(), prepared.as_ref(), camera.single()) else { return };
    seen.level = to_render(DVec3::ZERO, &origin).y;
    seen.wave_height = prepared.swell.height;
    if !on.0 || eye.translation.y <= seen.level {
        return;
    }
    seen.image = Some(image.0.id());
    // Nothing very far away is seen in the mirror.
    let near = casters.iter().filter(|(_, _, at, _)| at.translation().distance(eye.translation) < 3_000.0);
    let found = near.filter_map(|(mesh, material, at, (around, always))| {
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
            around: around.copied().filter(|_| !always),
        })
    });
    seen.casters.extend(found);
}

/// Whether the mirror's picture can show any of a box. `clip_from_world` is the camera's.
fn shows(around: &Aabb, world_from_local: &Mat4, clip_from_world: &Mat4, level: f32, lowest: f32) -> bool {
    let corners = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| {
        let side = |bit: i32| if i & bit == 0 { -1.0 } else { 1.0 };
        let corner = Vec3::from(around.center) + Vec3::from(around.half_extents) * Vec3::new(side(1), side(2), side(4));
        world_from_local.transform_point3(corner)
    });
    if corners.iter().all(|corner| corner.y < lowest) {
        return false;
    }
    let seen = corners.map(|at| *clip_from_world * Vec3::new(at.x, 2.0 * level - at.y, at.z).extend(1.0));
    // The picture goes down one whole screen below the camera's, see `vertex` in `mirror.wesl`. Whatever is before the
    // nearest plane has more than its w in z, and so has all that lies behind the camera.
    let outside: [fn(&Vec4) -> bool; 5] =
        [|c| c.x < -c.w, |c| c.x > c.w, |c| c.y > c.w, |c| c.y < -3.0 * c.w, |c| c.z > c.w];
    !outside.iter().any(|outside| seen.iter().all(outside))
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
    /// Of each texture in use, and the view it was made for.
    textures: HashMap<Option<AssetId<Image>>, (TextureViewId, BindGroup)>,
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
    let Some(view) = views.iter().next() else { return };
    let Some(view_key) = keys.get(&view.retained_view_entity) else { return };
    let clip_from_world = view.clip_from_view * Mat4::from(view.world_from_view.affine().inverse());
    let lowest = seen.level - seen.wave_height;
    let mut used: HashSet<Option<AssetId<Image>>> = default();

    let size = UVec2::new(image.size_2d().x, image.size_2d().y);
    let mut spent = MirrorCost { size, views: counted.iter().count(), ..default() };
    let texture_layout = cache.get_bind_group_layout(&pipeline.texture_layout);
    for caster in &seen.casters {
        let hidden = |around| !shows(around, &caster.world_from_local, &clip_from_world, seen.level, lowest);
        if caster.around.as_ref().is_some_and(hidden) {
            continue;
        }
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
            lowest,
            roughness: caster.roughness,
            metallic: caster.metallic,
            cutoff: caster.cutoff,
        });
        let (name, picture) = match caster.texture.and_then(|name| Some((name, images.get(name)?))) {
            Some((name, picture)) => (Some(name), picture),
            None => (None, &fallback.d2),
        };
        used.insert(name);
        let texture = match ready.textures.get(&name) {
            Some((of, group)) if *of == picture.texture_view.id() => group.clone(),
            _ => {
                let both = BindGroupEntries::sequential((&picture.texture_view, &picture.sampler));
                let group = device.create_bind_group("water_mirror_texture", &texture_layout, &both);
                ready.textures.insert(name, (picture.texture_view.id(), group.clone()));
                group
            }
        };
        ready.draws.push(DrawCall { pipeline: id, mesh: caster.mesh, offset, texture });
        spent.draws += 1;
        spent.triangles += match mesh.buffer_info {
            RenderMeshBufferInfo::Indexed { count, .. } => count,
            RenderMeshBufferInfo::NonIndexed => mesh.vertex_count,
        } / 3;
    }
    ready.textures.retain(|name, _| used.contains(name));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_leaves_out_what_is_behind_the_camera_but_no_tall_mast() {
        // 5 m above the sea, looking level to -z, 90 degrees wide and high.
        let clip = bevy::math::proj::perspective_infinite_reverse(std::f32::consts::FRAC_PI_2, 1.0, 0.1);
        let clip_from_world = clip * Mat4::from_translation(Vec3::NEG_Y * 5.0);
        let seen = |from: Vec3, to: Vec3| {
            let around = Aabb::from_min_max(from, to);
            shows(&around, &Mat4::IDENTITY, &clip_from_world, 0.0, -1.0)
        };
        let ship = |z: f32| seen(Vec3::new(-5.0, 0.0, z - 5.0), Vec3::new(5.0, 10.0, z + 5.0));
        assert!(ship(-50.0));
        assert!(!ship(50.0));
        // Also around the camera itself.
        assert!(ship(0.0));
        // Only the sides of the picture end what is seen there.
        assert!(!seen(Vec3::new(60.0, 0.0, -50.0), Vec3::new(70.0, 10.0, -40.0)));
        assert!(seen(Vec3::new(40.0, 0.0, -50.0), Vec3::new(70.0, 10.0, -40.0)));
        // The image of a masthead 80 m up lies 85 m below the eye. That is below the screen, but on the squeezed picture.
        assert!(seen(Vec3::new(0.0, 79.0, -50.0), Vec3::new(1.0, 80.0, -49.0)));
        assert!(!seen(Vec3::new(0.0, 159.0, -50.0), Vec3::new(1.0, 160.0, -49.0)));
        // Nothing below the lowest trough.
        assert!(!seen(Vec3::new(-5.0, -9.0, -55.0), Vec3::new(5.0, -2.0, -45.0)));
    }
}
