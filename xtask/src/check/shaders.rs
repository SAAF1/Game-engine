//! Finds shader code that this machine's software renderer forgives and a real graphics card may not.

use super::words::{entries, files};
use crate::Outcome;
use std::path::Path;

/// `smoothstep` with its edges the wrong way round is undefined in WGSL and in Metal.
pub fn check() -> Outcome {
    let crates = concat!(env!("CARGO_MANIFEST_DIR"), "/../crates");
    let mut problems = Vec::new();
    for krate in entries(Path::new(crates))? {
        for file in files(&krate.join("src"), &["wesl", "wgsl"])? {
            let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let short = file.strip_prefix(crates).unwrap_or(&file).display().to_string();
            problems.extend(reversed(&text).iter().map(|line| {
                format!("crates/{short}:{line}: smoothstep's edges are reversed. Write 1.0 - smoothstep(low, high, x)")
            }));
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

/// The lines where both edges are plain numbers and the first isn't below the second.
fn reversed(text: &str) -> Vec<usize> {
    let calls = text.match_indices("smoothstep(");
    let wrong = calls.filter(|(at, name)| {
        let mut edges = text[at + name.len()..].splitn(3, ',').map(|edge| edge.trim().parse::<f64>());
        matches!((edges.next(), edges.next()), (Some(Ok(low)), Some(Ok(high))) if low >= high)
    });
    wrong.map(|(at, _)| text[..at].matches('\n').count() + 1).collect()
}

#[cfg(test)]
mod tests {
    use super::reversed;

    #[test]
    fn only_reversed_edges_are_found() {
        let text = "let a = smoothstep(0.0, 1.0, x);\nlet b = smoothstep(4.0, 0.5, x)\n    * smoothstep(-1.0, -2.0, y);\n\
                    let c = smoothstep(\n    1.0,\n    0.8,\n    x);\nlet d = smoothstep(high, 0.0, x);";
        assert_eq!(reversed(text), [2, 3, 4]);
    }
}
