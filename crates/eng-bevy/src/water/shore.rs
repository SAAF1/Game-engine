//! Shallow water and the edge of the land, in the picture only.
//!
//! The simulation's waves know nothing of the sea floor. Where the water is shallower than [`PARTS`], the picture
//! slowly leaves them for waves that do: they slow down, crowd together, turn towards the beach, break and run
//! up it. Around a floating hull the simulation's waves stay, however shallow it is.
//!
//! The floor comes from the collision shapes of everything static. Nothing under the water means deep.

use super::sea::Swell;
use crate::{
    scene::{Origin, SceneData, to_render},
    shapes,
};
use bevy::{
    camera::primitives::{Aabb, Frustum},
    mesh::Indices,
    prelude::*,
    render::render_resource::ShaderType,
};
use eng_core::{DVec3, Pose};
use eng_physics::{BodyKind, Layer, Shape};
use eng_sim::Object;
use std::f64::consts::TAU;

/// In water this deep, in metres, the picture starts to leave the simulated waves, and at the second depth it has
/// left them.
const PARTS: [f32; 2] = [4.5, 1.5];
/// Higher waves break further out. The same two depths as a share of their height, and the most the first can be.
const PARTS_OF_HEIGHT: [f32; 2] = [4.5, 2.2];
const DEEPEST_PART: f32 = 9.0;
/// Ground above this never gets wet.
const DRY: f32 = 4.0;
const MOST_NODES: f32 = 512.0;
const DEEP: f32 = -1000.0;
/// The time from places no wave gets ashore from.
const NEVER: f32 = 1e6;
/// Even the thinnest water moves a little. Metres of depth.
const THINNEST: f32 = 0.15;
/// Metres to each side over which the way up the beach is smoothed, three times.
const SMOOTH: f32 = 12.0;

/// The sea floor as a grid of heights, in the world.
pub struct Floor {
    pub low: DVec3,
    cell: f32,
    size: UVec2,
    /// The highest ground at each node, also far above the water.
    land: Vec<f32>,
    /// For each node: height, seconds a wave needs from here to the shore, and the way it goes (x, z).
    pub nodes: Vec<Vec4>,
    /// For each node: the way ashore for a whole stretch of coast, also on dry land. Shorter where shores to several
    /// sides pull at it.
    coast: Vec<Vec2>,
}

#[derive(ShaderType, Clone, Copy, Default, Debug)]
pub struct ShoreTerm {
    /// In Bevy's space.
    pub low: Vec2,
    nodes_per_metre: f32,
    /// Where the nodes start in the buffer.
    first: u32,
    /// All zero without a shore.
    size: UVec2,
    /// Which way the waves go out at sea.
    travel: Vec2,
    /// Of the waves that reach the shore: turns per second, turns so far, height out at sea, and how high they run
    /// up the beach.
    rate: f32,
    turns: f32,
    height: f32,
    run_up: f32,
    /// See [`PARTS`].
    pub parts: Vec2,
    /// How far from the camera waves curl over, see [`super::breaker`].
    pub curls: f32,
}

pub fn parts(height: f32) -> Vec2 {
    let [begin, end] = [0, 1].map(|i| PARTS[i].max(PARTS_OF_HEIGHT[i] * height));
    let begin = begin.min(DEEPEST_PART - 1.0);
    Vec2::new(begin, end.min(0.6 * begin))
}

fn is_ground(object: &Object) -> bool {
    object.body.kind == BodyKind::Static && object.body.layer == Layer::World
}

/// Names of everything that makes up the ground, and where it is.
pub fn ground(data: &SceneData) -> Vec<(String, Pose)> {
    data.scenario.objects.iter().filter(|o| is_ground(o)).map(|o| (o.name.clone(), o.body.pose)).collect()
}

impl ShoreTerm {
    pub fn exists(&self) -> bool {
        self.size != UVec2::ZERO
    }

    /// None of the shore's own waves, or what runs up the beach, gets higher over the sea's middle level.
    pub fn highest(&self) -> f32 {
        0.2 + 2.0 * self.height
    }

