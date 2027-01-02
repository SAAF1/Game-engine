//! Collision shapes as meshes, for things without a model.

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, mesh::PrimitiveTopology, platform::collections::HashSet, prelude::*,
};
use eng_core::Pose;
use eng_physics::{HeightGround, Shape};

/// What draws one part, where that is, and the number of the part.
pub(crate) type Numbered = (Mesh, Transform, Option<u32>);

/// The same with the number of each part, for what is made of [`Shape::Parts`], but without those that `hidden` names.
pub(crate) fn numbered(shape: &Shape, hidden: impl Fn(u32) -> bool) -> (Vec<Numbered>, Vec<String>) {
    let Shape::Parts(parts) = shape else {
        let (all, problems) = meshes(shape);
        return (all.into_iter().map(|(mesh, at)| (mesh, at, None)).collect(), problems);
    };
    let (mut out, mut problems) = (Vec::new(), Vec::new());
    for number in parts.numbers().filter(|number| !hidden(*number)) {
        let mut one = Vec::new();
        if let Some(part) = parts.solid(number) {
            collect_part(part, Transform::IDENTITY, &mut one, &mut problems);
        }
        out.extend(one.into_iter().map(|(mesh, at)| (mesh, at, Some(number))));
    }
    (out, problems)
}

/// Every part of a shape with its place in the body, and the parts that couldn't be drawn.
pub fn meshes(shape: &Shape) -> (Vec<(Mesh, Transform)>, Vec<String>) {
    let (mut out, mut problems) = (Vec::new(), Vec::new());
    collect(shape, Transform::IDENTITY, &mut out, &mut problems);
    (out, problems)
}

fn collect_part(
    (pose, part): &(Pose, Shape),
    at: Transform,
    out: &mut Vec<(Mesh, Transform)>,
    problems: &mut Vec<String>,
) {
    let local = Transform::from_translation(pose.position.as_vec3()).with_rotation(pose.rotation.as_quat());
    collect(part, at * local, out, problems);
}

fn collect(shape: &Shape, at: Transform, out: &mut Vec<(Mesh, Transform)>, problems: &mut Vec<String>) {
    let mesh = match shape {
        Shape::Box { half } => Cuboid::from_size(*half * 2.0).into(),
        Shape::Sphere { radius } => Sphere::new(*radius).into(),
        Shape::Capsule { half_height, radius } => Capsule3d::new(*radius, half_height * 2.0).into(),
        Shape::Cylinder { half_height, radius } => Cylinder::new(*radius, half_height * 2.0).into(),
        Shape::Mesh { vertices, triangles } => triangle_mesh(vertices, triangles),
        Shape::Hull { points } => match convex_hull(points) {
            Some(triangles) => triangle_mesh(points, &triangles),
            None => return problems.push(format!("a hull of {} points has no volume", points.len())),
        },
        Shape::Compound { parts } => return parts.iter().for_each(|part| collect_part(part, at, out, problems)),
        Shape::Parts(parts) => return parts.there().for_each(|part| collect_part(part, at, out, problems)),
        Shape::Ground(ground) => ground_mesh(ground),
        Shape::FromModel => return problems.push("the model has no collision shape".into()),
    };
    out.push((mesh, at));
}

