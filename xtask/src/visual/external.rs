//! Gate 1: a project outside this workspace can use the engine through git and show its shaders.

use crate::{Outcome, run as start};
use std::path::{Path, absolute};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const URL: &str = "https://github.com/SAAF1/Game-engine";

/// Cargo fetches the engine with git, as a game would. Only the address is redirected, to a copy whose
/// `main` is the last commit here, so that a pull request tests itself.
pub fn run() -> Outcome {
    let text = |path: &Path| path.to_string_lossy().replace('\\', "/");
    let io = |e: std::io::Error| e.to_string();
    let root = absolute(ROOT).map_err(io)?;
    let work = root.join("out/external");
    if work.exists() {
        std::fs::remove_dir_all(&work).map_err(io)?;
    }
    let (engine, project) = (work.join("engine.git"), work.join("project"));
    std::fs::create_dir_all(project.join("src")).map_err(io)?;
    for file in ["Cargo.toml", "src/main.rs"] {
        std::fs::copy(root.join("tools/external-project").join(file), project.join(file)).map_err(io)?;
    }
    // A model with the surface material, or its shader would go unused.
    for file in ["plank.glb", "plank.astc.glb", "plank.model.ron"] {
        std::fs::copy(root.join("assets/cooked/test_surface").join(file), project.join(file)).map_err(io)?;
    }
    // The same versions as here, or Bevy would be built twice.
    std::fs::copy(root.join("Cargo.lock"), project.join("Cargo.lock")).map_err(io)?;

    let git = || {
        let mut git = Command::new("git");
        git.current_dir(&root);
        git
    };
    start(git().args(["init", "--quiet", "--bare", "--initial-branch=main"]).arg(&engine))?;
    // One new commit without history, because CI only has the newest commit and git won't pass on half a history.
    let commit = git()
        .args(["-c", "user.name=engine", "-c", "user.email=engine@localhost"])
        .args(["commit-tree", "HEAD^{tree}", "-m", "The engine"])
        .output()
        .map_err(io)?;
    if !commit.status.success() {
        return Err(format!("git commit-tree: {}", String::from_utf8_lossy(&commit.stderr)));
    }
    let commit = String::from_utf8_lossy(&commit.stdout).trim().to_owned();
    start(
        git()
            .args(["-c", "push.negotiate=false", "push", "--quiet"])
            .arg(&engine)
            .arg(format!("{commit}:refs/heads/main")),
    )?;

    let mut cargo = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    cargo
        .current_dir(&project)
        .args(["run", "--quiet", "--"])
        .arg(work.join("pictures"))
        .env("CARGO_TARGET_DIR", root.join("target"))
        .env("CARGO_NET_GIT_FETCH_WITH_CLI", "true")
        .env("GIT_CONFIG_COUNT", "2")
        .env("GIT_CONFIG_KEY_0", format!("url.file://{}.insteadOf", text(&engine)))
        .env("GIT_CONFIG_VALUE_0", URL)
        // Git may refuse to fetch from a folder otherwise.
        .env("GIT_CONFIG_KEY_1", "protocol.file.allow")
        .env("GIT_CONFIG_VALUE_1", "always");
    start(&mut cargo)
}
