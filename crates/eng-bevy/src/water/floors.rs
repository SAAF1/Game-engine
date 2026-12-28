//! What loose water runs over, stands against and leaves through, found in a model's own triangles: floors on small
//! squares, what is too high to run over, and the open places in its sides.

use super::spouts::{Hole, reaches};
use bevy::{math::Vec3Swizzles, prelude::*};
use eng_assets::MaskMesh;
use eng_ocean::basin::{Opening, SOLID, Squares};

/// Side of a square, metres.
pub const SIZE: f32 = 0.2;
/// Where in a square the floor is looked for. A gap between planks or a rope must not count for all of it.
const PROBES: [[f32; 2]; 5] = [[0.5, 0.5], [0.2, 0.25], [0.8, 0.3], [0.25, 0.8], [0.75, 0.75]];
/// Upright things and planks are looked for so far apart, metres.
const SLICE: f32 = 0.1;
/// What stands higher above the floor around it than this is not floor, and what lies so much lower is a pit, metres.
const STANDS: f32 = 0.55;
const PIT: f32 = 0.5;
/// So high above the floor a thing has to stand to stop water, metres.
const KNEE: f32 = 0.3;
/// How far inside and outside of the hull's widest place its planks are, metres.
const PLANKS: [f32; 2] = [0.7, 0.5];
/// The lowest hole in a side that counts, metres.
const LOW: f32 = 0.2;
/// Of a hole that lets water off the floor: height, and the part of a square's side.
const SCUPPER: [f32; 2] = [0.12, 1.0];

/// Everything that was found in the triangles so far.
#[derive(Clone, Debug)]
pub struct Found {
    pub squares: Squares,
    /// Upright things and planks are looked for from here up.
    from: f32,
    slices: usize,
    /// Heights of everything that faces up at each probe.
    ups: Vec<Vec<f32>>,
    /// How long upright things are in each square, in each slice.
    walls: Vec<f32>,
    /// Whether planks close the sides, to starboard and then to port: along the hull first, half a square each, then up.
    closed: [Vec<bool>; 2],
    /// How far the hull reaches to either side at each of those.
    reach: [Vec<f32>; 2],
}

/// The basin that comes of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub squares: Squares,
    pub floor: Vec<f32>,
    pub openings: Vec<Opening>,
}

impl Found {
    /// `low` and `high` are the corners of the hull, `water` is how high calm water stands beside it.
    pub fn new(mask: &MaskMesh, [low, high]: [Vec3; 2], water: f32) -> Self {
        let count = ((high - low).xz() / SIZE).ceil().as_uvec2().max(UVec2::ONE);
        let squares = Squares { count: [count.x as usize, count.y as usize], size: SIZE, corner: [low.x, low.z] };
        let slices = ((high.y + 0.4 - water) / SLICE).ceil().clamp(1.0, 100.0) as usize;
        let stations = 2 * squares.count[1];
        let at = f64::from(high.y - 0.6);
        let reach = [1.0, -1.0].map(|side| {
            let z = |i: usize| f64::from(low.z + (i as f32 + 0.5) * SIZE / 2.0);
            let far = |i| [0.0, -0.4, -0.8].iter().find_map(|down| reaches(mask, at + down, z(i), side));
            (0..stations).map(|i| far(i).unwrap_or(0.0) as f32).collect()
        });
        Self {
            squares,
            from: water,
            slices,
            ups: vec![Vec::new(); squares.len() * PROBES.len()],
            walls: vec![0.0; squares.len() * slices],
            closed: [(); 2].map(|()| vec![false; stations * slices]),
            reach,
        }
    }

