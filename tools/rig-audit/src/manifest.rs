//! Lightweight `.model.ron` parser for LOD and GLB cross-checking without depending on `eng-physics`.

use serde::Deserialize;
use serde::de::IgnoredAny;
use std::path::{Path, PathBuf};

/// Subset of `eng-assets::AssetManifest` needed to cross-check GLBs and LODs.
#[derive(Clone, Debug, Deserialize)]
pub struct ModelManifest {
    pub gltf_path: PathBuf,
    #[serde(default)]
    pub gltf_path_astc: Option<PathBuf>,
    #[serde(default)]
    pub lods: Vec<ManifestLod>,
    #[serde(default)]
    pub colliders: Option<IgnoredAny>,
    #[serde(default)]
    pub ground: Option<IgnoredAny>,
    #[serde(default)]
    pub center_of_mass: Option<IgnoredAny>,
    #[serde(default)]
    pub float: Option<IgnoredAny>,
    #[serde(default)]
    pub interior_mask: Option<IgnoredAny>,
    #[serde(default)]
    pub sockets: Option<IgnoredAny>,
}

/// One LOD entry from `<name>.model.ron`.
#[derive(Clone, Debug, Deserialize)]
pub struct ManifestLod {
    pub nodes: Vec<String>,
    pub min_screen_height: f32,
}

impl ModelManifest {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_ron(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn from_ron(text: &str) -> Result<Self, String> {
        ron::from_str(text).map_err(|e| e.to_string())
    }
}
