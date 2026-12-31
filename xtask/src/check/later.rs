//! Reminds whoever changes a file of the wishes in `docs/LATER.md` that depend on it. Nobody rereads old notes, so
//! the notes have to come by themselves. The same for the proposals in `docs/SAVINGS.md`. Fails when a reminder has lost its way: a file that moved, or a missing link.

use crate::Outcome;
use std::path::Path;
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const PAGE: &str = "LATER.md";
const SAVINGS: &str = "SAVINGS.md";

#[derive(Debug, Default, PartialEq)]
struct Wish {
    title: String,
    /// Files, or folders ending in `/`, that exist.
    touches: Vec<String>,
    /// Beginnings of names that don't exist yet.
    will_touch: Vec<String>,
}

pub fn check() -> Outcome {
    let root = Path::new(ROOT);
    let read = |name: &str| std::fs::read_to_string(root.join(name)).unwrap_or_default();
    let later = wishes(PAGE, &read("docs/LATER.md"))?;
    let savings = wishes(SAVINGS, &read("docs/SAVINGS.md"))?;
    let specs: Vec<String> = std::fs::read_dir(root.join("docs/specs"))
        .map_err(|error| format!("docs/specs: {error}"))?
        .flatten()
        .map(|file| format!("docs/specs/{}", file.file_name().to_string_lossy()))
        .collect();
    let exists = |name: &str| root.join(name).exists();
    let mut problems = problems_on(PAGE, &later, &specs, exists, read);
    problems.extend(problems_on(SAVINGS, &savings, &[], exists, read));
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

/// Comes last, where it is read.
pub fn remind() {
    let read = |name: &str| {
        let page = std::fs::read_to_string(Path::new(ROOT).join("docs").join(name)).unwrap_or_default();
        wishes(name, &page).unwrap_or_default()
    };
    match changed() {
        Some(changed) => {
            for (title, file) in reminders(&read(PAGE), &changed) {
                println!("READ docs/{PAGE}, \"{title}\": you changed {file}. Don't build it, keep it possible");
            }
            if let Some(line) = proposals(&read(SAVINGS), &changed) {
                println!("{line}");
            }
        }
        None => println!("no origin/main here, so no reminders from docs/{PAGE}"),
    }
}

fn wishes(name: &str, page: &str) -> Result<Vec<Wish>, String> {
    let names = |list: &str| list.split('`').skip(1).step_by(2).map(str::to_owned).collect();
    let mut all: Vec<Wish> = Vec::new();
    for line in page.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            all.push(Wish { title: title.trim().to_owned(), ..Default::default() });
        } else if let Some(wish) = all.last_mut() {
            if let Some(list) = line.strip_prefix("Touches:") {
                wish.touches = names(list);
            } else if let Some(list) = line.strip_prefix("Will touch:") {
                wish.will_touch = names(list);
            }
        }
    }
    if all.is_empty() {
        return Err(format!("docs/{name} is missing or has no sections"));
    }
    match all.iter().find(|wish| wish.touches.is_empty() && wish.will_touch.is_empty()) {
        Some(wish) => Err(format!("docs/{name}: \"{}\" names no files, so nobody would be reminded of it", wish.title)),
        None => Ok(all),
    }
}

fn problems_on(
    page: &str,
    wishes: &[Wish],
    specs: &[String],
    exists: impl Fn(&str) -> bool,
    read: impl Fn(&str) -> String,
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut must_link: Vec<String> = specs.iter().filter(|name| is_a_later_spec(name)).cloned().collect();
    for wish in wishes {
        for name in &wish.touches {
            if !exists(name) {
                problems
                    .push(format!("docs/{page}: \"{}\" names {name}, which isn't there. Where did it go?", wish.title));
            }
            let parts: Vec<&str> = name.split('/').collect();
            if let ["crates" | "tools", home, _, ..] = parts[..] {
                must_link.push(format!("{}/{home}/README.md", parts[0]));
            }
        }
    }
    must_link.sort();
    must_link.dedup();
    for name in must_link {
        if !read(&name).contains(page) {
            problems.push(if page == PAGE {
                format!("{name} must link to docs/{PAGE}, and what it plans must keep those wishes possible")
            } else {
                format!("{name} must link to docs/{page}")
            });
        }
    }
    problems
}

