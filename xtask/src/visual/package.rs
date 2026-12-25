use crate::{Outcome, cargo, run as start};
use std::path::{Path, absolute};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const SCENE: &str = "scenarios/fake.scenario.ron";

/// Text that is only in the program if the tools for agents are.
const TOOLS: [&str; 5] = ["bevy_remote", "out/snapshots", "snapshot.ron", "world.get_components", "studio.order"];

/// Builds what people download: the viewer without the feature `dev`, the scenes, and files to double-click.
pub fn run() -> Outcome {
    let io = |e: std::io::Error| e.to_string();
    let root = absolute(ROOT).map_err(io)?;
    let commit = Command::new("git")
        .current_dir(&root)
        .args(["describe", "--always", "--dirty", "--abbrev=40", "--exclude=*"])
        .output()
        .map_err(io)?;
    let commit = String::from_utf8_lossy(&commit.stdout).trim().to_owned();
    start(
        cargo(&["build", "--locked", "--release", "-p", "eng-bevy", "--bin", "eng-view"]).env("ENG_COMMIT", &commit),
    )?;

    let program = format!("eng-view{}", std::env::consts::EXE_SUFFIX);
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or(root.join("target"), Into::into);
    let built = target.join("release").join(&program);
    let bytes = std::fs::read(&built).map_err(|e| format!("{}: {e}", built.display()))?;
    let found = tools_in(&bytes);
    if !found.is_empty() {
        return Err(format!("{} contains tools for agents: {found:?}", built.display()));
    }

    let name = format!("game-engine-{}", std::env::consts::OS);
    let folder = root.join("out/package").join(&name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(io)?;
    }
    std::fs::create_dir_all(folder.join("scenarios")).map_err(io)?;
    std::fs::copy(&built, folder.join(&program)).map_err(io)?;
    // Only what is in the repo: a private model may be lying around in the same folder.
    let listed = Command::new("git").current_dir(&root).args(["ls-files", "-z", "scenarios/*.ron"]).output();
    let listed = String::from_utf8_lossy(&listed.map_err(io)?.stdout).into_owned();
    for file in listed.split('\0').filter(|file| !file.is_empty()) {
        let copy = folder.join(file);
        std::fs::create_dir_all(copy.parent().unwrap_or(&folder)).map_err(io)?;
        std::fs::copy(root.join(file), copy).map_err(io)?;
    }
    if commit.ends_with("-dirty") {
        println!("note: there are changes that aren't committed. The package is marked `-dirty`");
    }
    std::fs::write(folder.join("README.txt"), format!("{README}\nBuilt from commit {commit}\n")).map_err(io)?;
    let play = format!("{SCENE} --fake --quality low");
    script(&folder, "play", &program, &play)?;
    script(&folder, "benchmark", &program, &format!("{play} --benchmark benchmark.txt"))?;

    // `tar` keeps the files runnable, which a zip made by the CI service does not.
    let archive = format!("{name}.tar.gz");
    start(Command::new("tar").current_dir(root.join("out/package")).args(["-czf", &archive, &name]))?;
    println!("wrote {}", root.join("out/package").join(archive).display());
    Ok(())
}

fn tools_in(program: &[u8]) -> Vec<&'static str> {
    TOOLS.into_iter().filter(|text| program.windows(text.len()).any(|part| part == text.as_bytes())).collect()
}

/// A file to double-click. On a Mac those end in `.command`.
fn script(folder: &Path, name: &str, program: &str, options: &str) -> Outcome {
    let (ending, text) = match std::env::consts::OS {
        "windows" => ("bat", format!("@cd /d \"%~dp0\"\r\n@{program} {options}\r\n@pause\r\n")),
        "macos" => ("command", format!("#!/bin/sh\ncd \"$(dirname \"$0\")\" && ./{program} {options}\n")),
        _ => ("sh", format!("#!/bin/sh\ncd \"$(dirname \"$0\")\" && ./{program} {options}\n")),
    };
    let file = folder.join(format!("{name}.{ending}"));
    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

const README: &str = "\
Double-click `play` to look around, or `benchmark` to measure speed.
The benchmark takes under a minute, doesn't need any keys, and writes benchmark.txt here. Paste that back in chat.

Mac: this program isn't signed, so macOS refuses to open it the first time. Open Terminal, type
    xattr -dr com.apple.quarantine
then a space, drag this folder into the window and press Enter. After that, double-clicking works.

Keys in `play`: Tab for the next camera. Fly with W A S D, Q and E for down and up, Shift for faster.
Scroll to change speed, hold the right mouse button to look around, Escape to quit.
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_for_agents_are_noticed() {
        assert_eq!(tools_in(b"\0\x01 out/snapshots/ \xff"), ["out/snapshots"]);
        assert!(tools_in(b"just a game").is_empty());
    }
}
