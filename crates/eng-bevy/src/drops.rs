//! What water and surfaces share: what single raindrops do where they land (`drops.wesl`), and lumps (`lumps.wesl`).
//! Only keeps them loaded.

use crate::surface::noise::Blocks;
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    prelude::*,
};

pub(crate) struct DropsPlugin;

#[derive(Resource)]
struct Kept(#[allow(dead_code)] [Handle<Shader>; 2]);

impl Plugin for DropsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "drops.wesl");
        embedded_asset!(app, "lumps.wesl");
        app.init_resource::<Blocks>();
        app.add_systems(Startup, |assets: Res<AssetServer>, mut commands: Commands| {
            let paths = [embedded_path!("drops.wesl"), embedded_path!("lumps.wesl")];
            let load = |path| assets.load(AssetPath::from_path_buf(path).with_source("embedded"));
            commands.insert_resource(Kept(paths.map(load)));
        });
    }
}

/// Water and surfaces both need it, in any order.
pub(crate) fn add(app: &mut App) {
    if !app.is_plugin_added::<DropsPlugin>() {
        app.add_plugins(DropsPlugin);
    }
}