/// Milestone 4 and everything after it.
fn is_a_later_spec(name: &str) -> bool {
    let number = name.strip_prefix("docs/specs/SPEC-M").map(|rest| rest.split(|c: char| !c.is_ascii_digit()).next());
    number.flatten().and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| n >= 4)
}

/// Each wish at most once, with the first file that brings it up.
fn reminders<'a>(wishes: &'a [Wish], changed: &'a [String]) -> Vec<(&'a str, &'a str)> {
    let hit = |wish: &Wish, file: &str| {
        wish.touches.iter().any(|name| if name.ends_with('/') { file.starts_with(name) } else { file == name })
            || wish.will_touch.iter().any(|name| file.starts_with(name.as_str()))
    };
    wishes
        .iter()
        .filter_map(|wish| changed.iter().find(|file| hit(wish, file)).map(|file| (&*wish.title, file.as_str())))
        .collect()
}

/// One line, because it is only an offer.
fn proposals(savings: &[Wish], changed: &[String]) -> Option<String> {
    let titles: Vec<String> = reminders(savings, changed).iter().map(|(title, _)| format!("\"{title}\"")).collect();
    (!titles.is_empty()).then(|| {
        format!("Optional: docs/{SAVINGS} proposes ways to make what you changed faster: {}", titles.join(", "))
    })
}

/// Files that differ from where this branch left `main`, saved in git or not.
fn changed() -> Option<Vec<String>> {
    let git = |args: &[&str]| {
        let output = Command::new("git").current_dir(ROOT).args(args).output().ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let base = git(&["merge-base", "origin/main", "HEAD"])?;
    let mut all = git(&["diff", "--name-only", base.trim()])?;
    all += &git(&["ls-files", "--others", "--exclude-standard"])?;
    Some(all.lines().map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "# Wishes\nText.\n## Fly\nTouches: `crates/a/src/lib.rs`, `tools/b/`\nWill touch: `crates/wings`\nWhy.\n## Swim\nTouches: `docs/x.md`\n";

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_change_brings_up_its_wishes_once() {
        let wishes = wishes("x.md", EXAMPLE).unwrap();
        let about = |changed: &[&str]| {
            reminders(&wishes, &names(changed)).iter().map(|(title, _)| title.to_string()).collect::<Vec<_>>()
        };
        assert_eq!(about(&["crates/a/src/lib.rs", "tools/b/deep/c.py"]), ["Fly"]);
        assert_eq!(about(&["crates/wings-2/README.md", "docs/x.md"]), ["Fly", "Swim"]);
        assert!(about(&["crates/a/src/lib.rs.bak", "tools/bc", "README.md"]).is_empty());
    }

    #[test]
    fn a_lost_file_and_a_missing_link_are_found() {
        let wishes = wishes("x.md", EXAMPLE).unwrap();
        let specs = names(&["docs/specs/SPEC-M3-now.md", "docs/specs/SPEC-M12-then.md"]);
        assert!(problems_on(PAGE, &wishes, &specs, |_| true, |_| "see ../docs/LATER.md".into()).is_empty());
        let found = problems_on(
            PAGE,
            &wishes,
            &specs,
            |name| name != "docs/x.md",
            |name| match name {
                "tools/b/README.md" => "LATER.md".into(),
                _ => String::new(),
            },
        );
        assert_eq!(found.len(), 3, "{found:#?}");
        assert!(found[0].contains("docs/x.md"));
        assert!(found[1].starts_with("crates/a/README.md") && found[2].starts_with("docs/specs/SPEC-M12"));
    }

    #[test]
    fn savings_are_offered_in_one_line() {
        let savings = wishes("x.md", EXAMPLE).unwrap();
        let line = proposals(&savings, &names(&["tools/b/c.py", "docs/x.md"])).unwrap();
        assert!(line.starts_with("Optional") && line.ends_with("\"Fly\", \"Swim\""), "{line}");
        assert_eq!(proposals(&savings, &names(&["README.md"])), None);
    }

    #[test]
    fn a_wish_without_files_is_refused() {
        assert!(super::wishes("x.md", "## Fly\nSome day.\n").is_err());
        assert!(super::wishes("x.md", "").is_err());
    }
}
