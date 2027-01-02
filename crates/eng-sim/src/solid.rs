//! Which cells of a grid a collision shape shuts.

use eng_core::{DVec3, Pose, Vec3};
use eng_ocean::pieces::Cells;
use eng_physics::Shape;

/// The walls that a shape makes in a grid whose cells are this big: a cell is one if its middle lies in something solid.
/// Things thinner than a cell count too: between two cells next to each other that aren't walls, the way from middle to
/// middle is free. So nothing that goes from cell to cell gets through, and no surface is off by more than half a cell.
pub(crate) fn walls(shape: &Shape, cells: &Cells, size: f32) -> Vec<bool> {
    let mut solids = Vec::new();
    gather(shape, &Pose::IDENTITY, &mut solids);
    let mut walls = vec![false; cells.len()];
    let strides = [1, cells.count[0], cells.count[0] * cells.count[1]];
    for solid in &solids {
        solid.near(cells, size, |i, middle| walls[i] |= solid.cut(middle, Vec3::ZERO).is_some());
    }
    for solid in &solids {
        solid.near(cells, size, |i, middle| {
            for (axis, stride) in strides.into_iter().enumerate() {
                let next = i + stride;
                if walls[i] || next >= walls.len() || walls[next] {
                    continue;
                }
                if let Some([from, to]) = solid.cut(middle, Vec3::AXES[axis] * size) {
                    walls[if from + to < 1.0 { i } else { next }] = true;
                }
            }
        });
    }
    walls
}

enum Solid {
    /// Where `normal.dot(p) <= far` for each of them, between two corners.
    Planes(Vec<(Vec3, f32)>, [Vec3; 2]),
    /// All that is so near to the line between two points.
    Round([Vec3; 2], f32),
    Triangle([Vec3; 3]),
}

impl Solid {
    fn bounds(&self) -> [Vec3; 2] {
        match self {
            Self::Planes(_, bounds) => *bounds,
            Self::Round([a, b], radius) => [a.min(*b) - *radius, a.max(*b) + *radius],
            Self::Triangle([a, b, c]) => [a.min(*b).min(*c), a.max(*b).max(*c)],
        }
    }

    /// Calls it with the number and the middle of each cell in or next to it.
    fn near(&self, cells: &Cells, size: f32, mut each: impl FnMut(usize, Vec3)) {
        let [low, high] = self.bounds().map(|at| ((at - cells.corner) / size).floor());
        let most = Vec3::from_array(cells.count.map(|count| count as f32)) - 1.0;
        let (low, high) = ((low - 1.0).max(Vec3::ZERO), (high + 1.0).min(most));
        if !low.cmple(high).all() {
            return;
        }
        let [low, high] = [low, high].map(|at| at.to_array().map(|at| at as usize));
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    let middle = cells.corner + (Vec3::new(x as f32, y as f32, z as f32) + 0.5) * size;
                    each(x + cells.count[0] * (y + cells.count[1] * z), middle);
                }
            }
        }
    }

    /// The part of the way from `from` along `way` that lies in it, 0 to 1.
    fn cut(&self, from: Vec3, way: Vec3) -> Option<[f32; 2]> {
        let (mut first, mut last) = (0.0_f32, 1.0_f32);
        match self {
            Self::Planes(planes, _) => {
                for (normal, far) in planes {
                    let (off, goes) = (far - normal.dot(from), normal.dot(way));
                    if goes.abs() < 1e-9 {
                        if off < 0.0 {
                            return None;
                        }
                    } else if goes > 0.0 {
                        last = last.min(off / goes);
                    } else {
                        first = first.max(off / goes);
                    }
                }
            }
            Self::Round([a, b], radius) => {
                // Looked at in a few places, for it is as thick as a post.
                let inside = |part: f32| {
                    let at = from + way * part;
                    let line = *b - *a;
                    let along = ((at - *a).dot(line) / line.length_squared().max(1e-12)).clamp(0.0, 1.0);
                    at.distance_squared(*a + line * along) <= radius * radius
                };
                let mut parts = (0..=8).map(|n| n as f32 / 8.0).filter(|part| inside(*part));
                first = parts.next()?;
                last = parts.next_back().unwrap_or(first);
            }
            Self::Triangle([a, b, c]) => {
                let normal = (*b - *a).cross(*c - *a);
                let goes = normal.dot(way);
                if goes == 0.0 {
                    return None;
                }
                first = normal.dot(*a - from) / goes;
                last = first;
                let at = from + way * first;
                let side = |a: Vec3, b: Vec3| (b - a).cross(at - a).dot(normal) >= 0.0;
                if !(0.0..=1.0).contains(&first) || !(side(*a, *b) && side(*b, *c) && side(*c, *a)) {
                    return None;
                }
            }
        }
        (first <= last).then_some([first, last])
    }
}

