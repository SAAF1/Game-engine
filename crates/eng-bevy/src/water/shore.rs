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
use bevy::{mesh::Indices, prelude::*, render::render_resource::ShaderType};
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

/// The sea floor as a grid of heights, in the world.
pub struct Floor {
    pub low: DVec3,
    cell: f32,
    size: UVec2,
    /// For each node: height, seconds a wave needs from here to the shore, and the way it goes (x, z).
    pub nodes: Vec<Vec4>,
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

/// Names of everything that makes up the ground.
pub fn ground(data: &SceneData) -> Vec<String> {
    data.scenario.objects.iter().filter(|o| is_ground(o)).map(|o| o.name.clone()).collect()
}

impl ShoreTerm {
    pub fn exists(&self) -> bool {
        self.size != UVec2::ZERO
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

    fn from_triangles(triangles: &[[DVec3; 3]]) -> Option<Self> {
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
        let mut heights = vec![DEEP; (size.x * size.y) as usize];
        for t in near {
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
        Some(Self { low, cell, size, nodes })
    }

    /// The nodes where the ground lies between two heights, in metres from the corner.
    pub fn places(&self, from: f32, to: f32) -> impl Iterator<Item = Vec2> {
        let wide = self.size.x as usize;
        let within = move |(i, node): (usize, &Vec4)| {
            ((from..=to).contains(&node.x)).then(|| Vec2::new((i % wide) as f32, (i / wide) as f32) * self.cell)
        };
        self.nodes.iter().enumerate().filter_map(within)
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
