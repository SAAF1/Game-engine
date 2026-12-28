//! Draws the pieces as one skin. They go into a picture of how far away they are and one of how much of them lies behind
//! each other. Both are evened out, and then one material colors each pixel with the sea's own light.

use super::{Awake, Order, Orders, site::PIECE, watch};
use crate::{
    cinema::FlatsNear,
    scene::{SceneCamera, SceneSet},
    water::{
        Prepared, SeaTerms, Water, WaterMaterial,
        liquid::{
            Liquid,
            following::{Following, Softly},
        },
    },
};
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path, load_embedded_asset},
    camera::visibility::NoFrustumCulling,
    core_pipeline::{
        FullscreenShader,
        core_3d::main_opaque_pass_3d,
        prepass::ViewPrepassTextures,
        schedule::{Core3d, Core3dSystems},
    },
    light::NotShadowCaster,
    mesh::{MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{storage_buffer_read_only_sized, texture_2d, texture_depth_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        sync_world::RenderEntity,
        texture::{CachedTexture, GpuImage, TextureCache},
        view::{ExtractedView, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
    shader::ShaderRef,
};
use std::sync::Arc;

/// Pieces that there is room for.
const ROOM: usize = 60_000;
/// After the water on deck, which lies under it.
const AFTER_SHEET: f32 = 2.0e4;
const FAR: TextureFormat = TextureFormat::R32Float;
const MUCH: TextureFormat = TextureFormat::Rgba16Float;

#[derive(ShaderType, Clone, Copy, Debug)]
struct SkinTerms {
    ship_from_render: Mat4,
    /// How far the hull's inside reaches to both sides, how high her sides are, and how large a piece is.
    rails: Vec4,
    /// Seconds, starts again after an hour.
    time: f32,
    large: FlatsNear,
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
    #[texture(22, sample_type = "float", filterable = false)]
    far: Handle<Image>,
    #[texture(23)]
    much: Handle<Image>,
}

fn shader() -> ShaderRef {
    ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("skin.wesl")).with_source("embedded"))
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
    size: UVec2,
    pictures: [Handle<Image>; 2],
}

