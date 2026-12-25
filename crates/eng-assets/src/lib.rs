//! The model manifest: written by the cooker, read by simulation, rendering and the water mask.

use eng_core::*;
use eng_ocean::*;
use eng_physics::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// `<name>.model.ron`, written by the cooker. Everything is in the model's own space, metres.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetManifest {
    /// Relative to the manifest.
    pub gltf_path: PathBuf,
    /// Most detailed first. Empty means "draw the whole file".
    pub lods: Vec<Lod>,
    /// `None` for models that are only drawn.
    pub colliders: Option<Shape>,
    pub center_of_mass: Option<DVec3>,
    pub float: Option<HullFloat>,
    /// Closed volume that water must not be drawn in.
    pub interior_mask: Option<MaskMesh>,
    /// Named points such as `cannon_starboard_01` or `helm`. Forward is -Z.
    pub sockets: Vec<Socket>,
}

/// Draw only these glTF nodes while the model covers at least `min_screen_height` of the picture (0 to 1).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lod {
    pub nodes: Vec<String>,
    pub min_screen_height: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MaskMesh {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Socket {
    pub name: String,
    pub pose: Pose,
}

#[derive(Debug, thiserror::Error)]
#[error("{path}: {message}")]
pub struct AssetError {
    pub path: PathBuf,
    pub message: String,
}

impl AssetManifest {
    /// Reads `<name>.model.ron`. Task A1 adds checks of the contents.
    pub fn load(path: &Path) -> Result<Self, AssetError> {
        let fail = |message: String| AssetError { path: path.to_owned(), message };
        let text = std::fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
        ron::from_str(&text).map_err(|e| fail(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_hull_manifest_loads_with_a_closed_mask() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/fake-hull.model.ron");
        let mask = AssetManifest::load(&path).unwrap().interior_mask.unwrap();
        // Closed and consistently wound: every edge is used once in each direction.
        let mut edges = std::collections::HashSet::new();
        for [a, b, c] in &mask.triangles {
            for edge in [(a, b), (b, c), (c, a)] {
                assert!(edges.insert(edge), "edge {edge:?} used twice");
            }
        }
        assert!(edges.iter().all(|&(a, b)| edges.contains(&(b, a))));
        // Faces point outwards, so the enclosed volume is positive.
        let v = |i: &u32| mask.vertices[*i as usize];
        let volume: f32 = mask.triangles.iter().map(|[a, b, c]| v(a).dot(v(b).cross(v(c))) / 6.0).sum();
        assert!(volume > 0.0);
    }
}
