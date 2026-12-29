//! Paints the sky of a moment on the graphics card, from the day of skies in `day.rs`: what is seen, what is mirrored and
//! what lights the world. Everything else then uses it like any other sky. It is only done again once the sun has moved by
//! more than one could see.

use super::{Sky, day::PICTURES, replaced};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset, load_embedded_asset},
    image::ImageSampler,
    prelude::*,
    render::{
        Extract, Render, RenderApp, RenderStartup, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_cube, uniform_buffer},
            *,
        },
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
};

/// As in `mixed_sky.wesl`.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct SkyTerms {
    pub sun: Vec3,
    pub part: f32,
    pub sun_disc: Vec3,
    pub first_moonlit: u32,
    pub moon_disc: Vec3,
    pub second_moonlit: u32,
    pub to_stars: Vec4,
    pub stars: f32,
}

/// The number of the first of two hours to mix, and how.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Mixing {
    pub first: usize,
    pub terms: SkyTerms,
}

const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// Dots along each side, and how many levels, of what is seen, what is mirrored and what shines. The last two as cooked, so
/// each dot is a mix of just two. The first is sharper than the cooked ones: a sun and stars are drawn into it.
const SIZES: [(u32, u32); 3] = [(1024, 1), (256, 9), (32, 1)];
/// How far the sun goes before all is painted again, in radians. A dot of the sky is five times as wide.
const STEP: f32 = 0.0003;

/// Empty pictures to paint in.
pub(super) fn canvases() -> [Image; 3] {
    SIZES.map(|(size, levels)| {
        let extent = Extent3d { width: size, height: size, depth_or_array_layers: 6 };
        let mut image = Image::new_uninit(extent, TextureDimension::D2, FORMAT, RenderAssetUsages::all());
        image.texture_descriptor.mip_level_count = levels;
        image.texture_descriptor.usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
        image.texture_view_descriptor =
            Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
        image.sampler = ImageSampler::linear();
        image
    })
}

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "mixed_sky.wesl");
    replaced::try_out(app, "eng_bevy/cinema/mixed_sky.wesl");
    // There is none without graphics, as in tests.
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render
        .add_systems(RenderStartup, start)
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, paint.in_set(RenderSystems::PrepareBindGroups).run_if(resource_exists::<ToPaint>));
}

/// What to paint, from what and onto what.
#[derive(Resource)]
struct ToPaint {
    /// Of each hour, as in [`PICTURES`].
    hours: [[AssetId<Image>; PICTURES.len()]; 2],
    through: AssetId<Image>,
    onto: [AssetId<Image>; 3],
    mixing: Mixing,
}

fn extract(mut commands: Commands, sky: Extract<Option<Res<Sky>>>, mixing: Extract<Option<Res<Mixing>>>) {
    let (Some(sky), Some(mixing)) = (&*sky, &*mixing) else { return };
    let Some(day) = &sky.day else {
        commands.remove_resource::<ToPaint>();
        return;
    };
    commands.insert_resource(ToPaint {
        hours: [0, 1].map(|next| day.hours[mixing.first + next].each_ref().map(|picture| picture.id())),
        through: day.through.id(),
        onto: [&sky.background, &sky.reflections, &sky.diffuse].map(|image| image.id()),
        mixing: **mixing,
    });
}

#[derive(Resource)]
struct Painter {
    layout: BindGroupLayoutDescriptor,
    background: CachedRenderPipelineId,
    plain: CachedRenderPipelineId,
}

fn start(mut commands: Commands, assets: Res<AssetServer>, pipelines: Res<PipelineCache>) {
    let picture = || texture_cube(TextureSampleType::Float { filterable: true });
    let layout = BindGroupLayoutDescriptor::new(
        "mixed sky",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                uniform_buffer::<SkyTerms>(false),
                sampler(SamplerBindingType::Filtering),
                picture(),
                picture(),
                picture(),
                picture(),
                picture(),
            ),
        ),
    );
    let shader = load_embedded_asset!(assets.as_ref(), "mixed_sky.wesl");
    let pipeline = |entry_point: &'static str| {
        pipelines.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("mixed sky".into()),
            layout: vec![layout.clone()],
            vertex: VertexState { shader: shader.clone(), entry_point: Some("face".into()), ..default() },
            fragment: Some(FragmentState {
                shader: shader.clone(),
                entry_point: Some(entry_point.into()),
                targets: vec![Some(FORMAT.into())],
                ..default()
            }),
            ..default()
        })
    };
    let (background, plain) = (pipeline("background"), pipeline("plain"));
    commands.insert_resource(Painter { layout, background, plain });
}

/// What was painted last.
type Painted = Option<(Mixing, [TextureId; 3])>;

fn paint(
    asked: Res<ToPaint>,
    painter: Res<Painter>,
    pipelines: Res<PipelineCache>,
    images: Res<RenderAssets<GpuImage>>,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    mut painted: Local<Painted>,
) {
    let image = |id: &AssetId<Image>| images.get(*id);
    let [Some(seen), Some(mirrored), Some(shining)] = asked.onto.each_ref().map(image) else { return };
    let onto = [seen, mirrored, shining];
    let ids = onto.map(|image| image.texture.id());
    if let Some((before, onto)) = &*painted
        && *onto == ids
        && before.first == asked.mixing.first
        && before.terms.sun.distance(asked.mixing.terms.sun) < STEP
        // At the pole it only goes round.
        && before.terms.to_stars.distance(asked.mixing.terms.to_stars) < STEP
    {
        return;
    }
    let [
        [Some(a), Some(a_glow), Some(a_mirrored), Some(a_shining)],
        [Some(b), Some(b_glow), Some(b_mirrored), Some(b_shining)],
    ] = asked.hours.each_ref().map(|hour| hour.each_ref().map(image))
    else {
        return;
    };
    let (Some(through), Some(background), Some(plain)) = (
        image(&asked.through),
        pipelines.get_render_pipeline(painter.background),
        pipelines.get_render_pipeline(painter.plain),
    ) else {
        return;
    };
    let mut terms = UniformBuffer::from(asked.mixing.terms);
    terms.write_buffer(&device, &queue);
    let Some(terms) = terms.binding() else { return };
    let layout = pipelines.get_bind_group_layout(&painter.layout);
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("mixed sky") });
    let from = [(background, a, b), (plain, a_mirrored, b_mirrored), (plain, a_shining, b_shining)];
    for ((image, (_, levels)), (pipeline, a, b)) in onto.into_iter().zip(SIZES).zip(from) {
        let bindings = device.create_bind_group(
            "mixed sky",
            &layout,
            &BindGroupEntries::sequential((
                terms.clone(),
                &through.sampler,
                &a.texture_view,
                &b.texture_view,
                &a_glow.texture_view,
                &b_glow.texture_view,
                &through.texture_view,
            )),
        );
        for number in 0..6 * levels {
            let face = image.texture.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2),
                base_mip_level: number / 6,
                mip_level_count: Some(1),
                base_array_layer: number % 6,
                array_layer_count: Some(1),
                ..default()
            });
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("mixed sky"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &face,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load: LoadOp::Clear(Default::default()), store: StoreOp::Store },
                })],
                ..default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &*bindings, &[]);
            pass.draw(0..3, number..number + 1);
        }
    }
    queue.submit([encoder.finish()]);
    *painted = Some((asked.mixing, ids));
}