/// The corners of a solid that is simple, around which [`convex_hull`] gives it again. What is round gets some.
pub(crate) fn corners(shape: &Shape) -> Vec<Vec3> {
    let round = |radius: f32, up: f32| -> Vec<Vec3> {
        let lean = |ring: i32| (ring as f32 * std::f32::consts::FRAC_PI_6).sin_cos();
        let rings = [-3, -2, -1, 0].map(|ring| (ring, -up)).into_iter().chain([0, 1, 2, 3].map(|ring| (ring, up)));
        let points = rings.flat_map(|(ring, up)| {
            let (high, wide) = lean(ring);
            let sides = if ring.abs() == 3 { 1 } else { 16 };
            (0..sides).map(move |i| {
                let (sin, cos) = (i as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
                let wide = if sides == 1 { 0.0 } else { wide };
                Vec3::new(cos * wide * radius, high * radius + up, sin * wide * radius)
            })
        });
        points.collect()
    };
    match shape {
        Shape::Box { half } => (0..8).map(|i| Vec3::new(sign(i), sign(i >> 1), sign(i >> 2)) * *half).collect(),
        Shape::Hull { points } => points.clone(),
        Shape::Cylinder { half_height, radius } => eng_physics::rims(*half_height, *radius, 16).collect(),
        Shape::Sphere { radius } => round(*radius, 0.0),
        Shape::Capsule { half_height, radius } => round(*radius, *half_height),
        _ => Vec::new(),
    }
}

fn sign(bit: u32) -> f32 {
    if bit & 1 == 1 { 1.0 } else { -1.0 }
}

/// Flat-shaded, so edges are easy to see.
fn triangle_mesh(vertices: &[Vec3], triangles: &[[u32; 3]]) -> Mesh {
    let corners: Vec<Vec3> = triangles.iter().flatten().map(|&i| vertices[i as usize]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_computed_flat_normals()
}

/// The same triangles that things collide with, shaded smoothly.
fn ground_mesh(ground: &HeightGround) -> Mesh {
    let columns = ground.columns;
    let [half_x, half_z] = ground.half().map(|half| half as f32);
    let at = |i: u32, half: f32| i as f32 * ground.spacing - half;
    let corners = |i: u32| [i, i + columns, i + columns + 1, i, i + columns + 1, i + 1];
    let points: Vec<Vec3> = (0..)
        .zip(&ground.heights)
        .map(|(i, &y)| Vec3::new(at(i % columns, half_x), y, at(i / columns, half_z)))
        .collect();
    let cells = (0..columns * (ground.rows - 1)).filter(|i| i % columns < columns - 1);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(Indices::U32(cells.flat_map(corners).collect()))
        .with_computed_smooth_normals()
}

/// Triangles around `points`, facing outwards. `None` if they all lie in one plane.
///
/// Which side of a triangle a point is on is decided exactly. With rounding, the nearly flat sides of a
/// barrel can disagree with each other and leave holes.
pub(crate) fn convex_hull(points: &[Vec3]) -> Option<Vec<[u32; 3]>> {
    let p = |i: u32| points[i as usize].as_dvec3();
    let exact = |i: u32| {
        let p = p(i);
        robust::Coord3D { x: p.x, y: p.y, z: p.z }
    };
    // Whether `i` is strictly outside the triangle.
    let sees = |&[a, b, c]: &[u32; 3], i: u32| robust::orient3d(exact(a), exact(b), exact(c), exact(i)) < 0.0;
    let all = 0..points.len() as u32;
    let furthest = |distance: &dyn Fn(u32) -> f64| all.clone().max_by(|&a, &b| distance(a).total_cmp(&distance(b)));

    // Start with the biggest tetrahedron that is easy to find.
    let a = furthest(&|i| -p(i).x)?;
    let b = furthest(&|i| p(i).distance(p(a)))?;
    let size = p(a).distance(p(b));
    let along = (p(b) - p(a)).normalize_or_zero();
    let c = furthest(&|i| along.cross(p(i) - p(a)).length())?;
    let normal = along.cross(p(c) - p(a)).normalize_or_zero();
    let d = furthest(&|i| normal.dot(p(i) - p(a)).abs())?;
    let height = normal.dot(p(d) - p(a)).abs();
    if !size.is_finite() || height <= size * 1e-6 {
        return None;
    }
    let (b, c) = if sees(&[a, b, c], d) { (c, b) } else { (b, c) };
    let mut faces = vec![[a, b, c], [a, d, b], [b, d, c], [c, d, a]];

    // Add the rest one by one: remove the faces a point can see, then join their outline to it.
    for i in all.clone() {
        let (seen, kept): (Vec<[u32; 3]>, Vec<_>) = faces.iter().partition(|face| sees(face, i));
        let edges: HashSet<_> = seen.iter().flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)]).collect();
        let mut outline: Vec<_> = edges.iter().filter(|&&(a, b)| !edges.contains(&(b, a))).collect();
        outline.sort_unstable();
        faces = kept.into_iter().chain(outline.into_iter().map(|&(a, b)| [a, b, i])).collect();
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
    fn drawn_ground_is_the_ground_things_collide_with() {
        let ground = HeightGround::rectangle(9, 6, 2.0, |x, z| (x * 0.7).sin() + 0.1 * z * z);
        let mesh = ground_mesh(&ground);
        let triangles: Vec<_> = mesh.triangles().unwrap().collect();
        assert_eq!(triangles.len(), 2 * 8 * 5);
        for triangle in triangles {
            let [a, b, c] = triangle.vertices;
            assert!((b - a).cross(c - a).y > 0.0, "faces down");
            // Points inside a triangle only match if the cells are cut the same way.
            let p = a * 0.5 + b * 0.3 + c * 0.2;
            assert!((ground.height(p.x.into(), p.z.into()).unwrap() - f64::from(p.y)).abs() < 1e-5);
        }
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
    fn hulls_of_tilted_round_shapes_are_closed() {
        for sides in [3u32, 8, 24, 32, 48, 96] {
            for turn in 0..40 {
                let tilt = Quat::from_euler(EulerRot::XYZ, turn as f32 * 0.37, turn as f32 * 0.91, turn as f32 * 0.13);
                let points: Vec<Vec3> = (0..sides * 2)
                    .map(|i| {
                        let (sin, cos) = ((i / 2) as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
                        tilt * Vec3::new(cos * 0.4, i as f32 % 2.0 - 0.5, sin * 0.4) + Vec3::new(3.0, 1.0, -20.0)
                    })
                    .collect();
                let faces = convex_hull(&points).unwrap();
                let name = format!("{sides} sides, turn {turn}");
                assert!(faces.len() <= 2 * points.len() - 4, "{name}: {} triangles", faces.len());
                let edges: Vec<_> = faces.iter().flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)]).collect();
                let once: HashSet<_> = edges.iter().copied().collect();
                assert_eq!(once.len(), edges.len(), "{name}: an edge is used twice");
                assert!(once.iter().all(|&(a, b)| once.contains(&(b, a))), "{name}: not closed");
                let area = 0.5 * sides as f32 * 0.16 * (std::f32::consts::TAU / sides as f32).sin();
                assert!((volume(&points, &faces) - area).abs() < 1e-3 * area, "{name}: wrong volume");
            }
        }
    }

    #[test]
    fn flat_points_have_no_hull() {
        assert!(convex_hull(&[Vec3::ZERO, Vec3::X, Vec3::Z, Vec3::ONE.with_y(0.0)]).is_none());
        assert!(convex_hull(&[]).is_none());
    }
}
