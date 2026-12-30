//! Loose water in the scene: which of it the eye sees, and when the engine moves and draws its beads. It takes the place of
//! what is guessed to lie aboard, see `held.rs`.

use super::{
    damp::Damp,
    drawer::{Around, Drawer, FAR, HALF, Look, Spares, TILES, Tuning},
    hand::{Held, Step},
    handfuls::Asks,
    open::opens,
};
use crate::{
    cinema::{FlatsNear, draw_haze},
    play::Trails,
    scene::{CurrentFrame, Origin, SceneCamera, SceneSet},
    surface::Soaked,
    water::{
        Loose, Prepared, SeaTerms, Water, WaterMaterial, aboard::ship_from_render, aboard_surface::Refreshed,
        film::Soak,
    },
};
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    camera::{Exposure, visibility::NoFrustumCulling},
    core_pipeline::{
        core_3d::{main_opaque_pass_3d, main_transparent_pass_3d},
        schedule::{Core3d, Core3dSystems},
    },
    light::NotShadowCaster,
    math::Vec4Swizzles,
    mesh::{MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey, main_transmissive_pass_3d},
    prelude::*,
    render::{
        ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems,
        camera::TemporalJitter,
        render_asset::RenderAssets,
        render_resource::*,
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        sync_world::RenderEntity,
        texture::GpuImage,
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
    shader::ShaderRef,
};
use clap::ValueEnum;
use eng_core::DT;
use half::f16;
use std::sync::Arc;

/// How the loose water that the simulation moves is drawn, instead of what is guessed to lie aboard.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct LooseWater {
    /// Off, the guess comes back. Only to measure.
    pub on: bool,
    /// Also works out the skin where there is no water. Only to measure what leaving that out brings.
    pub everywhere: bool,
    /// Beads are drawn at a third of the picture's size, not at half. Only to measure.
    pub coarser: bool,
    /// Frothy water has every ripple and mirrors sails, as it did until 28 December 2026. Only to measure.
    pub froth_in_full: bool,
    /// Wood and iron stay as dry as without it.
    pub wets_nothing: bool,
    /// Those of [`Newer`] that it goes without, a bit for each. To compare.
    pub as_before: u8,
    /// How many of its passes are left out, the last one first, see [`Pass`]. Only to measure.
    pub passes_less: u8,
}

impl Default for LooseWater {
    fn default() -> Self {
        Self {
            on: true,
            everywhere: false,
            coarser: false,
            froth_in_full: false,
            wets_nothing: false,
            as_before: 0,
            passes_less: 0,
        }
    }
}

impl LooseWater {
    pub fn drawn(on: bool) -> Self {
        Self { on, ..Default::default() }
    }

    /// Without these.
    pub fn as_before(self, those: &[Newer]) -> Self {
        Self { as_before: those.iter().fold(self.as_before, |all, one| all | 1 << *one as u8), ..self }
    }

    fn has(self, one: Newer) -> bool {
        self.as_before & 1 << one as u8 == 0
    }

    fn does(self, pass: Pass) -> bool {
        self.passes_less < pass as u8
    }

    fn spares(self) -> Spares {
        Spares {
            wet: !self.everywhere,
            coarse: Spares::default().coarse + self.coarser as u32,
            smooth: self.has(Newer::Smooth),
        }
    }
}

/// What was added one after the other. Each can be left out, to see what it brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Newer {
    /// Water that runs over a deck is murkier, and the wood is dark along its edge.
    Edges,
    /// Falling water keeps together where there is much of it.
    Falls,
    /// Only water that has come to rest has a level, and a small patch has no rim.
    Rests,
    /// What is smooth already isn't evened out.
    Smooth,
}

/// What the card does for it, by how many passes have to be left out before this one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Drops = 1,
    Color,
    EvenOut,
    Softly,
    Plates,
    Moves,
}

/// About how many beads there may be.
const BEADS: u32 = 75_000;
/// After the water on deck of other ships.
const AFTER_SHEET: f32 = 2.0e4;

/// If the switch is on and there is any.
pub fn instead(on: Res<LooseWater>, trails: Res<Trails>) -> bool {
    on.on && !trails.3.0.is_empty()
}

