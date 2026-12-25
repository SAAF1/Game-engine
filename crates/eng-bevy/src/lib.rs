//! Shows simulation [`Frame`]s in Bevy. Reads the simulation, never drives or changes it.
//!
//! | Module | Lane |
//! |---|---|
//! | `scene`, `play`, `models`, `options`, `shapes`, `shifted`, `look`, `stats`, `capture`, `view`, `shaders` | Render |
//! | `water` | Ocean |
//! | `cinema` | Sky and camera |
//! | `character` | Characters |

pub mod capture;
pub mod character;
pub mod cinema;
pub mod look;
pub mod models;
pub mod options;
pub mod play;
pub mod scene;
pub mod shaders;
pub mod shapes;
pub mod shifted;
pub mod stats;
pub mod view;
pub mod water;

use bevy::{
    DefaultPlugins,
    app::{PluginGroup, PluginGroupBuilder},
    asset::{AssetPlugin, UnapprovedPathMode},
};

/// Bevy's `DefaultPlugins`, set up so that models, and the textures beside them, load from any folder.
/// Bevy blocks that by default because of files from strangers. Ours come with the game.
pub fn bevy_plugins() -> PluginGroupBuilder {
    DefaultPlugins.set(AssetPlugin { unapproved_path_mode: UnapprovedPathMode::Allow, ..Default::default() })
}

/// Everything needed to draw a scene. Add it next to [`bevy_plugins`].
pub struct EnginePlugins;

impl PluginGroup for EnginePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(scene::ScenePlugin)
            .add(look::LookPlugin)
            .add(cinema::CinemaPlugin)
            .add(models::ModelPlugin)
            .add(stats::StatsPlugin)
            .add(water::WaterPlugin)
            .add(character::CharacterPlugin)
    }
}
