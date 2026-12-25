//! Writes the scene's files from `src/scene.rs`, and checks that they still match.
//! After changing something there: `cargo test -p land --test files -- --ignored`

use eng_assets::GroundFile;
use eng_core::*;
use land::*;
use ron::{extensions::Extensions, ser::PrettyConfig};

const MODEL: &str = "land.model.ron";
const PICTURE: &str = "land.ground.png";

fn text(about: &str, value: &impl serde::Serialize) -> String {
    let style = PrettyConfig::new().depth_limit(3).new_line("\n").extensions(Extensions::IMPLICIT_SOME);
    let body = ron::ser::to_string_pretty(value, style).unwrap();
    let body = body.strip_prefix("#![enable(implicit_some)]\n").unwrap();
    format!(
        "#![enable(implicit_some)]\n// {about}\n// Written by tests/files.rs from src/scene.rs. Change it there.\n{body}\n"
    )
}

/// Writes the picture into `folder` and returns the text files that go with it.
fn files(folder: &std::path::Path) -> [(&'static str, String); 2] {
    std::fs::create_dir_all(folder).unwrap();
    let picture = GroundFile::write(&ground(), Pose::IDENTITY, &folder.join(MODEL), PICTURE).unwrap();
    [
        (
            MODEL,
            text("The house. The hills are in land.ground.png. There is no .glb: draw the colliders.", &model(picture)),
        ),
        ("land.scenario.ron", text("Someone walks over the hills into a house. No sea.", &scenario())),
    ]
}

#[test]
fn scene_files_match_the_source() {
    let fresh = std::env::temp_dir().join(format!("land-{}", std::process::id()));
    for (name, wanted) in files(&fresh) {
        // Git may check text files out with Windows line ends.
        let found = std::fs::read_to_string(folder().join(name)).unwrap_or_default().replace("\r\n", "\n");
        assert!(found == wanted, "{name} differs. Run: cargo test -p land --test files -- --ignored");
    }
    // The picture's bytes depend on who packs them, its heights don't.
    let any = GroundFile { file: PICTURE.into(), spacing: 1.0, low: 0.0, high: 100.0, pose: Pose::IDENTITY };
    assert!(any.read(&folder().join(MODEL)).unwrap() == any.read(&fresh.join(MODEL)).unwrap(), "{PICTURE} differs");
    std::fs::remove_dir_all(fresh).unwrap();
}

#[test]
#[ignore = "writes the scene files"]
fn write_the_scene_files() {
    for (name, text) in files(&folder()) {
        std::fs::write(folder().join(name), text).unwrap();
    }
}
