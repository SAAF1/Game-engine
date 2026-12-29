//! Banks of fog, lit by sun, sky, rooms and lamps, with the shadows of whatever stands in them. `eng-env` says where they
//! are, and `fog.wesl` is its card side.
//!
//! What they add is worked out in a box of air before the camera, 128 x 64 cells wide and 64 deep over 2 km, each slice a
//! ninth thicker than the one before. [`super::haze`] reads it once for each dot, and adds banks farther away and the plain
//! haze by distance itself, sharp at every dot. Without fog in the look nothing of this is made.

use super::{Cinema, Daylight, ScannedLight, beams::Dust, clouds::Breeze, haze, replaced};
use crate::{
    indoors::seen::{AIR, OnShelf, Shelf},
    look::Without,
    scene::{CurrentFrame, Eye, Origin, SceneSet},
    smoke::flashes::{FLASHES, add_flashes},
};
use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        FullscreenShader,
        core_3d::main_opaque_pass_3d,
        schedule::{Core3d, Core3dSystems},
    },
    math::DVec3,
    pbr::{
        MeshPipeline, MeshPipelineSystems, MeshPipelineViewLayoutKey, MeshPipelineViewLayouts, MeshViewBindGroup,
        ViewKeyCache,
    },
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        extract_component::{ComponentUniforms, DynamicUniformIndex, UniformComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{
                sampler, storage_buffer_read_only_sized, texture_2d, texture_3d, texture_depth_2d, texture_storage_2d,
                texture_storage_3d, uniform_buffer,
            },
            *,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        storage::GpuShaderBuffer,
        sync_component::{SyncComponent, SyncComponentPlugin},
        sync_world::RenderEntity,
        view::{ExtractedView, ViewDepthStencilTexture},
    },
    shader::load_shader_library,
};
use eng_env::Fog;

/// What a look says about fog.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FogBanks {
    /// Metres after which only 2% of the contrast is left in the middle of a bank.
    pub sight_m: f32,
    /// Metres above y = 0 up to which the thickest banks reach.
    pub height_m: f32,
    /// The share of the area with fog, from 0 to 1.
    pub cover: f32,
}

/// On a camera with [`haze::Haze`].
#[derive(Component, Clone, Copy)]
#[require(Shelf)]
pub(super) struct Foggy;

/// The fog of this moment, and how much of the sun gets through it to the camera.
#[derive(Resource, Clone, Copy, Default)]
pub(super) struct FogNow(Option<(Fog, f64)>);

impl FogNow {
    pub(super) fn terms(&self, origin: DVec3) -> FogTerms {
        let Some((fog, _)) = self.0 else { return default() };
        let Some(thinnest) = fog.thinnest() else { return default() };
        FogTerms {
            shift: fog.shift(origin).as_vec2(),
            level: origin.y as f32,
            thickest: fog.thickest() as f32,
            height: fog.height as f32,
            thinnest: thinnest as f32,
        }
    }
}

/// As in `fog.wesl`.
#[derive(ShaderType, Clone, Copy, Default)]
pub(super) struct FogTerms {
    shift: Vec2,
    level: f32,
    thickest: f32,
    height: f32,
    thinnest: f32,
}

/// `Box` in `fog.wesl`.
#[derive(Component, ShaderType, Clone, Copy, Default)]
pub struct BoxTerms {
    fog: FogTerms,
    eye: Vec3,
    ahead: Vec3,
    right: Vec3,
    up: Vec3,
    before: Mat4,
    known: u32,
    frame: u32,
    pub(super) count: u32,
    sun: f32,
    pub(super) lamps: UVec4,
    exposure: f32,
    brighter: f32,
}

/// Where Bevy's (0, 0, 0) lies in the world.
#[derive(Component, Clone, Copy)]
pub struct Lies(DVec3);

/// The enclosure that the camera is in, and from Bevy's space to that. Its air goes where it goes.
#[derive(Component, Clone, Copy)]
pub struct Rides(Option<(usize, Mat4)>);

