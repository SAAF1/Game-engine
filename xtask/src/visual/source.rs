//! Knowing which code drew a picture.
//!
//! Cargo decides by file dates what to build again, and two checkouts that share a build folder can
//! fool it. So we note which source files each build was made from, and make Cargo build our crates again
//! unless the note still fits. The program also carries that number, and we check it afterwards.

use serde_json::Value;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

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

/// Which files a build made, and when each was written.
type Built = BTreeMap<PathBuf, u128>;

fn written(file: &Path) -> Option<u128> {
    let time = file.metadata().ok()?.modified().ok()?;
    Some(time.duration_since(UNIX_EPOCH).ok()?.as_nanos())
}

fn still_there(note: &Path) -> bool {
    let built: Option<Built> = std::fs::read(note).ok().and_then(|text| serde_json::from_slice(&text).ok());
    built.is_some_and(|built| !built.is_empty() && built.iter().all(|(file, time)| written(file) == Some(*time)))
}

/// Runs `build`, a `cargo build` of `code` into the folder `target`, so that what comes out is surely made from
/// the files that `fingerprint` was made from.
pub fn build(build: &mut Command, code: &Path, target: &Path, fingerprint: &str) -> Result<(), String> {
    let notes = target.join("drawn-from");
    let note = notes.join(fingerprint);
    if !still_there(&note) {
        make_new(&code.join("crates"))?;
    }
    let output = build
        .arg("--message-format=json-render-diagnostics")
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("can't start cargo: {e}"))?;
    if !output.status.success() {
        return Err(format!("building {} failed", code.display()));
    }
    let failed = |e: std::io::Error| format!("{}: {e}", notes.display());
    std::fs::create_dir_all(&notes).map_err(failed)?;
    for old in std::fs::read_dir(&notes).map_err(failed)?.flatten() {
        if !still_there(&old.path()) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    let built = ours(&String::from_utf8_lossy(&output.stdout), &code.join("crates"));
    if built.is_empty() {
        return Err("Cargo didn't say what it built, so nobody can tell which code would be drawn".into());
    }
    std::fs::write(&note, serde_json::to_vec(&built).map_err(|e| e.to_string())?).map_err(failed)
}

/// The files Cargo made from our own crates, from its messages.
fn ours(messages: &str, crates: &Path) -> Built {
    let crates = std::fs::canonicalize(crates).unwrap_or_else(|_| crates.to_owned());
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| {
            let from = message["manifest_path"].as_str().and_then(|path| std::fs::canonicalize(path).ok());
            from.is_some_and(|from| from.starts_with(&crates))
        })
        .flat_map(|message| message["filenames"].as_array().cloned().unwrap_or_default())
        .filter_map(|file| {
            let file = PathBuf::from(file.as_str()?);
            Some((file.clone(), written(&file)?))
        })
        .collect()
}

/// Gives every crate's main file today's date, whatever it was, so that Cargo builds all of them again.
fn make_new(crates: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(crates).map_err(|e| format!("{}: {e}", crates.display()))?.flatten() {
        let file = entry.path().join("src/lib.rs");
        if file.is_file() {
            let opened = std::fs::File::options().append(true).open(&file);
            opened
                .and_then(|opened| opened.set_modified(SystemTime::now()))
                .map_err(|e| format!("{}: {e}", file.display()))?;
        }
    }
    Ok(())
}

/// Fails if the pictures in `folder` were drawn by other code than `expected`. Code from before this check
/// existed can't say what it is, which only an `older` commit may be.
pub fn check(folder: &Path, expected: &str, older: bool) -> Result<(), String> {
    let file = folder.join("shots.json");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let report: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    match report["source"].as_str() {
        Some(source) if source == expected => Ok(()),
        None if older => {
            println!("note: this older code can't say which code it is");
            Ok(())
        }
        _ => Err(format!(
            "{} was drawn by a program built from other code. Run `cargo clean -p eng-bevy` and try again",
            folder.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A workspace of two crates. The program prints what the library says.
    fn workspace(name: &str) -> PathBuf {
        let code = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&code);
        let package = |name| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
        for (file, text) in [
            ("Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n".to_owned()),
            ("Cargo.lock", "version = 4\n[[package]]\nname = \"low\"\nversion = \"0.1.0\"\n[[package]]\nname = \"top\"\nversion = \"0.1.0\"\ndependencies = [\"low\"]\n".into()),
            ("crates/low/Cargo.toml", package("low")),
            ("crates/low/src/lib.rs", "pub mod bob;".into()),
            ("crates/low/src/bob.rs", "pub const BOB: &str = \"one\";".into()),
            ("crates/top/Cargo.toml", package("top") + "[dependencies]\nlow = { path = \"../low\" }\n"),
            ("crates/top/src/lib.rs", "pub use low::bob::BOB;".into()),
            ("crates/top/src/main.rs", "fn main() { print!(\"{}\", top::BOB) }".into()),
        ] {
            std::fs::create_dir_all(code.join(file).parent().unwrap()).unwrap();
            std::fs::write(code.join(file), text).unwrap();
        }
        code
    }

    fn draw(code: &Path, target: &Path) -> String {
        let mut cargo = crate::cargo(&["build", "--quiet", "--offline"]);
        cargo.current_dir(code).env("CARGO_TARGET_DIR", target).env_remove("CARGO_BUILD_TARGET");
        build(&mut cargo, code, target, &fingerprint(code).unwrap()).unwrap();
        let program = target.join("debug").join(format!("top{}", std::env::consts::EXE_SUFFIX));
        String::from_utf8(Command::new(program).output().unwrap().stdout).unwrap()
    }

    #[test]
    fn an_edit_with_an_old_date_is_built() {
        let code = workspace("old-date");
        let (target, bob) = (code.join("target"), code.join("crates/low/src/bob.rs"));
        assert_eq!(draw(&code, &target), "one");
        std::fs::write(&bob, "pub const BOB: &str = \"two\";").unwrap();
        let long_ago = UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        std::fs::File::options().append(true).open(&bob).unwrap().set_modified(long_ago).unwrap();
        assert_eq!(draw(&code, &target), "two");
        std::fs::remove_dir_all(&code).unwrap();
    }

    #[test]
    fn checkouts_that_share_a_build_folder_are_told_apart() {
        let (one, two) = (workspace("shared-one"), workspace("shared-two"));
        std::fs::write(two.join("crates/low/src/bob.rs"), "pub const BOB: &str = \"two\";").unwrap();
        let target = one.join("target");
        for _ in 0..2 {
            assert_eq!(draw(&one, &target), "one");
            assert_eq!(draw(&two, &target), "two");
        }
        // Someone builds without us, which our note must not survive.
        assert_eq!(draw(&one, &target), "one");
        make_new(&two.join("crates")).unwrap();
        let mut plain = crate::cargo(&["build", "--quiet", "--offline"]);
        crate::run(plain.current_dir(&two).env("CARGO_TARGET_DIR", &target)).unwrap();
        assert_eq!(draw(&one, &target), "one");
        for code in [one, two] {
            std::fs::remove_dir_all(code).unwrap();
        }
    }

    #[test]
    fn only_older_code_may_be_unable_to_say_what_it_is() {
        let folder = std::env::temp_dir().join(format!("unstamped-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("shots.json"), "{}").unwrap();
        assert!(check(&folder, "abc", true).is_ok() && check(&folder, "abc", false).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }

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
