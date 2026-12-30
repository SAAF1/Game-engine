//! Keeps private men out of this public repo. The character workshop writes `private: false` into the file of
//! a man who may be seen, and `private: true` into the others. The cooker copies the mark.
//!
//! Files are judged by what is in them, not by their names. Run this before every push: afterwards a file is
//! already public.

use crate::{Outcome, run as start};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

pub fn check() -> Outcome {
    let mut problems = Vec::new();
    for name in files()? {
        let file = Path::new(ROOT).join(&name);
        // Deleted, but not yet from the index. Links and submodules hold nothing themselves.
        if !std::fs::symlink_metadata(&file).is_ok_and(|about| about.is_file()) {
            continue;
        }
        let bytes = std::fs::read(&file).map_err(|error| format!("{name}: {error}"))?;
        if let Err(problem) = judge(&name, &bytes) {
            problems.push(format!("{name} {problem}"));
        }
    }
    if !problems.is_empty() {
        problems.push("If a man is private, delete his file and tell the coordinator: this repo is public".into());
        return Err(problems.join("\n"));
    }
    guard_tests()
}

/// Every file that is committed, or would be by `git add`.
fn files() -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .current_dir(ROOT)
        .args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
        .output()
        .map_err(|error| format!("can't start git: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let all = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok(all.split('\0').filter(|name| !name.is_empty()).map(str::to_owned).collect())
}

fn judge(name: &str, bytes: &[u8]) -> Outcome {
    if let Some(kind) = packed(bytes) {
        return Err(format!(
            "is packed ({kind}), so nobody can see whether a private man is in it. Commit it unpacked"
        ));
    }
    let name = name.to_lowercase();
    // Python's way to store anything: the workshop keeps a whole man in one, textures too.
    if name.ends_with(".pkl") || name.ends_with(".pickle") || matches!(bytes, [0x80, 2..=5, .., b'.']) {
        return Err("is a Python pickle. The workshop keeps whole men in those".into());
    }
    let unreadable = Err("can't be read as glTF, so nobody can see whether it is a private man".into());
    if bytes.starts_with(b"glTF") {
        let file = json_part(bytes).and_then(|json| serde_json::from_slice::<Value>(json).ok());
        return file.map_or(unreadable, |file| judge_model(&file));
    }
    let text = std::str::from_utf8(bytes).unwrap_or_default().trim_start_matches('\u{feff}').trim_start();
    if text.starts_with('{')
        && let Ok(file) = serde_json::from_str::<Value>(text)
        && file["asset"]["version"].is_string()
    {
        return judge_model(&file);
    }
    if [".glb", ".gltf", ".vrm"].iter().any(|end| name.ends_with(end)) {
        return unreadable;
    }
    if is_recipe(text) && !says_public(text) {
        return Err("is a recipe for a man, without `private = false` at the top".into());
    }
    Ok(())
}

fn packed(bytes: &[u8]) -> Option<&'static str> {
    let kinds: [(&[u8], &str); 6] = [
        (b"\x1f\x8b", "gzip"),
        (b"PK\x03\x04", "zip"),
        (b"\x28\xb5\x2f\xfd", "zstd"),
        (b"\xfd7zXZ\0", "xz"),
        (b"7z\xbc\xaf\x27\x1c", "7z"),
        (b"BZh", "bzip2"),
    ];
    if bytes.get(257..262) == Some(b"ustar") {
        return Some("tar");
    }
    kinds.iter().find(|(start, _)| bytes.starts_with(start)).map(|(_, name)| *name)
}

