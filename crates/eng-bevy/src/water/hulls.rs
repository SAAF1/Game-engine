//! Packs each ship's closed `interior_mask` for the shader, which tests every water pixel against it.
//!
//! The test looks straight up from the pixel, in the ship's own space, and counts the mask triangles
//! it leaves through minus the ones it enters through. Anything but zero means inside, also where
//! parts of a mask overlap. It only depends on where the water is, so it works from any camera, also
//! one inside the hull, and never touches water that is merely seen past or through the ship.
//! A grid of cells keeps the count to a few triangles.

use super::grid::{PATCH_BEHIND, PATCH_SIDE};
use bevy::{prelude::*, render::render_resource::ShaderType};
use eng_assets::MaskMesh;
use std::collections::HashMap;

/// The shader's array size. With more ships than this, the nearest ones in view are used.
pub const MAX_HULLS: usize = 8;
const CELLS_ALONG: f32 = 48.0;
/// Foam is drawn up to this far from the hull, in metres.
const FOAM_REACH: f32 = 5.0;
const FOAM_CELL: f32 = 0.5;
const NO_FOAM: f32 = 1000.0;

/// One ship in the shader's uniform. Everything but `ship_from_render` is fixed when it is packed.
#[derive(ShaderType, Clone, Copy, Default, Debug)]
pub struct HullTerm {
    pub ship_from_render: Mat4,
    low: Vec3,
    cells_per_metre: f32,
    high: Vec3,
    /// Where this ship's lists start in the buffer.
    first_cell: u32,
    cells: UVec2,
    foam_size: UVec2,
    foam_low: Vec2,
    foam_per_metre: f32,
    first_foam: u32,
}

/// The rectangle of fine water around a ship, on the undisturbed sea.
#[derive(ShaderType, Clone, Copy, Default, Debug)]
pub struct Patch {
    /// In Bevy's space.
    pub center: Vec2,
    /// Towards the ship's stern, as (x, z).
    pub astern: Vec2,
    /// Across and along the ship.
    pub half_size: Vec2,
    pub spare: Vec2,
}

impl Patch {
    /// `corners` hold the hull in its own space. `position` is in Bevy's.
    pub fn around([low, high]: [Vec3; 2], position: Vec3, rotation: Quat) -> Self {
        let astern = (rotation * Vec3::Z).xz();
        // A ship standing on its bow or stern has no direction, and any will do.
        let astern = astern.try_normalize().unwrap_or(Vec2::Y);
        let across = Vec2::new(astern.y, -astern.x);
        let (mut from, mut to) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for i in 0..8 {
            let corner = Vec3::new([low.x, high.x][i & 1], [low.y, high.y][i >> 1 & 1], [low.z, high.z][i >> 2]);
            let flat = (rotation * corner).xz();
            let place = Vec2::new(flat.dot(across), flat.dot(astern));
            (from, to) = (from.min(place), to.max(place));
        }
        from -= PATCH_SIDE;
        to += Vec2::new(PATCH_SIDE, PATCH_BEHIND);
        let middle = (from + to) / 2.0;
        Self {
            center: position.xz() + across * middle.x + astern * middle.y,
            astern,
            half_size: (to - from) / 2.0,
            spare: Vec2::ZERO,
        }
    }
}

