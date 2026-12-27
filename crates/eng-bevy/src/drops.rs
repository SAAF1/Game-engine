//! What single raindrops do where they land. Only keeps `drops.wesl` loaded, which water and surfaces share.

use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    prelude::*,
};

pub(crate) struct DropsPlugin;

#[derive(Resource)]
struct Kept(#[allow(dead_code)] Handle<Shader>);

impl Plugin for DropsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "drops.wesl");
        app.add_systems(Startup, |assets: Res<AssetServer>, mut commands: Commands| {
            let path = AssetPath::from_path_buf(embedded_path!("drops.wesl")).with_source("embedded");
            commands.insert_resource(Kept(assets.load(path)));
        });
    }
}

/// Water and surfaces both need it, in any order.
pub(crate) fn add(app: &mut App) {
    if !app.is_plugin_added::<DropsPlugin>() {
        app.add_plugins(DropsPlugin);
    }
}
