//! How far down each sail every point of it is, so that rain can darken it from its head to its foot.

use bevy::{mesh::VertexAttributeValues, platform::collections::HashMap, prelude::*};

/// Writes it into the red of the mesh's vertex colors: 0 at the highest point of a piece of cloth and 1 at its lowest. One
/// mesh can hold many sails. `surface.wesl` takes the color out again before it paints.
pub(super) fn mark(mesh: &mut Mesh) {
    let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    let Some(indices) = mesh.indices() else { return };
    let triangles: Vec<usize> = indices.iter().collect();
    let colors: Vec<[f32; 4]> = down(points, &triangles).into_iter().map(|share| [share, 0.0, 0.0, 1.0]).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
}

fn down(points: &[[f32; 3]], triangles: &[usize]) -> Vec<f32> {
    // Points at the same place belong together, whatever their normals are.
    let mut places = HashMap::new();
    let mut of: Vec<usize> = (points.iter().enumerate())
        .map(|(i, p)| *places.entry(p.map(|part| (part * 1000.0).round() as i32)).or_insert(i))
        .collect();
    for corners in triangles.chunks_exact(3) {
        if corners.iter().any(|corner| *corner >= points.len()) {
            continue;
        }
        let first = whole(&mut of, corners[0]);
        for corner in &corners[1..] {
            let other = whole(&mut of, *corner);
            of[other] = first;
        }
    }
    let mut reach: HashMap<usize, [f32; 2]> = HashMap::new();
    for (i, point) in points.iter().enumerate() {
        let [low, high] = reach.entry(whole(&mut of, i)).or_insert([f32::MAX, f32::MIN]);
        (*low, *high) = (low.min(point[1]), high.max(point[1]));
    }
    (points.iter().enumerate())
        .map(|(i, point)| {
            let [low, high] = reach[&whole(&mut of, i)];
            (high - point[1]) / (high - low).max(1e-3)
        })
        .collect()
}

/// The point that stands for the whole piece.
fn whole(of: &mut [usize], mut point: usize) -> usize {
    while of[point] != point {
        of[point] = of[of[point]];
        point = of[point];
    }
    point
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sail_has_its_own_head_and_foot() {
        // Two sails in one mesh. The first is cut in two along its middle, as normals or pictures often need.
        let square =
            |low: f32, high: f32, x: f32| [[x, low, 0.0], [x + 1.0, low, 0.0], [x + 1.0, high, 0.0], [x, high, 0.0]];
        let points = [square(10.0, 12.0, 0.0), square(12.0, 14.0, 0.0), square(2.0, 3.0, 5.0)].concat();
        let triangles: Vec<usize> = (0..3).flat_map(|n| [0, 1, 2, 0, 2, 3].map(|corner| 4 * n + corner)).collect();
        assert_eq!(down(&points, &triangles), [1.0, 1.0, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0]);
    }
}
