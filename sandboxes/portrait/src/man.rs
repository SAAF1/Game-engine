//! Finds a man's file and the parts of the wanted detail level.

use crate::guard;
use bevy::prelude::Resource;
use eng_assets::{AssetManifest, Lod};
use std::path::{Path, PathBuf};

#[derive(Resource)]
pub struct Man {
    pub file: PathBuf,
    /// The wanted level only, so the camera's distance doesn't choose another. Empty if he has no levels.
    pub lods: Vec<Lod>,
    /// Turn him this much to face +X, as the workshop makes him and the cameras expect.
    pub turn: f32,
}

pub fn find(path: &Path, level: usize, out: &Path) -> Result<Man, String> {
    let cooked = path.extension().is_some_and(|e| e == "ron");
    let (file, turn) = if cooked {
        let manifest = AssetManifest::load(path).map_err(|e| e.to_string())?;
        // Pictures are taken on PCs and cloud machines, and those read BC7.
        let file = path.parent().unwrap_or(Path::new("")).join(manifest.gltf_for(cfg!(not(target_os = "macos"))));
        // Cooked models face the engine's -Z.
        (file, -std::f32::consts::FRAC_PI_2)
    } else {
        (path.to_owned(), 0.0)
    };
    let file = file.canonicalize().map_err(|e| format!("{}: {e}", file.display()))?;
    let glb = guard::check(&file, out)?;
    let levels = levels(&glb);
    let lods = match levels.get(level) {
        Some(nodes) => vec![Lod { nodes: nodes.clone(), min_screen_height: 0.0 }],
        None if levels.is_empty() && level == 0 => Vec::new(),
        None => return Err(format!("he has {} detail levels, so there is no level {level}", levels.len().max(1))),
    };
    Ok(Man { file, lods, turn })
}

/// Names of the nodes of each level: those that end in `_LOD0`, `_LOD1` and so on.
fn levels(file: &serde_json::Value) -> Vec<Vec<String>> {
    let names: Vec<&str> = file["nodes"].as_array().into_iter().flatten().filter_map(|n| n["name"].as_str()).collect();
    (0..)
        .map(|n| {
            let end = format!("_LOD{n}");
            names.iter().filter(|name| name.ends_with(&end)).map(|&name| name.to_owned()).collect::<Vec<_>>()
        })
        .take_while(|nodes| !nodes.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_parts_by_level() {
        let file = serde_json::json!({"nodes": [
            {"name": "man"}, {"name": "head"}, {"name": "face_LOD0"}, {"name": "hair_LOD0"}, {"name": "face_LOD1"}
        ]});
        assert_eq!(levels(&file), [vec!["face_LOD0", "hair_LOD0"], vec!["face_LOD1"]]);
        assert!(levels(&serde_json::json!({"nodes": [{"name": "man"}]})).is_empty());
    }
}
