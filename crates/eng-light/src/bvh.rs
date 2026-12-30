//! Finding what a ray hits.

use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Triangle {
    pub corners: [Vec3; 3],
    /// The share of light that comes back from the side it falls on.
    pub color: Vec3,
    /// The share that comes out of the other side: cloth, paper, leaves. Not black only for thin sheets, and those never
    /// part one room from another.
    pub through: Vec3,
}

impl Triangle {
    /// Points out of the side whose corners run counter-clockwise. As long as twice the area.
    pub fn cross(&self) -> Vec3 {
        let [a, b, c] = self.corners;
        (b - a).cross(c - a)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub distance: f32,
    pub triangle: u32,
}

#[derive(Clone, Copy)]
struct Node {
    low: Vec3,
    /// Of the first child, or of the first triangle if `count` isn't 0.
    start: u32,
    high: Vec3,
    count: u32,
}

/// Boxes in boxes around triangles.
pub struct Bvh {
    nodes: Vec<Node>,
    order: Vec<u32>,
    /// First corner and two edges of each triangle, in `order`.
    ready: Vec<[Vec3; 3]>,
    /// In the order given.
    normals: Vec<Vec3>,
}

impl Bvh {
    pub fn new(triangles: &[Triangle]) -> Self {
        let mut order: Vec<u32> = (0..triangles.len() as u32).collect();
        let boxes: Vec<(Vec3, Vec3)> = triangles
            .iter()
            .map(|t| {
                (t.corners.into_iter().reduce(Vec3::min).unwrap(), t.corners.into_iter().reduce(Vec3::max).unwrap())
            })
            .collect();
        let mut nodes = vec![Node { low: Vec3::ZERO, high: Vec3::ZERO, start: 0, count: 0 }];
        let mut todo = vec![(0usize, 0usize, order.len())];
        while let Some((node, from, to)) = todo.pop() {
            let list = &mut order[from..to];
            let around = |list: &[u32]| {
                list.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), &t| {
                    (low.min(boxes[t as usize].0), high.max(boxes[t as usize].1))
                })
            };
            let (low, high) = around(list);
            nodes[node] = Node { low, high, start: from as u32, count: list.len() as u32 };
            if list.len() <= 4 {
                continue;
            }
            let middle = |t: u32| boxes[t as usize].0 + boxes[t as usize].1;
            let area = |(low, high): (Vec3, Vec3)| {
                let size = (high - low).max(Vec3::ZERO);
                size.x * size.y + size.y * size.z + size.z * size.x
            };
            // The cheapest of a few cuts along each axis.
            let mut best = (f32::MAX, 0, 0.0);
            let (a, b) = list.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), &t| (a.min(middle(t)), b.max(middle(t))));
            for axis in 0..3 {
                const BINS: usize = 12;
                let (from, size) = (a[axis], b[axis] - a[axis]);
                if size <= 0.0 {
                    continue;
                }
                let mut bins = [(0usize, (Vec3::MAX, Vec3::MIN)); BINS];
                for &t in list.iter() {
                    let bin = (((middle(t)[axis] - from) / size * BINS as f32) as usize).min(BINS - 1);
                    let (low, high) = boxes[t as usize];
                    bins[bin].0 += 1;
                    bins[bin].1 = (bins[bin].1.0.min(low), bins[bin].1.1.max(high));
                }
                let join = |bins: &[(usize, (Vec3, Vec3))]| {
                    let sum = bins.iter().fold((0, (Vec3::MAX, Vec3::MIN)), |sum, bin| {
                        (sum.0 + bin.0, (sum.1.0.min(bin.1.0), sum.1.1.max(bin.1.1)))
                    });
                    if sum.0 == 0 { 0.0 } else { sum.0 as f32 * area(sum.1) }
                };
                for cut in 1..BINS {
                    let cost = join(&bins[..cut]) + join(&bins[cut..]);
                    if cost < best.0 {
                        best = (cost, axis, from + size * cut as f32 / BINS as f32);
                    }
                }
            }
            let (_, axis, at) = best;
            let mut cut = 0;
            for i in 0..list.len() {
                if middle(list[i])[axis] < at {
                    list.swap(i, cut);
                    cut += 1;
                }
            }
            if cut == 0 || cut == list.len() {
                cut = list.len() / 2;
            }
            let child = nodes.len();
            nodes[node].start = child as u32;
            nodes[node].count = 0;
            nodes.extend([Node { low, high, start: 0, count: 0 }; 2]);
            todo.extend([(child, from, from + cut), (child + 1, from + cut, to)]);
        }
        let ready = order
            .iter()
            .map(|&t| {
                let [a, b, c] = triangles[t as usize].corners;
                [a, b - a, c - a]
            })
            .collect();
        Self { nodes, order, ready, normals: triangles.iter().map(|t| t.cross().normalize_or_zero()).collect() }
    }

    /// Out of the side of a triangle that a ray along `along` meets.
    pub fn toward(&self, triangle: u32, along: Vec3) -> Vec3 {
        let normal = self.normals[triangle as usize];
        if normal.dot(along) > 0.0 { -normal } else { normal }
    }

    /// The first thing within `reach` that a ray from `from` along `along` meets.
    pub fn hit(&self, from: Vec3, along: Vec3, reach: f32) -> Option<Hit> {
        self.search(from, along, reach, false)
    }

    pub fn blocked(&self, from: Vec3, along: Vec3, reach: f32) -> bool {
        self.search(from, along, reach, true).is_some()
    }

    /// Whether a place is inside of something solid. Thin sheets have no inside.
    pub fn inside(&self, at: Vec3) -> bool {
        // Leaving more solids than entering, whatever way one goes. Solids that touch or overlap don't confuse that.
        [Vec3::new(0.61, 0.53, 0.59), Vec3::new(-0.57, 0.62, -0.54), Vec3::new(0.21, -0.93, -0.3)]
            .into_iter()
            .all(|way| self.leaves(at, way) > 0)
    }

    /// How many surfaces a ray leaves through, less those it enters by.
    fn leaves(&self, from: Vec3, along: Vec3) -> i32 {
        let inverse = along.recip();
        // As in `search`: there are many of these, and each would ask for memory.
        let (mut count, mut todo, mut left) = (0, [0u32; 64], 1);
        while left > 0 {
            left -= 1;
            let node = &self.nodes[todo[left] as usize];
            let (a, b) = ((node.low - from) * inverse, (node.high - from) * inverse);
            if a.min(b).max_element().max(0.0) > a.max(b).min_element() {
                continue;
            }
            if node.count == 0 {
                todo[left..left + 2].copy_from_slice(&[node.start, node.start + 1]);
                left += 2;
                continue;
            }
            for i in node.start as usize..(node.start + node.count) as usize {
                if self.meet(i, from, along).is_some() {
                    count += if self.normals[self.order[i] as usize].dot(along) > 0.0 { 1 } else { -1 };
                }
            }
        }
        count
    }

    /// How far along a ray it meets a triangle, by its place in `ready`.
    fn meet(&self, i: usize, from: Vec3, along: Vec3) -> Option<f32> {
        let [a, ab, ac] = self.ready[i];
        let across = along.cross(ac);
        let size = ab.dot(across);
        if size.abs() < 1e-12 {
            return None;
        }
        let u = (from - a).dot(across) / size;
        // Most triangles in a box are missed here.
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let up = (from - a).cross(ab);
        let v = along.dot(up) / size;
        let distance = ac.dot(up) / size;
        (v >= 0.0 && u + v <= 1.0 && distance > 0.0).then_some(distance)
    }

    fn search(&self, from: Vec3, along: Vec3, reach: f32, any: bool) -> Option<Hit> {
        if self.order.is_empty() {
            return None;
        }
        let inverse = along.recip();
        let enter = |node: &Node, reach: f32| {
            let (a, b) = ((node.low - from) * inverse, (node.high - from) * inverse);
            let (near, far) = (a.min(b).max_element().max(0.0), a.max(b).min_element().min(reach));
            if near <= far { near } else { f32::MAX }
        };
        let mut best = Hit { distance: reach, triangle: u32::MAX };
        let mut todo = [0u32; 64];
        let mut left = 1;
        while left > 0 {
            left -= 1;
            let node = &self.nodes[todo[left] as usize];
            if node.count > 0 {
                for i in node.start as usize..(node.start + node.count) as usize {
                    if let Some(distance) = self.meet(i, from, along).filter(|distance| *distance < best.distance) {
                        best = Hit { distance, triangle: self.order[i] };
                        if any {
                            return Some(best);
                        }
                    }
                }
                continue;
            }
            let children = [node.start, node.start + 1].map(|n| (enter(&self.nodes[n as usize], best.distance), n));
            let (near, far) = if children[0].0 <= children[1].0 { (0, 1) } else { (1, 0) };
            for child in [children[far], children[near]] {
                if child.0 < f32::MAX {
                    todo[left] = child.1;
                    left += 1;
                }
            }
        }
        (best.triangle != u32::MAX).then_some(best)
    }
}
