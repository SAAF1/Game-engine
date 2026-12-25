//! What every spot of a grid around a model can see.

use crate::{
    FACES, Nearest, all,
    bvh::{Bvh, Triangle},
    matte, point, sphere,
};
use glam::{IVec3, Vec3};
use std::collections::HashMap;

/// Boxes around a model, in its own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub low: Vec3,
    pub cell: f32,
    pub size: [usize; 3],
}

impl Grid {
    pub fn around(low: Vec3, high: Vec3, cell: f32) -> Self {
        let size = ((high - low) / cell).round().max(Vec3::ONE);
        Self { low, cell, size: size.to_array().map(|n| n as usize) }
    }
    pub fn count(&self) -> usize {
        self.size.iter().product()
    }
    pub fn middle(&self, i: usize) -> Vec3 {
        let [x, y, _] = self.size;
        self.low + (Vec3::new((i % x) as f32, (i / x % y) as f32, (i / x / y) as f32) + 0.5) * self.cell
    }
    pub fn extent(&self) -> Vec3 {
        Vec3::from_array(self.size.map(|n| n as f32)) * self.cell
    }
}

/// A piece of the model's surface, about half a metre wide.
#[derive(Clone, Debug)]
pub struct Patch {
    pub albedo: Vec3,
    /// Places on it that can be seen, with the way each faces.
    pub spots: Vec<(Vec3, Vec3)>,
}

/// Shares of the light that arrives somewhere. They add up to 1, less what is lost in places nothing can light.
#[derive(Clone, Debug, Default)]
pub struct Sight {
    /// Of directions in which only sky, sea or sails are.
    pub open: Vec<(u16, f32)>,
    pub patches: Vec<(u16, f32)>,
}

pub struct Baked {
    pub grid: Grid,
    pub directions: Vec<Vec3>,
    pub patches: Vec<Patch>,
    /// For every patch.
    pub from_patch: Vec<Sight>,
    /// For every box of the grid, and each of [`FACES`].
    pub from_box: Vec<Sight>,
    /// Whether the middle of a box is inside something solid.
    pub solid: Vec<bool>,
}

pub struct Settings {
    pub directions: usize,
    /// For every box and way of facing, and for every patch.
    pub rays: usize,
    pub patch: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { directions: 128, rays: 256, patch: 0.5 }
    }
}

type Key = (IVec3, u8);

fn key(at: Vec3, normal: Vec3, size: f32) -> Key {
    let axis = normal.abs().max_position();
    ((at / size).floor().as_ivec3(), axis as u8 * 2 + (normal[axis] > 0.0) as u8)
}

/// Nudges a point off its surface.
const OFF: f32 = 0.004;