/// Appends a ship to `buffer`. `waterline` is the height of calm water in the ship's own space.
pub fn pack(mask: &MaskMesh, waterline: Option<f32>, buffer: &mut Vec<Vec4>) -> Result<HullTerm, String> {
    check_closed(mask)?;
    let (low, high) = bounds(&mask.vertices).ok_or("it has no vertices")?;
    let size = high - low;
    if size.min_element() <= 0.0 {
        return Err("it is flat".into());
    }

    let cells_per_metre = CELLS_ALONG / size.x.max(size.z);
    let cells = UVec2::new(
        (size.x * cells_per_metre).ceil().max(1.0) as u32,
        (size.z * cells_per_metre).ceil().max(1.0) as u32,
    );
    // The same sum as in the shader, so that rounding can't put a point and its triangle in different cells.
    let cell = |at: f32, low: f32, count: u32| (((at - low) * cells_per_metre).floor().max(0.0) as u32).min(count - 1);
    let mut lists = vec![Vec::new(); (cells.x * cells.y) as usize];
    for corners in mask.triangles.iter().map(|t| t.map(|i| mask.vertices[i as usize])) {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        // Seen from above, an upright wall is a line. Nothing is ever under it.
        if normal.y.abs() <= 1e-6 * normal.length() {
            continue;
        }
        let (from, to) = bounds(&corners).expect("three corners");
        for z in cell(from.z, low.z, cells.y)..=cell(to.z, low.z, cells.y) {
            for x in cell(from.x, low.x, cells.x)..=cell(to.x, low.x, cells.x) {
                lists[(z * cells.x + x) as usize].push((corners, normal));
            }
        }
    }
    // Whole numbers up to 16 million are exact in `f32`.
    let first_cell = buffer.len() as u32;
    let mut next = first_cell + lists.len() as u32;
    for list in &lists {
        let count = list.len() as u32;
        buffer.push(Vec4::new(next as f32, count as f32, 0.0, 0.0));
        next += count * 3;
    }
    for ([a, b, c], n) in lists.into_iter().flatten() {
        // Height of the triangle's plane: `a.y + tilt · (p - a.xz)`.
        let tilt = Vec2::new(-n.x, -n.z) / n.y;
        buffer.push(Vec4::new(a.x, a.z, b.x, b.z));
        buffer.push(Vec4::new(c.x, c.z, tilt.x, tilt.y));
        buffer.push(Vec4::new(a.y, n.y.signum(), 0.0, 0.0));
    }

    let mut term = HullTerm { low, high, cells_per_metre, first_cell, cells, ..default() };
    let outline = outline(mask, waterline.unwrap_or((low.y + high.y) / 2.0));
    term.foam_low = low.xz() - FOAM_REACH;
    term.foam_per_metre = 1.0 / FOAM_CELL;
    term.foam_size = ((size.xz() + 2.0 * FOAM_REACH) / FOAM_CELL).ceil().as_uvec2() + 1;
    term.first_foam = buffer.len() as u32;
    let distances: Vec<f32> = (0..term.foam_size.x * term.foam_size.y)
        .map(|i| {
            let node = UVec2::new(i % term.foam_size.x, i / term.foam_size.x);
            distance_outside(&outline, term.foam_low + node.as_vec2() * FOAM_CELL)
        })
        .collect();
    buffer.extend(distances.chunks(4).map(|part| {
        let mut four = [NO_FOAM; 4];
        four[..part.len()].copy_from_slice(part);
        Vec4::from(four)
    }));
    Ok(term)
}

pub fn bounds(points: &[Vec3]) -> Option<(Vec3, Vec3)> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(low, high), p| (low.min(*p), high.max(*p))))
}

/// Counting triangles only works if there are no holes.
fn check_closed(mask: &MaskMesh) -> Result<(), String> {
    if !mask.vertices.iter().all(|v| v.is_finite()) {
        return Err("a corner isn't a finite number".into());
    }
    // Cookers may repeat a corner for each triangle, so compare places instead of indices.
    // Adding 0.0 turns -0.0, which mirroring leaves behind, into 0.0.
    let place = |i: u32| mask.vertices.get(i as usize).map(|v| v.to_array().map(|part| (part + 0.0).to_bits()));
    let mut edges: HashMap<_, i32> = HashMap::new();
    for [a, b, c] in &mask.triangles {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let (Some(from), Some(to)) = (place(*from), place(*to)) else {
                return Err("a triangle uses a vertex that doesn't exist".into());
            };
            if from < to {
                *edges.entry((from, to)).or_default() += 1;
            } else {
                *edges.entry((to, from)).or_default() -= 1;
            }
        }
    }
    let open = edges.values().filter(|count| **count != 0).count();
    if open == 0 { Ok(()) } else { Err(format!("it isn't closed: {open} edges have no matching neighbour")) }
}

