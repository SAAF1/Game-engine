//! The light that fire throws on everything around it for a moment.
//!
//! It is our own short list and not lamps of Bevy's: those would each have to be sorted into the picture, and most
//! flashes are over after three pictures. Every material that shows it binds [`FLASHES`], so nothing changes but one small
//! buffer, and while there is no flash each pixel only reads that there is none.

use super::Puffs;
use bevy::{
    asset::{RenderAssetUsages, uuid_handle},
    prelude::*,
    render::{RenderApp, render_resource::ShaderType, storage::ShaderBuffer},
    shader::load_shader_library,
};

/// One of them. See `flashes.wesl`.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Flash {
    /// In Bevy's space.
    pub place: Vec3,
    /// Metres. Light doesn't get stronger nearer than this.
    pub size: f32,
    pub candelas: Vec3,
    /// [`OUTDOORS`], [`ONLY_SMOKE`], or [`FIRST_ROOM`] and the number of the room it is in.
    pub spare: f32,
}

pub(super) const OUTDOORS: f32 = 0.0;
/// Everything else has its light from elsewhere.
pub(super) const ONLY_SMOKE: f32 = 1.0;
pub(super) const FIRST_ROOM: f32 = 2.0;

/// How many light things at the same time.
pub(crate) const MOST: usize = 16;

/// For binding 120 of a material.
pub(crate) const FLASHES: Handle<ShaderBuffer> = uuid_handle!("0d6a1d0c-52c5-4a53-8f0f-6a1a6f7a3e03");

/// As `flashes.wesl` has them.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct List {
    list: [Flash; MOST],
    count: u32,
}

impl From<&[Flash]> for List {
    fn from(flashes: &[Flash]) -> Self {
        let mut all = Self { count: flashes.len().min(MOST) as u32, ..default() };
        all.list.iter_mut().zip(flashes).for_each(|(to, from)| *to = *from);
        all
    }
}

/// Always the same size, so that the materials keep their places.
fn buffer(list: List) -> ShaderBuffer {
    let mut rows: Vec<[f32; 4]> = Vec::with_capacity(MOST * 2 + 1);
    rows.extend(
        list.list.iter().flat_map(|f| [f.place.extend(f.size).to_array(), f.candelas.extend(f.spare).to_array()]),
    );
    rows.push([f32::from_bits(list.count), 0.0, 0.0, 0.0]);
    ShaderBuffer::new(rows, RenderAssetUsages::RENDER_WORLD)
}

/// For whoever has a material that shows them.
pub(crate) fn add_flashes(app: &mut App) {
    // There are none without graphics, as in tests.
    let Some(mut buffers) = app.world_mut().get_resource_mut::<Assets<ShaderBuffer>>() else { return };
    if buffers.contains(&FLASHES) {
        return;
    }
    buffers.insert(&FLASHES, buffer(default())).expect("no other buffer has this number");
    if app.get_sub_app(RenderApp).is_some() {
        load_shader_library!(app, "flashes.wesl");
    }
}

pub(super) fn send(puffs: Res<Puffs>, buffers: Option<ResMut<Assets<ShaderBuffer>>>, mut sent: Local<List>) {
    let now = List::from(&puffs.flashes[..]);
    let Some(mut buffers) = buffers.filter(|_| *sent != now) else { return };
    *sent = now;
    buffers.insert(&FLASHES, buffer(now)).expect("no other buffer has this number");
}