fn judge_model(file: &Value) -> Outcome {
    if !from_workshop(file) {
        return Ok(());
    }
    let nodes = file["nodes"].as_array().map(Vec::as_slice).unwrap_or_default();
    let children = |node: &Value| -> Vec<usize> {
        let list = node["children"].as_array().into_iter().flatten();
        list.filter_map(|child| Some(child.as_u64()? as usize)).collect()
    };
    let mut inner = vec![false; nodes.len()];
    for child in nodes.iter().flat_map(children) {
        if let Some(inner) = inner.get_mut(child) {
            *inner = true;
        }
    }
    // Whoever stands at the top must say it himself. A mark further in counts only if it says private.
    let tops: Vec<usize> = (0..nodes.len()).filter(|&i| !inner[i]).collect();
    let men: Vec<usize> = tops
        .iter()
        .copied()
        .filter(|&top| {
            let (mut todo, mut seen) = (vec![top], vec![false; nodes.len()]);
            while let Some(i) = todo.pop() {
                let Some(node) = nodes.get(i).filter(|_| !std::mem::replace(&mut seen[i], true)) else { continue };
                if node.get("skin").is_some() || node.get("mesh").is_some() {
                    return true;
                }
                todo.extend(children(node).into_iter().filter(|&child| child < nodes.len()));
            }
            false
        })
        .collect();
    let mark = |i: &usize| nodes[*i]["extras"].get("private");
    if men.is_empty() || !men.iter().all(|top| mark(top) == Some(&Value::Bool(false))) {
        return Err("has a man from the character workshop whose top node doesn't say `private: false`".into());
    }
    if (0..nodes.len()).any(|i| mark(&i).is_some_and(|mark| *mark != false)) {
        return Err("has a man who is marked private".into());
    }
    Ok(())
}

/// The cooker writes its own name over the workshop's, so marks and what the materials say count too.
fn from_workshop(file: &Value) -> bool {
    let list = |key: &str| file[key].as_array().into_iter().flatten();
    let kinds = ["skin", "eye", "hair", "cloth", "tears", "mouth", "small"];
    file["asset"]["generator"].as_str().unwrap_or_default().contains("character workshop")
        || list("nodes").any(|node| node["extras"].get("private").is_some())
        || list("materials").any(|m| m["extras"]["kind"].as_str().is_some_and(|kind| kinds.contains(&kind)))
}

fn json_part(glb: &[u8]) -> Option<&[u8]> {
    let length = u32::from_le_bytes(glb.get(12..16)?.try_into().ok()?);
    glb.get(20..20usize.checked_add(length as usize)?)
}

/// A TOML text with a head and a skin or hair. A README that shows one starts with something else.
fn is_recipe(text: &str) -> bool {
    let first = text.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with('#'));
    let toml = first.is_some_and(|line| line.starts_with('[') || line.contains('='));
    let has = |section: &str| text.lines().any(|line| line.split('#').next().unwrap_or_default().trim() == section);
    toml && has("[head]") && (has("[skin]") || has("[hair]") || has("[[head.view]]"))
}