/// How many separate parts of a mask face the other way than its largest part. Where such a part overlaps
/// another, the two cancel out and water shows.
pub fn parts_facing_wrong(mask: &MaskMesh) -> usize {
    // Triangles belong together if they share an edge. A shared corner isn't enough: separate parts may touch
    // there. `part[i]` leads to the first triangle of the part that triangle `i` belongs to.
    let place = |i: u32| mask.vertices[i as usize].to_array().map(|part| (part + 0.0).to_bits());
    let mut part: Vec<usize> = (0..mask.triangles.len()).collect();
    fn first(part: &mut [usize], mut i: usize) -> usize {
        while part[i] != i {
            part[i] = part[part[i]];
            i = part[i];
        }
        i
    }
    let mut edges = HashMap::new();
    for (i, [a, b, c]) in mask.triangles.iter().enumerate() {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let (from, to) = (place(*from), place(*to));
            let neighbour = *edges.entry((from.min(to), from.max(to))).or_insert(i);
            let (one, other) = (first(&mut part, i), first(&mut part, neighbour));
            part[one] = other;
        }
    }
    let mut volumes: HashMap<usize, f64> = HashMap::new();
    for (i, t) in mask.triangles.iter().enumerate() {
        let [a, b, c] = t.map(|i| mask.vertices[i as usize].as_dvec3());
        *volumes.entry(first(&mut part, i)).or_default() += a.dot(b.cross(c)) / 6.0;
    }
    let largest = volumes.values().copied().max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0);
    volumes.values().filter(|volume| **volume * largest < 0.0).count()
}

impl HullTerm {
    /// A sphere around the ship's origin that holds the whole mask.
    pub fn radius(&self) -> f32 {
        self.low.abs().max(self.high.abs()).length()
    }
}

/// Whether `p` is inside the mask, by the same rule as the shader's: straight up, more triangles lead out than in.
pub fn is_inside(mask: &MaskMesh, p: Vec3) -> bool {
    let mut out = 0.0;
    for [a, b, c] in mask.triangles.iter().map(|t| t.map(|i| mask.vertices[i as usize])) {
        let crosses = |a: Vec3, b: Vec3| {
            let (low, high) = if a.z < b.z { (a, b) } else { (b, a) };
            (a.z > p.z) != (b.z > p.z) && p.x < low.x + (p.z - low.z) / (high.z - low.z) * (high.x - low.x)
        };
        if (crosses(a, b) != crosses(b, c)) == crosses(c, a) {
            continue;
        }
        let n = (b - a).cross(c - a);
        if n.y != 0.0 && a.y - ((p.x - a.x) * n.x + (p.z - a.z) * n.z) / n.y > p.y {
            out += n.y.signum();
        }
    }
    out != 0.0
}

/// Where the mask's surface crosses the height `y`, as line pieces seen from above.
pub fn outline(mask: &MaskMesh, y: f32) -> Vec<[Vec2; 2]> {
    let mut pieces = Vec::new();
    for corners in mask.triangles.iter().map(|t| t.map(|i| mask.vertices[i as usize])) {
        let crossings: Vec<Vec2> = [(0, 1), (1, 2), (2, 0)]
            .iter()
            .map(|&(a, b)| (corners[a], corners[b]))
            .filter(|(a, b)| (a.y > y) != (b.y > y))
            .map(|(a, b)| a.lerp(b, (y - a.y) / (b.y - a.y)).xz())
            .collect();
        if let [a, b] = crossings[..] {
            pieces.push([a, b]);
        }
    }
    pieces
}