/// One step for the card.
#[derive(Clone)]
struct Order {
    step: Arc<Step>,
    /// Of `step.each`.
    which: usize,
    /// All beads begin anew.
    fresh: bool,
}

#[derive(Clone)]
struct Scene {
    held: Arc<Held>,
    box_from_render: Mat4,
    /// Toward the brightest light, in the box.
    sun: Vec3,
    /// What the picture has for a 1 in the light of the sky.
    light: f32,
    sky: AssetId<Image>,
    pictures: Pictures<AssetId<Image>>,
    work: LooseWater,
}

#[derive(Clone)]
struct Pictures<T> {
    copy: T,
    far: T,
    shapes: [T; 2],
    tiles: T,
    opens: T,
}

impl<T> Pictures<T> {
    fn each<'a, U>(&'a self, mut of: impl FnMut(&'a T) -> Option<U>) -> Option<Pictures<U>> {
        let Self { copy, far, shapes: [shape, water], tiles, opens } = self;
        let shapes = [of(shape)?, of(water)?];
        Some(Pictures { copy: of(copy)?, far: of(far)?, shapes, tiles: of(tiles)?, opens: of(opens)? })
    }
}

/// What the card hasn't been told yet, and where the water is now.
#[derive(Resource, Default)]
struct Orders {
    all: Vec<Order>,
    scene: Option<Scene>,
    damp: Option<Damp>,
}

#[derive(ShaderType, Clone, Copy, Debug)]
struct SkinTerms {
    box_from_render: Mat4,
    corner: Vec3,
    /// Seconds, starts again after an hour.
    time: f32,
    /// Metres.
    size: Vec3,
    /// See `Spares`.
    coarse: f32,
    /// 1 with [`Newer::Edges`] and with [`Newer::Falls`].
    newer: Vec2,
    large: FlatsNear,
    /// 1 if froth has every ripple and mirrors sails.
    in_full: u32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct Skin {
    // The same numbers as in `WaterMaterial`, because the shader shares its functions.
    #[uniform(0)]
    sea: SeaTerms,
    #[texture(4)]
    #[sampler(5)]
    ripples_0: Handle<Image>,
    #[texture(6)]
    ripples_1: Handle<Image>,
    #[texture(7)]
    ripples_2: Handle<Image>,
    #[texture(8)]
    ripples_3: Handle<Image>,
    #[texture(12)]
    streaks: Handle<Image>,
    #[texture(17)]
    lace: Handle<Image>,
    #[uniform(20)]
    skin: SkinTerms,
    #[texture(21)]
    copy: Handle<Image>,
    #[texture(22, sample_type = "float", filterable = false)]
    far: Handle<Image>,
    #[texture(23)]
    shape: Handle<Image>,
    #[texture(24)]
    water: Handle<Image>,
    #[texture(25, dimension = "3d")]
    #[sampler(26)]
    opens: Handle<Image>,
    #[texture(27, visibility(vertex))]
    tiles: Handle<Image>,
}

fn shader() -> ShaderRef {
    ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("lit.wesl")).with_source("embedded"))
}

impl Material for Skin {
    fn vertex_shader() -> ShaderRef {
        shader()
    }
    fn fragment_shader() -> ShaderRef {
        shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn depth_bias(&self) -> f32 {
        AFTER_SHEET
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
        }
        // Alpha above 1 tells smoothing over frames to keep less history, as for the sea.
        if let Some(Some(target)) = descriptor.fragment.as_mut().and_then(|f| f.targets.first_mut()) {
            let alpha = BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            };
            target.blend = Some(BlendState { alpha, ..BlendState::PREMULTIPLIED_ALPHA_BLENDING });
        }
        Ok(())
    }
}

/// What is shown of it.
#[derive(Resource)]
struct Shown {
    entity: Entity,
    material: Handle<Skin>,
    /// Of the smaller pictures.
    size: UVec2,
    held: Arc<Held>,
    pictures: Pictures<Handle<Image>>,
}

