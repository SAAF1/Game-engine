//! Rolling ground, a house to walk into and a few crates, and what all that sounds like.

mod scene;
mod sound;

pub use scene::{DOOR, FLOOR, HOUSE, PATH, SPEED, ground, model, scenario};
pub use sound::{Ears, Heard};

use std::path::{Path, PathBuf};

/// The files of this scene, beside the source.
pub fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scene")
}