pub fn bake(triangles: &[Triangle], albedos: &[Vec3], bvh: &Bvh, grid: Grid, settings: &Settings) -> Baked {
    let Settings { directions, rays, patch: size } = *settings;
    // Where a ray ends: the place, the way the surface faces, and whether it came from behind.
    let end = |from: Vec3, along: Vec3| {
        let hit = bvh.hit(from, along, 1e4)?;
        let triangle = &triangles[hit.triangle as usize];
        let normal = triangle.cross().normalize_or_zero();
        let behind = normal.dot(along) > 0.0;
        Some((from + along * hit.distance, if behind { -normal } else { normal }, behind, triangle.material))
    };

    // First find what can be seen at all. Much of a model is hidden between its planks.
    let look: Vec<Vec3> = sphere(96);
    let seen = all(grid.count(), |i| {
        let from = grid.middle(i);
        let ends: Vec<_> = look.iter().filter_map(|&along| end(from, along)).collect();
        let behind = ends.iter().filter(|end| end.2).count();
        let solid = behind * 4 > look.len();
        (solid, if solid { Vec::new() } else { ends })
    });
    let solid: Vec<bool> = seen.iter().map(|(solid, _)| *solid).collect();
    let mut index: HashMap<Key, usize> = HashMap::new();
    let mut patches: Vec<(Patch, usize)> = Vec::new();
    type End = (Vec3, Vec3, bool, u16);
    let mut add = |patches: &mut Vec<(Patch, usize)>, (at, normal, _, material): End| {
        let next = patches.len();
        let id = *index.entry(key(at, normal, size)).or_insert(next);
        if id == next {
            patches.push((Patch { albedo: Vec3::ZERO, spots: Vec::new() }, 0));
        }
        let (patch, count) = &mut patches[id];
        *count += 1;
        patch.albedo += (albedos[material as usize] - patch.albedo) / *count as f32;
        if patch.spots.len() < 8 {
            patch.spots.push((at + normal * OFF, normal));
        } else if *count % 7 == 0 {
            let place = *count / 7 % 8;
            patch.spots[place] = (at + normal * OFF, normal);
        }
    };
    seen.into_iter().flat_map(|(_, ends)| ends).for_each(|end| add(&mut patches, end));
    // And what those places see, for corners no box looks into.
    let spots: Vec<_> = patches.iter().flat_map(|(patch, _)| patch.spots.clone()).collect();
    let more = all(spots.len(), |i| {
        let (from, normal) = spots[i];
        (0..16).filter_map(|ray| end(from, matte(normal, point(ray, i)))).filter(|end| !end.2).collect::<Vec<_>>()
    });
    more.into_iter().flatten().for_each(|end| add(&mut patches, end));
    let patches: Vec<Patch> = patches.into_iter().map(|(patch, _)| patch).collect();
    assert!(patches.len() < u16::MAX as usize, "too many patches: use larger ones");

    let directions = sphere(directions);
    let nearest = Nearest::new(&directions);
    let mut around: Vec<IVec3> = (0..27).map(|n| IVec3::new(n % 3, n / 3 % 3, n / 9) - 1).collect();
    around.sort_by_key(|step| step.length_squared());
    let gather = |origins: &[(Vec3, Vec3)], seed: usize| {
        let mut open: HashMap<u16, f32> = HashMap::new();
        let mut lit: HashMap<u16, f32> = HashMap::new();
        let share = 1.0 / rays as f32;
        for ray in 0..rays {
            let (from, normal) = origins[ray % origins.len()];
            let along = matte(normal, point(ray, seed));
            match end(from, along) {
                None => *open.entry(nearest.of(along) as u16).or_default() += share,
                Some((at, facing, _, _)) => {
                    let (cell, side) = key(at, facing, size);
                    // For a corner nobody noted, any neighbour that faces the same way.
                    let id = around.iter().find_map(|&step| index.get(&(cell + step, side)));
                    if let Some(&id) = id {
                        *lit.entry(id as u16).or_default() += share;
                    }
                }
            }
        }
        let sorted = |map: HashMap<u16, f32>| {
            let mut list: Vec<_> = map.into_iter().collect();
            list.sort_by_key(|(id, _)| *id);
            list
        };
        Sight { open: sorted(open), patches: sorted(lit) }
    };
    let from_patch = all(patches.len(), |i| gather(&patches[i].spots, i));
    // Each box lights the surfaces around it, so it gathers where they are, not in its middle, which can be on the
    // other side of a deck.
    let mut near: HashMap<IVec3, Vec<(Vec3, Vec3, f32)>> = HashMap::new();
    let home = |at: Vec3| ((at - grid.low) / grid.cell - 0.5).floor().as_ivec3();
    for (patch, sight) in patches.iter().zip(&from_patch) {
        let open = sight.open.iter().map(|(_, share)| share).sum::<f32>();
        for &(at, normal) in &patch.spots {
            near.entry(home(at)).or_default().push((at, normal, open));
        }
    }
    let from_box = all(grid.count() * 6, |i| {
        let (middle, face) = (grid.middle(i / 6), FACES[i % 6]);
        let here = home(middle + 0.01 * grid.cell);
        let mut list = Vec::new();
        for step in 0..8 {
            let around = near.get(&(here - IVec3::new(step & 1, step >> 1 & 1, step >> 2)));
            for &(at, normal, open) in around.into_iter().flatten() {
                let slope = normal.dot(face);
                let weight = (1.0 - (at - middle).abs() / grid.cell).max(Vec3::ZERO);
                let weight = weight.x * weight.y * weight.z * slope * slope;
                if slope > 0.5 && weight > 0.001 {
                    // If a box serves both sides of a wall, a dark hold matters more than a slightly darker deck.
                    list.push((at, face, weight / (0.1 + open)));
                }
            }
        }
        let total: f32 = list.iter().map(|(.., weight)| weight).sum();
        if list.is_empty() {
            return gather(&[(origin(bvh, triangles, middle, face, grid.cell), face)], i + 1_000_000);
        }
        // Heavier ones are picked more often.
        let (mut picked, mut sum, mut next) = (Vec::new(), 0.0, 0.5);
        for (at, face, weight) in list {
            sum += weight / total * 16.0;
            while next < sum {
                picked.push((at, face));
                next += 1.0;
            }
        }
        if picked.is_empty() {
            picked.push((origin(bvh, triangles, middle, face, grid.cell), face));
        }
        gather(&picked, i + 1_000_000)
    });
    // A box in a wall that serves a surface isn't lost.
    let solid = (0..grid.count())
        .map(|i| solid[i] && from_box[i * 6..i * 6 + 6].iter().all(|s| s.open.is_empty() && s.patches.len() < 3))
        .collect();
    Baked { grid, directions, patches, from_patch, from_box, solid }
}

/// Where a box gathers light for surfaces that face `face`. Usually its middle. But if a surface facing that way lies
/// less than a box further on, light must be gathered above it: the box under a deck lights the deck's top, too.
fn origin(bvh: &Bvh, triangles: &[Triangle], middle: Vec3, face: Vec3, cell: f32) -> Vec3 {
    let (mut from, mut left, mut found) = (middle, cell, middle);
    while let Some(hit) = bvh.hit(from, face, left) {
        let normal = triangles[hit.triangle as usize].cross();
        from += face * (hit.distance + 1e-4);
        left -= hit.distance + 1e-4;
        if normal.dot(face) > 0.5 * normal.length() {
            found = from + face * OFF;
        }
        if left <= 0.0 {
            break;
        }
    }
    found
}
