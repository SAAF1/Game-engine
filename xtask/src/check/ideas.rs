//! Keeps `docs/IDEAS.md` healthy: every relative link in it must resolve to a real file, and every key
//! entry-point doc must keep pointing agents to it.

use crate::Outcome;
use std::path::Path;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const INDEX: &str = "docs/IDEAS.md";
const MUST_LINK: [&str; 10] = [
    "AGENTS.md",
    "README.md",
    "docs/README.md",
    "docs/LATER.md",
    "docs/specs/README.md",
    "docs/decisions/README.md",
    "collab/PROTOCOL.md",
    "collab/tasks/README.md",
    "collab/requests/README.md",
    "collab/gemini/README.md",
];

pub fn check() -> Outcome {
    let root = Path::new(ROOT);
    let index_path = root.join(INDEX);
    let text = std::fs::read_to_string(&index_path).map_err(|e| format!("{INDEX}: {e}"))?;
    let mut problems = check_links(&text, root.join("docs").as_path());
    for doc in MUST_LINK {
        let contents = std::fs::read_to_string(root.join(doc)).unwrap_or_default();
        if !contents.contains("IDEAS.md") {
            problems.push(format!("{doc} must link to {INDEX}"));
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

fn check_links(markdown: &str, base_dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for (line_no, line) in markdown.lines().enumerate() {
        let mut rest = line;
        while let Some(open) = rest.find("](") {
            let after = &rest[open + 2..];
            let Some(close) = after.find(')') else { break };
            let raw = &after[..close];
            rest = &after[close + 1..];
            if raw.is_empty()
                || raw.starts_with('#')
                || raw.starts_with("http://")
                || raw.starts_with("https://")
                || raw.starts_with("mailto:")
            {
                continue;
            }
            let target = raw.split('#').next().unwrap_or(raw);
            if target.is_empty() {
                continue;
            }
            if !base_dir.join(target).exists() {
                problems.push(format!("{INDEX}:{}: broken link `{target}`", line_no + 1));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_broken_relative_links_and_ignores_anchors_and_urls() {
        let md = "[ok](./IDEAS.md) [anchor](#top) [web](https://example.com) [bad](./missing.md#sec)";
        let found = check_links(md, Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs")));
        assert_eq!(found, ["docs/IDEAS.md:1: broken link `./missing.md`"]);
    }
}