    /// Whether any place the ground could show through may be in the picture.
    pub fn in_view(&self, level: f32, frustum: &Frustum) -> bool {
        let half = 0.5 * self.size.as_vec2() / self.nodes_per_metre;
        let middle = self.low + half;
        // No wave of the shore's own carries water further than this.
        let more = 5.0 + self.highest();
        let half_extents = Vec3::new(half.x + more, more, half.y + more).into();
        let space = Aabb { center: Vec3::new(middle.x, level, middle.y).into(), half_extents };
        self.exists() && frustum.intersects_obb_identity(&space)
    }
}

impl Floor {
    pub fn new(data: &SceneData) -> Option<Self> {
        let mut triangles = Vec::new();
        for object in data.scenario.objects.iter().filter(|o| is_ground(o)) {
            let body = &object.body;
            let from_model = || data.models.get(&object.name).and_then(|m| m.colliders.as_ref());
            let shape = if let Shape::FromModel = body.shape { from_model() } else { Some(&body.shape) };
            triangles.extend(shape.map(|shape| solid(shape, body.pose)).unwrap_or_default());
        }
        Self::from_triangles(&triangles)
    }

    pub(super) fn from_triangles(triangles: &[[DVec3; 3]]) -> Option<Self> {
        // Only the strip where land and shallow water meet matters.
        let deepest = -DEEPEST_PART as f64;
        let near = |t: &&[DVec3; 3]| {
            let heights = t.map(|p| p.y);
            let (low, high) = heights.iter().fold((f64::MAX, f64::MIN), |(l, h), y| (l.min(*y), h.max(*y)));
            low < DRY as f64 && high > deepest && (t[1] - t[0]).cross(t[2] - t[0]).y.abs() > 1e-9
        };
        let near: Vec<_> = triangles.iter().filter(near).collect();
        let (mut low, mut high) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for p in near.iter().copied().flatten() {
            (low, high) = (low.min(*p), high.max(*p));
        }
        if near.is_empty() || high.y < -(DEEPEST_PART as f64) {
            return None;
        }
        (low, high) = (low - 2.0, high + 2.0);
        let extent = (high - low).as_vec3();
        let cell = (extent.x.max(extent.z) / (MOST_NODES - 1.0)).max(1.0);
        let size = (extent.xz() / cell).ceil().as_uvec2() + 1;
        let land = highest(triangles.iter(), low, cell, size);
        let mut heights = highest(near.into_iter(), low, cell, size);
        let times = travel_times(&heights, size, cell);
        // A shoal that no land belongs to has no beach for waves to run to. The simulation's waves stay there.
        for (height, time) in heights.iter_mut().zip(&times) {
            if *time >= NEVER {
                *height = DEEP;
            }
        }
        let at = |x: u32, z: u32| times[(z.min(size.y - 1) * size.x + x.min(size.x - 1)) as usize];
        let nodes = (0..size.x * size.y)
            .map(|i| {
                let (x, z) = (i % size.x, i / size.x);
                // Over three nodes to each side, so that the way ashore turns smoothly.
                let way =
                    Vec2::new(at(x.saturating_sub(3), z) - at(x + 3, z), at(x, z.saturating_sub(3)) - at(x, z + 3));
                let way = way.normalize_or_zero();
                Vec4::new(heights[i as usize], times[i as usize], way.x, way.y)
            })
            .collect();
        let coast = coast(&heights, &times, size, cell);
        Some(Self { low, cell, size, land, nodes, coast })
    }

    /// Metres of still water. Below 0 is dry land.
    pub fn depth(&self, x: f64, z: f64) -> f32 {
        let at = (DVec3::new(x, 0.0, z) - self.low).as_vec3().xz() / self.cell;
        let node = at.round().as_ivec2();
        let inside = node.cmpge(IVec2::ZERO).all() && node.cmplt(self.size.as_ivec2()).all();
        if inside { -self.land[(node.y as u32 * self.size.x + node.x as u32) as usize] } else { -DEEP }
    }

