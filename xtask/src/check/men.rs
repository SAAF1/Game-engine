//! Keeps private men out of this public repo. The character workshop writes `private: false` into the file of
//! a man who may be seen, and nothing into the others. The cooker copies the mark.

use crate::{Outcome, run as start};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

pub fn check() -> Outcome {
    let mut problems = Vec::new();
    for name in models()? {
        let file = Path::new(ROOT).join(&name);
        // Deleted, but not yet from the index.
        if !file.exists() {
            continue;
        }
        let bytes = std::fs::read(&file).map_err(|error| format!("{name}: {error}"))?;
        if let Err(problem) = judge(&name, &bytes) {
            problems.push(format!("{name} {problem}"));
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    guard_tests()
}

/// Every model that is committed, or would be by `git add`.
fn models() -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .current_dir(ROOT)
        .args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
        .output()
        .map_err(|error| format!("can't start git: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let all = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok(all.split('\0').filter(|name| is_model(name)).map(str::to_owned).collect())
}

fn is_model(name: &str) -> bool {
    let name = name.to_lowercase();
    [".glb", ".gltf", ".glb.gz", ".gltf.gz"].iter().any(|end| name.ends_with(end))
}

fn judge(name: &str, bytes: &[u8]) -> Outcome {
    if name.to_lowercase().ends_with(".gz") {
        return Err("is packed, so nobody can see whether it is a private man. Commit it unpacked".into());
    }
    let json = if name.to_lowercase().ends_with(".gltf") { Some(bytes) } else { json_part(bytes) };
    let Some(file) = json.and_then(|json| serde_json::from_slice::<Value>(json).ok()) else {
        return Err("can't be read as glTF, so nobody can see whether it is a private man".into());
    };
    let list = |key: &str| file[key].as_array().cloned().unwrap_or_default();
    let marks: Vec<Value> = list("nodes").iter().filter_map(|node| node["extras"].get("private").cloned()).collect();
    let public = !marks.is_empty() && marks.iter().all(|mark| *mark == false);
    if public || !from_workshop(&file, &marks) {
        return Ok(());
    }
    Err("is a man from the character workshop, without `private: false`. If he is private, delete the file and tell \
         the coordinator: this repo is public"
        .into())
}

/// The cooker writes its own name over the workshop's, so what the materials say counts too.
fn from_workshop(file: &Value, marks: &[Value]) -> bool {
    let made_by = file["asset"]["generator"].as_str().unwrap_or_default().contains("character workshop");
    let mut materials = file["materials"].as_array().into_iter().flatten();
    let kinds = ["skin", "eye", "hair", "cloth", "tears", "mouth"];
    made_by
        || !marks.is_empty()
        || materials.any(|m| m["extras"]["kind"].as_str().is_some_and(|kind| kinds.contains(&kind)))
}

fn json_part(glb: &[u8]) -> Option<&[u8]> {
    if !glb.starts_with(b"glTF") {
        return None;
    }
    let length = u32::from_le_bytes(glb.get(12..16)?.try_into().ok()?);
    glb.get(20..20usize.checked_add(length as usize)?)
}

/// The workshop's own guard is Python. Its tests need nothing installed.
fn guard_tests() -> Outcome {
    let found = ["python3", "python"].into_iter().find(|python| {
        let wanted = "import sys; sys.exit(sys.version_info < (3, 11))";
        Command::new(python).args(["-c", wanted]).output().is_ok_and(|output| output.status.success())
    });
    let Some(python) = found else {
        return Err("the workshop's privacy tests need Python 3.11 or newer".into());
    };
    start(Command::new(python).current_dir(ROOT).args(["-m", "unittest", "discover", "-q", "tools/characters/tests"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn glb(file: Value) -> Vec<u8> {
        let text = file.to_string();
        let mut bytes = b"glTF\x02\0\0\0\0\0\0\0".to_vec();
        bytes.extend((text.len() as u32).to_le_bytes());
        bytes.extend(b"JSON");
        bytes.extend(text.as_bytes());
        bytes
    }

    fn man(mark: Value) -> Value {
        json!({
            "asset": {"generator": "game-engine character workshop"},
            "nodes": [{"name": "man", "extras": mark}, {"name": "pelvis"}],
        })
    }

    #[test]
    fn only_men_marked_public_may_come_in() {
        assert!(judge("a.glb", &glb(man(json!({"private": false})))).is_ok());
        assert!(judge("a.glb", &glb(man(json!({"private": true})))).is_err());
        assert!(judge("a.glb", &glb(man(json!({"private": "false"})))).is_err());
        assert!(judge("a.glb", &glb(man(json!({})))).is_err());
        assert!(judge("A.GLTF", man(json!({})).to_string().as_bytes()).is_err());
    }

    #[test]
    fn cooked_men_are_recognised() {
        let cooked = |mark: Value| {
            glb(json!({
                "asset": {"generator": "glTF-Transform"},
                "nodes": [{"name": "turned", "extras": mark}],
                "materials": [{"name": "skin_face", "extras": {"kind": "skin", "sheet_mm": 300.0}}],
            }))
        };
        assert!(judge("a.glb", &cooked(json!({"private": false}))).is_ok());
        assert!(judge("a.glb", &cooked(json!({}))).is_err());
        assert!(judge("a.glb", &cooked(json!({"private": true}))).is_err());
    }

    #[test]
    fn one_private_mark_is_enough() {
        let two = json!({"nodes": [{"extras": {"private": false}}, {"extras": {"private": true}}]});
        assert!(judge("a.glb", &glb(two)).is_err());
    }

    #[test]
    fn other_models_are_left_alone() {
        assert!(judge("ship.glb", &glb(json!({"nodes": [{"name": "hull"}], "materials": [{"name": "oak"}]}))).is_ok());
    }

    #[test]
    fn what_cannot_be_read_is_refused() {
        assert!(judge("a.glb.gz", b"anything").is_err());
        assert!(judge("a.glb", b"short").is_err());
        assert!(is_model("x/Man.GLB") && is_model("man.glb.gz") && !is_model("man.png"));
    }
}
