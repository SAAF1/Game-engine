//! The light of rooms on what the picture shows, worked out once for each four of its dots, or nine
//! with [`RoomWork::Ninth`], before it is drawn. `seen.wesl`
//! does that, and whatever is drawn with `SEEN_ROOMS` reads it, see `volume.wesl`. What isn't solid still asks for each dot,
//! because the picture before the picture knows only what is.
//!
//! Every material can read the picture that Bevy makes of what lies behind glass. With [`Shelf`] it makes none, and a
//! picture of ours stands in for it: the box of air of `cinema/fog.rs`, and below it the four pictures from here.

use crate::surface::RoomWork;
use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    camera::Hdr,
    core_pipeline::{
        FullscreenShader,
        prepass::{DepthPrepass, NormalPrepass},
        schedule::{Core3d, Core3dSystems},
    },
    pbr::{
        MeshPipeline, MeshPipelineKey, MeshPipelineSystems, MeshPipelineViewLayoutKey, MeshPipelineViewLayouts,
        MeshViewBindGroup, ScreenSpaceTransmission, ViewKeyCache, ViewTransmissionTexture,
    },
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
        render_resource::*,
        renderer::{RenderContext, RenderDevice, ViewQuery},
        sync_component::{SyncComponent, SyncComponentPlugin},
        sync_world::RenderEntity,
        view::ExtractedView,
    },
};

/// On a camera whose materials can read what has been worked out for the picture.
#[derive(Component, Clone, Copy, Default)]
#[require(ScreenSpaceTransmission = ScreenSpaceTransmission { steps: 0, ..default() })]
pub(crate) struct Shelf;

/// The picture that lies there.
#[derive(Component)]
pub struct OnShelf(ViewTransmissionTexture);

impl OnShelf {
    pub(crate) fn view(&self) -> &TextureView {
        &self.0.view
    }
}

impl SyncComponent<RenderApp> for Shelf {
    type Target = (Shelf, OnShelf, ViewTransmissionTexture, SeenPictures, SeenPipeline);
}

const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// Dots that the box of air takes, see `fog.wesl`, where `SEEN_BELOW` is the second.
pub(crate) const AIR: UVec2 = UVec2::new(1024, 512);
const PICTURES: usize = 4;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(SyncComponentPlugin::<Shelf>::default())
        .add_systems(Update, clear_the_shelf.run_if(super::any_home));
    embedded_asset!(app, "seen.wesl");
    // There is none without graphics, as in tests.
    let Some(app) = app.get_sub_app_mut(RenderApp) else { return };
    app.add_systems(ExtractSchedule, extract)
        .add_systems(RenderStartup, start.after(MeshPipelineSystems))
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
        .add_systems(Core3d, draw.after(Core3dSystems::Prepass).before(Core3dSystems::MainPass));
}

type Bare = (With<Camera3d>, With<Hdr>, With<DepthPrepass>, With<NormalPrepass>, Without<Shelf>);

fn clear_the_shelf(mut commands: Commands, cameras: Query<Entity, Bare>) {
    for camera in &cameras {
        commands.entity(camera).insert(Shelf);
    }
}

/// How many dots of the picture there are each way for one that is worked out here. `volume.wesl` has the same.
#[derive(Resource, Clone, Copy, PartialEq)]
struct Apart(u32);

fn extract(
    mut commands: Commands,
    cameras: Extract<Query<RenderEntity, With<Shelf>>>,
    work: Extract<Option<Res<RoomWork>>>,
) {
    commands.insert_resource(Apart(if work.as_deref() == Some(&RoomWork::Ninth) { 3 } else { 2 }));
    for camera in &cameras {
        commands.entity(camera).insert(Shelf);
    }
}

/// Whether solid things in such a picture find the light of rooms worked out.
pub(crate) fn worked_out(key: MeshPipelineKey) -> bool {
    let needs = MeshPipelineKey::DEPTH_PREPASS
        | MeshPipelineKey::NORMAL_PREPASS
        | MeshPipelineKey::VIEW_TRANSMISSION_TEXTURE
        | MeshPipelineKey::VIEW_PROJECTION_PERSPECTIVE
        | MeshPipelineKey::IRRADIANCE_VOLUME;
    key.contains(needs) && key.msaa_samples() == 1
}

#[derive(Resource)]
struct Layouts {
    view: MeshPipelineViewLayouts,
    /// Whether light probes come in lists, as Bevy decides for its own shaders.
    lists: bool,
    smoothly: Sampler,
}

