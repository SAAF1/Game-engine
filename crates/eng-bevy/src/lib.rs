//! Shows simulation [`Frame`]s in Bevy. Reads the simulation, never drives or changes it.
//!
//! | Module | Lane |
//! |---|---|
//! | `scene`, `capture`, `shaders` | Render |
//! | `water` | Ocean |
//! | `character` | Characters |

pub mod capture;
pub mod character;
pub mod scene;
pub mod shaders;
pub mod water;

use bevy::app::{PluginGroup, PluginGroupBuilder};

/// Everything needed to draw a scene. Add it next to Bevy's `DefaultPlugins`.
pub struct EnginePlugins;

impl PluginGroup for EnginePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(scene::ScenePlugin)
            .add(water::WaterPlugin)
            .add(character::CharacterPlugin)
    }
}
