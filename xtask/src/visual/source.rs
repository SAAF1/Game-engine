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
    let mut files = sources(code)?;
    files.sort();
    let mut hasher = DefaultHasher::new();
    for file in files {
        let name = file.strip_prefix(code).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        (name, bytes).hash(&mut hasher);
    }
    Ok(format!("{:016x}", hasher.finish()))
}

fn sources(code: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = vec![code.join("Cargo.toml"), code.join("Cargo.lock")];
    collect(&code.join("crates"), &mut files)?;
    Ok(files)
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

fn read(note: &Path) -> Built {
    std::fs::read(note).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

fn still_there(built: &Built) -> bool {
    !built.is_empty() && built.iter().all(|(file, time)| written(file) == Some(*time))
}

/// Every source file, and when it was last touched. Putting an old file back can restore its date, but not the
/// second one that Unix keeps.
fn dates(code: &Path) -> Result<Vec<(PathBuf, u128, i64)>, String> {
    let mut files = sources(code)?;
    files.sort();
    let date = |file: PathBuf| {
        #[cfg(unix)]
        let second = std::os::unix::fs::MetadataExt::ctime_nsec(&file.metadata().ok()?);
        #[cfg(not(unix))]
        let second = 0;
        let time = written(&file)?;
        Some((file, time, second))
    };
    Ok(files.into_iter().filter_map(date).collect())
}

pub struct Program {
    pub file: PathBuf,
    /// Of the source files it was made from.
    pub fingerprint: String,
}

/// Builds the program in `code` with the `cargo build` that `command` makes for a fingerprint, into the folder
/// `target`. What comes out is surely made from the files in `code`, even if someone else builds into the same
/// folder or a file changes meanwhile.
pub fn build(code: &Path, target: &Path, mut command: impl FnMut(&str) -> Command) -> Result<Program, String> {
    let (crates, notes) = (code.join("crates"), target.join("drawn-from"));
    let failed = |e: std::io::Error| format!("{}: {e}", notes.display());
    for _ in 0..5 {
        let fingerprint = fingerprint(code)?;
        let note = read(&notes.join(&fingerprint));
        if !still_there(&note) {
            make_new(&crates)?;
        }
        let before = dates(code)?;
        if self::fingerprint(code)? != fingerprint {
            continue;
        }
        let output = command(&fingerprint)
            .arg("--message-format=json-render-diagnostics")
            .stderr(Stdio::inherit())
            .output()
            .map_err(|e| format!("can't start cargo: {e}"))?;
        if dates(code)? != before {
            println!("note: the code changed while it was being built, so it is built again");
            continue;
        }
        if !output.status.success() {
            return Err(format!("building {} failed", code.display()));
        }
        let (built, kept, program) = ours(&String::from_utf8_lossy(&output.stdout), &crates);
        let Some(file) = program.filter(|_| !built.is_empty()) else {
            return Err("Cargo didn't say what it built, so nobody can tell which code would be drawn".into());
        };
        // While we waited for Cargo's lock, another checkout may have put its own build there.
        if kept.iter().any(|file| note.get(file) != built.get(file)) {
            println!("note: someone else built into the same folder, so our code is built again");
            let _ = std::fs::remove_file(notes.join(&fingerprint));
            continue;
        }
        std::fs::create_dir_all(&notes).map_err(failed)?;
        for old in std::fs::read_dir(&notes).map_err(failed)?.flatten() {
            if !still_there(&read(&old.path())) {
                let _ = std::fs::remove_file(old.path());
            }
        }
        let text = serde_json::to_vec(&built).map_err(|e| e.to_string())?;
        std::fs::write(notes.join(&fingerprint), text).map_err(failed)?;
        return Ok(Program { file, fingerprint });
    }
    Err("the code, or the build folder, keeps changing. Try again when nobody else is building".into())
}

/// From Cargo's messages: the files made from our own crates, those of them it kept from an earlier build, and
/// the program.
fn ours(messages: &str, crates: &Path) -> (Built, Vec<PathBuf>, Option<PathBuf>) {
    let crates = std::fs::canonicalize(crates).unwrap_or_else(|_| crates.to_owned());
    let (mut built, mut kept, mut program) = (Built::new(), Vec::new(), None);
    for message in messages.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        let from = message["manifest_path"].as_str().and_then(|path| std::fs::canonicalize(path).ok());
        if !from.is_some_and(|from| from.starts_with(&crates)) {
            continue;
        }
        for file in message["filenames"].as_array().into_iter().flatten().filter_map(Value::as_str).map(PathBuf::from) {
            if message["fresh"] != false {
                kept.push(file.clone());
            }
            // A missing file has the date 0, which no note has.
            built.insert(file.clone(), written(&file).unwrap_or_default());
        }
        program = message["executable"].as_str().map(PathBuf::from).or(program);
    }
    (built, kept, program)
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

    fn cargo_build(code: &Path, target: &Path) -> Command {
        let mut cargo = crate::cargo(&["build", "--quiet", "--offline"]);
        cargo.current_dir(code).env("CARGO_TARGET_DIR", target).env_remove("CARGO_BUILD_TARGET");
        cargo
    }

    fn print(program: Program) -> String {
        String::from_utf8(Command::new(program.file).output().unwrap().stdout).unwrap()
    }

    fn draw(code: &Path, target: &Path) -> String {
        print(build(code, target, |_| cargo_build(code, target)).unwrap())
    }

    const TWO: &str = "pub const BOB: &str = \"two\";";

    #[test]
    fn a_build_by_someone_else_while_we_wait_is_noticed() {
        let (one, two) = (workspace("wait-one"), workspace("wait-two"));
        std::fs::write(two.join("crates/low/src/bob.rs"), TWO).unwrap();
        let target = one.join("target");
        // The first time there is no note yet. The second time there is one that fits until we wait.
        for _ in 0..2 {
            let mut tries = 0;
            let program = build(&one, &target, |_| {
                tries += 1;
                if tries == 1 {
                    make_new(&two.join("crates")).unwrap();
                    crate::run(&mut cargo_build(&two, &target)).unwrap();
                }
                cargo_build(&one, &target)
            });
            assert_eq!((print(program.unwrap()).as_str(), tries), ("one", 2));
        }
        for code in [one, two] {
            std::fs::remove_dir_all(code).unwrap();
        }
    }

    #[test]
    fn an_edit_during_the_build_is_noticed() {
        let code = workspace("edited");
        let (target, bob) = (code.join("target"), code.join("crates/low/src/bob.rs"));
        let clean = std::fs::read(&bob).unwrap();
        let mut tries = 0;
        let program = build(&code, &target, |_| {
            tries += 1;
            if tries == 1 {
                std::fs::write(&bob, TWO).unwrap();
            } else if tries == 2 {
                std::fs::write(&bob, &clean).unwrap();
                let file = std::fs::File::options().append(true).open(&bob).unwrap();
                file.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000)).unwrap();
            }
            cargo_build(&code, &target)
        });
        assert_eq!((print(program.unwrap()).as_str(), tries), ("one", 3));
        std::fs::remove_dir_all(&code).unwrap();
    }

    /// The same, but put back with its old date before the build has ended.
    #[cfg(unix)]
    #[test]
    fn an_edit_undone_during_the_build_is_noticed() {
        let code = workspace("undone");
        let (target, bob, kept) = (code.join("target"), code.join("crates/low/src/bob.rs"), code.join("kept.rs"));
        // Cargo writes its lock file the first time, which would be noticed too.
        assert_eq!(draw(&code, &target), "one");
        crate::run(Command::new("cp").arg("-p").args([&bob, &kept])).unwrap();
        let mut tries = 0;
        let program = build(&code, &target, |_| {
            tries += 1;
            if tries > 1 {
                return cargo_build(&code, &target);
            }
            std::fs::write(&bob, TWO).unwrap();
            let mut slow = Command::new("sh");
            slow.arg("-c").arg("cargo build --quiet --offline \"$1\"; cp -p kept.rs crates/low/src/bob.rs").arg("sh");
            slow.current_dir(&code).env("CARGO_TARGET_DIR", &target);
            slow
        });
        assert_eq!((print(program.unwrap()).as_str(), tries), ("one", 2));
        std::fs::remove_dir_all(&code).unwrap();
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