pub fn build(app: &mut App) {
    embedded_asset!(app, "skin.wesl");
    embedded_asset!(app, "pieces.wesl");
    app.add_plugins(MaterialPlugin::<Skin>::default()).add_systems(
        Update,
        show.after(watch)
            .after(crate::water::aboard_surface::Refreshed)
            .in_set(SceneSet::Draw)
            .run_if(resource_exists::<Prepared>.and_then(super::on)),
    );
    // There is none without graphics, as in tests.
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render
        .init_resource::<Card>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, (move_on, prepare).in_set(RenderSystems::PrepareResources))
        .add_systems(Core3d, draw.before(main_opaque_pass_3d).in_set(Core3dSystems::MainPass));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn show(
    mut commands: Commands,
    orders: Res<Orders>,
    shown: Option<ResMut<Shown>>,
    (mut meshes, mut images, mut skins): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<Skin>>),
    seas: Res<Assets<WaterMaterial>>,
    water: Query<(&Water, &MeshMaterial3d<WaterMaterial>)>,
    large: Option<Res<FlatsNear>>,
    camera: Query<&Camera, With<SceneCamera>>,
    mut visible: Query<&mut Visibility>,
) {
    let Some(awake) = &orders.awake else {
        if let Some(mut visible) = shown.and_then(|shown| visible.get_mut(shown.entity).ok()) {
            visible.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    let sea = water.iter().find(|(water, _)| water.0 == 0).and_then(|(_, material)| seas.get(&material.0));
    let size = camera.single().ok().and_then(|camera| camera.physical_target_size());
    let (Some(sea), Some(size)) = (sea, size) else { return };
    let terms = SkinTerms {
        ship_from_render: awake.ship_from_render,
        rails: awake.rails.extend(PIECE),
        time: awake.time,
        large: large.map_or_else(FlatsNear::default, |large| *large),
    };
    let mut picture = |format| images.add(Image::new_target_texture(size.x.max(1), size.y.max(1), format, None));
    match shown {
        Some(mut shown) => {
            if let Ok(mut visible) = visible.get_mut(shown.entity) {
                visible.set_if_neq(Visibility::Inherited);
            }
            let Some(mut skin) = skins.get_mut(&shown.material) else { return };
            skin.sea = sea.sea.clone();
            skin.skin = terms;
            if shown.size != size {
                shown.size = size;
                shown.pictures = [picture(FAR), picture(MUCH)];
                [skin.far, skin.much] = shown.pictures.clone();
            }
        }
        None => {
            let pictures = [picture(FAR), picture(MUCH)];
            let [far, much] = pictures.clone();
            let material = skins.add(Skin {
                sea: sea.sea.clone(),
                ripples_0: sea.ripples_0.clone(),
                ripples_1: sea.ripples_1.clone(),
                ripples_2: sea.ripples_2.clone(),
                ripples_3: sea.ripples_3.clone(),
                streaks: sea.streaks.clone(),
                lace: sea.lace.clone(),
                skin: terms,
                far,
                much,
            });
            // The shader puts its corners at those of the picture.
            let whole = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(
                    Mesh::ATTRIBUTE_POSITION,
                    vec![[-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]],
                );
            let entity = commands
                .spawn((
                    Mesh3d(meshes.add(whole)),
                    MeshMaterial3d(material.clone()),
                    NoFrustumCulling,
                    NotShadowCaster,
                    Visibility::Inherited,
                    Transform::default(),
                ))
                .id();
            commands.insert_resource(Shown { entity, material, size, pictures });
        }
    }
}

/// The liquid itself, and what is asked of it.
#[derive(Resource, Default)]
struct Card {
    orders: Vec<Order>,
    awake: Option<Awake>,
    pictures: Option<[AssetId<Image>; 2]>,
    liquid: Option<(Arc<super::Site>, Liquid, Following)>,
}

/// On the view that shows it.
#[derive(Component)]
struct Close;

fn extract(mut commands: Commands, mut main: ResMut<MainWorld>, mut card: ResMut<Card>) {
    let Some(mut orders) = main.get_resource_mut::<Orders>() else { return };
    card.orders.append(&mut orders.all);
    card.awake = orders.awake;
    card.pictures = main.get_resource::<Shown>().map(|shown| [shown.pictures[0].id(), shown.pictures[1].id()]);
    if card.awake.is_none() {
        card.liquid = None;
        card.orders.clear();
        return;
    }
    let mut cameras = main.query_filtered::<RenderEntity, With<SceneCamera>>();
    for camera in cameras.iter(&main) {
        commands.entity(camera).insert(Close);
    }
}

/// Before anything of this picture is drawn, so that the pieces belong to the same moment as the hull.
fn move_on(mut card: ResMut<Card>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    let device = device.wgpu_device();
    for order in std::mem::take(&mut card.orders) {
        let Order { site, told, born, feels, steps, seconds, fresh } = order;
        if card.liquid.as_ref().is_none_or(|(old, ..)| !Arc::ptr_eq(old, &site)) {
            let liquid = Liquid::with_room(device, site.space, super::NATURE, &[], ROOM, &site.walls);
            let following = Following::new(device, &liquid, site.map, site.inside);
            card.liquid = Some((site, liquid, following));
        }
        let (_, liquid, following) = card.liquid.as_mut().expect("just made");
        let softly = if fresh {
            Softly { comes: 0.0, leaves: 0.0, speed: 0.0, air: 0.0 }
        } else {
            Softly { comes: 0.6, leaves: 0.8, speed: 0.4, air: 5.0 }
        };
        following.tell(&queue, &told, &born, seconds, softly);
        liquid.feel(&queue, feels);
        let mut encoder = device.create_command_encoder(&Default::default());
        following.renew(&mut encoder, liquid);
        liquid.move_on(&mut encoder, steps);
        queue.submit([encoder.finish()]);
    }
}

#[derive(ShaderType, Clone, Copy)]
struct BoxTerms {
    render_from_box: Mat4,
    piece: f32,
}

/// Pictures that are only needed on the way.
#[derive(Component)]
struct Drafts {
    /// How far away the pieces are, and that evened out across.
    far: [CachedTexture; 2],
    much: [CachedTexture; 2],
    nearest: CachedTexture,
    terms: UniformBuffer<BoxTerms>,
}

#[derive(Clone)]
struct Pipelines {
    pieces: BindGroupLayoutDescriptor,
    evens: BindGroupLayoutDescriptor,
    far: CachedRenderPipelineId,
    much: CachedRenderPipelineId,
    even: [CachedRenderPipelineId; 2],
}

#[allow(clippy::too_many_arguments)]
fn prepare(
    mut commands: Commands,
    card: Res<Card>,
    mut known: Local<Option<Pipelines>>,
    pipelines: Res<PipelineCache>,
    whole: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    images: Res<RenderAssets<GpuImage>>,
    mut textures: ResMut<TextureCache>,
    views: Query<Entity, (With<Close>, With<ExtractedView>)>,
) {
    let Some(awake) = &card.awake else { return };
    let Some(picture) = card.pictures.and_then(|pictures| images.get(pictures[0])) else { return };
    let known = known.get_or_insert_with(|| queue_all(&pipelines, &whole, &assets));
    for view in &views {
        let mut texture = |label, format| {
            textures.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size: picture.texture_descriptor.size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
            )
        };
        let mut terms = UniformBuffer::from(BoxTerms { render_from_box: awake.render_from_box, piece: PIECE });
        terms.write_buffer(&device, &queue);
        let drafts = Drafts {
            far: [texture("pieces far", FAR), texture("pieces far, even across", FAR)],
            much: [texture("pieces much", MUCH), texture("pieces much, even across", MUCH)],
            nearest: texture("pieces nearest", TextureFormat::Depth32Float),
            terms,
        };
        commands.entity(view).insert((drafts, Ways(known.clone())));
    }
}

#[derive(Component)]
struct Ways(Pipelines);

fn queue_all(pipelines: &PipelineCache, whole: &FullscreenShader, assets: &AssetServer) -> Pipelines {
    let shader = load_embedded_asset!(assets, "pieces.wesl");
    let both = ShaderStages::VERTEX_FRAGMENT;
    let raw = TextureSampleType::Float { filterable: false };
    let pieces = BindGroupLayoutDescriptor::new(
        "pieces",
        &BindGroupLayoutEntries::sequential(
            both,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<BoxTerms>(false),
                storage_buffer_read_only_sized(false, None),
                texture_depth_2d(),
            ),
        ),
    );
    let evens = BindGroupLayoutDescriptor::new(
        "pieces evened out",
        &BindGroupLayoutEntries::with_indices(
            both,
            (
                (0, uniform_buffer::<ViewUniform>(true)),
                (1, uniform_buffer::<BoxTerms>(false)),
                (4, texture_2d(raw)),
                (5, texture_2d(raw)),
            ),
        ),
    );
    let target = |format, blend| Some(ColorTargetState { format, blend, write_mask: ColorWrites::ALL });
    let drawn = |entry: &'static str, targets, depth| {
        pipelines.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some(entry.into()),
            layout: vec![pieces.clone()],
            vertex: VertexState { shader: shader.clone(), entry_point: Some("piece".into()), ..default() },
            fragment: Some(FragmentState {
                shader: shader.clone(),
                entry_point: Some(entry.into()),
                targets,
                ..default()
            }),
            depth_stencil: depth,
            ..default()
        })
    };
    let nearest = DepthStencilState {
        format: TextureFormat::Depth32Float,
        depth_write_enabled: Some(true),
        depth_compare: Some(CompareFunction::Greater),
        stencil: default(),
        bias: default(),
    };
    let adds =
        BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
    let even = ["across", "down"].map(|entry| {
        pipelines.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some(entry.into()),
            layout: vec![evens.clone()],
            vertex: whole.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: shader.clone(),
                entry_point: Some(entry.into()),
                targets: vec![target(FAR, None), target(MUCH, None)],
                ..default()
            }),
            ..default()
        })
    });
    Pipelines {
        far: drawn("far", vec![target(FAR, None)], Some(nearest)),
        much: drawn("much", vec![target(MUCH, Some(BlendState { color: adds, alpha: adds }))], None),
        even,
        pieces,
        evens,
    }
}