/// Distance from `p` to the outline, or 0 inside it.
fn distance_outside(outline: &[[Vec2; 2]], p: Vec2) -> f32 {
    let mut nearest = NO_FOAM;
    let mut inside = false;
    for [a, b] in outline {
        let along = b - a;
        let t = ((p - a).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
        nearest = nearest.min(p.distance(a + along * t));
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) * along.x / along.y {
            inside = !inside;
        }
    }
    if inside { 0.0 } else { nearest }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> MaskMesh {
        let corner = |i: u32| Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32) * 2.0;
        let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        MaskMesh {
            vertices: (0..8).map(corner).collect(),
            triangles: quads.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).collect(),
        }
    }

    #[test]
    fn a_mask_with_a_hole_is_refused() {
        let mut buffer = Vec::new();
        assert!(pack(&cube(), None, &mut buffer).is_ok());
        let mut open = cube();
        open.triangles.pop();
        assert!(pack(&open, None, &mut buffer).unwrap_err().contains("closed"));
    }

    #[test]
    fn inside_is_told_from_outside() {
        // The cube reaches from 0 to 2.
        let inside = |x, y, z| is_inside(&cube(), Vec3::new(x, y, z));
        assert!(inside(1.0, 1.0, 1.1) && inside(0.1, 1.9, 0.2));
        assert!(!inside(1.0, 2.1, 1.1) && !inside(1.0, -0.1, 1.1) && !inside(-0.1, 1.0, 1.1) && !inside(1.0, 1.0, 2.1));
    }

    #[test]
    fn a_part_that_faces_the_wrong_way_is_noticed() {
        let cube_at = |x: f32, flipped: bool| {
            let mut part = cube();
            part.vertices.iter_mut().for_each(|v| v.x += x);
            if flipped {
                part.triangles.iter_mut().for_each(|t| t.swap(0, 1));
            }
            part
        };
        let both = |a: MaskMesh, b: MaskMesh| {
            let after = a.vertices.len() as u32;
            MaskMesh {
                vertices: [a.vertices, b.vertices].concat(),
                triangles: a.triangles.into_iter().chain(b.triangles.iter().map(|t| t.map(|i| i + after))).collect(),
            }
        };
        let wrong = |a, b| parts_facing_wrong(&both(cube_at(0.0, a), cube_at(0.7, b)));
        assert_eq!((wrong(false, false), wrong(true, true)), (0, 0), "facing the same way is enough");
        assert_eq!((wrong(false, true), wrong(true, false)), (1, 1));

        // The smaller one stands on a corner of the bigger one.
        let mut small = cube_at(0.0, true);
        small.vertices.iter_mut().for_each(|v| *v = *v * 0.5 + 2.0);
        assert_eq!(parts_facing_wrong(&both(cube_at(0.0, false), small)), 1);
    }

    #[test]
    fn corners_are_compared_by_value() {
        let mut buffer = Vec::new();
        // Zero and minus zero are the same place. Each triangle gets its own corners, as cookers write them.
        let mut mirrored = MaskMesh { vertices: Vec::new(), triangles: Vec::new() };
        for (n, triangle) in cube().triangles.iter().enumerate() {
            let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
            let first = mirrored.vertices.len() as u32;
            mirrored.vertices.extend(triangle.map(|i| {
                let v = cube().vertices[i as usize];
                Vec3::from(v.to_array().map(|part| if part == 0.0 { 0.0 * sign } else { part }))
            }));
            mirrored.triangles.push([first, first + 1, first + 2]);
        }
        assert!(pack(&mirrored, None, &mut buffer).is_ok());

        let mut broken = cube();
        broken.vertices[3].y = f32::NAN;
        assert!(pack(&broken, None, &mut buffer).unwrap_err().contains("number"));
    }

    #[test]
    fn foam_knows_how_far_the_hull_is() {
        let outline = outline(&cube(), 1.0);
        assert_eq!(distance_outside(&outline, Vec2::new(1.0, 0.7)), 0.0);
        assert!((distance_outside(&outline, Vec2::new(5.0, 1.0)) - 3.0).abs() < 1e-6);
        assert!((distance_outside(&outline, Vec2::new(-3.0, -4.0)) - 5.0).abs() < 1e-6);
    }
}