    /// The nodes as the shader's `unpacked` reads them, with both ways in one.
    pub fn packed(&self) -> impl Iterator<Item = Vec4> {
        self.nodes.iter().zip(&self.coast).map(|(node, coast)| {
            // 12 bits each. A number that large is still exact.
            let steps = |way: Vec2| ((way.clamp(Vec2::NEG_ONE, Vec2::ONE) + 1.0) * 2047.0).round();
            let both = steps(node.zw()) + 4096.0 * steps(*coast);
            Vec4::new(node.x, node.y, both.x, both.y)
        })
    }

    /// The cells between nodes where some of the ground lies between two heights: their low and high corners, in metres
    /// from the floor's own.
    pub fn cells(&self, from: f32, to: f32) -> impl Iterator<Item = (Vec2, Vec2)> {
        let height = |at: UVec2| self.nodes[(at.y * self.size.x + at.x) as usize].x;
        let cells = self.size.saturating_sub(UVec2::ONE);
        let all = (0..cells.y).flat_map(move |y| (0..cells.x).map(move |x| UVec2::new(x, y)));
        all.filter_map(move |at| {
            let corners = [at, at + UVec2::X, at + UVec2::Y, at + UVec2::ONE].map(height);
            let (low, high) = corners.iter().fold((f32::MAX, f32::MIN), |(l, h), c| (l.min(*c), h.max(*c)));
            (low <= to && high >= from).then(|| (at.as_vec2() * self.cell, (at + UVec2::ONE).as_vec2() * self.cell))
        })
    }

    /// For each node, how many nodes it is along either axis, whichever is more, to a cell where water is shallower than
    /// `deep`. Four to a vector. The shader's `far_from_shore` looks here.
    pub fn far_from(&self, deep: f32) -> Vec<Vec4> {
        let (wide, high) = (self.size.x as usize, self.size.y as usize);
        // Further than any two nodes are apart.
        let mut away = vec![2.0 * (wide + high) as f32; wide * high];
        // A hair deeper, because the shader's numbers are rounded.
        for (from, to) in self.cells(-deep - 0.01, f32::MAX) {
            let [from, to] = [from, to].map(|at| (at / self.cell).round().as_uvec2());
            for (x, z) in [(from.x, from.y), (to.x, from.y), (from.x, to.y), (to.x, to.y)] {
                away[z as usize * wide + x as usize] = 0.0;
            }
        }
        // Forwards and backwards once each is exact for steps to all eight neighbours.
        for back in [false, true] {
            for n in 0..wide * high {
                let n = if back { wide * high - 1 - n } else { n };
                let (x, z) = ((n % wide) as i64, (n / wide) as i64);
                let side = if back { 1 } else { -1 };
                for (i, j) in [(-1, side), (0, side), (1, side), (side, 0)] {
                    let (x, z) = (x + i, z + j);
                    if x >= 0 && z >= 0 && x < wide as i64 && z < high as i64 {
                        away[n] = away[n].min(away[z as usize * wide + x as usize] + 1.0);
                    }
                }
            }
        }
        let four = |four: &[f32]| Vec4::from_array(std::array::from_fn(|i| four.get(i).copied().unwrap_or(0.0)));
        away.chunks(4).map(four).collect()
    }

    /// `first` is where the nodes start in the buffer.
    pub fn term(&self, first: u32, swell: &Swell, origin: &Origin, time: f64) -> ShoreTerm {
        let main = swell.main;
        let rate = main.angular_frequency() / TAU;
        let [x, z] = main.direction();
        ShoreTerm {
            low: to_render(self.low, origin).xz(),
            nodes_per_metre: 1.0 / self.cell,
            first,
            size: self.size,
            travel: Vec2::new(x as f32, z as f32),
            rate: rate as f32,
            // The shader's random numbers repeat after this many waves.
            turns: (rate * time).rem_euclid(256.0) as f32,
            height: swell.significant,
            // About what is measured on beaches of pebbles and sand.
            run_up: 0.5 * swell.significant,
            parts: parts(swell.significant),
            curls: 0.0,
        }
    }
}