type CloseView = (&'static Drafts, &'static Ways, &'static ViewPrepassTextures, &'static ViewUniformOffset);

fn draw(
    view: ViewQuery<CloseView, With<Close>>,
    card: Res<Card>,
    pipelines: Res<PipelineCache>,
    views: Res<ViewUniforms>,
    images: Res<RenderAssets<GpuImage>>,
    mut ctx: RenderContext,
) {
    let (drafts, Ways(ways), prepass, offset) = view.into_inner();
    let pictures = card.pictures.and_then(|[far, much]| Some([images.get(far)?, images.get(much)?]));
    let [across, down] = ways.even;
    let ids = [ways.far, ways.much, across, down];
    let (
        Some((_, liquid, _)),
        Some(pictures),
        Some(views),
        Some(terms),
        Some(depth),
        [Some(far), Some(much), Some(across), Some(down)],
    ) = (
        &card.liquid,
        pictures,
        views.uniforms.binding(),
        drafts.terms.binding(),
        &prepass.depth,
        ids.map(|id| pipelines.get_render_pipeline(id)),
    )
    else {
        return;
    };
    let device = ctx.render_device().clone();
    let pieces = device.create_bind_group(
        "pieces",
        &pipelines.get_bind_group_layout(&ways.pieces),
        &BindGroupEntries::sequential((
            views.clone(),
            terms.clone(),
            liquid.pieces.as_entire_binding(),
            &depth.texture.default_view,
        )),
    );
    let evens = |far: &TextureView, much: &TextureView| {
        device.create_bind_group(
            "pieces evened out",
            &pipelines.get_bind_group_layout(&ways.evens),
            &BindGroupEntries::with_indices(((0, views.clone()), (1, terms.clone()), (4, far), (5, much))),
        )
    };
    let first = evens(&drafts.far[0].default_view, &drafts.much[0].default_view);
    let second = evens(&drafts.far[1].default_view, &drafts.much[1].default_view);
    fn onto(view: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
        let ops = Operations { load: LoadOp::Clear(LinearRgba::NONE.into()), store: StoreOp::Store };
        Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops })
    }
    let [last_far, last_much] = pictures.map(|picture| &picture.texture_view);
    let encoder = ctx.command_encoder();
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("pieces far"),
            color_attachments: &[onto(&drafts.far[0].default_view)],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &drafts.nearest.default_view,
                depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..default()
        });
        pass.set_pipeline(far);
        pass.set_bind_group(0, &pieces, &[offset.offset]);
        pass.draw(0..6, 0..liquid.room());
    }
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("pieces much"),
            color_attachments: &[onto(&drafts.much[0].default_view)],
            ..default()
        });
        pass.set_pipeline(much);
        pass.set_bind_group(0, &pieces, &[offset.offset]);
        pass.draw(0..6, 0..liquid.room());
    }
    let ways = [
        (across, first, [&drafts.far[1].default_view, &drafts.much[1].default_view]),
        (down, second, [last_far, last_much]),
    ];
    for (pipeline, group, targets) in &ways {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("pieces evened out"),
            color_attachments: &[onto(targets[0]), onto(targets[1])],
            ..default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[offset.offset]);
        pass.draw(0..3, 0..1);
    }
}
