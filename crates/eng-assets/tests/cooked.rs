//! Every model in `assets/cooked` loads, so a new one is checked without a test of its own.

use eng_assets::AssetManifest;
use std::path::{Path, PathBuf};

#[test]
fn every_cooked_model_loads_and_has_its_files() {
    let cooked = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/cooked");
    let files = |folder: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).collect()
    };
    let mut loaded = 0;
    for folder in files(&cooked).iter().filter(|path| path.is_dir()) {
        let is_manifest = |path: &&PathBuf| path.to_string_lossy().ends_with(".model.ron");
        let all = files(folder);
        let manifests: Vec<_> = all.iter().filter(is_manifest).collect();
        assert!(!manifests.is_empty(), "{} has no .model.ron, so nothing can load it", folder.display());
        for path in manifests {
            let manifest = AssetManifest::load(path).unwrap_or_else(|error| panic!("{error}"));
            manifest.check_gltf(path).unwrap_or_else(|error| panic!("{error}"));
            loaded += 1;
        }
    }
    assert!(loaded > 3, "only {loaded} models were found");
}