/// The highest point of the triangles at each node of a grid that begins at `low`.
fn highest<'a>(triangles: impl Iterator<Item = &'a [DVec3; 3]>, low: DVec3, cell: f32, size: UVec2) -> Vec<f32> {
    let mut heights = vec![DEEP; (size.x * size.y) as usize];
    for t in triangles {
        let [a, b, c] = t.map(|p| (p - low).as_vec3() / Vec3::new(cell, 1.0, cell));
        let area = (b - a).xz().perp_dot((c - a).xz());
        let from = a.min(b).min(c).ceil().max(Vec3::ZERO).xz().as_uvec2();
        let to = a.max(b).max(c).floor().xz().as_uvec2().min(size - 1);
        for z in from.y..=to.y {
            for x in from.x..=to.x {
                let p = Vec2::new(x as f32, z as f32) - a.xz();
                let (v, w) = (p.perp_dot((c - a).xz()) / area, (b - a).xz().perp_dot(p) / area);
                if v >= -1e-4 && w >= -1e-4 && v + w <= 1.0001 {
                    let height = low.y as f32 + a.y + v * (b.y - a.y) + w * (c.y - a.y);
                    let node = &mut heights[(z * size.x + x) as usize];
                    *node = node.max(height);
                }
            }
        }
    }
    heights
}

/// A collision shape's triangles in the world.
fn solid(shape: &Shape, pose: Pose) -> Vec<[DVec3; 3]> {
    let mut out = Vec::new();
    for (mut mesh, at) in shapes::meshes(shape).0 {
        // Bevy only lists the triangles of meshes with indices.
        if mesh.indices().is_none() {
            mesh.insert_indices(Indices::U32((0..mesh.count_vertices() as u32).collect()));
        }
        let place = |p: Vec3| pose.point_to_world(at.transform_point(p).as_dvec3());
        match mesh.triangles() {
            Ok(triangles) => out.extend(triangles.map(|t| t.vertices.map(place))),
            Err(problem) => error!("the water can't see part of the ground: {problem}"),
        }
    }
    out
}

/// Seconds that a wave needs from each node to the nearest land. In shallow water it runs at `√(g · depth)`, so
/// lines of equal time are the lines its crests take, bent towards the beach.
fn travel_times(heights: &[f32], size: UVec2, cell: f32) -> Vec<f32> {
    let (width, height) = (size.x as i64, size.y as i64);
    let slow: Vec<f32> = heights.iter().map(|h| cell / (9.81 * (-h).clamp(THINNEST, 60.0)).sqrt()).collect();
    // The water's edge lies between nodes. Counted from the nodes, it would be a staircase.
    let start = |n: usize| {
        if heights[n] >= 0.0 {
            return 0.0;
        }
        let (x, z) = (n as i64 % width, n as i64 / width);
        let to_land = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(i, j)| {
            let (x, z) = (x + i, z + j);
            let inside = x >= 0 && z >= 0 && x < width && z < height;
            let land = if inside { heights[(z * width + x) as usize] } else { DEEP };
            if land >= 0.0 && heights[n] > DEEP { -heights[n] / (land - heights[n]) } else { f32::MAX }
        });
        // With land on two sides, the edge runs across the cell at a slant.
        let (a, b) = (to_land[0].min(to_land[1]), to_land[2].min(to_land[3]));
        let away = if a.max(b) < f32::MAX { a * b / a.hypot(b).max(1e-6) } else { a.min(b) };
        if away < f32::MAX { away * slow[n] } else { NEVER }
    };
    let mut times: Vec<f32> = (0..heights.len()).map(start).collect();
    // Fast sweeping: each pass carries times on in one of the four diagonal directions.
    for sweep in 0..8 {
        for i in 0..height {
            let z = if sweep & 1 == 0 { i } else { height - 1 - i };
            for j in 0..width {
                let x = if sweep & 2 == 0 { j } else { width - 1 - j };
                let n = (z * width + x) as usize;
                // Where the ground isn't known, waves don't find a way around it.
                if heights[n] >= 0.0 || heights[n] <= DEEP {
                    continue;
                }
                let get = |x: i64, z: i64| {
                    if x < 0 || z < 0 || x >= width || z >= height { NEVER } else { times[(z * width + x) as usize] }
                };
                let (a, b) = (get(x - 1, z).min(get(x + 1, z)), get(x, z - 1).min(get(x, z + 1)));
                let (low, high, f) = (a.min(b), a.max(b), slow[n]);
                let time = if high - low >= f {
                    low + f
                } else {
                    (low + high + (2.0 * f * f - (high - low).powi(2)).sqrt()) / 2.0
                };
                times[n] = times[n].min(time);
            }
        }
    }
    times
}