    /// Any triangle of the hull: planks may close its side.
    pub fn plank(&mut self, at: [Vec3; 3]) {
        let (least, most) = (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]));
        if most.y < self.from || least.x.abs().max(most.x.abs()) < 0.5 {
            return;
        }
        let stations = self.reach[0].len();
        let corner = Vec2::new(self.squares.corner[1], self.from);
        let step = Vec2::new(SIZE / 2.0, SLICE);
        let from = ((least.zy() - corner) / step - 0.5).ceil().max(Vec2::ZERO).as_uvec2();
        let to = ((most.zy() - corner) / step - 0.5).floor();
        if to.min_element() < 0.0 {
            return;
        }
        let whole = (at[1] - at[0]).zy().perp_dot((at[2] - at[0]).zy());
        if whole.abs() < 1e-9 {
            return;
        }
        for y in from.y..=(to.y as u32).min(self.slices as u32 - 1) {
            for z in from.x..=(to.x as u32).min(stations as u32 - 1) {
                let p = corner + (Vec2::new(z as f32, y as f32) + 0.5) * step;
                let b = (p - at[0].zy()).perp_dot((at[2] - at[0]).zy()) / whole;
                let c = (at[1] - at[0]).zy().perp_dot(p - at[0].zy()) / whole;
                if b < 0.0 || c < 0.0 || b + c > 1.0 {
                    continue;
                }
                let x = at[0].x + (at[1].x - at[0].x) * b + (at[2].x - at[0].x) * c;
                let side = usize::from(x < 0.0);
                let off = x.abs() - self.reach[side][z as usize];
                if -PLANKS[0] < off && off < PLANKS[1] {
                    self.closed[side][y as usize * stations + z as usize] = true;
                }
            }
        }
    }

    /// A triangle inside of the hull that faces up more than to a side.
    pub fn floor(&mut self, at: [Vec3; 3]) {
        let flat = (at[1] - at[0]).cross(at[2] - at[0]);
        if flat.y == 0.0 {
            return;
        }
        let (low, count) = (Vec2::from(self.squares.corner), self.squares.count);
        let (least, most) = (at[0].min(at[1]).min(at[2]).xz(), at[0].max(at[1]).max(at[2]).xz());
        let first = ((least - low) / SIZE).floor().max(Vec2::ZERO).as_uvec2();
        let last = ((most - low) / SIZE).max(Vec2::ZERO).as_uvec2();
        for z in first.y..=last.y.min(count[1] as u32 - 1) {
            for x in first.x..=last.x.min(count[0] as u32 - 1) {
                for (probe, part) in PROBES.iter().enumerate() {
                    let p = low + (Vec2::new(x as f32, z as f32) + Vec2::from(*part)) * SIZE;
                    let side = |a: Vec3, b: Vec3| (b - a).xz().perp_dot(p - a.xz());
                    let sides = [side(at[0], at[1]), side(at[1], at[2]), side(at[2], at[0])];
                    if sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0) {
                        let y = at[0].y - ((p.x - at[0].x) * flat.x + (p.y - at[0].z) * flat.z) / flat.y;
                        let all = &mut self.ups[self.squares.index(x as usize, z as usize) * PROBES.len() + probe];
                        if !all.iter().any(|other| (other - y).abs() < 0.004) {
                            all.push(y);
                        }
                    }
                }
            }
        }
    }

    /// An upright triangle inside of the hull.
    pub fn wall(&mut self, at: [Vec3; 3]) {
        let (least, most) = (at[0].min(at[1]).min(at[2]).y, at[0].max(at[1]).max(at[2]).y);
        let first = ((least - self.from) / SLICE).ceil().max(0.0) as usize;
        let (low, count) = (Vec2::from(self.squares.corner), self.squares.count);
        for (slice, y) in (first..self.slices).map(|slice| (slice, self.from + slice as f32 * SLICE)) {
            if y >= most {
                break;
            }
            let cuts = [[at[0], at[1]], [at[1], at[2]], [at[2], at[0]]]
                .map(|[a, b]| ((a.y > y) != (b.y > y)).then(|| a.xz().lerp(b.xz(), (y - a.y) / (b.y - a.y))));
            let mut cuts = cuts.iter().flatten();
            let (Some(a), Some(b)) = (cuts.next(), cuts.next()) else { continue };
            let long = a.distance(*b);
            let parts = (long / 0.05).ceil().clamp(1.0, 2000.0) as usize;
            for part in 0..parts {
                let p = (a.lerp(*b, (part as f32 + 0.5) / parts as f32) - low) / SIZE;
                if p.min_element() >= 0.0 && p.x < count[0] as f32 && p.y < count[1] as f32 {
                    let square = self.squares.index(p.x as usize, p.y as usize);
                    self.walls[square * self.slices + slice] += long / parts as f32;
                }
            }
        }
    }

    /// How high the floor is in each square, [`SOLID`] where water can't be.
    fn floors(&self, mask: &MaskMesh) -> Vec<f32> {
        let [across, along] = self.squares.count;
        let highest: Vec<Option<f32>> = self.ups.iter().map(|all| all.iter().copied().reduce(f32::max)).collect();
        // What most of the floor around it does.
        let around = |x: usize, z: usize| {
            let rows = z.saturating_sub(4)..=(z + 4).min(along - 1);
            let near = rows.flat_map(|z| (x.saturating_sub(4)..=(x + 4).min(across - 1)).map(move |x| [x, z]));
            let near = near.map(|[x, z]| self.squares.index(x, z) * PROBES.len());
            let mut all: Vec<f32> = near.filter_map(|first| highest[first]).collect();
            all.sort_by(f32::total_cmp);
            all.get(all.len() * 2 / 5).copied()
        };
        let floor = |x: usize, z: usize| {
            let square = self.squares.index(x, z);
            let around = around(x, z)?;
            let probe = |probe: usize| {
                let all = &self.ups[square * PROBES.len() + probe];
                let near = |y: &f32| around - PIT < *y && *y < around + STANDS;
                all.iter().copied().filter(near).reduce(f32::max).or(highest[square * PROBES.len() + probe])
            };
            let mut found: Vec<f32> = (0..PROBES.len()).filter_map(probe).collect();
            found.sort_by(f32::total_cmp);
            let floor = found.get(found.len() / 2).copied().filter(|_| found.len() * 2 > PROBES.len())?;
            let slice = ((floor + KNEE - self.from) / SLICE).round().clamp(0.0, self.slices as f32 - 1.0) as usize;
            let [px, pz] = self.squares.middle(x, z);
            let stands = self.walls[square * self.slices + slice] > 0.6 * SIZE;
            (!stands && mask.contains(Vec3::new(px, floor + KNEE, pz))).then_some(floor)
        };
        (0..self.squares.len()).map(|i| floor(i % across, i / across).unwrap_or(SOLID)).collect()
    }

    /// Everything together. `holes` let water out at the height of the floor.
    pub fn shape(&self, mask: &MaskMesh, holes: &[Hole]) -> Shape {
        let mut floor = self.floors(mask);
        let squares = self.squares;
        without_ledges(&mut floor, squares);
        only_the_largest(&mut floor, squares);
        let count = squares.count.map(|count| count as i32);
        let mut openings = Vec::new();
        let mut scuppers: Vec<Option<usize>> = vec![None; holes.len()];
        for square in (0..floor.len()).filter(|i| floor[*i] < SOLID) {
            let at = [(square % squares.count[0]) as i32, (square / squares.count[0]) as i32];
            for out in [[1, 0], [-1, 0], [0, 1], [0, -1_i32]] {
                let next = [at[0] + out[0], at[1] + out[1]];
                let border = next[0] < 0 || next[1] < 0 || next[0] >= count[0] || next[1] >= count[1];
                if !border && floor[(next[1] * count[0] + next[0]) as usize] < SOLID {
                    continue;
                }
                let [x, z] = squares.middle(at[0] as usize, at[1] as usize);
                let above = |x: f32, z: f32, up: f32| Vec3::new(x, floor[square] + up, z);
                // The side of the hull is no further away than its planks are thick. Else something stands there.
                let far = |metres: f32| [x + metres * out[0] as f32, z + metres * out[1] as f32];
                let [beyond_x, beyond_z] = far(4.0 * SIZE);
                if mask.contains(above(beyond_x, beyond_z, KNEE)) {
                    continue;
                }
                let rises = (0..40).map(|i| KNEE + i as f32 * 0.05).take_while(|up| mask.contains(above(x, z, *up)));
                let rail = floor[square] + rises.last().unwrap_or(KNEE) + 0.05;
                let out = out.map(|out| out as i8);
                openings.push(Opening { square, out, sill: rail, lid: f32::INFINITY, share: 1.0 });
                if out[0] == 0 {
                    continue;
                }
                let side = f64::from(out[0]);
                openings.extend(self.ports(square, out, floor[square], rail));
                for (hole, scupper) in holes.iter().zip(&mut scuppers) {
                    let here = hole.side == side && (hole.at.z as f32 - z).abs() <= 0.5 * SIZE && scupper.is_none();
                    if here {
                        *scupper = Some(openings.len());
                        let [high, share] = SCUPPER;
                        openings.push(Opening { square, out, sill: floor[square], lid: floor[square] + high, share });
                    }
                }
            }
        }
        Shape { squares, floor, openings }
    }

    /// The places between floor and rail that no planks close, at the side of a square.
    fn ports(&self, square: usize, out: [i8; 2], floor: f32, rail: f32) -> Vec<Opening> {
        let stations = self.reach[0].len();
        let first = 2 * (square / self.squares.count[0]);
        let closed = &self.closed[usize::from(out[0] < 0)];
        let open =
            |slice: usize| [first, first + 1].iter().filter(|z| !closed[slice * stations + **z]).count() as f32 / 2.0;
        let height = |slice: usize| self.from + slice as f32 * SLICE;
        let mut found: Vec<Opening> = Vec::new();
        let slices = (0..self.slices).filter(|i| height(*i) >= floor + 0.05 && height(*i) + SLICE <= rail - 0.1);
        for slice in slices.filter(|slice| open(*slice) > 0.0) {
            let (sill, lid, share) = (height(slice), height(slice) + SLICE, open(slice));
            match found.last_mut().filter(|last| (last.lid - sill).abs() < 0.01) {
                Some(last) => {
                    let [before, more] = [last.lid - last.sill, SLICE];
                    last.share = (last.share * before + share * more) / (before + more);
                    last.lid = lid;
                }
                None => found.push(Opening { square, out, sill, lid, share }),
            }
        }
        found.retain(|port| port.lid - port.sill > LOW);
        found
    }
}