impl Rides {
    /// Where the air at a place was in the last picture, in Bevy's space of that time. `moved` is how far that was moved since.
    /// In a room it is what the walls are to it that counts: else some of the fog outdoors would stay behind in a hold that
    /// sails into where it was.
    fn back(&self, before: &Self, moved: Vec3) -> Mat4 {
        match (self.0, before.0) {
            (Some((home, now)), Some((same, before))) if home == same => before.inverse() * now,
            _ => Mat4::from_translation(moved),
        }
    }
}

/// How the last picture was taken.
#[derive(Component, Clone, Copy)]
pub struct Before {
    clip_from_world: Mat4,
    origin: DVec3,
    rides: Rides,
    exposure: f32,
    frame: u32,
    /// How many pictures of it there have been, the shaders being ready.
    known: u32,
}

impl SyncComponent<RenderApp> for Foggy {
    type Target = (BoxTerms, Lies, Rides, Before, Boxes, BoxPipelines);
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<FogNow>()
        .add_systems(Update, drift.in_set(SceneSet::Draw).run_if(resource_exists::<Cinema>))
        .add_plugins((SyncComponentPlugin::<Foggy>::default(), UniformComponentPlugin::<BoxTerms>::default()));
    embedded_asset!(app, "box_fill.wesl");
    embedded_asset!(app, "box_gather.wesl");
    embedded_asset!(app, "box_reach.wesl");
    replaced::try_out(app, "eng_bevy/cinema/box_fill.wesl");
    replaced::try_out(app, "eng_bevy/cinema/box_gather.wesl");
    // There is none without graphics, as in tests.
    if app.get_sub_app(RenderApp).is_none() {
        return;
    }
    load_shader_library!(app, "fog.wesl");
    add_flashes(app);
    app.sub_app_mut(RenderApp)
        .add_systems(ExtractSchedule, extract)
        .add_systems(RenderStartup, start.after(MeshPipelineSystems))
        .add_systems(Render, aim.in_set(RenderSystems::Queue))
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
        .add_systems(Core3d, draw.after(main_opaque_pass_3d).before(haze::draw).in_set(Core3dSystems::MainPass));
}

/// Banks go with the wind near the ground. One around the camera takes sunlight from everything there.
pub(super) fn drift(
    (cinema, daylight, without): (Res<Cinema>, Res<Daylight>, Res<Without>),
    (frame, eye): (Option<Res<CurrentFrame>>, Option<Res<Eye>>),
    breeze: Res<Breeze>,
    mut now: ResMut<FogNow>,
    mut suns: Query<&mut DirectionalLight, With<ScannedLight>>,
) {
    let banks = cinema.choice.fog.filter(|_| !without.fog);
    let (Some(banks), Some(sun)) = (banks, daylight.sun) else {
        now.0 = banks.map(|banks| (fog(banks, *breeze, &frame), 1.0));
        return;
    };
    let fog = fog(banks, *breeze, &frame);
    let left = eye.map_or(1.0, |eye| fog.light(eye.position, daylight.from().as_dvec3()));
    now.0 = Some((fog, left));
    for mut light in &mut suns {
        light.illuminance = sun.max_element() * left as f32;
    }
}

fn fog(banks: FogBanks, breeze: Breeze, frame: &Option<Res<CurrentFrame>>) -> Fog {
    Fog {
        sight: banks.sight_m.into(),
        height: banks.height_m.into(),
        cover: banks.cover.into(),
        drift: breeze.0 * frame.as_ref().map_or(0.0, |frame| frame.0.time),
    }
}

