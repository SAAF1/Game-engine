//! Swaps shaders of Bevy's for ours: the smoothing over frames, which has to know about water, the glow, which can do with
//! fewer reads, and the corner shading, which has nothing to do on the sea and the sky. Their Rust sides have no switch for that, and copies of them would be 500 lines or more each to keep up to date.

use bevy::{asset::io::embedded::EmbeddedAssetRegistry, prelude::*};
use std::path::{Path, PathBuf};

const SMOOTH: &str = "bevy_anti_alias/taa/taa.wesl";
const GLOW: &str = "bevy_post_process/bloom/bloom.wesl";
const CORNERS: &str = "bevy_pbr/ssao/ssao.wesl";
const CORNERS_SMOOTH: &str = "bevy_pbr/ssao/spatial_denoise.wesl";
pub(crate) const REPLACED: [&str; 4] = [SMOOTH, GLOW, CORNERS, CORNERS_SMOOTH];

/// After Bevy's own plugins and before anything is loaded.
pub(super) fn replace(app: &mut App) {
    let Some(files) = app.world().get_resource::<EmbeddedAssetRegistry>() else { return };
    for (path, ours) in [
        (SMOOTH, include_str!("smooth.wesl")),
        (GLOW, include_str!("glow.wesl")),
        (CORNERS, include_str!("corners.wesl")),
        (CORNERS_SMOOTH, include_str!("corners_smooth.wesl")),
    ] {
        files.insert_asset(PathBuf::from(path), Path::new(path), ours.as_bytes());
    }
}
