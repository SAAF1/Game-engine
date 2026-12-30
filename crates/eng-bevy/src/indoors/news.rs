//! Writes only the numbers that changed into the picture that surfaces read their light from. The rest of it, which room
//! each spot is in, is most of it and stays as it is while a ship rolls.

use bevy::{
    prelude::*,
    render::{
        ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect},
        renderer::RenderQueue,
        texture::GpuImage,
    },
};
use eng_light::Packed;

/// Ready for the graphics card, four numbers of 16 bits a dot.
pub(super) struct Dots {
    pub from: UVec3,
    pub size: UVec3,
    pub bytes: Vec<u8>,
}

impl From<Packed> for Dots {
    fn from(Packed { from, size, dots }: Packed) -> Self {
        let numbers = dots.iter().flat_map(|dot| dot.to_array()).map(|n| half::f16::from_f32(n.min(65504.0)));
        Self { from, size, bytes: numbers.flat_map(|n| n.to_le_bytes()).collect() }
    }
}

/// The newest for each picture, until it is on the card.
#[derive(Resource, Default)]
pub(super) struct News(pub Vec<(AssetId<Image>, Dots)>);

pub(super) fn build(app: &mut App) {
    app.init_resource::<News>();
    // There is none without graphics, as in tests.
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render
        .init_resource::<News>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, write.in_set(RenderSystems::PrepareResources));
}

fn extract(mut world: ResMut<MainWorld>, mut waiting: ResMut<News>) {
    let new = std::mem::take(&mut world.resource_mut::<News>().0);
    waiting.0.retain(|(picture, _)| !new.iter().any(|(other, _)| other == picture));
    waiting.0.extend(new);
}

fn write(mut waiting: ResMut<News>, images: Res<RenderAssets<GpuImage>>, queue: Res<RenderQueue>) {
    waiting.0.retain(|(picture, dots)| {
        let Some(image) = images.get(*picture) else { return true };
        let UVec3 { x, y, z } = dots.from;
        let to = TexelCopyTextureInfo {
            texture: &image.texture,
            mip_level: 0,
            origin: Origin3d { x, y, z },
            aspect: TextureAspect::All,
        };
        let UVec3 { x, y, z } = dots.size;
        let layout = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(x * 8), rows_per_image: Some(y) };
        queue.write_texture(to, &dots.bytes, layout, Extent3d { width: x, height: y, depth_or_array_layers: z });
        false
    });
}
