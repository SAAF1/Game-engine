mod later;
mod materials;
mod men;
mod parts;
mod shaders;
mod vendored;
mod words;

use crate::{Outcome, cargo, run as start};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

#[derive(clap::Args)]
pub struct Args {
    /// Also check the crates that use Bevy. The first build takes about 12 minutes.
    #[arg(long)]
    all: bool,
    /// One part of the work, such as 2/3, to share it between machines. Only the first part does more than tests.
    #[arg(long)]
    part: Option<parts::Part>,
    /// Leave out the slow pictures of water. For a change that doesn't draw water. `--joined` needs it too then.
    #[arg(long)]
    few_water: bool,
    /// Only check that the parts, which report in this folder, ran every test once.
    #[arg(long, conflicts_with_all = ["all", "part"])]
    joined: Option<std::path::PathBuf>,
    /// Run the tests of these crates only, such as `eng-audio,land`.
    #[arg(long, value_delimiter = ',', conflicts_with_all = ["all", "part", "joined"])]
    tests_of: Vec<String>,
    /// Stop early: after the quick rules, or after them and lint.
    #[arg(long, conflicts_with_all = ["part", "joined", "tests_of"])]
    only: Option<Only>,
}

#[derive(Clone, Copy, PartialEq, clap::ValueEnum)]
enum Only {
    Rules,
    Lint,
}

/// Crates that may use Bevy. Everything else in the workspace may not, directly or indirectly.
const MAY_USE_BEVY: [&str; 3] = ["eng-bevy", "portrait", "cooker-load-check"];

pub fn run(args: Args) -> Outcome {
    if let Some(folder) = args.joined {
        return step("every test ran once", || parts::joined(&folder, args.few_water));
    }
    if args.few_water && args.part.is_none() {
        return Err("--few-water needs --part or --joined, which say what was left out".into());
    }
    let mut clippy = vec!["clippy", "--locked", "--all-targets", "--quiet"];
    let mut test = vec!["test", "--locked"];
    if args.all {
        for command in [&mut clippy, &mut test] {
            command.extend(["--workspace", "--features", "eng-bevy/dev,eng-audio/speakers"]);
        }
    }
    clippy.extend(["--", "-D", "warnings"]);
    test.extend(args.tests_of.iter().flat_map(|name| ["--package", name.as_str()]));

    if args.part.is_none_or(parts::Part::is_first) {
        step("format", || start(&mut cargo(&["fmt", "--all", "--check"])))?;
        step("no Bevy in simulation crates", no_bevy)?;
        step("no private men", men::check)?;
        step("no game words in the engine", words::check)?;
        step("known materials", materials::check)?;
        step("shaders safe for every graphics card", shaders::check)?;
        step("vendored code", vendored::check)?;
        step("wishes for later", later::check)?;
        if args.only != Some(Only::Rules) {
            step("lint", || start(&mut cargo(&clippy)))?;
        }
    }
    match args.part {
        Some(part) => step("tests of this part", || parts::run(&test, part, args.few_water))?,
        None if args.only.is_some() => println!("NOT RUN: tests, because of --only"),
        None => {
            test.push("--quiet");
            step("tests", || start(&mut cargo(&test)))?;
        }
    }
    later::remind();
    let chosen = args.few_water || args.only.is_some() || !args.tests_of.is_empty();
    println!("{}", if chosen { "all chosen checks passed" } else { "all checks passed" });
    Ok(())
}

fn step(name: &str, work: impl FnOnce() -> Outcome) -> Outcome {
    let started = Instant::now();
    let result = work();
    let seconds = started.elapsed().as_secs_f32();
    println!("{} {name} ({seconds:.1} s)", if result.is_ok() { "ok  " } else { "FAIL" });
    result.map_err(|error| format!("{name}: {error}"))
}

fn no_bevy() -> Outcome {
    let output = cargo(&["metadata", "--format-version", "1", "--locked", "--all-features"])
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let problems = bevy_users(&metadata);
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

/// One line for each workspace crate that reaches Bevy but isn't allowed to, with the path to it.
fn bevy_users(metadata: &Value) -> Vec<String> {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let names: HashMap<String, String> =
        list(&metadata["packages"]).iter().map(|p| (text(&p["id"]), text(&p["name"]))).collect();
    let uses: HashMap<String, Vec<String>> = list(&metadata["resolve"]["nodes"])
        .iter()
        .map(|n| (text(&n["id"]), list(&n["dependencies"]).iter().map(text).collect()))
        .collect();

    let mut problems = Vec::new();
    for default in list(&metadata["workspace_default_members"]).iter().map(text) {
        if MAY_USE_BEVY.contains(&names[&default].as_str()) {
            problems
                .push(format!("{} must not be in `default-members`: fast checks would build Bevy", names[&default]));
        }
    }
    for start in list(&metadata["workspace_members"]).iter().map(text) {
        if MAY_USE_BEVY.contains(&names[&start].as_str()) {
            continue;
        }
        let mut seen = HashSet::from([start.clone()]);
        let mut queue = VecDeque::from([vec![start]]);
        while let Some(path) = queue.pop_front() {
            let last = &path[path.len() - 1];
            if names[last] == "bevy" || names[last].starts_with("bevy_") {
                let path: Vec<_> = path.iter().map(|id| names[id].as_str()).collect();
                problems.push(format!("{} must not depend on Bevy: {}", path[0], path.join(" -> ")));
                break;
            }
            for next in uses.get(last).into_iter().flatten() {
                if seen.insert(next.clone()) {
                    queue.push_back([path.clone(), vec![next.clone()]].concat());
                }
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn workspace(ocean_uses: &[&str], defaults: &[&str]) -> Value {
        json!({
            "packages": [
                {"id": "1", "name": "eng-ocean"}, {"id": "2", "name": "eng-bevy"},
                {"id": "3", "name": "helper"}, {"id": "4", "name": "bevy_math"},
            ],
            "workspace_members": ["1", "2"],
            "workspace_default_members": defaults,
            "resolve": {"nodes": [
                {"id": "1", "dependencies": ocean_uses}, {"id": "2", "dependencies": ["4"]},
                {"id": "3", "dependencies": ["4"]}, {"id": "4", "dependencies": []},
            ]},
        })
    }

    #[test]
    fn only_the_bridge_may_use_bevy() {
        assert!(bevy_users(&workspace(&[], &["1"])).is_empty());
    }

    #[test]
    fn bevy_crates_stay_out_of_the_fast_check() {
        assert_eq!(bevy_users(&workspace(&[], &["1", "2"])).len(), 1);
    }

    #[test]
    fn an_indirect_use_is_caught_and_explained() {
        assert_eq!(
            bevy_users(&workspace(&["3"], &["1"])),
            ["eng-ocean must not depend on Bevy: eng-ocean -> helper -> bevy_math"]
        );
    }
}
