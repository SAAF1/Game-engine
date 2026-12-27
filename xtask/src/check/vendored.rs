//! `vendor/oxijolt` must be the published crate plus `vendor/oxijolt.patch`, and nothing else.

use crate::{Outcome, run as start};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf, absolute};
use std::process::{Command, Stdio};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// Takes the patch off a copy and compares every file with the list of the published ones.
pub fn check() -> Outcome {
    let root = absolute(ROOT).map_err(|e| e.to_string())?;
    check_in(&root.join("vendor"), &root.join("out/vendored"))
}

fn check_in(vendor: &Path, work: &Path) -> Outcome {
    let io = |e: std::io::Error| e.to_string();
    if work.exists() {
        std::fs::remove_dir_all(work).map_err(io)?;
    }
    let copy = work.join("oxijolt");
    for file in files(&vendor.join("oxijolt")).map_err(io)? {
        let to = copy.join(&file);
        std::fs::create_dir_all(to.parent().unwrap_or(&copy)).map_err(io)?;
        std::fs::copy(vendor.join("oxijolt").join(&file), to).map_err(io)?;
    }
    start(git(work, &copy).args(["apply", "--reverse", "--whitespace=nowarn"]).arg(vendor.join("oxijolt.patch")))
        .map_err(|error| format!("vendor/oxijolt.patch doesn't fit vendor/oxijolt any more: {error}"))?;

    let list = std::fs::read_to_string(vendor.join("oxijolt.published")).map_err(io)?;
    let published = list.lines().filter_map(|line| line.split_once(' ')).map(|(hash, file)| (file.into(), hash.into()));
    let published: BTreeMap<String, String> = published.collect();
    let found = hashes(work, &copy)?;
    let names = published.keys().chain(found.keys().filter(|file| !published.contains_key(*file)));
    let wrong: Vec<_> = names.filter(|file| published.get(*file) != found.get(*file)).map(String::as_str).collect();
    if wrong.is_empty() {
        return Ok(());
    }
    Err(format!(
        "vendor/oxijolt differs from the published crate in more than vendor/oxijolt.patch: {}. See vendor/README.md",
        wrong.join(", ")
    ))
}

/// Git outside any repository, or it would leave out files that ours ignores. There, Git on Windows would
/// also change the line ends of what it patches.
fn git(work: &Path, folder: &Path) -> Command {
    let mut git = Command::new("git");
    git.args(["-c", "core.autocrlf=false"]);
    git.current_dir(folder).env("GIT_CEILING_DIRECTORIES", work).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE");
    git
}

fn hashes(work: &Path, folder: &Path) -> Result<BTreeMap<String, String>, String> {
    let files = files(folder).map_err(|e| e.to_string())?;
    let names: Vec<String> = files.iter().map(|f| f.to_string_lossy().replace('\\', "/")).collect();
    let mut git = git(work, folder);
    git.args(["hash-object", "--no-filters", "--stdin-paths"]).stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut child = git.spawn().map_err(|e| format!("can't start git: {e}"))?;
    let mut input = child.stdin.take().ok_or("git takes no input")?;
    let text = names.join("\n");
    let writer = std::thread::spawn(move || input.write_all(text.as_bytes()));
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if writer.join().is_err() || !output.status.success() {
        return Err("git hash-object failed".into());
    }
    let hashes = String::from_utf8_lossy(&output.stdout).lines().map(str::to_owned).collect::<Vec<_>>();
    Ok(names.into_iter().zip(hashes).collect())
}

/// Every file under a folder, relative to it.
fn files(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let (mut found, mut folders) = (Vec::new(), vec![PathBuf::new()]);
    while let Some(inside) = folders.pop() {
        for entry in std::fs::read_dir(folder.join(&inside))? {
            let entry = entry?;
            let path = inside.join(entry.file_name());
            if entry.file_type()?.is_dir() { folders.push(path) } else { found.push(path) }
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_outside_the_patch_is_noticed() {
        let vendor = absolute(ROOT).unwrap().join("vendor");
        let base = std::env::temp_dir().join(format!("vendored-{}", std::process::id()));
        let (mine, work) = (base.join("vendor"), base.join("work"));
        for file in files(&vendor).unwrap() {
            let to = mine.join(&file);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(vendor.join(&file), to).unwrap();
        }
        check_in(&mine, &work).unwrap();
        let math = mine.join("oxijolt/src/math.rs");
        let text = std::fs::read_to_string(&math).unwrap();
        std::fs::write(&math, format!("{text}// one more line\n")).unwrap();
        assert!(check_in(&mine, &work).unwrap_err().contains("src/math.rs"));
        std::fs::write(&math, text).unwrap();
        std::fs::write(mine.join("oxijolt/src/extra.rs"), "").unwrap();
        assert!(check_in(&mine, &work).unwrap_err().contains("src/extra.rs"));
        std::fs::remove_dir_all(&base).unwrap();
    }
}
