//! Swaps shaders of Bevy's for ours: the smoothing over frames, which has to know about water, and the glow, which can do
//! with fewer reads. Their Rust sides have no switch for that, and copies of them would be 500 lines each to keep up to date.

use bevy::{asset::io::embedded::EmbeddedAssetRegistry, prelude::*};
use std::path::{Path, PathBuf};

const SMOOTH: &str = "bevy_anti_alias/taa/taa.wesl";
const GLOW: &str = "bevy_post_process/bloom/bloom.wesl";
pub(crate) const REPLACED: [&str; 2] = [SMOOTH, GLOW];

/// After Bevy's own plugins and before anything is loaded.
pub(super) fn replace(app: &mut App) {
    let Some(files) = app.world().get_resource::<EmbeddedAssetRegistry>() else { return };
    for (path, ours) in [(SMOOTH, include_str!("smooth.wesl")), (GLOW, include_str!("glow.wesl"))] {
        files.insert_asset(PathBuf::from(path), Path::new(path), ours.as_bytes());
    }
}
