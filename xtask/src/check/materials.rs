//! One word for what a thing is made of, the same for everything that asks: how it breaks, how it sounds, how it grips.
//! Refuses a word that `assets/materials` doesn't know, so that no system starts a list of its own that drifts away.

use crate::Outcome;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const WORDS: &str = "assets/materials/words.ron";
const MATERIAL: &str = ".material.ron";
const PIECES: &str = ".pieces.ron";
/// How a rope, a cable or a chain is made. Its weight and bend come from the numbers of its material.
const LINE: &str = ".line.ron";

/// The parts of a `*.sounds.ron` that name materials.
#[derive(Deserialize)]
struct Sounds {
    #[serde(default)]
    impacts: Vec<Pair>,
    #[serde(default)]
    steps: Option<Steps>,
}

#[derive(Deserialize)]
struct Pair {
    between: (String, String),
}

#[derive(Deserialize)]
struct Steps {
    on: BTreeMap<String, String>,
}

/// The parts of a `*.pieces.ron` that name materials. A file may begin with the name that `eng-assets` gives the list.
#[derive(Deserialize)]
#[serde(rename = "PieceList")]
struct Pieces {
    pieces: Vec<Piece>,
}

#[derive(Deserialize)]
struct Piece {
    of: String,
}

pub fn check() -> Outcome {
    let root = Path::new(ROOT);
    let read = |name: &str| std::fs::read_to_string(root.join(name)).map_err(|error| format!("{name}: {error}"));
    let git = Command::new("git")
        .current_dir(root)
        .args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
        .output()
        .map_err(|error| format!("git: {error}"))?;
    if !git.status.success() {
        return Err(format!("git ls-files: {}", String::from_utf8_lossy(&git.stderr)));
    }
    let list = String::from_utf8_lossy(&git.stdout);
    // A file that was deleted but not yet committed is still in git's list.
    let files: Vec<&str> = list.split('\0').filter(|name| root.join(name).is_file()).collect();

    let materials = files.iter().filter_map(|name| name.strip_prefix("assets/materials/")?.strip_suffix(MATERIAL));
    let exact: BTreeSet<String> = materials.clone().map(str::to_owned).collect();
    let (known, mut problems) = known(materials, &read(WORDS)?)?;
    // Broken examples in tests are refused by the tests themselves.
    for name in files.iter().filter(|name| !name.split('/').any(|folder| folder == "test" || folder == "tests")) {
        if [".sounds.ron", ".surfaces.ron", ".build.json", PIECES, LINE].iter().any(|end| name.ends_with(end)) {
            let used = used(name, &read(name)?).map_err(|error| format!("{name}: {error}"))?;
            // Only an exact material has the numbers for how a piece breaks, or what a rope weighs.
            let known = if [PIECES, LINE].iter().any(|end| name.ends_with(end)) { &exact } else { &known };
            problems.extend(
                used.difference(known).map(|word| {
                    format!("{name}: nothing in assets/materials is called `{word}`. Known: {}", join(known))
                }),
            );
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

fn join(words: &BTreeSet<String>) -> String {
    words.iter().map(String::as_str).collect::<Vec<_>>().join(", ")
}

/// All words, and what is wrong with the list of kinds.
fn known<'a>(materials: impl Iterator<Item = &'a str>, kinds: &str) -> Result<(BTreeSet<String>, Vec<String>), String> {
    let materials: BTreeSet<String> = materials.map(str::to_owned).collect();
    let kinds: BTreeMap<String, Vec<String>> = ron::from_str(kinds).map_err(|error| format!("{WORDS}: {error}"))?;
    let mut problems = Vec::new();
    let mut kind_of = BTreeMap::new();
    for (kind, members) in &kinds {
        if materials.contains(kind) {
            problems.push(format!("{WORDS}: `{kind}` is a material and a kind"));
        }
        for member in members {
            if !materials.contains(member) {
                problems.push(format!("{WORDS}: `{member}` has no file {member}{MATERIAL}"));
            }
            if let Some(other) = kind_of.insert(member, kind) {
                problems.push(format!("{WORDS}: `{member}` is both {other} and {kind}"));
            }
        }
    }
    Ok((materials.into_iter().chain(kinds.into_keys()).collect(), problems))
}

/// The words for materials in a bank of sounds, a list of what things are made of, a model made of pieces, or a line.
fn used(name: &str, text: &str) -> Result<BTreeSet<String>, String> {
    if name.ends_with(".sounds.ron") {
        // As `eng-audio` reads them.
        let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let Sounds { impacts, steps } = options.from_str(text).map_err(|error| error.to_string())?;
        let steps = steps.into_iter().flat_map(|steps| steps.on.into_keys());
        Ok(impacts.into_iter().flat_map(|pair| [pair.between.0, pair.between.1]).chain(steps).collect())
    } else if name.ends_with(".surfaces.ron") {
        let things: BTreeMap<String, String> = ron::from_str(text).map_err(|error| error.to_string())?;
        Ok(things.into_values().collect())
    } else if name.ends_with(PIECES) {
        let Pieces { pieces } = ron::from_str(text).map_err(|error| error.to_string())?;
        Ok(pieces.into_iter().map(|piece| piece.of).collect())
    } else if name.ends_with(LINE) {
        let Piece { of } = ron::from_str(text).map_err(|error| error.to_string())?;
        Ok(BTreeSet::from([of]))
    } else {
        let model: serde_json::Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        let mut words = BTreeSet::new();
        made_of(&model, &mut words);
        Ok(words)
    }
}

/// Every `"of": "oak"`, however deep.
fn made_of(value: &serde_json::Value, words: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::Object(fields) => {
            words.extend(fields.get("of").and_then(|of| of.as_str()).map(str::to_owned));
            fields.values().for_each(|field| made_of(field, words));
        }
        serde_json::Value::Array(items) => items.iter().for_each(|item| made_of(item, words)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: &str = r#"{ "wood": ["oak"], "grass": [] }"#;

    #[test]
    fn words_come_from_files_and_kinds() {
        let (known, problems) = known(["oak", "stone"].into_iter(), KINDS).unwrap();
        assert_eq!(join(&known), "grass, oak, stone, wood");
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn a_wrong_list_of_kinds_is_found() {
        let kinds = r#"{ "wood": ["oak", "ok"], "metal": ["oak"], "stone": [] }"#;
        let (_, problems) = known(["oak", "stone"].into_iter(), kinds).unwrap();
        assert_eq!(problems.len(), 3, "{problems:#?}");
        assert!(known(["oak"].into_iter(), "{ wood").is_err());
    }

    #[test]
    fn every_place_that_names_a_material_is_read() {
        let sounds = r#"(voices: 3, impacts: [(between: ("wood", "tin"), sound: "clank")],
            steps: (stride_m: 0.7, on: {"moss": "step"}, other: "step"), sounds: {"step": (length: 1)})"#;
        assert_eq!(join(&used("a.sounds.ron", sounds).unwrap()), "moss, tin, wood");
        assert_eq!(join(&used("a.sounds.ron", r#"(steps: Some((on: {"moss": "step"})))"#).unwrap()), "moss");
        assert_eq!(join(&used("a.sounds.ron", "(steps: None)").unwrap()), "");
        assert_eq!(join(&used("a.surfaces.ron", r#"{ "left crate": "wod" }"#).unwrap()), "wod");
        let model = r#"{ "name": "cart", "pieces": { "beam": { "of": "oak" }, "floor": { "of": "pine", "row": {} } },
            "groups": [ { "skin": { "of": "elm" } } ] }"#;
        assert_eq!(join(&used("a.build.json", model).unwrap()), "elm, oak, pine");
        let list = r#"(pieces: [(name: "rib", of: "oak", solid: []), (name: "rock", of: "stone")], fastenings: [])"#;
        assert_eq!(join(&used("a.pieces.ron", list).unwrap()), "oak, stone");
        // The engine's reader takes a file that begins with the name of the list too.
        assert_eq!(join(&used("a.pieces.ron", &format!("PieceList{list}")).unwrap()), "oak, stone");
        assert_eq!(join(&used("a.line.ron", r#"(of: "hemp", thick: 0.03)"#).unwrap()), "hemp");
        assert!(used("a.surfaces.ron", "{").is_err());
    }
}
