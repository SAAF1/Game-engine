//! What a blow breaks out of a thing and throws about: chips, crumbs and shards. Rule 10 of `docs/specs/BREAKING.md`. Only
//! where, how much and how fast. They are drawn, and nothing ever runs into them.

use super::{Blow, End, Inside, Material, Outcome};
use crate::snapping::{STRIPS, Scar};
use eng_core::DVec3;
use serde::{Deserialize, Serialize};

/// Two torn faces never quite fit: so much of what stands out on them comes off.
const LOOSE: f64 = 0.05;
/// Less than this isn't worth a word, m3.
const LEAST: f64 = 1e-8;

/// What came off one place in one step. The same replay gives the same, and the seed says how it falls into single bits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bits {
    /// The step in which it happened.
    pub step: u64,
    /// The material.
    pub of: String,
    pub inside: Inside,
    /// kg/m3.
    pub density: f64,
    /// In the world, like the directions.
    pub place: DVec3,
    /// Where they fly on the whole, with length 1.
    pub way: DVec3,
    /// The grain, along which the longest lie at first.
    pub along: DVec3,
    /// From how wide a place they come, m.
    pub wide: f64,
    /// All of them together, m3.
    pub volume: f64,
    /// None is faster, m/s. If all were, they would have no more energy than the blow left for them.
    pub speed: f64,
    /// How high the ground is around there, m. `None` if there is none near.
    pub floor: Option<f64>,
    pub seed: u64,
}

/// How much more of it is gone than before, m3. `wide` is the face that the notch goes across.
pub(crate) fn dug(before: Option<&Scar>, after: &Scar, wide: f64) -> f64 {
    let gone = |scar: &Scar| scar.deep.iter().sum::<f64>() * wide / STRIPS as f64 * scar.open();
    (gone(after) - before.map_or(0.0, gone)).max(0.0)
}

/// What crumbles off two torn faces, m3.
pub(crate) fn crumbled(wide: f64, thick: f64, strays: f64) -> f64 {
    // What breaks in shards strays far along its face, but that is no deeper than it is thick.
    LOOSE * wide * thick * strays.min(3.0 * thick)
}

/// How fast bits fly, m/s. `left` is the energy that there is for them, J.
///
/// What is crushed springs back like the end of anything that lets go. What lies before the striker where it gets out goes
/// with it.
pub(crate) fn speed(material: &Material, volume: f64, left: f64, driven: Option<f64>) -> f64 {
    if volume < LEAST || left <= 0.0 {
        return 0.0;
    }
    let springs = material.strength.crushing * 1e6 / (material.stiffness * 1e9 * material.density).sqrt();
    let most = (2.0 * left / (volume * material.density)).sqrt();
    driven.unwrap_or(0.0).max(springs).min(most)
}

/// Shares what came off at one blow between the side it came from and the one it went out at: for each, which way, how much
/// of the volume and how fast.
pub(crate) fn sides(
    material: &Material,
    (face, blow, outcome): (DVec3, &Blow, &Outcome),
    volume: f64,
    left: f64,
) -> Vec<(DVec3, f64, f64)> {
    if volume < LEAST {
        return Vec::new();
    }
    let gets_out = outcome.end == End::Through && outcome.velocity.dot(face) < 0.0;
    // It breaks out wider behind than it went in.
    let behind = if gets_out { outcome.back / (outcome.back + outcome.front).max(1e-9) } else { 0.0 };
    let one = |way: DVec3, part: f64, driven: Option<f64>| {
        let speed = speed(material, volume * part, left * part, driven).min(blow.velocity.length());
        (way, volume * part, speed)
    };
    let front = one(face, 1.0 - behind, None);
    let back = one(-face, behind, Some(outcome.velocity.length()));
    [front, back].into_iter().filter(|(_, volume, speed)| *volume >= LEAST && *speed > 0.0).collect()
}
