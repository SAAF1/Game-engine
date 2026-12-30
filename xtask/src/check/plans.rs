//! Keeps the researched ideas from getting lost: each has exactly one row in the plan pages of its set, with a link
//! that opens its full text, and the specs of later milestones link to those pages.

use super::later::is_a_later_spec;
use crate::Outcome;
use std::collections::BTreeMap;
use std::path::Path;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
/// The letter in front of the numbers, the folder of the plan pages, and how many ideas there are.
const SETS: [(char, &str, usize); 2] = [('M', "docs/specs/next-systems", 500), ('W', "docs/specs/world-systems", 500)];
const VIEWS: [&str; 8] = ["First", "Next", "Test", "Later", "Same", "Doubt", "Built", "Dropped"];

pub fn check() -> Outcome {
    let root = Path::new(ROOT);
    let read = |name: &str| std::fs::read_to_string(root.join(name)).map_err(|error| format!("{name}: {error}"));
    let mut problems = Vec::new();
    for (letter, pages, ideas) in SETS {
        let mut rows = String::new();
        for name in files(pages)? {
            rows += &read(&name)?;
        }
        problems.extend(self::problems(letter, &rows, ideas, |link| {
            // Links start from the folder of the pages.
            std::fs::read_to_string(root.join(pages).join(link)).unwrap_or_default()
        }));
        let folder = pages.rsplit('/').next().unwrap_or_default();
        for name in files("docs/specs")?.iter().filter(|name| is_a_later_spec(name)) {
            if !read(name)?.contains(&format!("{folder}/")) {
                problems.push(format!(
                    "{name} must link to {pages}/README.md and keep together what it says belongs together"
                ));
            }
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

fn files(folder: &str) -> Result<Vec<String>, String> {
    let mut names: Vec<String> = std::fs::read_dir(Path::new(ROOT).join(folder))
        .map_err(|error| format!("{folder}: {error}"))?
        .flatten()
        .map(|file| format!("{folder}/{}", file.file_name().to_string_lossy()))
        .filter(|name| name.ends_with(".md"))
        .collect();
    names.sort();
    Ok(names)
}

/// A row looks like `| [M001](file.md#m001--title) | what | view | shares | note |`.
fn problems(letter: char, rows: &str, ideas: usize, read: impl Fn(&str) -> String) -> Vec<String> {
    let start = format!("| [{letter}");
    let mut problems = Vec::new();
    let mut seen: BTreeMap<String, usize> = (1..=ideas).map(|n| (format!("{letter}{n:03}"), 0)).collect();
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for row in rows.lines().filter_map(|line| line.strip_prefix(&start)) {
        let Some((id, (link, rest))) = row
            .split_once("](")
            .and_then(|(number, rest)| Some((format!("{letter}{number}"), rest.split_once(") |")?)))
        else {
            problems.push(format!("can't read this row: {start}{row}"));
            continue;
        };
        match seen.get_mut(&id) {
            Some(count) => *count += 1,
            None => problems.push(format!("{id} isn't one of the {ideas} ideas")),
        }
        let view = rest.split('|').nth(1).unwrap_or_default().trim();
        if !VIEWS.contains(&view) {
            problems.push(format!("{id}: \"{view}\" is no view. Use one of {}", VIEWS.join(", ")));
        }
        let (file, place) = link.split_once('#').unwrap_or((link, ""));
        let text = texts.entry(file.to_owned()).or_insert_with(|| read(file));
        match text
            .lines()
            .find_map(|line| line.strip_prefix("### ").filter(|title| title.starts_with(&format!("{id} "))))
        {
            None => problems.push(format!("{id}: its full text isn't in {file}")),
            Some(title) if anchor(title) != place => {
                problems.push(format!("{id}: the link should end in #{}", anchor(title)));
            }
            Some(_) => {}
        }
    }
    for (id, count) in seen.iter().filter(|(_, count)| **count != 1) {
        problems
            .push(format!("{id} has {count} rows in the plan pages, not one. Mark an idea Dropped, don't delete it"));
    }
    problems
}

/// The name GitHub gives a heading, for links to it.
fn anchor(title: &str) -> String {
    let kept = |c: &char| c.is_alphabetic() || c.is_ascii_digit() || matches!(c, ' ' | '-' | '_');
    title.to_lowercase().chars().filter(kept).map(|c| if c == ' ' { '-' } else { c }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "| Idea |\n| [M001](a.md#m001--x) | Fly | First | wind | - |\n| [M002](a.md#m002--y) | Swim | Dropped | - | Sank |\n";

    fn text(_: &str) -> String {
        "### M001 — x\n### M002 — y\n".into()
    }

    #[test]
    fn every_idea_once_is_fine() {
        assert!(problems('M', GOOD, 2, text).is_empty());
    }

    #[test]
    fn a_lost_a_doubled_and_a_misfiled_idea_are_found() {
        assert_eq!(problems('M', GOOD, 3, |_| text("") + "### M003 — z").len(), 1);
        assert_eq!(problems('M', &format!("{GOOD}{GOOD}"), 2, text).len(), 2);
        assert_eq!(problems('M', GOOD, 2, |_| "### M001 — x".into()).len(), 1);
        assert_eq!(problems('M', &GOOD.replace("First", "Maybe"), 2, text).len(), 1);
        assert_eq!(problems('M', GOOD, 1, text).len(), 1);
    }

    #[test]
    fn a_link_that_opens_the_wrong_place_is_found() {
        assert_eq!(problems('M', &GOOD.replace("m001--x", "m001--z"), 2, text).len(), 1);
        assert_eq!(anchor("W026 \u{2014} Chunks (`16³` Bricks) & Caves"), "w026--chunks-16-bricks--caves");
    }
}