pub fn build(app: &mut App) {
    embedded_asset!(app, "lit.wesl");
    app.init_resource::<LooseWater>()
        .init_resource::<Soaked>()
        .init_resource::<Orders>()
        .add_plugins(MaterialPlugin::<Skin>::default())
        .add_systems(Update, let_read_depth.run_if(|on: Res<LooseWater>| on.on))
        .add_systems(
            Update,
            show.after(Soak)
                .after(Refreshed)
                .in_set(SceneSet::Draw)
                .run_if(resource_exists::<Prepared>.and_then(resource_exists::<Trails>).and_then(instead)),
        )
        .add_systems(Update, forget.before(Soak).run_if(resource_changed::<LooseWater>.and_then(instead)))
        .add_systems(Update, hide.run_if(resource_changed::<LooseWater>.and_then(|on: Res<LooseWater>| !on.on)));
    // There is none without graphics, as in tests.
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render
        .init_resource::<Card>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, move_on.in_set(RenderSystems::PrepareResources))
        .add_systems(
            Core3d,
            (
                draw.after(main_opaque_pass_3d)
                    .after(draw_haze)
                    .before(main_transmissive_pass_3d)
                    .before(main_transparent_pass_3d),
                draw_drops.after(main_transparent_pass_3d),
            )
                .in_set(Core3dSystems::MainPass),
        );
}

fn let_read_depth(mut cameras: Query<&mut Camera3d, Added<Camera3d>>) {
    for mut camera in &mut cameras {
        camera.depth_texture_usages.0 |= TextureUsages::TEXTURE_BINDING.bits();
    }
}

/// What was guessed to lie aboard goes away. It would stand still, because nothing moves it any more.
fn forget(guessed: Option<ResMut<Loose>>) {
    if let Some(mut guessed) = guessed {
        guessed.0.clear();
    }
}

/// After it was switched off.
fn hide(shown: Option<Res<Shown>>, mut visible: Query<&mut Visibility>, mut soaked: ResMut<Soaked>) {
    *soaked = Soaked::default();
    if let Some(mut visible) = shown.and_then(|shown| visible.get_mut(shown.entity).ok()) {
        *visible = Visibility::Hidden;
    }
}

