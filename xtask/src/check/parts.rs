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

/// Tests that are given away even if no table below has them, with the seconds each then counts for: those that draw
/// without a graphics card. The numbers are what such a test takes on average.
const DRAWN: [(&str, u32); 2] = [("water::tests::", 46), ("cinema::tests::", 4)];

/// Every other test that is given away, and the measured seconds, on GitHub's Linux machines. Old numbers only make the
/// split less even. A slow test that is neither here nor in `DRAWN` runs on the first machine: add it when that one
/// takes longest.
#[rustfmt::skip]
const LINUX: &[(&str, u32)] = &[
    ("water::tests::wind::open_water_in_a_storm_is_right", 220),
    ("water::tests::wind::open_water_in_a_high_storm_is_right", 216),
    ("water::tests::wind::open_water_in_a_wind_is_right_through_every_lens", 206),
    ("water::tests::wind::water_beside_a_hull_is_exact_in_a_wind", 198),
    ("water::tests::water_beside_a_hull_is_exact_at_any_distance", 158),
    ("water::tests::patches_leave_no_gaps", 119),
    ("water::tests::wind::drawn_height_matches_in_other_winds", 111),
    ("water::tests::wind::water_holds_still_in_a_wind", 105),
    ("water::tests::motion_vectors_follow_the_water", 95),
    ("water::tests::shore::no_wall_of_water_stands_on_the_beach", 79),
    ("water::tests::wind::far_water_and_waterlines_are_right_in_a_wind", 76),
    ("water::tests::wind::foam_of_three_ages_is_as_white_as_measured", 71),
    ("water::tests::wind::drawn_height_matches_the_simulated_height_in_a_wind", 70),
    ("water::tests::shore::deep_water_at_a_shore_is_the_simulated_water", 60),
    ("water::tests::wind::waves_can_stand_still_after_any_other_way_to_draw_them", 57),
    ("water::tests::open_water_is_right_to_a_pixel_through_a_spyglass", 52),
    ("water::tests::water_near_the_horizon_is_right_from_low_down", 51),
    ("painted::tests::more_cover_hides_more_sky", 46),
    ("water::tests::a_spyglass_shows_the_first_water_it_meets", 44),
    ("water::tests::shore::waves_curl_over_near_the_camera_without_holes", 39),
    ("water::tests::wind::a_light_wind_ruffles_the_water", 39),
    ("water::tests::shore::foam_on_the_beach_has_a_white_edge_and_clear_gaps", 38),
    ("water::tests::shore::no_line_is_drawn_along_the_waters_edge", 37),
    ("water::tests::shore::ground_that_the_water_just_left_mirrors_the_sky_in_patches", 34),
    ("water::tests::a_curved_listing_hull_is_cut_out_exactly", 33),
    ("water::tests::shore::no_ground_shows_between_a_ship_and_breaking_waves", 31),
    ("water::tests::shore::a_rising_wave_is_light_and_green_at_its_top", 30),
    ("water::tests::shore::the_beach_is_wet_as_far_as_the_waves_came", 30),
    ("water::tests::an_eye_exactly_on_the_water_still_sees", 29),
    ("water::tests::the_mirror_is_no_second_camera", 27),
    ("water::tests::deck_water::water_on_deck_is_drawn_and_a_dry_deck_is_not", 26),
    ("water::tests::wind::the_sea_seen_from_below_is_the_same_on_the_mesh", 25),
    ("water::tests::wind::a_rolled_camera_that_looks_steeply_down_sees_true_water", 24),
    ("water::tests::water_holds_still_while_the_camera_moves", 23),
    ("water::tests::wind::no_crest_is_skipped_in_a_wind", 22),
    ("water::tests::deck_film::a_wet_deck_behind_something_can_be_drawn", 18),
    ("water::tests::open_water_is_right_to_a_pixel_through_a_normal_lens", 18),
    ("cinema::tests::glass_nearby_has_no_haze_whatever_is_behind_it", 15),
    ("water::tests::overlapping_parts_stay_dry", 14),
    ("water::tests::a_ship_behind_another_is_mirrored_whole", 13),
    ("water::tests::drawn_height_matches_the_simulated_height", 13),
    ("water::tests::no_water_inside_a_moving_hull", 13),
    ("water::tests::the_mirror_shows_textures", 13),
    ("cinema::tests::drops_ring_and_burst_on_a_wet_floor", 12),
    ("cinema::tests::far_rain_does_not_cut_ropes", 12),
    ("knocked_1", 12),
    ("knocked_2", 12),
    ("leaned_on_1", 12),
    ("leaned_on_2", 12),
    ("leaned_on_3", 12),
    ("leaned_on_4", 12),
    ("people", 12),
    ("volley", 12),
    ("water::tests::a_bow_wave_stays_outside", 12),
    ("water::tests::a_far_ships_waterline_is_right_through_a_spyglass", 12),
    ("water::tests::only_water_in_front_of_a_ship_mirrors_her", 12),
    ("waves_1", 12),
    ("waves_2", 12),
    ("waves_3", 12),
    ("waves_4", 12),
    ("water::tests::an_eye_under_water_is_noticed_after_the_rain_too", 11),
    ("water::tests::far_water_is_right_to_about_a_pixel", 11),
    ("water::tests::marks::marks_about_to_be_left_out_have_faded", 11),
    ("water::tests::no_water_shows_through_an_open_hatch", 10),
    ("cinema::tests::a_wet_floor_mirrors_what_stands_on_it", 7),
    ("water::kept::tests::every_point_finds_its_water_for_little_work", 7),
    ("cinema::tests::a_picture_built_up_from_smaller_ones_is_the_same", 6),
    ("cinema::tests::a_broken_pixel_does_not_spread", 5),
    ("cinema::tests::a_place_made_wet_is_dark_and_the_rest_stays_dry", 5),
    ("cinema::tests::haze_left_out_where_nobody_sees_it_changes_nothing", 5),
    ("cinema::tests::low_clouds_hang_over_the_horizon_only", 4),
    ("water::tests::a_sea_close_to_folding_keeps_the_mesh_through_a_spyglass", 0),
    ("water::tests::a_wake_stays_when_its_ship_is_out_of_view", 0),
    ("water::tests::foam_streaks_follow_the_wind_and_repeat_with_the_noise", 0),
    ("water::tests::motion_starts_from_the_same_waves", 0),
    ("water::tests::open_water_is_right_to_a_pixel_through_every_lens", 0),
    ("water::tests::ships_in_view_come_first", 0),
    ("water::tests::water_beside_a_hull_is_exact_in_every_sea", 0),
    ("water::tests::wind::open_water_in_a_wind_is_right_100_km_out", 0),
    ("water::tests::wind::open_water_in_other_winds", 0),
    ("water::tests::wind::open_water_in_the_rough_test_sea", 0),
];
/// The same on GitHub's Windows machines, which draw nothing.
#[rustfmt::skip]
const WINDOWS: &[(&str, u32)] = &[
    ("painted::tests::more_cover_hides_more_sky", 44),
    ("landings_stop_at_the_surface", 35),
    ("walking_neither_catches_nor_hops", 35),
    ("walking_off_an_edge_never_snaps_back_up", 35),
    ("knocked_1", 31),
    ("knocked_2", 31),
    ("leaned_on_1", 31),
    ("leaned_on_2", 31),
    ("leaned_on_3", 31),
    ("leaned_on_4", 31),
    ("people", 31),
    ("volley", 31),
    ("waves_1", 31),
    ("waves_2", 31),
    ("waves_3", 31),
    ("waves_4", 31),
];
/// Pictures of water that take at least this many seconds are left out when a change doesn't draw water.
const SLOW_WATER: u32 = 20;
/// What the first machine does besides the tests that can be given away: lint and all other tests.
const FIRST_SECONDS: u32 = if cfg!(windows) { 650 } else { 240 };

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
    /// The slow pictures of water that no machine had to run, because the change doesn't draw water. Sorted.
    skipped: Vec<String>,
    /// How many the test programs say they ran.
    ran: usize,
    /// How many they skipped because of `#[ignore]`. `--list` names these too.
    ignored: usize,
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../out/parts")
}

