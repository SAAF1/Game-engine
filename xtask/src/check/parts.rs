//! Splits the tests over several machines and proves that none got lost.
//!
//! Every machine asks all test programs for their list and works out the same split. The first one runs everything
//! that wasn't given to another, so a new test always runs somewhere. Each writes down what it was given and how many
//! tests really ran, and `joined` compares that with the list.

use crate::{Outcome, cargo};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Only these are given away: the water, drawn without a graphics card, one test at a time.
const MOVABLE: &str = "water::tests::";

/// Seconds on GitHub's Linux machines. Old numbers only make the split less even.
const SECONDS: [(&str, u32); 24] = [
    ("water_beside_a_hull_is_exact_at_any_distance", 606),
    ("patches_leave_no_gaps", 244),
    ("open_water_is_right_to_a_pixel_through_a_spyglass", 222),
    ("overlapping_parts_stay_dry", 124),
    ("water_near_the_horizon_is_right_from_low_down", 111),
    ("a_spyglass_shows_the_first_water_it_meets", 67),
    ("water_holds_still_while_the_camera_moves", 66),
    ("a_curved_listing_hull_is_cut_out_exactly", 59),
    ("open_water_is_right_to_a_pixel_through_a_normal_lens", 33),
    ("no_water_inside_a_moving_hull", 28),
    ("the_mirror_is_no_second_camera", 26),
    ("a_ship_behind_another_is_mirrored_whole", 22),
    ("only_water_in_front_of_a_ship_mirrors_her", 22),
    ("a_far_ships_waterline_is_right_through_a_spyglass", 16),
    ("far_water_is_right_to_about_a_pixel", 16),
    ("the_mirror_shows_textures", 15),
    ("a_bow_wave_stays_outside", 14),
    ("no_water_shows_through_an_open_hatch", 14),
    ("drawn_height_matches_the_simulated_height", 13),
    ("a_wake_stays_when_its_ship_is_out_of_view", 0),
    ("motion_starts_from_the_same_waves", 0),
    ("open_water_is_right_to_a_pixel_through_every_lens", 0),
    ("ships_in_view_come_first", 0),
    ("water_beside_a_hull_is_exact_in_every_sea", 0),
];
/// For tests that aren't in the list above.
const UNKNOWN_SECONDS: u32 = 60;
/// What the first machine does besides these tests: lint, all other tests, pictures, the separate project.
const FIRST_SECONDS: u32 = 420;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    number: usize,
    of: usize,
}

impl Part {
    pub fn is_first(self) -> bool {
        self.number == 1
    }
}

impl std::str::FromStr for Part {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let (number, of) = text.split_once('/').ok_or("write it like 2/3")?;
        let read = |text: &str| text.parse::<usize>().map_err(|e| format!("{text}: {e}"));
        let part = Part { number: read(number)?, of: read(of)? };
        if (1..=part.of).contains(&part.number) { Ok(part) } else { Err("there is no such part".into()) }
    }
}

/// What one machine did.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Report {
    number: usize,
    of: usize,
    /// Every test there is, sorted.
    listed: Vec<String>,
    /// The ones this machine had to run.
    given: Vec<String>,
    /// How many the test programs say they ran.
    ran: usize,
    /// How many they skipped because of `#[ignore]`. `--list` names these too.
    ignored: usize,
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../out/parts")
}

