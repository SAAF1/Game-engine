use super::{
    picture::{self, Difference},
    shot::{Scene, shoot, shoot_from},
};
use crate::{Outcome, cargo, run as start};
use serde_json::Value;
use std::path::{Path, PathBuf, absolute};
use std::process::Command;

#[derive(clap::Args)]
pub struct Args {
    #[command(flatten)]
    scene: Scene,
    /// The commit or branch to compare with
    #[arg(long, default_value = "origin/main")]
    before: String,
    /// Compare with the pictures in this folder instead of drawing an older commit
    #[arg(long, conflicts_with = "before")]
    before_folder: Option<PathBuf>,
}

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

pub fn run(args: Args) -> Outcome {
    let work = absolute(ROOT).map_err(|e| e.to_string())?.join("out/compare");
    let (after, result) = (work.join("after"), work.join("result"));
    for folder in [&after, &result] {
        clear(folder)?;
    }
    let before = match &args.before_folder {
        Some(folder) => folder.clone(),
        None => draw_older(&args, &work)?,
    };
    shoot(&args.scene.scenario, &after, &args.scene.options())?;
    report(&before, &after, &result)
}

/// Both checkouts share a build folder, and Cargo can't tell our crates in them apart: it may run the
/// program of one for the other. A version of its own for every older commit keeps them separate.
fn separate_build(code: &Path, commit: &str) -> Outcome {
    let file = code.join("Cargo.toml");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let (rest, version) = ("[workspace.package]\nversion = \"0.1.0\"", format!("0.1.0-{}", &commit[..12]));
    // Git may have written Windows line ends.
    let text = text.replace("\r\n", "\n");
    if !text.contains(rest) {
        return Err(format!("{}: expected {rest:?}, so this code can't be built apart from ours", file.display()));
    }
    let text = text.replace(rest, &rest.replace("0.1.0", &version));
    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    // Writes the new version into Cargo.lock and leaves every other package alone.
    start(cargo(&["update", "--workspace", "--offline", "--quiet"]).current_dir(code))
}

