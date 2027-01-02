//! `cargo xtask same`: every scenario ends as it did in an older version, bit for bit. Both versions are built and played
//! here and now, for Intel and AMD give slightly different ends, so no stored number could tell.

use crate::{Outcome, cargo, run as start, visual::check_out};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf, absolute};
use std::process::Command;

#[derive(clap::Args)]
pub struct Args {
    /// Leave it out to play every scenario in the repository.
    scenarios: Vec<PathBuf>,
    /// The commit or branch to compare with
    #[arg(long, default_value = "origin/main")]
    before: String,
    /// Play at most this many seconds of each, for a quick look. What happens later isn't compared then.
    #[arg(long, default_value_t = f64::INFINITY)]
    seconds: f64,
    /// Leave out scenarios whose path contains this, such as those whose models you don't have.
    #[arg(long)]
    without: Vec<String>,
}

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
/// The program that plays them.
const ENDS: &str = "xtask/examples/ends.rs";
/// What was changed on purpose.
const CHANGED: &str = "xtask/src/sim/changed.txt";
/// It finds some of its scenes by itself, so the older version needs today's.
const GATES: &str = "sandboxes/naval/scenarios";

pub fn run(args: Args) -> Outcome {
    let root = absolute(ROOT).and_then(std::fs::canonicalize).map_err(|e| e.to_string())?;
    let work = root.join("out/same");
    let code = work.join("code");
    let (scenarios, left_out) = scenarios(&args, &root)?;
    let commit = check_out(&args.before, &code)?;
    let show = |file: &str| {
        let output = Command::new("git").current_dir(&code).args(["show", &format!("{commit}:{file}")]).output();
        output.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let on_purpose = on_purpose(&show(CHANGED).unwrap_or_default(), &text(&root.join(CHANGED))?)?;
    if let Some(path) = on_purpose.keys().find(|path| !root.join(path).is_file()) {
        return Err(format!("{CHANGED}: there is no scenario `{path}`").into());
    }
    // First of all, so that you see mistakes at once and can go on writing while it plays.
    let ours = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |target| root.join(target));
    let newer = build(&root, &ours)?;
    let kept = keep(&root, &work, &commit, show(ENDS), args.seconds)?;
    let missing: Vec<_> = scenarios.iter().filter(|path| !facts_file(&kept, path).is_file()).cloned().collect();
    println!("{} of {} are kept from an earlier run", scenarios.len() - missing.len(), scenarios.len());
    let play =
        |program: &Path, mode, folder: &Path, which: &[String]| play(program, mode, &root, folder, args.seconds, which);
    if !missing.is_empty() {
        let texts = build_older(&root, &work, &code, show(ENDS).is_some())
            .and_then(|older| Ok([play(&older, "play", &kept, &missing)?, play(&older, "again", &kept, &missing)?]));
        // Only now, because it reads its gates while it plays. Clean, so nobody commits these files by accident.
        start(Command::new("git").current_dir(&code).args(["checkout", "--quiet", "--", "."]))?;
        start(Command::new("git").current_dir(&code).args(["clean", "--quiet", "--force", "-d", "xtask", GATES]))?;
        let texts = texts?;
        for path in &missing {
            let own = |line: &&str| line.split('\t').next() == Some(path);
            let text: String = texts.iter().flat_map(|t| t.lines()).filter(own).map(|l| format!("{l}\n")).collect();
            write(&facts_file(&kept, path), &text)?;
        }
    }
    let before: Result<Vec<_>, _> = scenarios.iter().map(|path| text(&facts_file(&kept, path))).collect();
    let before = read(&before?);
    // The newer one also goes on from what the older one wrote: its recordings and saves have to work in it. Where the
    // older one wrote nothing, it goes on from its own.
    let own = work.join("after");
    let mut after = vec![play(&newer, "play", &own, &scenarios)?];
    let (from_older, from_own) = go_on_from(&scenarios, &before);
    for (folder, which) in [(&kept, from_older), (&own, from_own)] {
        if !which.is_empty() {
            after.push(play(&newer, "again", folder, &which)?);
        }
    }

    let result = compare(&before, &read(&after), &on_purpose);
    result.notes.iter().for_each(|note| println!("{note}"));
    left_out.iter().for_each(|path| println!("LEFT OUT: {path}"));
    println!("{} of {} scenarios end the same", result.same, scenarios.len() + left_out.len());
    if result.problems.is_empty() { Ok(()) } else { Err(result.problems.join("\n  ")) }
}

fn text(file: &Path) -> Result<String, String> {
    std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))
}