/// Foam slides up and down the beach by metres. With [`Floor::nodes`]' ways, which turn at every rock, neighbouring
/// bits of it would slide apart, and tear into streaks.
fn coast(heights: &[f32], times: &[f32], size: UVec2, cell: f32) -> Vec<Vec2> {
    let (wide, high) = (size.x as usize, size.y as usize);
    // Dry land goes on uphill, as if the waves took ever less than no time. Where the ground isn't known, only what is
    // known around it counts.
    let start = |(height, time): (&f32, &f32)| match *height {
        h if h <= DEEP => 0.0,
        h if h >= 0.0 => -2.0 * h.min(2.0),
        _ => time.min(20.0),
    };
    let mut field: Vec<f32> = heights.iter().zip(times).map(start).collect();
    let mut known: Vec<f32> = heights.iter().map(|h| (*h > DEEP) as u32 as f32).collect();
    let reach = (SMOOTH / cell).ceil() as usize;
    // An even blur, three times, is close to a round one.
    for _ in 0..3 {
        for all in [&mut field, &mut known] {
            (0..high).for_each(|z| blur(all, z * wide, 1, wide, reach));
            (0..wide).for_each(|x| blur(all, x, wide, high, reach));
        }
    }
    field.iter_mut().zip(&known).for_each(|(value, known)| *value /= known.max(1e-3));
    let at = |x: usize, z: usize| field[z.min(high - 1) * wide + x.min(wide - 1)];
    (0..wide * high)
        .map(|i| {
            let (x, z) = (i % wide, i / wide);
            let way = Vec2::new(at(x.saturating_sub(1), z) - at(x + 1, z), at(x, z.saturating_sub(1)) - at(x, z + 1));
            let way = way / (2.0 * cell);
            way / (way.length_squared() + 0.05f32.powi(2)).sqrt()
        })
        .collect()
}

