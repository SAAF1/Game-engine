//! Swaps the shader of Bevy's smoothing over frames for ours, which knows about water. Its Rust side has no switch
//! for that, and a copy of it would be 500 lines to keep up to date.

use bevy::{asset::io::embedded::EmbeddedAssetRegistry, prelude::*};
use std::path::{Path, PathBuf};

pub(crate) const REPLACED: &str = "bevy_anti_alias/taa/taa.wesl";

/// After Bevy's own plugins and before anything is loaded.
pub(super) fn replace(app: &mut App) {
    if let Some(files) = app.world().get_resource::<EmbeddedAssetRegistry>() {
        files.insert_asset(PathBuf::from(REPLACED), Path::new(REPLACED), include_bytes!("smooth.wesl").as_slice());
    }
}