fn write(file: &Path, text: &str) -> Outcome {
    std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

fn facts_file(kept: &Path, scenario: &str) -> PathBuf {
    kept.join(scenario.replace(['/', '\\', ':'], "_") + ".facts")
}

/// The folder with what the older version did, so it plays each scenario only once. Its name follows from everything
/// that makes a difference: the code, the scenes and models, how long, and the processor, for this may be another
/// computer than last time.
fn keep(root: &Path, work: &Path, commit: &str, own: Option<String>, seconds: f64) -> Result<PathBuf, String> {
    let mut hasher = DefaultHasher::new();
    own.map_or_else(|| text(&root.join(ENDS)), Ok)?.hash(&mut hasher);
    seconds.to_bits().hash(&mut hasher);
    let processor = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    processor
        .lines()
        .filter(|l| l.starts_with("model name") || l.starts_with("flags"))
        .for_each(|l| l.hash(&mut hasher));
    let mut files = Vec::new();
    for folder in ["scenarios", "sandboxes", "assets", "tools", "xtask", "out"] {
        find(&root.join(folder), work, &mut files)?;
    }
    files.sort();
    for file in files {
        file.hash(&mut hasher);
        std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?.hash(&mut hasher);
    }
    let kept = work.join("before").join(format!("{commit}-{:016x}", hasher.finish()));
    // Those of other commits aren't needed again.
    for old in std::fs::read_dir(work.join("before")).into_iter().flatten().flatten() {
        if !old.file_name().to_string_lossy().starts_with(commit) && old.path().is_dir() {
            std::fs::remove_dir_all(old.path()).map_err(|e| format!("{}: {e}", old.path().display()))?;
        }
    }
    std::fs::create_dir_all(&kept).map_err(|e| format!("{}: {e}", kept.display()))?;
    Ok(kept)
}

/// Every text file the simulation may read, in a folder and those in it. Not those of a second copy of the code.
fn find(folder: &Path, except: &Path, files: &mut Vec<PathBuf>) -> Outcome {
    for entry in std::fs::read_dir(folder).into_iter().flatten() {
        let path = entry.map_err(|e| format!("{}: {e}", folder.display()))?.path();
        if path.is_dir() {
            if path != except && !path.join(".git").exists() {
                find(&path, except, files)?;
            }
        } else if path.extension().is_some_and(|e| e == "ron") {
            files.push(path);
        }
    }
    Ok(())
}

/// Those to play and those left out, seen from the root.
fn scenarios(args: &Args, root: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let all = if args.scenarios.is_empty() {
        let words = ["ls-files", "--cached", "--others", "--exclude-standard", "*.scenario.ron"];
        let list = Command::new("git").current_dir(root).args(words).output().map_err(|e| format!("git: {e}"))?;
        let list = String::from_utf8_lossy(&list.stdout).into_owned();
        list.lines().filter(|path| root.join(path).is_file()).map(str::to_owned).collect()
    } else {
        let mut all = Vec::new();
        for path in &args.scenarios {
            let full = std::fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
            all.push(full.strip_prefix(root).unwrap_or(&full).to_string_lossy().replace('\\', "/"));
        }
        all
    };
    let (left_out, mut play): (Vec<_>, Vec<_>) =
        all.into_iter().partition(|path| args.without.iter().any(|part| path.contains(part)));
    // The largest take longest. Last, they would keep one processor busy and the others waiting.
    play.sort_by_key(|path| std::cmp::Reverse(std::fs::metadata(root.join(path)).map_or(0, |file| file.len())));
    if play.is_empty() { Err("there is nothing to compare".into()) } else { Ok((play, left_out)) }
}

/// Copies a file, or a folder of files.
fn copy(from: &Path, to: &Path, what: &str) -> Outcome {
    let (from, to) = (from.join(what), to.join(what));
    let failed = |e: std::io::Error| format!("{what}: {e}");
    if from.is_file() {
        return std::fs::copy(from, to).map(drop).map_err(failed);
    }
    std::fs::create_dir_all(&to).map_err(failed)?;
    for file in std::fs::read_dir(from).map_err(failed)? {
        let file = file.map_err(failed)?;
        std::fs::copy(file.path(), to.join(file.file_name())).map_err(failed)?;
    }
    Ok(())
}

/// Builds the older version in a folder of its own, so Cargo never takes one for the other.
fn build_older(root: &Path, work: &Path, code: &Path, own: bool) -> Result<PathBuf, String> {
    if !own {
        println!("the older version has no {ENDS} yet, so it gets ours");
        copy(root, code, "xtask/examples")?;
        copy(root, code, "xtask/Cargo.toml")?;
    }
    copy(root, code, GATES)?;
    build(code, &work.join("target"))
}

fn build(code: &Path, target: &Path) -> Result<PathBuf, String> {
    let mut command = cargo(&["build", "--quiet", "--release", "--package", "xtask", "--example", "ends"]);
    start(command.current_dir(code).env("CARGO_TARGET_DIR", target).env_remove("CARGO_BUILD_TARGET"))?;
    Ok(target.join("release/examples").join(format!("ends{}", std::env::consts::EXE_SUFFIX)))
}

/// What the program prints. Both versions read today's scenes, and write into the folder.
fn play(
    program: &Path,
    mode: &str,
    root: &Path,
    folder: &Path,
    seconds: f64,
    scenarios: &[String],
) -> Result<String, String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut command = Command::new(program);
    command.current_dir(root).arg(mode).arg(folder).arg(seconds.to_string()).args(scenarios);
    let output = command.stderr(std::process::Stdio::inherit()).output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!("{} {mode} stopped: {}", program.display(), output.status));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// What the program says instead when it can't play one, or can't go on from what the older version left.