fn extract(
    mut commands: Commands,
    cameras: Extract<Query<RenderEntity, With<Foggy>>>,
    now: Extract<Res<FogNow>>,
    origin: Extract<Option<Res<Origin>>>,
    dust: Extract<Option<Res<Dust>>>,
) {
    let origin = origin.as_ref().map_or(DVec3::ZERO, |origin| origin.0);
    let fog = now.terms(origin);
    let sun = now.0.map_or(1.0, |(_, left)| 1.0 / left.max(1e-6)) as f32;
    let rides = Rides(dust.as_ref().filter(|dust| dust.much > 0.5).map(|dust| (dust.home, dust.rides)));
    for entity in &cameras {
        commands.entity(entity).insert((BoxTerms { fog, sun, ..default() }, Lies(origin), rides));
    }
}

#[derive(Resource)]
struct Layouts {
    view: MeshPipelineViewLayouts,
    /// Whether light probes come in lists, as Bevy decides for its own shaders.
    lists: bool,
    reach: BindGroupLayoutDescriptor,
    fill: BindGroupLayoutDescriptor,
    gather: BindGroupLayoutDescriptor,
    smoothly: Sampler,
}

const CELLS: UVec3 = UVec3::new(128, 64, 64);
const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// Of how far one sees in each column.
const REACH: TextureFormat = TextureFormat::R32Float;