type Eye<'a> = (&'a Camera, &'a Transform, Option<&'a EnvironmentMapLight>, Option<&'a Exposure>, &'a Msaa);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn show(
    mut commands: Commands,
    (on, frame, origin, trails): (Res<LooseWater>, Res<CurrentFrame>, Res<Origin>, Res<Trails>),
    (mut orders, mut soaked): (ResMut<Orders>, ResMut<Soaked>),
    shown: Option<ResMut<Shown>>,
    (mut meshes, mut images, mut skins): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<Skin>>),
    seas: Res<Assets<WaterMaterial>>,
    water: Query<(&Water, &MeshMaterial3d<WaterMaterial>)>,
    large: Option<Res<FlatsNear>>,
    camera: Query<Eye, With<SceneCamera>>,
    suns: Query<(&DirectionalLight, &GlobalTransform)>,
    mut visible: Query<&mut Visibility>,
    mut told: Local<Option<(Arc<Held>, f64)>>,
) {
    let sea = water.iter().find(|(water, _)| water.0 == 0).and_then(|(_, material)| seas.get(&material.0));
    let Ok((camera, eye, sky, exposure, msaa)) = camera.single() else { return };
    if !camera.is_active || camera.physical_target_size() == Some(UVec2::ZERO) {
        // Nobody would take the orders, so they would pile up.
        return;
    }
    // Bevy only copies pictures with one sample per pixel, and without a look there is no light of the sky to draw drops by.
    let (Some(sea), Some(size), Some(sky), Msaa::Off) = (sea, camera.physical_target_size(), sky, msaa) else {
        warn_once!("loose water needs a scene with a sea and a look");
        return;
    };
    let now = frame.0.time;
    let kept: Vec<_> = trails.3.0.iter().filter(|step| step.time <= now + 0.5 * DT).collect();
    let Some(newest) = kept.last() else { return };
    let from_render = |held: &Held| {
        let pose = frame.0.objects.iter().find(|object| object.name == held.name)?.value;
        Some(Mat4::from_translation(-held.corner) * ship_from_render(&pose, &origin))
    };
    let far = |held: &Held| {
        let box_from_render = from_render(held)?;
        let eye = box_from_render.transform_point3(eye.translation);
        let nearest = eye.clamp(Vec3::ZERO, held.room.cells.as_vec3() * held.room.cell);
        Some((eye.distance(nearest), box_from_render))
    };
    let near = newest.each.iter().filter_map(|wave| Some((wave, far(&wave.held)?)));
    let Some((wave, (_, box_from_render))) = near.min_by(|a, b| a.1.0.total_cmp(&b.1.0)) else { return };
    let held = wave.held.clone();

    // The steps that weren't drawn yet. After a jump all begins anew, some steps back, so that the beads are in their places.
    let goes_on = told.as_ref().filter(|(old, time)| {
        Arc::ptr_eq(old, &held) && *time < newest.time + 0.5 * DT && kept[0].time < time + 1.5 * DT
    });
    let since = goes_on.map(|(_, time)| time + 0.5 * DT);
    let mut fresh = since.is_none();
    let mut damp = orders.damp.take().filter(|damp| damp.of(&held)).unwrap_or_else(|| Damp::new(held.clone()));
    for step in kept.iter().filter(|step| since.is_none_or(|since| step.time > since)) {
        if let Some(which) = step.each.iter().position(|wave| Arc::ptr_eq(&wave.held, &held)) {
            damp.take(&step.each[which], fresh);
            orders.all.push(Order { step: (*step).clone(), which, fresh: std::mem::take(&mut fresh) });
        }
    }
    *told = Some((held.clone(), newest.time));
    *soaked = if on.wets_nothing { Soaked::default() } else { damp.show(box_from_render, &mut images) };
    orders.damp = Some(damp);

    let spares = on.spares();
    let small = spares.small(size.max(UVec2::ONE));
    let tiles = spares.tiles(size.max(UVec2::ONE));
    let mut picture = |format| {
        let UVec2 { x, y } = if format == TILES { tiles } else { small };
        images.add(Image::new_target_texture(x, y, format, None))
    };
    let terms = SkinTerms {
        box_from_render,
        corner: held.corner,
        time: now.rem_euclid(3600.0) as f32,
        size: held.room.cells.as_vec3() * held.room.cell,
        coarse: spares.coarse as f32,
        newer: Vec2::from([Newer::Edges, Newer::Falls].map(|one| on.has(one) as u8 as f32)),
        large: large.map_or_else(FlatsNear::default, |large| *large),
        in_full: on.froth_in_full as u32,
    };
    let pictures = match shown {
        Some(mut shown) => {
            if shown.size != small {
                shown.size = small;
                let opens = shown.pictures.opens.clone();
                let shapes = [picture(HALF), picture(HALF)];
                shown.pictures =
                    Pictures { copy: picture(HALF), far: picture(FAR), shapes, tiles: picture(TILES), opens };
                commands.entity(shown.entity).insert(Mesh3d(meshes.add(squares(tiles))));
            }
            if !Arc::ptr_eq(&shown.held, &held) {
                shown.held = held.clone();
                shown.pictures.opens = images.add(light(&held));
            }
            if let Ok(mut visible) = visible.get_mut(shown.entity) {
                visible.set_if_neq(if on.does(Pass::Color) { Visibility::Inherited } else { Visibility::Hidden });
            }
            let Some(mut skin) = skins.get_mut(&shown.material) else { return };
            skin.sea = sea.sea.clone();
            skin.skin = terms;
            let Pictures { copy, far, shapes: [shape, water], tiles, opens } = shown.pictures.clone();
            if skin.far != far || skin.opens != opens {
                (skin.copy, skin.far, skin.shape, skin.water) = (copy, far, shape, water);
                (skin.tiles, skin.opens) = (tiles, opens);
            }
            shown.pictures.each(|picture| Some(picture.id()))
        }
        None => {
            let [copy, far, shape, water, on] = [HALF, FAR, HALF, HALF, TILES].map(&mut picture);
            let opens = images.add(light(&held));
            let pictures = Pictures {
                copy: copy.clone(),
                far: far.clone(),
                shapes: [shape.clone(), water.clone()],
                tiles: on.clone(),
                opens: opens.clone(),
            };
            let ids = pictures.each(|picture| Some(picture.id()));
            let material = skins.add(Skin {
                sea: sea.sea.clone(),
                ripples_0: sea.ripples_0.clone(),
                ripples_1: sea.ripples_1.clone(),
                ripples_2: sea.ripples_2.clone(),
                ripples_3: sea.ripples_3.clone(),
                streaks: sea.streaks.clone(),
                lace: sea.lace.clone(),
                skin: terms,
                copy,
                far,
                shape,
                water,
                opens,
                tiles: on,
            });
            let entity = commands
                .spawn((
                    Mesh3d(meshes.add(squares(tiles))),
                    MeshMaterial3d(material.clone()),
                    NoFrustumCulling,
                    NotShadowCaster,
                    Visibility::Inherited,
                    Transform::default(),
                ))
                .id();
            commands.insert_resource(Shown { entity, material, size: small, held: held.clone(), pictures });
            ids
        }
    };
    let bright = |light: &DirectionalLight| light.illuminance * light.color.to_linear().to_vec3().element_sum();
    let sun = suns.iter().max_by(|a, b| bright(a.0).total_cmp(&bright(b.0)));
    let sun = sun.map_or(Vec3::Y, |(_, place)| box_from_render.transform_vector3(*place.back()));
    orders.scene = Some(Scene {
        held,
        box_from_render,
        sun,
        light: sky.intensity * exposure.copied().unwrap_or_default().exposure(),
        sky: sky.specular_map.id(),
        pictures: pictures.expect("every picture has a number"),
        work: *on,
    });
}