/// Runs one part of what `cargo <test>` would run.
pub fn run(test: &[&str], part: Part) -> Outcome {
    let mut listed = Vec::new();
    let list = [test, &["--", "--list", "--format", "terse"]].concat();
    read_lines(&list, |line| listed.extend(line.strip_suffix(": test").map(str::to_owned)))?;
    listed.sort();
    let mut shares = split(&listed, part.of);
    let given = shares.swap_remove(part.number - 1);
    println!("part {} of {}: {} of {} tests", part.number, part.of, given.len(), listed.len());

    let mut command = [test, &["--", "--exact"]].concat();
    if part.is_first() {
        // Skips what the others have, so that whatever nobody has is run here.
        // After `swap_remove` the first share is gone and only the others are left.
        for name in shares.iter().flatten() {
            command.extend(["--skip", name.as_str()]);
        }
    } else if given.is_empty() {
        return Err("nothing to run: without a name every test would run. Use fewer parts".into());
    } else {
        command.extend(given.iter().map(String::as_str));
    }
    let (mut ran, mut ignored) = (0, 0);
    read_lines(&command, |line| {
        println!("{line}");
        ran += count(line, &["passed", "failed"]);
        ignored += count(line, &["ignored"]);
    })?;

    let report = Report { number: part.number, of: part.of, listed, given, ran, ignored };
    report.check()?;
    let file = folder().join(format!("{}.json", part.number));
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(folder())
        .and_then(|()| std::fs::write(&file, text))
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// Compares the reports of all machines, one JSON file each, with the list of tests.
pub fn joined(folder: &Path) -> Outcome {
    let problem = |e: std::io::Error| format!("{}: {e}", folder.display());
    let mut reports = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(problem)? {
        let text = std::fs::read_to_string(entry.map_err(problem)?.path()).map_err(problem)?;
        reports.push(serde_json::from_str(&text).map_err(|e| format!("{}: {e}", folder.display()))?);
    }
    println!("{}", compare(reports)?);
    Ok(())
}

impl Report {
    fn check(&self) -> Outcome {
        let Report { number, given, ran, ignored, .. } = self;
        if ran + ignored == given.len() {
            return Ok(());
        }
        Err(format!("part {number} had to run {} tests, but {ran} ran and {ignored} are ignored", given.len()))
    }
}

/// Fails unless every listed test ran on exactly one machine.
fn compare(mut reports: Vec<Report>) -> Result<String, String> {
    reports.sort_by_key(|report| report.number);
    let first = reports.first().ok_or("no part has reported")?;
    let numbers: Vec<_> = reports.iter().map(|report| report.number).collect();
    if numbers != (1..=first.of).collect::<Vec<_>>() || reports.iter().any(|report| report.of != first.of) {
        return Err(format!("expected parts 1 to {}, got {numbers:?}", first.of));
    }
    if first.listed.is_empty() {
        return Err("the list of tests is empty".into());
    }
    for report in &reports {
        report.check()?;
        if report.listed != first.listed {
            return Err(format!("parts 1 and {} don't have the same list of tests", report.number));
        }
    }
    // Two programs can have a test with the same name, so this counts instead of only looking for names.
    let mut open: HashMap<&str, i64> = HashMap::new();
    for name in &first.listed {
        *open.entry(name).or_default() += 1;
    }
    for name in reports.iter().flat_map(|report| &report.given) {
        *open.entry(name).or_default() -= 1;
    }
    let mut wrong: Vec<_> = open
        .into_iter()
        .filter(|&(_, left)| left != 0)
        .map(|(name, left)| format!("{name}: {}", if left > 0 { "no part ran it" } else { "ran more than once" }))
        .collect();
    wrong.sort();
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    let shares: Vec<_> = reports.iter().map(|report| report.given.len().to_string()).collect();
    let ran: usize = reports.iter().map(|report| report.ran).sum();
    let ignored: usize = reports.iter().map(|report| report.ignored).sum();
    let (all, shares) = (first.listed.len(), shares.join(" + "));
    Ok(format!("{ran} ran, {ignored} ignored: {shares} = {all} tests, all that --list names"))
}

/// The tests of each part. The slowest are given out first, each to the part with the least to do.
fn split(listed: &[String], parts: usize) -> Vec<Vec<String>> {
    let mut times: HashMap<&str, usize> = HashMap::new();
    for name in listed {
        *times.entry(name).or_default() += 1;
    }
    // A name that two programs use can't be given away: the filter would pick both.
    let (mut movable, rest): (Vec<_>, Vec<_>) =
        listed.iter().cloned().partition(|name| name.starts_with(MOVABLE) && times[name.as_str()] == 1);
    movable.sort_by_key(|name| (std::cmp::Reverse(seconds(name)), name.clone()));

    let mut shares = vec![(0, Vec::new()); parts];
    shares[0] = (FIRST_SECONDS, rest);
    for name in movable {
        let (load, share) = shares.iter_mut().min_by_key(|(load, _)| *load).expect("at least one part");
        *load += seconds(&name);
        share.push(name);
    }
    shares.into_iter().map(|(_, share)| share).collect()
}

fn seconds(name: &str) -> u32 {
    let short = name.strip_prefix(MOVABLE).unwrap_or(name);
    SECONDS.iter().find(|(known, _)| *known == short).map_or(UNKNOWN_SECONDS, |(_, seconds)| *seconds)
}

/// How many tests of these kinds are in a line such as `test result: ok. 5 passed; 0 failed; 1 ignored; ...`.
fn count(line: &str, kinds: &[&str]) -> usize {
    let Some((_, result)) = line.split_once("test result: ") else { return 0 };
    result
        .split(';')
        .filter_map(|piece| {
            let mut words = piece.split_whitespace().rev();
            let kind = words.next()?;
            let number = words.next()?.parse::<usize>().ok()?;
            kinds.contains(&kind).then_some(number)
        })
        .sum()
}

/// Runs Cargo and hands over each line it prints.
fn read_lines(args: &[&str], mut each: impl FnMut(&str)) -> Outcome {
    let failed = |e: std::io::Error| format!("cargo {}: {e}", args[0]);
    let mut child = cargo(args).stdout(Stdio::piped()).spawn().map_err(failed)?;
    let mut output = BufReader::new(child.stdout.take().expect("piped above"));
    let mut line = Vec::new();
    while output.read_until(b'\n', &mut line).map_err(failed)? > 0 {
        each(String::from_utf8_lossy(&line).trim_end());
        line.clear();
    }
    let status = child.wait().map_err(failed)?;
    if status.success() { Ok(()) } else { Err(format!("{status}\n  run it again with: cargo {}", args.join(" "))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 20 water tests, some others, and a name that two programs share.
    fn listed() -> Vec<String> {
        let mut names: Vec<_> = (0..20).map(|n| format!("{MOVABLE}t{n}")).collect();
        names.extend(["a", "same", "same", "water::tests::twice", "water::tests::twice"].map(String::from));
        names.sort();
        names
    }

    fn reports(parts: usize) -> Vec<Report> {
        let shares = split(&listed(), parts).into_iter().enumerate();
        shares
            .map(|(i, given)| Report {
                number: i + 1,
                of: parts,
                listed: listed(),
                ran: given.len(),
                ignored: 0,
                given,
            })
            .collect()
    }

    #[test]
    fn every_test_runs_once_however_many_parts() {
        for parts in 1..=5 {
            compare(reports(parts)).unwrap();
        }
        assert!(reports(3).iter().all(|report| !report.given.is_empty()));
    }

    #[test]
    fn names_that_two_programs_share_stay_in_the_first_part() {
        let first = &reports(3)[0].given;
        assert_eq!(first.iter().filter(|name| name.ends_with("twice") || *name == "same").count(), 4);
    }

    #[test]
    fn a_lost_test_is_named() {
        let mut lost = reports(3);
        let name = lost[1].given.pop().unwrap();
        lost[1].ran -= 1;
        assert_eq!(compare(lost).unwrap_err(), format!("{name}: no part ran it"));
    }

    #[test]
    fn a_test_that_runs_twice_is_named() {
        let mut twice = reports(3);
        let name = twice[1].given[0].clone();
        twice[2].given.push(name.clone());
        twice[2].ran += 1;
        assert_eq!(compare(twice).unwrap_err(), format!("{name}: ran more than once"));
    }

    #[test]
    fn missing_parts_and_wrong_counts_fail() {
        let mut missing = reports(3);
        missing.pop();
        assert!(compare(missing).unwrap_err().contains("expected parts 1 to 3"));

        let mut fewer = reports(3);
        fewer[0].ran -= 1;
        assert!(compare(fewer).unwrap_err().contains("part 1 had to run"));

        let mut other_list = reports(3);
        other_list[2].listed.push("new".into());
        assert!(compare(other_list).unwrap_err().contains("same list"));
        assert!(compare(Vec::new()).is_err());
    }

    #[test]
    fn counts_come_from_the_result_line() {
        let line = "test result: ok. 102 passed; 0 failed; 2 ignored; 0 measured; 7 filtered out; finished in 1.2s";
        assert_eq!(count(line, &["passed", "failed"]), 102);
        assert_eq!(count(line, &["ignored"]), 2);
        assert_eq!(count("test a ... ok", &["passed"]), 0);
    }

    #[test]
    fn ignored_tests_are_counted_apart() {
        let mut some = reports(3);
        some[1].ran -= 2;
        some[1].ignored += 2;
        assert!(compare(some).unwrap().starts_with("23 ran, 2 ignored: "));
    }

    #[test]
    fn parts_are_written_as_two_numbers() {
        assert_eq!("2/3".parse(), Ok(Part { number: 2, of: 3 }));
        for wrong in ["0/3", "4/3", "2", "a/3", "0/0"] {
            assert!(wrong.parse::<Part>().is_err(), "{wrong}");
        }
    }
}