fn output(command: &mut Command) -> Result<String, String> {
    let output = command.output().map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn clear(folder: &Path) -> Outcome {
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    Ok(())
}

/// Puts the files of an older commit into the folder `code`, which Git keeps as a second copy. Returns its full name.
pub(crate) fn check_out(before: &str, code: &Path) -> Result<String, String> {
    let git = |args: &[&str], folder: &Path| start(Command::new("git").current_dir(folder).args(args));
    let commit = Command::new("git")
        .current_dir(ROOT)
        .args(["rev-parse", "--verify", "--quiet", &format!("{before}^{{commit}}")])
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !commit.status.success() {
        return Err(format!("there is no commit called `{before}`. Try `git fetch origin main` first"));
    }
    let commit = String::from_utf8_lossy(&commit.stdout).trim().to_owned();
    let mut line = Command::new("git");
    line.current_dir(ROOT).args(["log", "-1", "--format=%h, %ad: %s", "--date=short", &commit]);
    println!("before: `{before}` is {}", output(&mut line)?);
    if code.join(".git").exists() {
        git(&["checkout", "--quiet", "--force", "--detach", &commit], code)?;
    } else {
        // Forgets a copy that was deleted by hand.
        git(&["worktree", "prune"], Path::new(ROOT))?;
        git(&["worktree", "add", "--quiet", "--force", "--detach", &code.to_string_lossy(), &commit], Path::new(ROOT))?;
    }
    // Cargo also reads the settings of the folders above. Having them twice would build Bevy again.
    let _ = std::fs::remove_file(code.join(".cargo/config.toml"));
    Ok(commit)
}

/// Draws the same scenario with the code, and the scenario file, of an older commit.
fn draw_older(args: &Args, work: &Path) -> Result<PathBuf, String> {
    let (code, pictures) = (work.join("code"), work.join("before"));
    clear(&pictures)?;
    let git = |args: &[&str], folder: &Path| start(Command::new("git").current_dir(folder).args(args));
    let commit = check_out(&args.before, &code)?;
    separate_build(&code, &commit)?;
    let full = absolute(&args.scene.scenario).map_err(|e| e.to_string())?;
    let root = std::fs::canonicalize(ROOT).map_err(|e| e.to_string())?;
    let old = std::fs::canonicalize(&full).ok().and_then(|f| Some(code.join(f.strip_prefix(root).ok()?)));
    let scenario = old.filter(|file| file.is_file()).unwrap_or_else(|| {
        println!("{} is new, so the older code draws the new file", full.display());
        full
    });
    let drawn = shoot_from(&code, &scenario, &pictures, &args.scene.options());
    // Leaves the copy clean, so nobody commits the missing file by accident.
    git(&["checkout", "--quiet", "--", "."], &code)?;
    drawn.map_err(|e| format!("drawing `{}` failed: {e}", args.before))?;
    Ok(pictures)
}

fn report(before: &Path, after: &Path, result: &Path) -> Outcome {
    let name = |path: &PathBuf| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let (old, new) = (picture::list(before)?, picture::list(after)?);
    let old_names: Vec<_> = old.iter().map(name).collect();
    let new_names: Vec<_> = new.iter().map(name).collect();
    let mut problems = Vec::new();
    problems.extend(old_names.iter().filter(|n| !new_names.contains(n)).map(|n| format!("{n} is gone")));
    problems.extend(new_names.iter().filter(|n| !old_names.contains(n)).map(|n| format!("{n} is new")));
    if new.is_empty() {
        problems.push("there are no pictures to compare".into());
    }

    let (old_costs, new_costs) = (costs(before), costs(after));
    for file in new_names.iter().filter(|n| old_names.contains(n)) {
        let (was, now) = (picture::open(&before.join(file))?, picture::open(&after.join(file))?);
        let found = picture::difference(&was, &now).map_err(|e| format!("{file}: {e}"))?;
        let Difference { changed, largest, .. } = found;
        if found.different == 0 {
            println!("same     {file}: every pixel is identical");
        } else {
            let verdict = if found.matches() { "SLIGHTLY" } else { "CHANGED " };
            println!(
                "{verdict} {file}: {} pixels differ at all, {:.3}% by more than {}, largest step {largest} of 255",
                found.different,
                changed * 100.0,
                picture::PIXEL_TOLERANCE,
            );
            if found.matches() {
                println!("         too little to fail, but look at the picture if you didn't expect it");
            }
        }
        for line in cost_changes(&old_costs, &new_costs, file) {
            println!("        {line}");
        }
        if !found.matches() {
            problems.push(format!("{file} changed"));
        }
        let trio = [("before".to_owned(), was), ("after".into(), now), ("changed pixels".into(), found.map)];
        picture::save(&picture::grid(&trio, 3, 960), &result.join(file))?;
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!("{}\n  look at the pictures in {}", problems.join("\n"), result.display()))
}

/// `shots.json`, or nothing if an older version didn't write one that we understand.
fn costs(folder: &Path) -> Value {
    std::fs::read_to_string(folder.join("shots.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn cost_changes(old: &Value, new: &Value, file: &str) -> Vec<String> {
    let shot = |all: &Value| all["shots"].as_array()?.iter().find(|s| s["file"] == file).cloned();
    let (Some(old), Some(new)) = (shot(old), shot(new)) else { return Vec::new() };
    let paths =
        ["/view/triangles", "/view/draws", "/shadows/triangles", "/shadows/draws", "/texture_bytes"].into_iter();
    paths
        .filter_map(|path| {
            let (was, now) = (old.pointer(path)?.as_i64()?, new.pointer(path)?.as_i64()?);
            let what = path.trim_start_matches('/').replace(['/', '_'], " ");
            (was != now).then(|| format!("{what}: {was} -> {now} ({:+})", now - was))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_costs_that_moved_are_listed() {
        let shot = |triangles| json!({"shots": [{"file": "a.png", "view": {"triangles": triangles, "draws": 3}}]});
        assert_eq!(cost_changes(&shot(100), &shot(150), "a.png"), ["view triangles: 100 -> 150 (+50)"]);
        assert!(cost_changes(&shot(100), &Value::Null, "a.png").is_empty());
    }
}
