//! Water that came aboard leaves through the scuppers, holes in a ship's side at the height of her deck. The streams
//! are drawn with the other thrown water, by `drops.wesl`.
//!
//! Nothing is remembered: how much runs out follows from the water that runs over the deck now, see `aboard.rs`.

use bevy::{math::DVec2, prelude::*};
use eng_assets::MaskMesh;
use eng_core::{DVec3, Pose};
use eng_ocean::WaterSurface;

/// Metres between two holes along a ship.
const APART: f64 = 2.4;
/// Planks are about as thick, metres.
const PLANKS: f64 = 0.18;
/// Water runs down the deck this fast before a hole takes all of it, m/s.
const FULL: f64 = 0.7;

/// A hole in a ship's side, in her own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub at: DVec3,
    /// 1 to starboard and -1 to port.
    pub side: f64,
    /// How far she gets wider below it, metres.
    bulges: f64,
}

/// Water that runs out of a hole now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spout {
    pub place: DVec3,
    pub outward: DVec2,
    /// Of the hole.
    pub velocity: DVec3,
    /// How far it falls into the sea, metres.
    pub falls: f64,
    pub bulges: f64,
    /// From 0 to 1.
    pub much: f64,
    pub seed: f64,
}

/// Those of all ships that are near enough for wet decks.
#[derive(Resource, Clone, Default)]
pub struct Spouts(pub Vec<Spout>);

/// How far a hull reaches to `side` at some height, metres from her middle.
pub fn reaches(mask: &MaskMesh, y: f64, z: f64, side: f64) -> Option<f64> {
    let p = DVec2::new(y, z);
    let mut far: Option<f64> = None;
    for triangle in &mask.triangles {
        let [a, b, c] = triangle.map(|i| mask.vertices[i as usize].as_dvec3());
        let flat = |v: DVec3| DVec2::new(v.y, v.z);
        let whole = (flat(b) - flat(a)).perp_dot(flat(c) - flat(a));
        if whole.abs() < 1e-9 {
            continue;
        }
        let of_b = (p - flat(a)).perp_dot(flat(c) - flat(a)) / whole;
        let of_c = (flat(b) - flat(a)).perp_dot(p - flat(a)) / whole;
        if of_b >= 0.0 && of_c >= 0.0 && of_b + of_c <= 1.0 {
            let x = (a.x + (b.x - a.x) * of_b + (c.x - a.x) * of_c) * side;
            far = Some(far.map_or(x, |far| far.max(x)));
        }
    }
    far
}

/// The holes of a ship from `low` to `high`. `floor` says how high her deck is at the edge, by place along her and side,
/// and `water` how high the sea is when she floats at rest.
pub fn holes(mask: &MaskMesh, low: Vec3, high: Vec3, water: f64, floor: impl Fn(f64, f64) -> Option<f64>) -> Vec<Hole> {
    let (from, to) = (f64::from(low.z), f64::from(high.z));
    // Bow and stern are closed.
    let long = 0.8 * (to - from);
    let count = (long / APART) as usize;
    let mut found = Vec::new();
    for (i, side) in (0..count).flat_map(|i| [(i, 1.0), (i, -1.0)]) {
        let z = (from + to) / 2.0 + (i as f64 - (count as f64 - 1.0) / 2.0) * APART;
        let Some(deck) = floor(z, side) else { continue };
        let Some(x) = reaches(mask, deck + 0.05, z, side) else { continue };
        let below = (1..5).filter_map(|n| reaches(mask, deck + (water - deck) * f64::from(n) / 4.0, z, side));
        let widest = below.fold(x, f64::max);
        found.push(Hole { at: DVec3::new((x + PLANKS) * side, deck + 0.03, z), side, bulges: widest - x });
    }
    found
}

/// What runs out of `hole`. `stands` is how much water there is on deck beside it, `runs` how fast it runs down her deck
/// as she lies now, and `moves` how she moves, as speed and turning.
pub fn spout(
    hole: &Hole,
    pose: &Pose,
    moves: [DVec3; 2],
    stands: f64,
    runs: DVec2,
    ocean: &dyn WaterSurface,
    time: f64,
) -> Option<Spout> {
    // `stands` knows how she rolled. What is left on the high side is only a film.
    let much = stands * ((runs.x * hole.side + 0.6 * FULL) / FULL).clamp(0.0, 1.0);
    if much < 0.04 {
        return None;
    }
    let arm = pose.rotation * hole.at;
    let place = pose.position + arm;
    let falls = place.y - ocean.sample(place.x, place.z, time).height;
    // Under water nothing runs out that could be seen.
    let clear = ((falls - 0.1) / 0.3).clamp(0.0, 1.0);
    let outward = pose.rotation * (DVec3::X * hole.side);
    (clear > 0.0).then(|| Spout {
        place,
        outward: DVec2::new(outward.x, outward.z).normalize_or(DVec2::X),
        velocity: moves[0] + moves[1].cross(arm),
        falls,
        bulges: hole.bulges,
        much: much * clear,
        seed: (hole.at.z * 10.0).round() * 7.0 + hole.side * 3.0 + 1000.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::DQuat;
    use eng_ocean::FlatWater;

    fn hull() -> MaskMesh {
        // Wider at the bottom, like most old ships: 3 m to each side there and 2.5 m at the rail.
        let at = |i: u32| {
            let (x, y) = (if i & 1 > 0 { 1.0 } else { -1.0 }, if i & 2 > 0 { 2.0 } else { 0.0 });
            Vec3::new(x * (3.0 - 0.25 * y), y, if i & 4 > 0 { 12.0 } else { -12.0 })
        };
        let faces = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
        MaskMesh {
            vertices: (0..8).map(at).collect(),
            triangles: faces.iter().flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]]).collect(),
        }
    }

    fn found() -> Vec<Hole> {
        holes(&hull(), Vec3::new(-3.0, 0.0, -12.0), Vec3::new(3.0, 2.0, 12.0), 0.0, |_, _| Some(1.0))
    }

    #[test]
    fn holes_are_in_both_sides_at_the_height_of_the_deck() {
        let found = found();
        assert_eq!(found.len(), 16);
        for hole in found {
            assert!((hole.at.x * hole.side - (2.7375 + PLANKS)).abs() < 1e-6, "{hole:?}");
            assert!((hole.at.y - 1.03).abs() < 1e-9 && hole.at.z.abs() < 10.0, "{hole:?}");
            assert!((hole.bulges - 0.2625).abs() < 1e-3, "{hole:?}");
        }
        assert!(holes(&hull(), Vec3::ZERO, Vec3::ONE, 0.0, |_, _| None).is_empty());
    }

    #[test]
    fn water_leaves_at_the_low_side_and_only_above_the_sea() {
        let sea = FlatWater::default();
        let out = |hole: &Hole, height: f64, stands: f64| {
            let lies = Pose { position: DVec3::Y * height, rotation: DQuat::IDENTITY };
            // To starboard.
            spout(hole, &lies, [DVec3::ZERO; 2], stands, DVec2::X, &sea, 0.0)
        };
        let [starboard, port] = [0, 1].map(|i| found()[i]);
        assert_eq!((starboard.side, port.side), (1.0, -1.0));
        let runs = out(&starboard, 1.0, 0.8).unwrap();
        assert!(runs.much > 0.7 && runs.outward.x > 0.99 && (runs.falls - 2.03).abs() < 1e-6, "{runs:?}");
        assert_eq!(out(&port, 1.0, 0.8), None);
        assert_eq!(out(&starboard, 1.0, 0.0), None);
        assert_eq!(out(&starboard, -1.0, 0.8), None);
    }
}