/// Replaces each of `count` numbers, `step` apart, by the mean of all up to `reach` to each side. The outermost count
/// as going on for ever.
fn blur(field: &mut [f32], first: usize, step: usize, count: usize, reach: usize) {
    let old: Vec<f32> = (0..count).map(|i| field[first + i * step]).collect();
    let get = |i: isize| old[i.clamp(0, count as isize - 1) as usize] as f64;
    let reach = reach as isize;
    let mut sum: f64 = (-reach..=reach).map(get).sum();
    for i in 0..count as isize {
        field[first + i as usize * step] = (sum / (2 * reach + 1) as f64) as f32;
        sum += get(i + reach + 1) - get(i - reach);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A beach that rises towards +x by 1 in 10, with its edge at x = 0.
    pub fn beach() -> Floor {
        let p = |x: f64, z: f64| DVec3::new(x, x / 10.0, z);
        let (a, b, c, d) = (p(-60.0, -80.0), p(30.0, -80.0), p(-60.0, 80.0), p(30.0, 80.0));
        Floor::from_triangles(&[[a, c, b], [b, c, d]]).unwrap()
    }

    #[test]
    fn waves_slow_down_towards_the_beach() {
        let floor = beach();
        let node = |x: f64| {
            let at = ((DVec3::new(x, 0.0, 0.0) - floor.low).as_vec3() / floor.cell).round();
            floor.nodes[(at.z as u32 * floor.size.x + at.x as u32) as usize]
        };
        assert!((node(-30.0).x + 3.0).abs() < 0.1 && (node(20.0).x - 2.0).abs() < 0.1);
        assert_eq!(node(5.0).y, 0.0);
        // The exact time from a to b is 2 · (√(-a / (g · slope)) - √(-b / (g · slope))). The last stretch counts as
        // evenly deep.
        let last = THINNEST * 10.0;
        let exact = |x: f32| 2.0 * ((-x / 0.981).sqrt() - (last / 0.981).sqrt()) + last / (9.81 * THINNEST).sqrt();
        for x in [-50.0, -30.0, -15.0] {
            assert!((node(x).y / exact(x as f32) - 1.0).abs() < 0.12, "{x}: {} {}", node(x).y, exact(x as f32));
        }
        assert!(node(-30.0).z > 0.99, "{}", node(-30.0));
    }

    #[test]
    fn land_far_above_the_water_is_land_too() {
        let p = |x: f64, z: f64| DVec3::new(x, x / 10.0, z);
        // The second half lies wholly above what waves can reach.
        let strip = |from: f64, to: f64| {
            let (a, b, c, d) = (p(from, -80.0), p(to, -80.0), p(from, 80.0), p(to, 80.0));
            [[a, c, b], [b, c, d]]
        };
        let floor = Floor::from_triangles(&[strip(-60.0, 45.0), strip(45.0, 46.0)].concat()).unwrap();
        for x in [-30.0, 20.0, 45.6] {
            assert!((floor.depth(x, 0.0) + x as f32 / 10.0).abs() < 0.11, "{x}: {}", floor.depth(x, 0.0));
        }
        assert!(floor.depth(-500.0, 0.0) > 100.0);
    }

    #[test]
    fn the_waters_edge_is_no_staircase() {
        // Seen from above, this beach lies at a slant to the nodes.
        let uphill = DVec3::new(0.8, 0.0, 0.6);
        let p = |x: f64, z: f64| DVec3::new(x, DVec3::new(x, 0.0, z).dot(uphill) / 10.0, z);
        let (a, b, c, d) = (p(-60.0, -60.0), p(60.0, -60.0), p(-60.0, 60.0), p(60.0, 60.0));
        let floor = Floor::from_triangles(&[[a, c, b], [b, c, d]]).unwrap();
        // All nodes about 2 m from the edge, away from the corners.
        let times = floor.nodes.iter().enumerate().filter_map(|(i, node)| {
            let at = UVec2::new(i as u32 % floor.size.x, i as u32 / floor.size.x);
            let inside = at.min_element() > 15 && (floor.size - at).min_element() > 15;
            (inside && (node.x + 0.2).abs() < 0.011).then_some(node.y)
        });
        let (least, most) = times.fold((f32::MAX, 0.0_f32), |(a, b), time| (a.min(time), b.max(time)));
        assert!(least > 0.5 && most / least < 1.2, "from {least} to {most} s");
    }

    #[test]
    fn foam_slides_up_a_rocky_beach_without_tearing() {
        // The same beach, with rocks that stand out of the water at its edge.
        let p = |x: f64, z: f64| DVec3::new(x, x / 10.0, z);
        let (a, b, c, d) = (p(-60.0, -80.0), p(30.0, -80.0), p(-60.0, 80.0), p(30.0, 80.0));
        let mut triangles = vec![[a, c, b], [b, c, d]];
        for (x, z) in [(-4.0, -12.0), (-2.0, 3.0), (-6.0, 9.0), (1.0, 20.0)] {
            let q = |i: f64, j: f64| DVec3::new(x + i, 1.0, z + j);
            triangles.push([q(-1.5, -1.5), q(-1.5, 1.5), q(2.0, 0.0)]);
        }
        let floor = Floor::from_triangles(&triangles).unwrap();
        // How far the ways of neighbours are apart, per metre, where foam slides.
        let most = |way: &dyn Fn(usize) -> Vec2| {
            let shift = |i: usize| [i + 1, i + floor.size.x as usize].map(|j| way(j).distance(way(i)) / floor.cell);
            let near = |i: &usize| (-0.6..0.8).contains(&floor.nodes[*i].x);
            (0..floor.nodes.len())
                .filter(near)
                .filter(|i| (20..140).contains(&(i / floor.size.x as usize)))
                .flat_map(shift)
                .fold(0f32, f32::max)
        };
        let (nodes, coast) = (most(&|i| floor.nodes[i].zw()), most(&|i| floor.coast[i]));
        println!("ways turn by {nodes} per metre at the rocks, {coast} smoothed");
        // Foam slides by up to 9 m. Up to about a third of its length it may be drawn out.
        assert!(coast * 9.0 < 0.35 && coast < 0.1 * nodes);
        let ashore = floor.nodes.iter().zip(&floor.coast).filter(|(n, _)| (-1.0..1.0).contains(&n.x));
        assert!(ashore.clone().count() > 1000 && ashore.into_iter().all(|(_, way)| way.x > 0.6));
    }

    /// Against looking at every pair of a node and a cell.
    #[test]
    fn nodes_know_how_far_shallow_water_is() {
        let floor = beach();
        let far = floor.far_from(4.5);
        let shallow: Vec<_> = floor.cells(-4.51, f32::MAX).map(|(a, b)| [a / floor.cell, b / floor.cell]).collect();
        let mut furthest = 0.0f32;
        for i in (0..floor.nodes.len()).step_by(37) {
            let at = UVec2::new(i as u32 % floor.size.x, i as u32 / floor.size.x).as_vec2();
            let to = |[a, b]: &[Vec2; 2]| (*a - at).max(at - *b).max(Vec2::ZERO).max_element().round();
            let nearest = shallow.iter().map(to).fold(f32::MAX, f32::min);
            assert_eq!(far[i / 4][i % 4], nearest, "at {at}");
            furthest = furthest.max(nearest);
        }
        assert!(furthest > 5.0, "{furthest}");
    }

    #[test]
    fn both_ways_fit_into_one_node() {
        let floor = beach();
        for ((node, coast), packed) in floor.nodes.iter().zip(&floor.coast).zip(floor.packed()) {
            // As in `swash.wesl`.
            let high = (packed.zw() / 4096.0).floor();
            let way = (packed.zw() - 4096.0 * high - 2047.0) / 2047.0;
            assert!(way.distance(node.zw()) < 0.001 && ((high - 2047.0) / 2047.0).distance(*coast) < 0.001);
        }
    }

    #[test]
    fn every_kind_of_shape_counts_as_ground() {
        let points = [-1.0, 1.0].into_iter().flat_map(|x| [[x, 0.0, -1.0], [x, 0.0, 1.0], [x, 1.0, 0.0]]);
        let hull = Shape::Hull { points: points.map(Vec3::from).collect() };
        for shape in [Shape::Box { half: Vec3::ONE }, hull] {
            let floor = Floor::from_triangles(&solid(&shape, Pose::IDENTITY)).expect("ground");
            assert!(floor.nodes.iter().any(|n| (n.x - 1.0).abs() < 0.01), "{shape:?}");
        }
    }

    #[test]
    fn open_sea_has_no_shore() {
        let p = |x: f64, z: f64| DVec3::new(x, -30.0, z);
        assert!(Floor::from_triangles(&[[p(0.0, 0.0), p(0.0, 9.0), p(9.0, 0.0)]]).is_none());
        assert!(Floor::from_triangles(&[]).is_none());
        // A shoal without land keeps the simulation's waves.
        let p = |x: f64, z: f64| DVec3::new(x, -2.0, z);
        let shoal = Floor::from_triangles(&[[p(0.0, 0.0), p(0.0, 9.0), p(9.0, 0.0)]]).unwrap();
        assert!(shoal.nodes.iter().all(|n| n.x == DEEP));
    }
}
