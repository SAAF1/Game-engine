//! Private men stay out of git: neither their files nor pictures of them may lie inside a checkout.
//! The same rule as `tools/characters/man/paths.py`.

use std::path::{Path, PathBuf};

pub fn check(man: &Path, out: &Path) -> Result<(), String> {
    let file = std::fs::read(man).map_err(|error| format!("{}: {error}", man.display()))?;
    if says_public(&file) {
        return Ok(());
    }
    for path in [man, out] {
        if let Some(tree) = work_tree(path).map_err(|error| format!("{}: {error}", path.display()))? {
            return Err(format!(
                "refused: this man isn't marked public, and {} is inside the git checkout {}. Use --out",
                path.display(),
                tree.display()
            ));
        }
    }
    Ok(())
}

/// Only a file that says `private: false` is public.
fn says_public(glb: &[u8]) -> bool {
    let Some(length) = glb.get(12..16).map(|b| u32::from_le_bytes(b.try_into().expect("four bytes"))) else {
        return false;
    };
    let json = 20usize.checked_add(length as usize).and_then(|end| glb.get(20..end)).unwrap_or_default();
    let Ok(file) = serde_json::from_slice::<serde_json::Value>(json) else { return false };
    let mut marks =
        file["nodes"].as_array().into_iter().flatten().filter_map(|n| n["extras"].get("private")).peekable();
    marks.peek().is_some() && marks.all(|mark| mark == false)
}

/// The checkout a path lies in, or would lie in once made.
fn work_tree(path: &Path) -> std::io::Result<Option<PathBuf>> {
    let mut there = std::path::absolute(path)?;
    let mut rest = Vec::new();
    // Follow links in the part that exists already.
    while !there.exists() {
        rest.push(there.file_name().map(ToOwned::to_owned));
        if !there.pop() {
            break;
        }
    }
    let mut full = there.canonicalize()?;
    for part in rest.into_iter().rev() {
        match part {
            Some(part) => full.push(part),
            None => drop(full.pop()),
        }
    }
    Ok(full.ancestors().find(|p| p.join(".git").exists()).map(Path::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glb(json: &str) -> Vec<u8> {
        let mut file = b"glTF\x02\0\0\0\0\0\0\0".to_vec();
        file.extend((json.len() as u32).to_le_bytes());
        file.extend(b"JSON");
        file.extend(json.as_bytes());
        file
    }

    #[test]
    fn private_unless_marked_public() {
        assert!(says_public(&glb(r#"{"nodes":[{"name":"man","extras":{"private":false}},{"name":"pelvis"}]}"#)));
        assert!(!says_public(&glb(r#"{"nodes":[{"extras":{"private":true}}]}"#)));
        assert!(!says_public(&glb(r#"{"nodes":[{"extras":{"private":"false"}}]}"#)));
        assert!(!says_public(&glb(r#"{"nodes":[{"extras":{"private":false}},{"extras":{"private":true}}]}"#)));
        assert!(!says_public(&glb(r#"{"nodes":[{"name":"man"}]}"#)));
        assert!(!says_public(b"short"));
        assert!(!says_public(&[255; 40]));
    }

    #[test]
    fn finds_checkouts() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let root = here.join("../..").canonicalize().unwrap();
        // A copy of the sources without git, as some build machines have, has no checkout to find.
        if root.join(".git").exists() {
            assert_eq!(work_tree(&here.join("not/made/yet")).unwrap(), Some(root));
        }
        let outside = std::env::temp_dir().join("portrait-guard-test");
        assert_eq!(work_tree(&outside).unwrap(), None);
    }
}