const FAILED: &str = "failed";

/// By scenario, what was measured and the value.
type Facts = BTreeMap<String, BTreeMap<String, String>>;

fn read(texts: &[String]) -> Facts {
    let mut facts = Facts::new();
    for line in texts.iter().flat_map(|text| text.lines()) {
        if let [scenario, what, value] = line.splitn(3, '\t').collect::<Vec<_>>()[..] {
            facts.entry(scenario.to_owned()).or_default().insert(what.to_owned(), value.to_owned());
        }
    }
    facts
}

/// The scenes that the newer version goes on with from what the older one left, and those from its own. Only what the
/// older one couldn't play at all is among the second. If it only couldn't go on itself, the newer one still has to.
fn go_on_from(scenarios: &[String], before: &Facts) -> (Vec<String>, Vec<String>) {
    let unplayed = |path: &&String| before.get(*path).is_some_and(|facts| facts.contains_key(FAILED));
    let (own, older) = scenarios.iter().partition::<Vec<_>, _>(unplayed);
    (older.into_iter().cloned().collect(), own.into_iter().cloned().collect())
}

/// Stands in [`CHANGED`] for a scene that the older version can't play.
const NOT_COMPARED: &str = "not compared";

/// What may differ in a scenario, and why.
struct Reason {
    facts: Vec<String>,
    why: String,
}

/// By scenario: the lines that the older version didn't have.
fn on_purpose(earlier: &str, now: &str) -> Result<BTreeMap<String, Reason>, String> {
    let new = now.lines().filter(|line| !line.starts_with('#') && !earlier.lines().any(|old| old == *line));
    let mut reasons = BTreeMap::new();
    for line in new.filter(|line| !line.trim().is_empty()) {
        let parts = line.split_once(" [").and_then(|(path, rest)| Some((path, rest.split_once("]: ")?)));
        let (path, (facts, why)) =
            parts.ok_or_else(|| format!("{CHANGED}: `{line}` should be `<scenario> [<what differs>]: <why>`"))?;
        let facts = facts.split(',').map(|fact| fact.trim().to_owned()).collect();
        if reasons.insert(path.to_owned(), Reason { facts, why: why.to_owned() }).is_some() {
            return Err(format!("{CHANGED}: {path} has two new lines. Name everything that differs in one"));
        }
    }
    Ok(reasons)
}

#[derive(Default)]
struct Compared {
    same: usize,
    notes: Vec<String>,
    problems: Vec<String>,
}