fn start(mut commands: Commands, mesh: Res<MeshPipeline>, device: Res<RenderDevice>) {
    let filterable = TextureSampleType::Float { filterable: true };
    let fill = BindGroupLayoutDescriptor::new(
        "box_fill",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                uniform_buffer::<BoxTerms>(true),
                texture_depth_2d(),
                texture_2d(TextureSampleType::Float { filterable: false }),
            ),
        ),
    );
    let reach = BindGroupLayoutDescriptor::new(
        "box_reach",
        &BindGroupLayoutEntries::with_indices(ShaderStages::FRAGMENT, ((1, texture_depth_2d()),)),
    );
    let gather = BindGroupLayoutDescriptor::new(
        "box_gather",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<BoxTerms>(true),
                texture_2d(filterable),
                texture_3d(filterable),
                sampler(SamplerBindingType::Filtering),
                texture_storage_3d(FORMAT, StorageTextureAccess::WriteOnly),
                texture_storage_2d(FORMAT, StorageTextureAccess::WriteOnly),
                storage_buffer_read_only_sized(false, None),
            ),
        ),
    );
    let smoothly = device.create_sampler(&SamplerDescriptor {
        label: Some("box_of_air"),
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    let lists = mesh.binding_arrays_are_usable;
    commands.insert_resource(Layouts { view: mesh.view_layouts.clone(), lists, reach, fill, gather, smoothly });
}

type NewAim = (
    Entity,
    &'static ExtractedView,
    &'static ExtractedCamera,
    (&'static Lies, &'static Rides),
    Option<&'static Before>,
    Option<&'static BoxPipelines>,
    &'static mut BoxTerms,
);

/// The box lies before the camera, and keeps what it knew of the air it still holds.
fn aim(mut commands: Commands, pipelines: Res<PipelineCache>, mut cameras: Query<NewAim>) {
    for (camera, view, shown, (lies, rides), before, own, mut terms) in &mut cameras {
        let space = view.world_from_view.affine();
        let clip = view.clip_from_view;
        terms.eye = space.translation.into();
        terms.ahead = (-space.matrix3.z_axis).into();
        terms.right = (space.matrix3.x_axis / clip.x_axis.x).into();
        terms.up = (space.matrix3.y_axis / clip.y_axis.y).into();
        (terms.exposure, terms.brighter) = (shown.exposure, 1.0);
        if let Some(before) = before {
            terms.brighter = shown.exposure / before.exposure;
            terms.known = before.known;
            terms.frame = before.frame + 1;
            terms.before = before.clip_from_world * rides.back(&before.rides, (lies.0 - before.origin).as_vec3());
        }
        let clip_from_world = clip * Mat4::from(space.inverse());
        let ready = own.is_some_and(|own| {
            [own.reach, own.fill].iter().all(|&id| pipelines.get_render_pipeline(id).is_some())
                && pipelines.get_compute_pipeline(own.gather).is_some()
        });
        let known = if ready { terms.known + 1 } else { 0 };
        commands.entity(camera).insert(Before {
            clip_from_world,
            origin: lies.0,
            rides: *rides,
            exposure: shown.exposure,
            frame: terms.frame,
            known,
        });
    }
}

/// The cells side by side, and two boxes that take turns in remembering them. The sums for the picture lie on the [`Shelf`],
/// side by side too, because whatever is drawn after the haze needs them as well: films of water, spray, see
/// `through_air.wesl`.
#[derive(Component)]
pub struct Boxes {
    farthest: TextureView,
    cells: TextureView,
    kept: [TextureView; 2],
}

#[derive(Component)]
pub struct BoxPipelines {
    reach: CachedRenderPipelineId,
    fill: CachedRenderPipelineId,
    gather: CachedComputePipelineId,
    key: MeshPipelineViewLayoutKey,
}

type NewView = (Entity, &'static ExtractedView, Option<&'static BoxPipelines>, Has<Boxes>);

fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    pipelines: Res<PipelineCache>,
    whole_picture: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    (layouts, keys): (Res<Layouts>, Res<ViewKeyCache>),
    cameras: Query<NewView, With<BoxTerms>>,
) {
    for (camera, view, old, boxes) in &cameras {
        if !boxes {
            let texture = |dimension, size: UVec3, format, usage| {
                let texture = device.create_texture(&TextureDescriptor {
                    label: Some("box_of_air"),
                    size: Extent3d { width: size.x, height: size.y, depth_or_array_layers: size.z },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension,
                    format,
                    usage: usage | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                texture.create_view(&default())
            };
            let deep = || texture(TextureDimension::D3, CELLS, FORMAT, TextureUsages::STORAGE_BINDING);
            let drawn = |size, format| texture(TextureDimension::D2, size, format, TextureUsages::RENDER_ATTACHMENT);
            commands.entity(camera).insert(Boxes {
                farthest: drawn(CELLS.with_z(1), REACH),
                cells: drawn(AIR.extend(1), FORMAT),
                kept: [deep(), deep()],
            });
        }
        let Some(key) = keys.get(&view.retained_view_entity) else { continue };
        let key = MeshPipelineViewLayoutKey::from(*key);
        if old.is_some_and(|old| old.key == key) {
            continue;
        }
        let mut shader_defs: Vec<bevy::shader::ShaderDefVal> =
            vec!["SHADOW_FILTER_METHOD_HARDWARE_2X2".into(), "IRRADIANCE_VOLUMES_ARE_USABLE".into()];
        if layouts.lists {
            shader_defs.push("MULTIPLE_LIGHT_PROBES_IN_ARRAY".into());
        }
        if key.contains(MeshPipelineViewLayoutKey::ENVIRONMENT_MAP) {
            shader_defs.push("ENVIRONMENT_MAP".into());
        }
        if key.contains(MeshPipelineViewLayoutKey::IRRADIANCE_VOLUME) {
            shader_defs.push("IRRADIANCE_VOLUME".into());
        }
        let of_view = layouts.view.get_view_layout(key);
        let fill = pipelines.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("box_fill".into()),
            layout: vec![of_view.main_layout.clone(), of_view.binding_array_layout.clone(), layouts.fill.clone()],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: load_embedded_asset!(assets.as_ref(), "box_fill.wesl"),
                entry_point: Some("fill".into()),
                shader_defs,
                targets: vec![Some(FORMAT.into())],
                ..default()
            }),
            ..default()
        });
        let reach = pipelines.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("box_reach".into()),
            layout: vec![of_view.main_layout, of_view.binding_array_layout, layouts.reach.clone()],
            vertex: whole_picture.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: load_embedded_asset!(assets.as_ref(), "box_reach.wesl"),
                entry_point: Some("reach".into()),
                targets: vec![Some(REACH.into())],
                ..default()
            }),
            ..default()
        });
        let gather = pipelines.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("box_gather".into()),
            layout: vec![layouts.gather.clone()],
            shader: load_embedded_asset!(assets.as_ref(), "box_gather.wesl"),
            entry_point: Some("gather".into()),
            ..default()
        });
        commands.entity(camera).insert(BoxPipelines { reach, fill, gather, key });
    }
}