/// Runs one part of what `cargo <test>` would run.
pub fn run(test: &[&str], part: Part, few_water: bool) -> Outcome {
    let mut listed = Vec::new();
    let list = [test, &["--", "--list", "--format", "terse"]].concat();
    read_lines(&list, |line| listed.extend(line.strip_suffix(": test").map(str::to_owned)))?;
    listed.sort();
    let (mut shares, skipped) = split(&listed, part.of, few_water);
    let given = shares.swap_remove(part.number - 1);
    println!("part {} of {}: {} of {} tests", part.number, part.of, given.len(), listed.len());
    for name in &skipped {
        println!("LEFT OUT, slow and not needed before merging: {name}");
    }

    let mut command = [test, &["--", "--exact"]].concat();
    if part.is_first() {
        // Skips what the others have, so that whatever nobody has is run here.
        // After `swap_remove` the first share is gone and only the others are left.
        for name in shares.iter().flatten().chain(&skipped) {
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

    let report = Report { number: part.number, of: part.of, listed, given, skipped, ran, ignored };
    report.check()?;
    let file = folder().join(format!("{}.json", part.number));
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(folder())
        .and_then(|()| std::fs::write(&file, text))
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// Compares the reports of all machines, one JSON file each, with the list of tests. Fails if slow water was left out
/// and nobody said it may be.
pub fn joined(folder: &Path, few_water: bool) -> Outcome {
    let problem = |e: std::io::Error| format!("{}: {e}", folder.display());
    let mut reports = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(problem)? {
        let text = std::fs::read_to_string(entry.map_err(problem)?.path()).map_err(problem)?;
        reports.push(serde_json::from_str(&text).map_err(|e| format!("{}: {e}", folder.display()))?);
    }
    println!("{}", compare(reports, few_water)?);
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

/// Fails unless every listed test ran on exactly one machine, or was left out by all where that is allowed.
fn compare(mut reports: Vec<Report>, few_water: bool) -> Result<String, String> {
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
        if report.skipped != first.skipped {
            return Err(format!("parts 1 and {} left out different tests", report.number));
        }
    }
    if !few_water && !first.skipped.is_empty() {
        return Err(format!("nobody said that these may be left out:\n{}", first.skipped.join("\n")));
    }
    if let Some(name) = first.skipped.iter().find(|name| !slow_water(name)) {
        return Err(format!("{name} was left out, but it isn't a slow picture of water"));
    }
    // Two programs can have a test with the same name, so this counts instead of only looking for names.
    let mut open: HashMap<&str, i64> = HashMap::new();
    for name in &first.listed {
        *open.entry(name).or_default() += 1;
    }
    for name in reports.iter().flat_map(|report| &report.given).chain(&first.skipped) {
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
    let skipped = match first.skipped.len() {
        0 => String::new(),
        some => format!(" + {some} slow pictures of water left out"),
    };
    Ok(format!("{ran} ran, {ignored} ignored: {shares}{skipped} = {all} tests, all that --list names"))
}

fn slow_water(name: &str) -> bool {
    name.starts_with("water::tests::") && seconds(name).is_some_and(|seconds| seconds >= SLOW_WATER)
}

/// The tests of each part, and those left out. The slowest are given out first, each to the part with the least to do.
fn split(listed: &[String], parts: usize, few_water: bool) -> (Vec<Vec<String>>, Vec<String>) {
    let mut times: HashMap<&str, usize> = HashMap::new();
    for name in listed {
        *times.entry(name).or_default() += 1;
    }
    let (mut movable, mut rest, mut skipped) = (Vec::new(), Vec::new(), Vec::new());
    for name in listed {
        match seconds(name) {
            Some(_) if few_water && slow_water(name) && times[name.as_str()] == 1 => skipped.push(name.clone()),
            // A name that two programs use can't be given away: the filter would pick both.
            Some(seconds) if times[name.as_str()] == 1 => movable.push((seconds, name.clone())),
            _ => rest.push(name.clone()),
        }
    }
    movable.sort_by_key(|(seconds, name)| (std::cmp::Reverse(*seconds), name.clone()));

    let mut shares = vec![(0, Vec::new()); parts];
    shares[0] = (FIRST_SECONDS, rest);
    for (seconds, name) in movable {
        // Tests that take no time go where the fewest are, so that no part is left without any.
        let (load, share) =
            shares.iter_mut().min_by_key(|(load, share)| (*load, share.len())).expect("at least one part");
        *load += seconds;
        share.push(name);
    }
    (shares.into_iter().map(|(_, share)| share).collect(), skipped)
}

/// How long a test takes on this system, or nothing if it stays on the first machine.
fn seconds(name: &str) -> Option<u32> {
    let known = if cfg!(windows) { WINDOWS } else { LINUX };
    let drawn = || DRAWN.iter().find(|(start, _)| name.starts_with(start));
    let unknown = || drawn().map(|(_, seconds)| if cfg!(windows) { 0 } else { *seconds });
    known.iter().find(|(known, _)| *known == name).map(|(_, seconds)| *seconds).or_else(unknown)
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
        let mut names: Vec<_> = (0..20).map(|n| format!("water::tests::t{n}")).collect();
        names.extend(["a", "same", "same", "water::tests::twice", "water::tests::twice"].map(String::from));
        names.sort();
        names
    }

    fn reports(parts: usize) -> Vec<Report> {
        reports_of(parts, false)
    }

    fn reports_of(parts: usize, few_water: bool) -> Vec<Report> {
        let (shares, skipped) = split(&listed(), parts, few_water);
        shares
            .into_iter()
            .enumerate()
            .map(|(i, given)| Report {
                number: i + 1,
                of: parts,
                listed: listed(),
                ran: given.len(),
                ignored: 0,
                skipped: skipped.clone(),
                given,
            })
            .collect()
    }

    #[test]
    fn every_test_runs_once_however_many_parts() {
        for parts in 1..=5 {
            compare(reports(parts), false).unwrap();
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
        assert_eq!(compare(lost, false).unwrap_err(), format!("{name}: no part ran it"));
    }

    #[test]
    fn a_test_that_runs_twice_is_named() {
        let mut twice = reports(3);
        let name = twice[1].given[0].clone();
        twice[2].given.push(name.clone());
        twice[2].ran += 1;
        assert_eq!(compare(twice, false).unwrap_err(), format!("{name}: ran more than once"));
    }

    #[test]
    fn missing_parts_and_wrong_counts_fail() {
        let mut missing = reports(3);
        missing.pop();
        assert!(compare(missing, false).unwrap_err().contains("expected parts 1 to 3"));

        let mut fewer = reports(3);
        fewer[0].ran -= 1;
        assert!(compare(fewer, false).unwrap_err().contains("part 1 had to run"));

        let mut other_list = reports(3);
        other_list[2].listed.push("new".into());
        assert!(compare(other_list, false).unwrap_err().contains("same list"));
        assert!(compare(Vec::new(), false).is_err());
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
        assert!(compare(some, false).unwrap().starts_with("23 ran, 2 ignored: "));
    }

    /// Windows draws nothing, so its tests take no time and none is left out.
    #[test]
    #[cfg(not(windows))]
    fn slow_water_is_left_out_only_where_that_is_allowed() {
        for parts in 1..=3 {
            let few = reports_of(parts, true);
            assert_eq!(few[0].skipped.len(), 20);
            assert!(compare(few.clone(), false).unwrap_err().starts_with("nobody said"));
            assert!(compare(few, true).unwrap().contains(" + 20 slow pictures of water left out = 25 tests"));
        }
        let mut other = reports_of(2, true);
        other.iter_mut().for_each(|report| report.skipped.push("a".into()));
        assert!(compare(other, true).unwrap_err().contains("a was left out, but"));
        let mut differ = reports_of(2, true);
        differ[1].skipped.pop();
        assert!(compare(differ, true).unwrap_err().contains("left out different tests"));
    }

    #[test]
    fn parts_are_written_as_two_numbers() {
        assert_eq!("2/3".parse(), Ok(Part { number: 2, of: 3 }));
        for wrong in ["0/3", "4/3", "2", "a/3", "0/0"] {
            assert!(wrong.parse::<Part>().is_err(), "{wrong}");
        }
    }
}