fn compare(before: &Facts, after: &Facts, on_purpose: &BTreeMap<String, Reason>) -> Compared {
    let mut result = Compared::default();
    let nothing = BTreeMap::new();
    let names: std::collections::BTreeSet<_> = before.keys().chain(after.keys()).collect();
    for scenario in names {
        let facts = |of: &'_ Facts| of.get(scenario).unwrap_or(&nothing).clone();
        let (old, new) = (facts(before), facts(after));
        if let Some((what, why)) = new.iter().find(|(what, _)| what.starts_with(FAILED)) {
            result.problems.push(format!("{scenario} {what}: {why}"));
            continue;
        }
        let reason = on_purpose.get(scenario);
        let excused = |what: &str| reason.is_some_and(|reason| reason.facts.iter().any(|fact| fact == what));
        if let Some((what, why)) = old.iter().find(|(what, _)| what.starts_with(FAILED)) {
            let line = format!("NOT COMPARED: the older version {what} with {scenario}: {why}");
            if excused(NOT_COMPARED) {
                result.notes.push(line)
            } else {
                result.problems.push(line)
            }
            continue;
        }
        let other = |what: &&String| new.get(*what) != old.get(*what);
        let (known, other): (Vec<_>, Vec<_>) =
            old.keys().filter(other).map(String::as_str).partition(|what| excused(what));
        if let Some(reason) = reason.filter(|_| !known.is_empty()) {
            result.notes.push(format!("CHANGED ON PURPOSE: {scenario} ({}): {}", known.join(", "), reason.why));
        }
        if !other.is_empty() || old.is_empty() {
            result.problems.push(format!("{scenario} is different: {}", other.join(", ")));
        } else if known.is_empty() {
            result.same += 1;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(lines: &[&str]) -> Facts {
        read(&[lines.join("\n").replace(' ', "\t")])
    }

    #[test]
    fn any_other_end_is_a_problem() {
        let before = facts(&["a end 1", "a save 2", "b end 1"]);
        let check = |after: &[&str]| compare(&before, &facts(after), &BTreeMap::new());
        let same = check(&["a end 1", "a save 2", "a new 5", "b end 1"]);
        assert!(same.problems.is_empty() && same.same == 2, "{:?}", same.problems);
        assert_eq!(check(&["a end 1", "a save 3", "b end 1"]).problems, ["a is different: save"]);
        assert_eq!(check(&["a end 1", "b end 1"]).problems, ["a is different: save"]);
        assert_eq!(check(&["a end 1", "a save 2"]).problems, ["b is different: end"]);
        assert_eq!(check(&["a end 1", "a save 2", "b failed no"]).problems, ["b failed: no"]);
    }

    #[test]
    fn a_scene_that_wasnt_compared_is_a_problem_unless_a_line_says_so() {
        let reasons = on_purpose("", "a [not compared]: its orders are new").unwrap();
        let (broken, plays) = (facts(&["a failed no"]), facts(&["a end 1"]));
        assert_eq!(compare(&broken, &broken, &reasons).problems.len(), 1);
        assert_eq!(compare(&broken, &plays, &BTreeMap::new()).problems.len(), 1);
        let new = compare(&broken, &plays, &reasons);
        assert!(new.problems.is_empty() && new.same == 0 && new.notes.len() == 1);
        // Nor does such a line excuse any other end.
        assert_eq!(compare(&plays, &facts(&["a end 2"]), &reasons).problems.len(), 1);
    }

    #[test]
    fn only_a_scene_the_older_version_couldnt_play_goes_on_from_our_own_save() {
        let before =
            read(&["a\tend\t1\nb\tfailed\tno\nb\tfailed to go on\tno\nc\tend\t1\nc\tfailed to go on\tno".into()]);
        let scenes = ["a", "b", "c", "d"].map(str::to_owned);
        let (older, own) = go_on_from(&scenes, &before);
        assert_eq!((older.join(" "), own.join(" ")), ("a c d".into(), "b".into()));
    }

    #[test]
    fn a_scene_that_went_on_from_our_own_save_still_needs_its_line_and_has_to_go_on() {
        let reasons = on_purpose("", "a [not compared]: its orders are new").unwrap();
        let before = read(&["a\tfailed\tno\na\tfailed to go on\tno".into()]);
        let goes_on = read(&["a\tend\t1".into(), "a\tgoes on\t1".into()]);
        assert_eq!(compare(&before, &goes_on, &BTreeMap::new()).problems.len(), 1);
        assert!(compare(&before, &goes_on, &reasons).problems.is_empty());
        let stops = read(&["a\tend\t1".into(), "a\tfailed to go on\tno".into()]);
        assert_eq!(compare(&before, &stops, &reasons).problems, ["a failed to go on: no"]);
    }

    #[test]
    fn a_reason_counts_only_once_and_only_for_what_it_names() {
        let line = "a [end, replay]: the wind is right now";
        let before = facts(&["a end 1", "a replay 1", "a save 1", "b end 1"]);
        let after = facts(&["a end 2", "a replay 2", "a save 1", "b end 2"]);
        let new = on_purpose("# x", &format!("# x\n{line}")).unwrap();
        let result = compare(&before, &after, &new);
        assert_eq!((result.problems.len(), result.notes.len(), result.same), (1, 1, 0));
        assert_eq!(compare(&before, &after, &on_purpose(line, line).unwrap()).problems.len(), 2);

        let more = compare(&before, &facts(&["a end 2", "a replay 2", "a save 2", "b end 1"]), &new);
        assert_eq!(more.problems, ["a is different: save"]);
        // An older recording may end differently then, but it still has to play.
        let stops = compare(&before, &facts(&["a end 2", "a failed no", "b end 1"]), &new);
        assert_eq!(stops.problems, ["a failed: no"]);
    }

    #[test]
    fn a_line_has_to_say_what_differs() {
        assert!(on_purpose("", "a: the wind is right now").is_err());
        assert!(on_purpose("", "a [end]: one\na [save]: two").is_err());
        assert!(on_purpose("a: from long ago", "a: from long ago\n\n").unwrap().is_empty());
    }
}
