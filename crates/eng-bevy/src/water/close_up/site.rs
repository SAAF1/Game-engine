//! A box for the liquid around one part of a hull: where it lies, and its walls as they follow from the hull's shape.

use crate::water::{
    floors::Shape,
    liquid::{
        Nature, Space,
        columns::{Column, Columns},
        following::{Map, NO_FLOOR},
    },
};
use bevy::{math::Vec3Swizzles, platform::collections::HashSet, prelude::*};
use eng_ocean::basin::{Held, SOLID};

/// Side of a piece's cube, metres.
pub const PIECE: f32 = 0.07;
const CELL: f32 = 1.8 * PIECE;
pub const NATURE: Nature = Nature { piece: PIECE, step: 1.0 / 240.0, sound: 16.0, thick: 0.0005 };
/// How far the box reaches along the hull, above its floor, below it and beyond its rails, metres.
const LONG: f32 = 10.0;
const ABOVE: f32 = 3.0;
const BELOW: f32 = 0.9;
const BESIDE: f32 = 0.9;
/// Pieces further out than this many cells before the box ends are gone.
const EDGE: f32 = 3.0;
/// Squares that a side is thick. Thinner walls leak.
const THICK: i32 = 2;
/// Shallower water than this stays a sheet, metres.
const SHEET: f32 = 0.05;
/// A hatch is no larger, squares.
const HATCH: usize = 250;

/// An open edge of the hull: how high it is and where, in the hull's own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rail {
    pub place: Vec3,
    /// 1 to starboard, -1 to port.
    pub side: f32,
}

#[derive(Clone, Debug)]
pub struct Site {
    pub name: String,
    pub space: Space,
    pub walls: Vec<Vec4>,
    /// Where the box begins in the hull's own space.
    pub corner: Vec3,
    pub map: Map,
    /// The first of the shape's rows that the map has.
    first: usize,
    pub inside: [Vec3; 2],
    pub rails: Vec<Rail>,
}

impl Site {
    /// Around the place `along` the hull.
    pub fn new(name: &str, shape: &Shape, along: f32) -> Option<Self> {
        let squares = shape.squares;
        let [across, rows] = squares.count;
        let long = ((LONG / squares.size) as usize).min(rows);
        let middle = (along - squares.corner[1]) / squares.size - long as f32 / 2.0;
        let first = (middle.max(0.0) as usize).min(rows - long);
        let own = first * across..(first + long) * across;
        let floors = shape.floor[own.clone()].iter().copied().filter(|floor| *floor < SOLID);
        let (low, high) = floors.fold((f32::MAX, f32::MIN), |(low, high), floor| (low.min(floor), high.max(floor)));
        if low > high {
            return None;
        }
        let wide = across as f32 * squares.size;
        let corner = Vec3::new(squares.corner[0], low, squares.middle(0, first)[1] - squares.size / 2.0)
            - Vec3::new(BESIDE, BELOW, 0.0);
        let size = Vec3::new(wide + 2.0 * BESIDE, high - low + BELOW + ABOVE, long as f32 * squares.size);
        let space = Space::around(size, CELL);
        let map = Map { count: [across as u32, long as u32], side: squares.size, corner: Vec2::new(BESIDE, 0.0) };
        let columns = columns(shape, first, long, corner);
        let reach = 2.0 * CELL;
        let walls = space.walls(|at| columns.away(at, reach));
        let inside = [Vec3::splat(EDGE * CELL), space.size() - EDGE * CELL];
        let rails = (shape.openings.iter().zip(&shape.down))
            .filter(|(opening, down)| down.is_none() && opening.lid == f32::INFINITY && opening.out[0] != 0)
            .map(|(opening, _)| {
                let [x, z] = squares.middle(opening.square % across, opening.square / across);
                let side = f32::from(opening.out[0]);
                Rail { place: Vec3::new(x + side * squares.size / 2.0, opening.sill, z), side }
            })
            .collect();
        Some(Self { name: name.to_owned(), space, walls, corner, map, first, inside, rails })
    }

    pub fn reaches(&self, along: f32) -> bool {
        let z = along - self.corner.z;
        z > 1.0 && z < self.space.size().z - 1.0
    }

    /// How far the hull's inside reaches to both sides in the middle of the box, and how high her sides are there.
    pub fn sides(&self) -> Vec3 {
        let along = self.corner.z + self.space.size().z / 2.0;
        let [port, starboard] = [-1.0, 1.0].map(|side| self.rail(side, along).map_or(Vec3::ZERO, |rail| rail.place));
        Vec3::new(port.x, starboard.x, port.y.max(starboard.y))
    }

    /// The top of the hull's side nearest to this place.
    pub fn rail(&self, side: f32, along: f32) -> Option<Rail> {
        let own = self.rails.iter().filter(|rail| rail.side * side > 0.0);
        own.min_by(|a, b| (a.place.z - along).abs().total_cmp(&(b.place.z - along).abs())).copied()
    }

    /// What is told where there is no flat map.
    pub fn no_map(&self) -> Vec<Vec4> {
        vec![Vec4::new(NO_FLOOR, 0.0, 0.0, 0.0); self.map.count.iter().product::<u32>() as usize]
    }

    /// What the flat map says of the water, for [`Following::tell`](crate::water::liquid::following::Following::tell).
    pub fn told(&self, held: &Held, time: f64) -> Vec<Vec4> {
        let across = self.map.count[0] as usize;
        let own = self.first * across..(self.first + self.map.count[1] as usize) * across;
        own.map(|i| {
            let floor = held.floor[i];
            if floor >= SOLID {
                return Vec4::new(NO_FLOOR, 0.0, 0.0, 0.0);
            }
            let water = held.at(i, time);
            let depth = if water.depth > SHEET { water.depth } else { 0.0 };
            Vec4::new(floor - self.corner.y, depth, water.speed[0], water.speed[1])
        })
        .collect()
    }
}

