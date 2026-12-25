//! Knowing which code drew a picture.
//!
//! Cargo decides by file dates what to build again, and two checkouts that share a build folder can
//! fool it. So the program carries a number made from all source files, and we check it afterwards.

use serde_json::Value;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

/// A number for everything that can change what `eng-shot` draws, uncommitted changes included.
pub fn fingerprint(code: &Path) -> Result<String, String> {
    let mut files = vec![code.join("Cargo.toml"), code.join("Cargo.lock")];
    collect(&code.join("crates"), &mut files)?;
    files.sort();
    let mut hasher = DefaultHasher::new();
    for file in files {
        let name = file.strip_prefix(code).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        (name, bytes).hash(&mut hasher);
    }
    Ok(format!("{:016x}", hasher.finish()))
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() { collect(&path, files)? } else { files.push(path) }
    }
    Ok(())
}

/// Fails if the pictures in `folder` were drawn by other code than `expected`.
pub fn check(folder: &Path, expected: &str) -> Result<(), String> {
    let file = folder.join("shots.json");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let report: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    match report["source"].as_str() {
        Some(source) if source == expected => Ok(()),
        // Before this check existed. Its build has a version of its own, so it can't be mixed up.
        None => {
            println!("note: this older code can't say which code it is");
            Ok(())
        }
        Some(_) => Err(format!(
            "{} was drawn by a program built from other code. Run `cargo clean -p eng-bevy` and try again",
            folder.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_changed_source_file_changes_the_number() {
        let code = std::env::temp_dir().join(format!("fingerprint-{}", std::process::id()));
        std::fs::create_dir_all(code.join("crates/a")).unwrap();
        for file in ["Cargo.toml", "Cargo.lock", "crates/a/lib.rs"] {
            std::fs::write(code.join(file), "one").unwrap();
        }
        let before = fingerprint(&code).unwrap();
        assert_eq!(before, fingerprint(&code).unwrap());
        std::fs::write(code.join("crates/a/lib.rs"), "two").unwrap();
        assert_ne!(before, fingerprint(&code).unwrap());
        std::fs::remove_dir_all(&code).unwrap();
    }
}
