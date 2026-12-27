//! Where water drips from: the undersides of yards, ropes and rails, and the feet of sails. Found once for each object, from its
//! model, together with its roof (see `roofs.rs`). `rain.wesl` lets the drops fall.

use bevy::{platform::collections::HashMap, prelude::*};

/// Places on one object. They are in random order, so any first part of them is spread over all of it.
const MOST: usize = 5000;
/// Metres along an edge for one of them.
const APART: f32 = 0.12;
/// A few places pour out several drops at a time, one after the other.
const POURS: usize = 5;

/// One edge that water gathers at, and how long it is.
pub struct Edge {
    from: Vec3,
    to: Vec3,
}

/// Undersides of whatever is solid. Those that a roof covers are left out later.
pub fn undersides(triangles: &[[Vec3; 3]], edges: &mut Vec<Edge>) {
    for [a, b, c] in triangles {
        if (b - a).cross(c - a).normalize_or_zero().y < -0.5 {
            // Along its longest side, through its middle: that is how a long spar or rope lies.
            let sides = [b - a, c - b, a - c];
            let along = sides.into_iter().max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or_default();
            let middle = (a + b + c) / 3.0;
            edges.push(Edge { from: middle - 0.5 * along, to: middle + 0.5 * along });
        }
    }
}

/// The feet of sails: open edges with cloth above them. Sails have a front and a back in the same place.
pub fn feet(triangles: &[[Vec3; 3]], edges: &mut Vec<Edge>) {
    let place = |p: Vec3| (p * 1000.0).round().as_ivec3().to_array();
    let mut sheets = HashMap::new();
    for triangle in triangles {
        let mut corners = triangle.map(place);
        corners.sort_unstable();
        sheets.insert(corners, *triangle);
    }
    let mut sides = HashMap::new();
    for corners in sheets.values() {
        for i in 0..3 {
            let (a, b, above) = (corners[i], corners[(i + 1) % 3], corners[(i + 2) % 3]);
            let mut key = [place(a), place(b)];
            key.sort_unstable();
            sides.entry(key).and_modify(|side: &mut Option<_>| *side = None).or_insert(Some((a, b, above)));
        }
    }
    for (from, to, above) in sides.into_values().flatten() {
        let level = (from.y - to.y).abs() < 0.7 * from.distance(to);
        if level && above.y > 0.5 * (from.y + to.y) {
            edges.push(Edge { from, to });
        }
    }
}

/// Places along those edges, where `open` says that rain gets there and how much of a fall there is, from 0 to 1.
pub fn places(edges: &[Edge], open: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
    let mut places = Vec::new();
    for (n, edge) in edges.iter().enumerate() {
        let length = edge.from.distance(edge.to);
        // Short ones only sometimes have one.
        let wanted = length / APART + chance(n, 1);
        for i in 0..(wanted as usize).min(500) {
            let at = edge.from.lerp(edge.to, chance(n * 509 + i, 2));
            if chance(n * 509 + i, 3) < open(at) {
                places.push(at);
            }
        }
    }
    // The order that `HashMap`s and models give says nothing.
    places.sort_by_cached_key(|at| at.to_array().map(|part| (part * 1000.0).round() as i32));
    places.dedup();
    let mut mixed: Vec<_> = places.into_iter().enumerate().map(|(n, at)| (chance(n, 4), at)).collect();
    mixed.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut places: Vec<Vec3> = Vec::new();
    for (n, (_, at)) in mixed.into_iter().enumerate() {
        places.extend(std::iter::repeat_n(at, if n % 12 == 0 { POURS } else { 1 }));
        if places.len() >= MOST {
            break;
        }
    }
    places
}

/// From 0 to 1, always the same for the same numbers.
fn chance(n: usize, seed: u32) -> f32 {
    let mut h = (n as u32).wrapping_mul(0x9e37_79b9) ^ seed.wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(corners: [[f32; 3]; 4]) -> [[Vec3; 3]; 2] {
        let [a, b, c, d] = corners.map(Vec3::from);
        [[a, b, c], [a, c, d]]
    }

    #[test]
    fn only_the_foot_of_a_sail_drips() {
        let front = square([[0.0, 2.0, 0.0], [4.0, 2.0, 0.0], [4.0, 6.0, 0.0], [0.0, 6.0, 0.0]]);
        let back = front.map(|[a, b, c]| [a, c, b]);
        let mut edges = Vec::new();
        feet(&[front, back].concat(), &mut edges);
        assert_eq!(edges.len(), 1);
        let places = places(&edges, |_| 1.0);
        assert!(places.len() > 30 && places.iter().all(|at| at.y == 2.0 && (0.0..=4.0).contains(&at.x)));
        // Some pour.
        assert!(places.windows(2).any(|two| two[0] == two[1]));
    }

    #[test]
    fn water_drips_from_below_and_only_where_rain_gets() {
        let top = square([[0.0, 5.0, 0.0], [0.0, 5.0, 0.2], [9.0, 5.0, 0.2], [9.0, 5.0, 0.0]]);
        let under = square([[0.0, 4.8, 0.0], [9.0, 4.8, 0.0], [9.0, 4.8, 0.2], [0.0, 4.8, 0.2]]);
        let mut edges = Vec::new();
        undersides(&[top, under].concat(), &mut edges);
        let places = places(&edges, |at| f32::from(at.x > 3.0));
        assert!(places.len() > 50 && places.iter().all(|at| at.x > 3.0 && at.y == 4.8), "{}", places.len());
    }
}