/// What stands in each square of these rows, in the box's space.
fn columns(shape: &Shape, first: usize, long: usize, corner: Vec3) -> Columns {
    let squares = shape.squares;
    let [across, rows] = [squares.count[0] as i32, squares.count[1] as i32];
    let within = |x: i32, z: i32| (0..across).contains(&x) && (0..rows).contains(&z);
    let index = |x: i32, z: i32| (z * across + x) as usize;
    let place = |i: usize| (i as i32 % across, i as i32 / across);
    // The squares of hatches: all without floor that hang together with one beside a hatch's opening.
    let mut open: HashSet<usize> = HashSet::default();
    let mut frames = Vec::new();
    for (opening, _) in shape.openings.iter().zip(&shape.down).filter(|(_, down)| down.is_some()) {
        let (x, z) = place(opening.square);
        let next = (x + i32::from(opening.out[0]), z + i32::from(opening.out[1]));
        if !within(next.0, next.1) {
            continue;
        }
        let next = index(next.0, next.1);
        if opening.sill > shape.floor[opening.square] + 0.05 {
            frames.push((next, shape.floor[opening.square], opening.sill));
        }
        if !open.insert(next) {
            continue;
        }
        let mut todo = vec![next];
        while let Some(i) = todo.pop().filter(|_| open.len() < HATCH) {
            let (x, z) = place(i);
            for (x, z) in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
                if within(x, z) && shape.floor[index(x, z)] >= SOLID && open.insert(index(x, z)) {
                    todo.push(index(x, z));
                }
            }
        }
    }
    let up = |height: f32| height - corner.y;
    // Beyond the rail: solid up to its top, but for its ports.
    let side = |square: usize| {
        let own = || {
            let all = shape.openings.iter().zip(&shape.down).zip(&shape.hole);
            all.filter(move |((opening, down), _)| opening.square == square && down.is_none())
        };
        let top = own().filter(|((opening, _), _)| opening.lid == f32::INFINITY).map(|((opening, _), _)| opening.sill);
        let top = top.reduce(f32::max)?;
        let mut parts = Vec::new();
        let mut from = f32::NEG_INFINITY;
        // Scuppers are too small for pieces. What runs out there is missing in the map, and so leaves.
        let ports = own().filter(|((opening, _), hole)| {
            hole.is_none()
                && opening.lid < f32::INFINITY
                && opening.share > 0.5
                && opening.sill > shape.floor[square] + 0.02
        });
        for ((port, _), _) in ports {
            parts.push([from, up(port.sill)]);
            from = up(port.lid);
        }
        parts.push([from, up(top)]);
        Some(parts)
    };
    let near = |x: i32, z: i32| {
        let around = (-THICK..=THICK).flat_map(|dz| (-THICK..=THICK).map(move |dx| (dx, dz)));
        let mut found: Vec<_> = around
            .filter(|(dx, dz)| within(x + dx, z + dz) && shape.floor[index(x + dx, z + dz)] < SOLID)
            .map(|(dx, dz)| (dx * dx + dz * dz, index(x + dx, z + dz)))
            .collect();
        found.sort_unstable();
        found
    };
    let column = |i: usize| {
        let (x, z) = place(i);
        if shape.floor[i] < SOLID {
            return Column::Floor(up(shape.floor[i]));
        }
        if open.contains(&i) {
            let frame = frames.iter().find(|(square, ..)| *square == i);
            return Column::Parts(frame.map(|(_, floor, sill)| [up(*floor) - 0.1, up(*sill)]).into_iter().collect());
        }
        let near = near(x, z);
        if near.is_empty() {
            return Column::Parts(vec![]);
        }
        // Without a way out something stands there, such as a mast.
        let parts = near.iter().find_map(|(_, floor)| side(*floor));
        Column::Parts(parts.unwrap_or_else(|| vec![[f32::NEG_INFINITY, f32::INFINITY]]))
    };
    let all = (index(0, first as i32)..index(0, (first + long) as i32)).map(column).collect();
    Columns {
        count: [across as usize, long],
        side: squares.size,
        corner: Vec2::from(squares.corner) - corner.xz(),
        all,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box 6 m wide with its floor at 2 m, sides up to 3 m, and a hole in its floor.
    #[test]
    fn a_hull_becomes_floor_sides_and_hatch() {
        let site = Site::new("hull", &crate::water::floors::tests::holder(), 0.0).unwrap();
        let wall = |at: Vec3| {
            let cell = ((at - site.corner) / site.space.cell).as_uvec3();
            let cells = site.space.cells;
            site.walls[(cell.x + cells.x * (cell.y + cells.y * cell.z)) as usize].w
        };
        for (what, at, solid) in [
            ("in the planks", Vec3::new(-1.5, 1.75, 0.0), true),
            ("above them", Vec3::new(-1.5, 2.4, 0.0), false),
            ("in the hatch", Vec3::new(0.0, 1.9, 1.7), false),
            ("the starboard side", Vec3::new(3.2, 2.7, 2.0), true),
            ("above its rail", Vec3::new(3.2, 3.4, 2.0), false),
        ] {
            assert_eq!(wall(at) < 0.0, solid, "{what}: {}", wall(at));
        }
        let rail = site.rail(-1.0, 1.0).unwrap();
        assert!((rail.place - Vec3::new(-3.0, 3.0, 1.0)).abs().max_element() < 0.25, "{rail:?}");
        assert!(site.reaches(0.0) && !site.reaches(5.0));
    }
}