/// The same as [`gather`] for one part of a shape.
fn gather_part((own, shape): &(Pose, Shape), pose: &Pose, all: &mut Vec<Solid>) {
    let position: DVec3 = pose.point_to_world(own.position);
    gather(shape, &Pose { position, rotation: pose.rotation * own.rotation }, all);
}

/// Every simple solid in a shape. Ground is far larger than anything that holds water, so it isn't among them.
fn gather(shape: &Shape, pose: &Pose, all: &mut Vec<Solid>) {
    let at = |point: Vec3| pose.point_to_world(point.as_dvec3()).as_vec3();
    match shape {
        Shape::Box { half } => {
            let corner = |n: u32| {
                let side = |bit: u32| if n >> bit & 1 > 0 { 1.0 } else { -1.0 };
                *half * Vec3::new(side(0), side(1), side(2))
            };
            all.push(hull(&(0..8).map(|n| at(corner(n))).collect::<Vec<_>>()));
        }
        Shape::Hull { points } => all.push(hull(&points.iter().map(|point| at(*point)).collect::<Vec<_>>())),
        Shape::Cylinder { half_height, radius } => {
            all.push(hull(&eng_physics::rims(*half_height, *radius, 16).map(at).collect::<Vec<_>>()));
        }
        Shape::Sphere { radius } => all.push(Solid::Round([at(Vec3::ZERO); 2], *radius)),
        Shape::Capsule { half_height, radius } => {
            all.push(Solid::Round([at(Vec3::Y * *half_height), at(Vec3::NEG_Y * *half_height)], *radius));
        }
        Shape::Compound { parts } => parts.iter().for_each(|part| gather_part(part, pose, all)),
        Shape::Parts(parts) => parts.there().for_each(|part| gather_part(part, pose, all)),
        Shape::Mesh { vertices, triangles } => {
            all.extend(triangles.iter().map(|corners| Solid::Triangle(corners.map(|i| at(vertices[i as usize])))));
        }
        Shape::Ground(_) | Shape::FromModel => {}
    }
}

/// The smallest solid without dents around some points.
fn hull(points: &[Vec3]) -> Solid {
    let low = points.iter().copied().reduce(Vec3::min).unwrap_or_default();
    let high = points.iter().copied().reduce(Vec3::max).unwrap_or_default();
    // Corners that rounding has moved apart still lie in one plane.
    let near = 1e-4 * (high - low).max_element().max(1.0);
    let mut planes: Vec<(Vec3, f32)> = Vec::new();
    for (i, a) in points.iter().enumerate() {
        for (j, b) in points.iter().enumerate().skip(i + 1) {
            for c in &points[j + 1..] {
                let Some(normal) = (*b - *a).cross(*c - *a).try_normalize() else { continue };
                for normal in [normal, -normal] {
                    let far = normal.dot(*a);
                    let new = planes.iter().all(|(other, _)| other.dot(normal) < 1.0 - 1e-6);
                    if new && points.iter().all(|point| normal.dot(*point) <= far + near) {
                        planes.push((normal, far));
                    }
                }
            }
        }
    }
    Solid::Planes(planes, [low, high])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A leaning plank much thinner than a cell across a box, of each kind of shape that can be one.
    #[test]
    fn nothing_gets_through_a_thin_leaning_plank() {
        let rotation = eng_core::DQuat::from_rotation_x(0.4) * eng_core::DQuat::from_rotation_z(0.2);
        let half = Vec3::new(4.0, 0.01, 4.0);
        let corner = |n: u32| half * Vec3::new(n as f32 % 2.0 * 2.0 - 1.0, 1.0, (n / 2) as f32 * 2.0 - 1.0);
        let vertices: Vec<Vec3> = (0..4).map(corner).collect();
        let points = vertices.iter().flat_map(|top| [*top, top.with_y(-half.y)]).collect();
        let sheet = Shape::Mesh { vertices, triangles: vec![[0, 1, 3], [0, 3, 2]] };
        for plank in [Shape::Box { half }, Shape::Hull { points }, sheet] {
            let shape = Shape::Compound { parts: vec![(Pose { position: DVec3::ZERO, rotation }, plank)] };
            let cells = Cells { count: [20; 3], corner: Vec3::splat(-2.0) };
            let walls = walls(&shape, &cells, 0.2);
            let share = walls.iter().filter(|wall| **wall).count() as f32 / 400.0;
            // One cell thick, and a little more where it goes down a stair.
            assert!((1.0..2.0).contains(&share), "{share}");
            let mut seen = walls.clone();
            let mut next = vec![[0, 19, 0]];
            while let Some(at) = next.pop() {
                assert_ne!(at, [19, 0, 19], "a way through");
                for axis in 0..3 {
                    for step in [-1, 1] {
                        let mut to: [i32; 3] = at;
                        to[axis] += step;
                        let i = (to[0] + 20 * (to[1] + 20 * to[2])) as usize;
                        if (0..20).contains(&to[axis]) && !std::mem::replace(&mut seen[i], true) {
                            next.push(to);
                        }
                    }
                }
            }
        }
    }
}
