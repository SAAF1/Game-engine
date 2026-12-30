//! How wet an object is in every spot, for as long as something keeps count of it: a small box of numbers around it.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDimension,
            TextureFormat,
        },
        renderer::RenderQueue,
        texture::GpuImage,
    },
};
use std::sync::Arc;

/// Write it whenever the object moved or got wetter or drier. Surfaces inside the box follow it, and nothing else does.
#[derive(Resource, Clone, Default)]
pub(crate) struct Soaked {
    /// `None` while nothing is wet, which costs the surfaces next to nothing.
    pub shown: Option<Shown>,
}

#[derive(Clone)]
pub(crate) struct Shown {
    pub picture: Handle<Image>,
    /// From where Bevy has things to 0 to 1 along each edge of the box.
    pub into: Mat4,
    /// What changed since `count` was one less. The card keeps the rest.
    pub news: Arc<News>,
    pub count: u32,
}

/// 0 is dry and 255 is under water, for the cells from `low` on, x fastest and z slowest.
pub(crate) struct News {
    pub low: UVec3,
    pub size: UVec3,
    pub wet: Vec<u8>,
}

/// A dry box of so many cells. Make a new one for each object.
pub(crate) fn dry(cells: UVec3) -> Image {
    let size = Extent3d { width: cells.x, height: cells.y, depth_or_array_layers: cells.z };
    let format = TextureFormat::R8Unorm;
    Image::new_fill(size, TextureDimension::D3, &[0], format, RenderAssetUsages::RENDER_WORLD)
}

pub(super) fn build(app: &mut App) {
    app.init_resource::<Soaked>();
    // There is none without graphics, as in tests.
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render
        .init_resource::<Waiting>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(Render, write.in_set(RenderSystems::PrepareResources));
}

/// Written once its picture is on the card.
#[derive(Resource, Default)]
struct Waiting {
    all: Vec<(AssetId<Image>, Arc<News>)>,
    last: Option<(AssetId<Image>, u32)>,
}

fn extract(soaked: Extract<Option<Res<Soaked>>>, mut waiting: ResMut<Waiting>) {
    let Some(shown) = soaked.as_ref().and_then(|soaked| soaked.shown.as_ref()) else { return };
    let now = (shown.picture.id(), shown.count);
    if waiting.last != Some(now) {
        waiting.last = Some(now);
        waiting.all.retain(|(picture, _)| *picture == now.0);
        waiting.all.push((now.0, shown.news.clone()));
    }
}

fn write(mut waiting: ResMut<Waiting>, images: Res<RenderAssets<GpuImage>>, queue: Res<RenderQueue>) {
    waiting.all.retain(|(picture, news)| {
        let Some(image) = images.get(*picture) else { return true };
        let UVec3 { x, y, z } = news.size;
        let to = TexelCopyTextureInfo {
            texture: &image.texture,
            mip_level: 0,
            origin: Origin3d { x: news.low.x, y: news.low.y, z: news.low.z },
            aspect: TextureAspect::All,
        };
        let layout = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(x), rows_per_image: Some(y) };
        let size = Extent3d { width: x, height: y, depth_or_array_layers: z };
        queue.write_texture(to, &news.wet, layout, size);
        false
    });
}