/// One for each tile of the picture: which it is, then which corner. The shader puts them there if they have water.
fn squares(tiles: UVec2) -> Mesh {
    let corners = (0..tiles.element_product())
        .flat_map(|i| [0, 1, 2, 2, 1, 3].map(|corner| [(i % tiles.x) as f32, (i / tiles.x) as f32, corner as f32]));
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.collect::<Vec<_>>())
}

/// What each cell sees of the sky.
fn light(held: &Held) -> Image {
    let UVec3 { x, y, z } = held.room.cells;
    let data = opens(&held.room).as_flattened().iter().flat_map(|n| f16::from_f32(*n).to_le_bytes()).collect();
    let size = Extent3d { width: x, height: y, depth_or_array_layers: z };
    let mut image = Image::new(size, TextureDimension::D3, data, HALF, RenderAssetUsages::RENDER_WORLD);
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

/// The beads, and what is asked of them.
#[derive(Resource, Default)]
struct Card {
    orders: Vec<Order>,
    scene: Option<Scene>,
    drawer: Option<(Arc<Held>, TextureFormat, Drawer)>,
}

/// On the view that shows them.
#[derive(Component)]
struct Beaded;

fn extract(mut commands: Commands, mut main: ResMut<MainWorld>, mut card: ResMut<Card>) {
    let Some(mut orders) = main.get_resource_mut::<Orders>() else { return };
    card.orders.append(&mut orders.all);
    // Again in the next picture if there still is any.
    card.scene = orders.scene.take();
    if card.scene.is_none() {
        return;
    }
    let mut cameras = main.query_filtered::<RenderEntity, With<SceneCamera>>();
    for camera in cameras.iter(&main) {
        commands.entity(camera).insert(Beaded);
    }
}

/// Before anything of this picture is drawn, so that the beads belong to the same moment as the hull.
fn move_on(
    mut card: ResMut<Card>,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    views: Query<&ExtractedView, With<Beaded>>,
) {
    let Card { orders, scene: Some(scene), drawer } = &mut *card else { return };
    let Some(view) = views.iter().next() else { return };
    let device = device.wgpu_device();
    let same = |(old, format, drawer): &(Arc<Held>, TextureFormat, Drawer)| {
        Arc::ptr_eq(old, &scene.held) && *format == view.target_format && drawer.spares == scene.work.spares()
    };
    if !drawer.as_ref().is_some_and(same) {
        let Held { room, slots, .. } = &*scene.held;
        let new = Drawer::new(device, &queue, room.clone(), [*slots, BEADS], view.target_format, scene.work.spares());
        *drawer = Some((scene.held.clone(), view.target_format, new));
    }
    let Some((_, _, drawer)) = drawer else { return };
    let box_from_view = scene.box_from_render * view.world_from_view.to_matrix();
    let asks = Asks { eye: box_from_view.w_axis.xyz(), ahead: -box_from_view.z_axis.xyz(), wishes: 1.0, room: BEADS };
    for Order { step, which, fresh } in orders.drain(..) {
        let wave = &step.each[which];
        if !Arc::ptr_eq(&wave.held, &scene.held) {
            continue;
        }
        if fresh {
            drawer.forget();
        }
        let work = scene.work;
        let (keeps, rests) = (work.has(Newer::Falls), work.has(Newer::Rests));
        drawer.tuning = Tuning { wind: wave.wind, keeps, rests, ..Tuning::default() };
        drawer.take(&queue, &wave.moment, &asks);
        let mut encoder = device.create_command_encoder(&Default::default());
        if scene.work.does(Pass::Moves) {
            drawer.move_beads(&mut encoder);
        }
        queue.submit([encoder.finish()]);
    }
}

type BeadedView =
    (&'static ExtractedView, &'static ViewTarget, &'static ViewDepthStencilTexture, Option<&'static TemporalJitter>);

/// What stands around the water. A pass over the whole picture may swap where that is, so ask each time.
fn around(card: &Card, images: &RenderAssets<GpuImage>, target: &ViewTarget, depth: &TextureView) -> Option<Around> {
    let scene = card.scene.as_ref()?;
    let view = |image: &AssetId<Image>| Some((*images.get(*image)?.texture_view).clone());
    let Pictures { copy, far, shapes, tiles, opens } = scene.pictures.each(view)?;
    let size = target.main_texture().size();
    Some(Around {
        size: UVec2::new(size.width, size.height),
        color: (**target.main_texture_view()).clone(),
        depth: (**depth).clone(),
        sky: view(&scene.sky)?,
        copy,
        far,
        shapes,
        tiles,
        opens,
    })
}

fn draw(
    view: ViewQuery<BeadedView, With<Beaded>>,
    mut card: ResMut<Card>,
    images: Res<RenderAssets<GpuImage>>,
    queue: Res<RenderQueue>,
    mut ctx: RenderContext,
) {
    let (view, target, depth, jitter) = view.into_inner();
    let Some(depth) = depth.attachment.depth_stencil_views().depth_only_view() else { return };
    let Some(around) = around(&card, &images, target, depth) else { return };
    let Card { scene: Some(scene), drawer: Some((_, _, drawer)), .. } = &mut *card else { return };
    let mut clip_from_view = view.clip_from_view;
    if let Some(jitter) = jitter {
        jitter.jitter_projection(&mut clip_from_view, around.size.as_vec2());
    }
    let box_from_view = scene.box_from_render * Mat4::from(view.world_from_view.affine());
    drawer.stand(ctx.render_device().wgpu_device(), around);
    drawer.look(&queue, Look { clip_from_view, box_from_view, sun: scene.sun, light: scene.light });
    let encoder = ctx.command_encoder();
    if scene.work.does(Pass::Plates) {
        drawer.copy_scene(encoder);
        drawer.draw_plates(encoder);
    }
    if scene.work.does(Pass::Softly) {
        drawer.draw_softly(encoder);
    }
    if scene.work.does(Pass::EvenOut) {
        drawer.even_out(encoder);
    }
}

/// Over everything, also what is seen through.
fn draw_drops(
    view: ViewQuery<BeadedView, With<Beaded>>,
    mut card: ResMut<Card>,
    images: Res<RenderAssets<GpuImage>>,
    mut ctx: RenderContext,
) {
    let (_, target, depth, _) = view.into_inner();
    let Some(depth) = depth.attachment.depth_stencil_views().depth_only_view() else { return };
    let Some(around) = around(&card, &images, target, depth) else { return };
    let Card { scene: Some(scene), drawer: Some((_, _, drawer)), .. } = &mut *card else { return };
    if !scene.work.does(Pass::Drops) {
        return;
    }
    let color = around.color.clone();
    drawer.stand(ctx.render_device().wgpu_device(), around);
    let encoder = ctx.command_encoder();
    drawer.copy_scene(encoder);
    drawer.draw_drops(encoder, &color);
}
