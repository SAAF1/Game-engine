//! Collision shapes as meshes, for things without a model.

use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};
use eng_physics::Shape;

/// Every part of a shape with its place in the body, and the parts that couldn't be drawn.
pub fn meshes(shape: &Shape) -> (Vec<(Mesh, Transform)>, Vec<String>) {
    let (mut out, mut problems) = (Vec::new(), Vec::new());
    collect(shape, Transform::IDENTITY, &mut out, &mut problems);
    (out, problems)
}

fn collect(shape: &Shape, at: Transform, out: &mut Vec<(Mesh, Transform)>, problems: &mut Vec<String>) {
    let mesh = match shape {
        Shape::Box { half } => Cuboid::from_size(*half * 2.0).into(),
        Shape::Sphere { radius } => Sphere::new(*radius).into(),
        Shape::Capsule { half_height, radius } => Capsule3d::new(*radius, half_height * 2.0).into(),
        Shape::Mesh { vertices, triangles } => triangle_mesh(vertices, triangles),
        Shape::Hull { points } => match convex_hull(points) {
            Some(triangles) => triangle_mesh(points, &triangles),
            None => return problems.push(format!("a hull of {} points has no volume", points.len())),
        },
        Shape::Compound { parts } => {
            for (pose, part) in parts {
                let local = Transform::from_translation(pose.position.as_vec3()).with_rotation(pose.rotation.as_quat());
                collect(part, at * local, out, problems);
            }
            return;
        }
        Shape::FromModel => return problems.push("the model has no collision shape".into()),
    };
    out.push((mesh, at));
}

/// Flat-shaded, so edges are easy to see.
fn triangle_mesh(vertices: &[Vec3], triangles: &[[u32; 3]]) -> Mesh {
    let corners: Vec<Vec3> = triangles.iter().flatten().map(|&i| vertices[i as usize]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_computed_flat_normals()
}

/// Triangles around `points`, facing outwards. `None` if they all lie in one plane.
fn convex_hull(points: &[Vec3]) -> Option<Vec<[u32; 3]>> {
    let p = |i: u32| points[i as usize].as_dvec3();
    let all = 0..points.len() as u32;
    let furthest = |distance: &dyn Fn(u32) -> f64| all.clone().max_by(|&a, &b| distance(a).total_cmp(&distance(b)));

    // Start with the biggest tetrahedron that is easy to find.
    let a = furthest(&|i| -p(i).x)?;
    let b = furthest(&|i| p(i).distance(p(a)))?;
    let size = p(a).distance(p(b));
    let close = size * 1e-6;
    let along = (p(b) - p(a)).normalize_or_zero();
    let c = furthest(&|i| along.cross(p(i) - p(a)).length())?;
    let normal = along.cross(p(c) - p(a)).normalize_or_zero();
    let d = furthest(&|i| normal.dot(p(i) - p(a)).abs())?;
    let height = normal.dot(p(d) - p(a));
    if size == 0.0 || height.abs() <= close {
        return None;
    }
    let (b, c) = if height > 0.0 { (c, b) } else { (b, c) };
    let mut faces = vec![[a, b, c], [a, d, b], [b, d, c], [c, d, a]];

    // Add the rest one by one: remove the faces a point can see, then join their outline to it.
    for i in all.clone() {
        let sees =
            |&[a, b, c]: &[u32; 3]| (p(b) - p(a)).cross(p(c) - p(a)).normalize_or_zero().dot(p(i) - p(a)) > close;
        let (seen, kept): (Vec<[u32; 3]>, Vec<_>) = faces.iter().partition(|face| sees(face));
        if seen.is_empty() {
            continue;
        }
        let edges: Vec<_> = seen.iter().flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)]).collect();
        let outline = edges.iter().filter(|&&(a, b)| !edges.contains(&(b, a)));
        faces = kept.into_iter().chain(outline.map(|&(a, b)| [a, b, i])).collect();
    }
    Some(faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(points: &[Vec3], faces: &[[u32; 3]]) -> f32 {
        let p = |i: u32| points[i as usize];
        faces.iter().map(|&[a, b, c]| p(a).dot(p(b).cross(p(c))) / 6.0).sum()
    }

    #[test]
    fn hull_of_a_box_ignores_points_inside_it() {
        let mut points: Vec<Vec3> =
            (0..8).map(|i| Vec3::new((i & 1) as f32 * 2.0, (i >> 1 & 1) as f32 * 3.0, (i >> 2) as f32 * 4.0)).collect();
        points.extend([Vec3::new(1.0, 1.0, 1.0), Vec3::new(0.0, 1.5, 2.0), Vec3::ZERO]);
        let faces = convex_hull(&points).unwrap();
        assert_eq!(faces.len(), 12);
        assert!((volume(&points, &faces) - 24.0).abs() < 1e-4);
    }

    #[test]
    fn hull_of_a_ball_is_closed_and_faces_out() {
        // Evenly spread points on a unit sphere.
        let points: Vec<Vec3> = (0..200)
            .map(|i| {
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / 200.0;
                let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
                Vec3::new(cos * (1.0 - y * y).sqrt(), y, sin * (1.0 - y * y).sqrt())
            })
            .collect();
        let faces = convex_hull(&points).unwrap();
        // Euler: a closed surface through every point has 2n - 4 triangles.
        assert_eq!(faces.len(), 396);
        let full = 4.0 / 3.0 * std::f32::consts::PI;
        assert!((0.95 * full..full).contains(&volume(&points, &faces)));
    }

    #[test]
    fn flat_points_have_no_hull() {
        assert!(convex_hull(&[Vec3::ZERO, Vec3::X, Vec3::Z, Vec3::ONE.with_y(0.0)]).is_none());
        assert!(convex_hull(&[]).is_none());
    }
}