type BoxView = (
    &'static ViewDepthStencilTexture,
    &'static BoxPipelines,
    (&'static Boxes, &'static OnShelf),
    &'static BoxTerms,
    &'static MeshViewBindGroup,
    &'static DynamicUniformIndex<BoxTerms>,
);

fn draw(
    view: ViewQuery<BoxView>,
    pipelines: Res<PipelineCache>,
    layouts: Res<Layouts>,
    terms: Res<ComponentUniforms<BoxTerms>>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    mut ctx: RenderContext,
) {
    let (depth, own, (boxes, shelf), now, group, index) = view.into_inner();
    let (Some(reach), Some(fill), Some(gather), Some(terms), Some(depth), Some(flashes)) = (
        pipelines.get_render_pipeline(own.reach),
        pipelines.get_render_pipeline(own.fill),
        pipelines.get_compute_pipeline(own.gather),
        terms.binding(),
        depth.attachment.depth_stencil_views().depth_only_view(),
        buffers.get(&FLASHES),
    ) else {
        return;
    };
    let turn = (now.frame % 2) as usize;
    let to_reach = ctx.render_device().create_bind_group(
        "box_reach",
        &pipelines.get_bind_group_layout(&layouts.reach),
        &BindGroupEntries::with_indices(((1, depth),)),
    );
    let to_fill = ctx.render_device().create_bind_group(
        "box_fill",
        &pipelines.get_bind_group_layout(&layouts.fill),
        &BindGroupEntries::sequential((terms.clone(), depth, &boxes.farthest)),
    );
    let to_gather = ctx.render_device().create_bind_group(
        "box_gather",
        &pipelines.get_bind_group_layout(&layouts.gather),
        &BindGroupEntries::sequential((
            terms,
            &boxes.cells,
            &boxes.kept[1 - turn],
            &layouts.smoothly,
            &boxes.kept[turn],
            shelf.view(),
            flashes.buffer.as_entire_buffer_binding(),
        )),
    );
    let offset = [index.index()];
    for (label, pipeline, own, offset, onto) in [
        ("box_reach", reach, &to_reach, &[][..], &boxes.farthest),
        ("box_fill", fill, &to_fill, &offset[..], &boxes.cells),
    ] {
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: onto,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Clear(default()), store: StoreOp::Store },
            })],
            ..default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group.main, &group.main_offsets);
        pass.set_bind_group(1, &group.binding_array, &[]);
        pass.set_bind_group(2, own, offset);
        pass.draw(0..3, 0..1);
    }
    let mut pass =
        ctx.command_encoder().begin_compute_pass(&ComputePassDescriptor { label: Some("box_gather"), ..default() });
    pass.set_pipeline(gather);
    pass.set_bind_group(0, &to_gather, &[index.index()]);
    pass.dispatch_workgroups(CELLS.x / 8, CELLS.y / 8, 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_air_of_a_room_goes_where_the_room_goes() {
        let room =
            |x: f32, turn: f32| Mat4::from_rotation_translation(Quat::from_rotation_z(turn), Vec3::new(x, 1.0, 0.0));
        let (was, is) = (room(0.0, 0.0), room(2.0, 0.3));
        let in_it = Vec3::new(0.5, 1.0, -3.0);
        let now = Rides(Some((0, is.inverse())));
        let moved = Vec3::X;
        let from = now.back(&Rides(Some((0, was.inverse()))), moved).transform_point3(is.transform_point3(in_it));
        assert!(from.distance(was.transform_point3(in_it)) < 1e-5, "{from}");
        // The air outdoors, and that of another ship, doesn't.
        for before in [Rides(None), Rides(Some((1, was.inverse())))] {
            assert_eq!(now.back(&before, moved).transform_point3(in_it), in_it + moved);
        }
    }
}