/// Closes what lies outside and lower than the edge of the floor: the hull's own planks seen from above.
fn without_ledges(floor: &mut [f32], squares: Squares) {
    let [across, along] = squares.count;
    let ledge = |floor: &[f32], here: usize, outside: Option<usize>, inside: Option<usize>| {
        let ends = outside.is_none_or(|i| floor[i] >= SOLID);
        ends && inside.is_some_and(|i| floor[i] < SOLID && floor[here] < floor[i] - 0.25)
    };
    for _ in 0..2 {
        let before = floor.to_vec();
        for i in (0..before.len()).filter(|i| before[*i] < SOLID) {
            let (x, z) = (i % across, i / across);
            let near = [
                [(x > 0).then(|| i - 1), (x + 1 < across).then_some(i + 1)],
                [(z > 0).then(|| i - across), (z + 1 < along).then_some(i + across)],
            ];
            // Only near the edge of all: a stairwell stays.
            let edge = z < 4 || z + 4 >= along || x < 4 || x + 4 >= across;
            if edge && near.iter().any(|[a, b]| ledge(&before, i, *a, *b) || ledge(&before, i, *b, *a)) {
                floor[i] = SOLID;
            }
        }
    }
}

/// Closes every place that water can't get to from the largest one: the inside of a mast, a cupboard.
fn only_the_largest(floor: &mut [f32], squares: Squares) {
    let [across, along] = squares.count;
    let mut part = vec![0_usize; floor.len()];
    let mut sizes = vec![0_usize];
    for start in 0..floor.len() {
        if floor[start] >= SOLID || part[start] > 0 {
            continue;
        }
        let name = sizes.len();
        sizes.push(0);
        let mut todo = vec![start];
        part[start] = name;
        while let Some(i) = todo.pop() {
            sizes[name] += 1;
            let (x, z) = (i % across, i / across);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < across).then_some(i + 1),
                (z > 0).then(|| i - across),
                (z + 1 < along).then_some(i + across),
            ];
            for next in near.into_iter().flatten().filter(|next| floor[*next] < SOLID) {
                if part[next] == 0 {
                    part[next] = name;
                    todo.push(next);
                }
            }
        }
    }
    let largest = (1..sizes.len()).max_by_key(|name| sizes[*name]).unwrap_or(0);
    floor.iter_mut().zip(&part).filter(|(_, part)| **part != largest).for_each(|(floor, _)| *floor = SOLID);
}