fn start(mut commands: Commands, mesh: Res<MeshPipeline>, device: Res<RenderDevice>) {
    let smoothly = device.create_sampler(&SamplerDescriptor {
        label: Some("shelf"),
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    commands.insert_resource(Layouts {
        view: mesh.view_layouts.clone(),
        lists: mesh.binding_arrays_are_usable,
        smoothly,
    });
}

/// Drawn on their own and then put on the shelf, which nothing can be drawn on while a camera's materials may read it.
#[derive(Component)]
pub struct SeenPictures {
    each: [(Texture, TextureView); PICTURES],
    size: UVec2,
}

#[derive(Component)]
pub struct SeenPipeline(CachedRenderPipelineId, MeshPipelineViewLayoutKey, Apart);

type NewView = (
    Entity,
    &'static ExtractedView,
    Option<&'static OnShelf>,
    Option<&'static SeenPictures>,
    Option<&'static SeenPipeline>,
);

fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    (layouts, keys, apart): (Res<Layouts>, Res<ViewKeyCache>, Res<Apart>),
    cameras: Query<NewView, With<Shelf>>,
) {
    for (camera, view, shelf, pictures, pipeline) in &cameras {
        let key = keys.get(&view.retained_view_entity).copied().filter(|key| worked_out(*key));
        // One more where that doesn't come out even.
        let size = key.map_or(UVec2::ZERO, |_| (view.viewport.zw() + apart.0 - 1) / apart.0);
        let needs = AIR.max(UVec2::new(PICTURES as u32 * size.x, AIR.y + size.y));
        let texture = |label, size: UVec2, usage| {
            let texture = device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: FORMAT,
                usage,
                view_formats: &[],
            });
            (texture.clone(), texture.create_view(&default()))
        };
        let old =
            shelf.map(|shelf| &shelf.0).filter(|old| old.texture.width() >= needs.x && old.texture.height() >= needs.y);
        let (texture_of_all, view_of_all) = match old {
            Some(old) => (old.texture.clone(), old.view.clone()),
            None => {
                let usage = TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
                texture("shelf", needs, usage)
            }
        };
        let all = || ViewTransmissionTexture {
            texture: texture_of_all.clone(),
            view: view_of_all.clone(),
            sampler: layouts.smoothly.clone(),
        };
        // Bevy takes its own away with each picture.
        commands.entity(camera).insert((OnShelf(all()), all()));

        let Some(key) = key else {
            commands.entity(camera).remove::<(SeenPictures, SeenPipeline)>();
            continue;
        };
        if pictures.is_none_or(|pictures| pictures.size != size) {
            let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC;
            let each = [(); PICTURES].map(|()| texture("seen_rooms", size, usage));
            commands.entity(camera).insert(SeenPictures { each, size });
        }
        let key = MeshPipelineViewLayoutKey::from(key);
        if pipeline.is_some_and(|old| old.1 == key && old.2 == *apart) {
            continue;
        }
        let mut shader_defs: Vec<bevy::shader::ShaderDefVal> = [
            "SHADOW_FILTER_METHOD_HARDWARE_2X2",
            "IRRADIANCE_VOLUMES_ARE_USABLE",
            "IRRADIANCE_VOLUME",
            "DEPTH_PREPASS",
            "NORMAL_PREPASS",
        ]
        .map(Into::into)
        .into();
        if apart.0 == 3 {
            shader_defs.push("NINTH_OF_ROOMS".into());
        }
        if layouts.lists {
            shader_defs.push("MULTIPLE_LIGHT_PROBES_IN_ARRAY".into());
        }
        if key.contains(MeshPipelineViewLayoutKey::ENVIRONMENT_MAP) {
            shader_defs.push("ENVIRONMENT_MAP".into());
        }
        let of_view = layouts.view.get_view_layout(key);
        let id = pipelines.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("seen_rooms".into()),
            layout: vec![of_view.main_layout, of_view.binding_array_layout],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: load_embedded_asset!(assets.as_ref(), "seen.wesl"),
                entry_point: Some("seen".into()),
                shader_defs,
                targets: vec![Some(FORMAT.into()); PICTURES],
                ..default()
            }),
            ..default()
        });
        commands.entity(camera).insert(SeenPipeline(id, key, *apart));
    }
}

type SeenView = (&'static SeenPictures, &'static SeenPipeline, &'static OnShelf, &'static MeshViewBindGroup);

fn draw(view: ViewQuery<SeenView>, pipelines: Res<PipelineCache>, mut ctx: RenderContext) {
    let (pictures, pipeline, shelf, group) = view.into_inner();
    let Some(pipeline) = pipelines.get_render_pipeline(pipeline.0) else { return };
    {
        let onto = pictures.each.each_ref().map(|(_, view)| {
            Some(RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Clear(default()), store: StoreOp::Store },
            })
        });
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("seen_rooms"),
            color_attachments: &onto,
            ..default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group.main, &group.main_offsets);
        pass.set_bind_group(1, &group.binding_array, &[]);
        pass.draw(0..3, 0..1);
    }
    let size = Extent3d { width: pictures.size.x, height: pictures.size.y, depth_or_array_layers: 1 };
    for (i, (picture, _)) in pictures.each.iter().enumerate() {
        let mut to = shelf.0.texture.as_image_copy();
        to.origin = Origin3d { x: i as u32 * size.width, y: AIR.y, z: 0 };
        ctx.command_encoder().copy_texture_to_texture(picture.as_image_copy(), to, size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_things_look_it_up_only_where_it_was_worked_out() {
        let whole = MeshPipelineKey::DEPTH_PREPASS
            | MeshPipelineKey::NORMAL_PREPASS
            | MeshPipelineKey::VIEW_TRANSMISSION_TEXTURE
            | MeshPipelineKey::VIEW_PROJECTION_PERSPECTIVE
            | MeshPipelineKey::IRRADIANCE_VOLUME;
        let one = MeshPipelineKey::from_msaa_samples(1);
        assert!(worked_out(whole | one));
        assert!(!worked_out(whole | MeshPipelineKey::from_msaa_samples(4)));
        assert!(!worked_out((whole - MeshPipelineKey::IRRADIANCE_VOLUME) | one));
        assert!(!worked_out((whole - MeshPipelineKey::NORMAL_PREPASS) | one));
    }

    #[test]
    fn both_sides_agree_where_it_lies() {
        let shader = include_str!("../cinema/fog.wesl");
        assert!(shader.contains(&format!("const SEEN_BELOW: u32 = {}u;", AIR.y)));
    }
}
