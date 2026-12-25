//! The notices of every library in a program people download. Their licenses ask for that.

use crate::cargo;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::process::Command;

/// Everything `eng-bevy` is linked with on this system: first a list, then each license text once.
pub fn text(root: &Path) -> Result<String, String> {
    let version = Command::new("rustc").arg("-vV").output().map_err(|e| format!("rustc: {e}"))?;
    let version = String::from_utf8_lossy(&version.stdout).into_owned();
    let host = version.lines().find_map(|line| line.strip_prefix("host: ")).ok_or("rustc didn't say its host")?;
    let output = cargo(&["metadata", "--locked", "--format-version", "1", "--filter-platform", host])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    let data: Value = serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let word = |value: &Value| value.as_str().unwrap_or_default().to_owned();

    let packages: HashMap<String, Value> = list(&data["packages"]).into_iter().map(|p| (word(&p["id"]), p)).collect();
    let nodes: HashMap<String, Value> =
        list(&data["resolve"]["nodes"]).into_iter().map(|n| (word(&n["id"]), n)).collect();
    let start = packages.iter().find(|(_, p)| p["name"] == "eng-bevy").ok_or("there is no eng-bevy")?.0;
    let (mut todo, mut seen) = (vec![start.clone()], BTreeSet::new());
    while let Some(id) = todo.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        for dep in list(&nodes[&id]["deps"]) {
            // Not what only builds or tests it.
            if list(&dep["dep_kinds"]).iter().any(|kind| kind["kind"].is_null()) {
                todo.push(word(&dep["pkg"]));
            }
        }
    }

    let (mut index, mut texts) = (Vec::new(), BTreeMap::<String, Vec<String>>::new());
    // Ours have no source. Neither have the copies in `vendor`, but those are others' work.
    let vendor = root.join("vendor").canonicalize().unwrap_or_default();
    let others = |package: &&Value| {
        let file = Path::new(package["manifest_path"].as_str().unwrap_or_default());
        !package["source"].is_null()
            || (vendor.is_absolute() && file.canonicalize().is_ok_and(|f| f.starts_with(&vendor)))
    };
    for package in seen.iter().map(|id| &packages[id]).filter(others) {
        let name = format!("{} {}", word(&package["name"]), word(&package["version"]));
        let folder = Path::new(package["manifest_path"].as_str().unwrap_or_default()).parent().ok_or("no folder")?;
        let mut found = Vec::new();
        collect(folder, 0, &mut found);
        if package["source"].is_null() {
            // Beside the copy, so that the copy stays as it was published.
            for kind in ["APACHE", "MIT"] {
                let beside = vendor.join(format!("{}-LICENSE-{kind}", word(&package["name"])));
                let text = std::fs::read_to_string(&beside).map_err(|e| format!("{}: {e}", beside.display()))?;
                found.push(text.replace("\r\n", "\n").trim().to_owned());
            }
        }
        let license = package["license"].as_str().unwrap_or("see its text below");
        let authors: Vec<_> = list(&package["authors"]).iter().map(|a| without_address(&word(a))).collect();
        let by =
            if found.is_empty() { format!(", by {}. It comes without a text", authors.join(", ")) } else { "".into() };
        index.push(format!("{name}: {license}{by}"));
        for text in found {
            texts.entry(text).or_default().push(name.clone());
        }
    }
    if index.len() < 100 {
        return Err(format!("only {} libraries found, that can't be all", index.len()));
    }
    index.sort_by_key(|line| line.to_lowercase());
    let mut out = format!(
        "This program is built with the Rust standard library (MIT OR Apache-2.0) and these {} libraries.\n\
         Their license texts follow. Where a library lets us choose, we use it under MIT or Apache-2.0 if it offers them.\n\n{}\n",
        index.len(),
        index.join("\n")
    );
    for (text, names) in texts {
        out += &format!("\n{}\n{}\n\n{text}\n", "=".repeat(100), names.join(", "));
    }
    Ok(out)
}

/// The license files in a library, also of code it brings along from others.
fn collect(folder: &Path, depth: usize, found: &mut Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_uppercase();
        let named =
            ["LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT"].iter().any(|n| name.starts_with(n));
        if path.is_dir() && depth < 4 && !["TESTS", "BENCHES", "EXAMPLES"].contains(&name.as_str()) {
            collect(&path, depth + 1, found);
        } else if path.is_file()
            && (named || folder.file_name().is_some_and(|f| f == "LICENSES"))
            && ![".RS", ".H", ".PY"].iter().any(|code| name.ends_with(code))
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            let text = text.replace("\r\n", "\n").trim().to_owned();
            if !text.is_empty() && !found.contains(&text) {
                found.push(text);
            }
        }
    }
}

/// `Ann Example <ann@example.com>` without the address.
fn without_address(author: &str) -> String {
    author.split('<').next().unwrap_or_default().trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_library_is_named_with_its_text() {
        let text = text(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).unwrap();
        for name in ["\nbevy ", "\nwgpu ", "\noxijolt 2", "\noxijolt-sys ", "Apache License", "Jorrit Rouwe"] {
            assert!(text.contains(name), "{name:?} is missing");
        }
        assert!(!text.contains("\neng-"), "our own crates aren't libraries of others");
        assert_eq!(without_address("Ann Example <ann@example.com>"), "Ann Example");
    }
}