fn says_public(recipe: &str) -> bool {
    let top = recipe.lines().map(|line| line.split('#').next().unwrap_or_default().trim());
    let marks: Vec<_> = top
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| key.trim() == "private")
        .collect();
    matches!(marks[..], [(_, value)] if value.trim() == "false")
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

    fn glb(file: &Value) -> Vec<u8> {
        let text = file.to_string();
        let mut bytes = b"glTF\x02\0\0\0\0\0\0\0".to_vec();
        bytes.extend((text.len() as u32).to_le_bytes());
        bytes.extend(b"JSON");
        bytes.extend(text.as_bytes());
        bytes
    }

    fn man(mark: Value) -> Value {
        json!({
            "asset": {"version": "2.0", "generator": "game-engine character workshop"},
            "nodes": [{"extras": mark, "children": [1, 2]}, {"name": "pelvis"}, {"mesh": 0, "skin": 0}],
        })
    }

    #[test]
    fn only_men_marked_public_may_come_in() {
        assert!(judge("a.glb", &glb(&man(json!({"private": false})))).is_ok());
        assert!(judge("a.glb", &glb(&man(json!({"private": true})))).is_err());
        assert!(judge("a.glb", &glb(&man(json!({"private": "false"})))).is_err());
        assert!(judge("a.glb", &glb(&man(json!({})))).is_err());
    }

    #[test]
    fn names_do_not_matter() {
        let private = glb(&man(json!({})));
        for name in ["a.bin", "a.vrm", "a", "a.png"] {
            assert!(judge(name, &private).is_err(), "{name}");
        }
        assert!(judge("a.json", man(json!({})).to_string().as_bytes()).is_err());
        assert!(judge("a.glb", b"short").is_err());
        assert!(judge("a.json", b"{\"a\": 1}").is_ok());
    }

    #[test]
    fn packed_files_and_pickles_are_refused() {
        for start in [&b"\x1f\x8b\x08"[..], b"PK\x03\x04", b"\x28\xb5\x2f\xfd", b"\xfd7zXZ\0", b"BZh9"] {
            assert!(judge("anything", start).is_err());
        }
        assert!(judge("man.pkl", b"").is_err());
        assert!(judge("man.dat", b"\x80\x04\x95rest.").is_err());
    }

    #[test]
    fn cooked_men_are_recognised() {
        let cooked = |mark: Value| {
            glb(&json!({
                "asset": {"version": "2.0", "generator": "glTF-Transform"},
                "nodes": [{"extras": mark, "children": [1]}, {"extras": {"private": false}, "mesh": 0, "skin": 0}],
                "materials": [{"name": "skin_face", "extras": {"kind": "skin", "sheet_mm": 300.0}}],
            }))
        };
        assert!(judge("a.glb", &cooked(json!({"private": false}))).is_ok());
        // The mark further in isn't enough.
        assert!(judge("a.glb", &cooked(json!({}))).is_err());
        assert!(judge("a.glb", &cooked(json!({"private": true}))).is_err());
    }

    #[test]
    fn every_man_in_a_file_must_be_public() {
        let two = |second: Value| {
            json!({"nodes": [
                {"extras": {"private": false}, "children": [2]}, {"extras": second, "children": [3]},
                {"mesh": 0, "skin": 0}, {"mesh": 1, "skin": 1},
            ]})
        };
        assert!(judge_model(&two(json!({"private": false}))).is_ok());
        assert!(judge_model(&two(json!({}))).is_err());
        let mut joint = man(json!({}));
        joint["nodes"][1]["extras"] = json!({"private": false});
        assert!(judge_model(&joint).is_err());
        let mut hidden = man(json!({"private": false}));
        hidden["nodes"][1]["extras"] = json!({"private": true});
        assert!(judge_model(&hidden).is_err());
    }

    #[test]
    fn broken_trees_do_not_hang() {
        let ring = json!({"nodes": [{"extras": {"private": false}, "children": [1]}, {"children": [0, 9]}]});
        assert!(judge_model(&ring).is_err());
    }

    #[test]
    fn other_models_are_left_alone() {
        let ship = json!({"asset": {"version": "2.0"}, "nodes": [{"mesh": 0}], "materials": [{"name": "oak"}]});
        assert!(judge("ship.glb", &glb(&ship)).is_ok());
    }

    #[test]
    fn recipes_must_say_so_too() {
        let recipe = |top: &str| format!("# A man\nname = \"x\"\n{top}\n[head]\nseed = 1\n[skin]\nsize = 1024\n");
        assert!(judge("x.toml", recipe("private = false  # public parts only").as_bytes()).is_ok());
        assert!(judge("x.toml", recipe("private = true").as_bytes()).is_err());
        assert!(judge("x.txt", recipe("").as_bytes()).is_err());
        // Too late in the file to be the recipe's own.
        assert!(judge("x.toml", (recipe("") + "private = false\n").as_bytes()).is_err());
        assert!(judge("README.md", b"# Workshop\nSuch as:\n[head]\n[skin]\n").is_ok());
    }
}
