//! Light on what [`bake`](crate::bake()) found, for one moment.

use crate::{
    Baked, FACES, all,
    bvh::{Bvh, Triangle},
};
use glam::{Affine3A, Vec3};
use std::f32::consts::PI;

/// Everything outside the model that light comes from, seen from the model.
pub struct Moment<'a> {
    /// Towards the sun.
    pub sun: Vec3,
    /// Lux on a surface that faces the sun.
    pub sun_lux: Vec3,
    /// cd/m2 of sky and sea in a direction.
    pub sky: &'a (dyn Fn(Vec3) -> Vec3 + Sync),
}

/// Cloth that moves by itself: it blocks light, glows where the sun strikes it, and lets some light through.
pub struct Sails {
    pub triangles: Vec<Triangle>,
    bvh: Bvh,
    /// From where they were read to where they are now.
    pub place: Affine3A,
    pub albedo: Vec3,
    /// Share of what isn't swallowed that comes out on the other side.
    pub through: f32,
}

impl Sails {
    pub fn new(triangles: Vec<Triangle>, albedo: Vec3, through: f32) -> Self {
        Self { bvh: Bvh::new(&triangles), triangles, place: Affine3A::IDENTITY, albedo, through }
    }
    /// The triangle a ray meets, and how far along.
    pub fn hit(&self, from: Vec3, along: Vec3) -> Option<(usize, f32)> {
        let back = self.place.inverse();
        let hit = self.bvh.hit(back.transform_point3(from), back.transform_vector3(along), 1e4)?;
        Some((hit.triangle as usize, hit.distance))
    }
    fn blocks(&self, from: Vec3, along: Vec3) -> bool {
        let back = self.place.inverse();
        self.bvh.blocked(back.transform_point3(from), back.transform_vector3(along), 1e4)
    }
    /// What a triangle glows with on the side that `along` comes from.
    fn glow(&self, glows: &[[Vec3; 2]], triangle: usize, along: Vec3) -> Vec3 {
        let normal = self.place.transform_vector3(self.triangles[triangle].cross());
        glows[triangle][(normal.dot(along) > 0.0) as usize]
    }
}

pub struct Lamp<'a> {
    pub baked: &'a Baked,
    pub ship: &'a Bvh,
    /// What each patch glowed with last time, so that light bounces once more every time.
    glow: Vec<Vec3>,
}

impl<'a> Lamp<'a> {
    pub fn new(baked: &'a Baked, ship: &'a Bvh) -> Self {
        Self { baked, ship, glow: vec![Vec3::ZERO; baked.patches.len()] }
    }

    /// The light in every box of the grid, for each of [`FACES`]. Call it several times to let light settle.
    pub fn light(&mut self, moment: &Moment, sails: &Sails) -> Vec<[Vec3; 6]> {
        let Baked { grid, directions, patches, from_patch, from_box, solid } = self.baked;
        let sky: Vec<Vec3> = directions.iter().map(|&d| (moment.sky)(d)).collect();
        let sails_glow = self.light_sails(moment, sails, &sky);
        // What comes from a direction where the ship isn't: a sail or the sky.
        let beyond = |from: Vec3, d: usize| match sails.hit(from, directions[d]) {
            Some((triangle, _)) => sails.glow(&sails_glow, triangle, directions[d]),
            None => sky[d],
        };
        let before = std::mem::take(&mut self.glow);
        let ship = self.ship;
        self.glow = all(patches.len(), |i| {
            let (patch, sight) = (&patches[i], &from_patch[i]);
            let mut light = Vec3::ZERO;
            for &(at, normal) in &patch.spots {
                let slope = normal.dot(moment.sun);
                if slope > 0.0 && !ship.blocked(at, moment.sun, 1e4) && !sails.blocks(at, moment.sun) {
                    light += moment.sun_lux * slope / PI / patch.spots.len() as f32;
                }
            }
            let at = patch.spots[0].0;
            light += sight.open.iter().map(|&(d, share)| beyond(at, d as usize) * share).sum::<Vec3>();
            light += sight.patches.iter().map(|&(p, share)| before[p as usize] * share).sum::<Vec3>();
            light * patch.albedo
        });
        let glow = &self.glow;
        // Sails are far from most boxes, so eight neighbours share where they see them.
        let [x, y, z] = grid.size;
        let half = [x.div_ceil(2), y.div_ceil(2), z.div_ceil(2)];
        let needed: Vec<Vec<bool>> = all(half.iter().product(), |b| {
            let mut needed = vec![false; directions.len()];
            for i in eight(b, half, grid.size) {
                for sight in &from_box[i * 6..i * 6 + 6] {
                    sight.open.iter().for_each(|&(d, _)| needed[d as usize] = true);
                }
            }
            needed
        });
        let coming: Vec<Vec<Vec3>> = all(half.iter().product(), |b| {
            let boxes: Vec<usize> = eight(b, half, grid.size).collect();
            let from = boxes.iter().map(|&i| grid.middle(i)).sum::<Vec3>() / boxes.len() as f32;
            (0..directions.len()).map(|d| if needed[b][d] { beyond(from, d) } else { Vec3::ZERO }).collect()
        });
        let mut light: Vec<[Vec3; 6]> = all(grid.count(), |i| {
            let (a, b, c) = (i % x, i / x % y, i / x / y);
            let coming = &coming[(c / 2 * half[1] + b / 2) * half[0] + a / 2];
            std::array::from_fn(|face| {
                let sight = &from_box[i * 6 + face];
                sight.open.iter().map(|&(d, share)| coming[d as usize] * share).sum::<Vec3>()
                    + sight.patches.iter().map(|&(p, share)| glow[p as usize] * share).sum::<Vec3>()
            })
        });
        // The inside of something solid takes the light around it, or it would darken what lies near.
        for i in (0..grid.count()).filter(|&i| solid[i]) {
            let at = [i % x, i / x % y, i / x / y];
            let mut near = Vec::new();
            for axis in 0..3 {
                let step = [1, x, x * y][axis];
                if at[axis] > 0 && !solid[i - step] {
                    near.push(i - step);
                }
                if at[axis] + 1 < grid.size[axis] && !solid[i + step] {
                    near.push(i + step);
                }
            }
            if !near.is_empty() {
                light[i] = std::array::from_fn(|f| near.iter().map(|&n| light[n][f]).sum::<Vec3>() / near.len() as f32);
            }
        }
        light
    }

    /// What each triangle of the sails glows with, on either side.
    fn light_sails(&self, moment: &Moment, sails: &Sails, sky: &[Vec3]) -> Vec<[Vec3; 2]> {
        let directions = &self.baked.directions;
        all(sails.triangles.len(), |i| {
            let triangle = &sails.triangles[i];
            let normal = sails.place.transform_vector3(triangle.cross()).normalize_or_zero();
            let middle = sails.place.transform_point3(triangle.corners.iter().sum::<Vec3>() / 3.0);
            // Light on the back (0) and the front (1).
            let mut on = [Vec3::ZERO; 2];
            let side = (normal.dot(moment.sun) > 0.0) as usize;
            let off = middle + normal * if side == 1 { 0.02 } else { -0.02 };
            if !self.ship.blocked(off, moment.sun, 1e4) && !sails.blocks(off, moment.sun) {
                on[side] += moment.sun_lux * normal.dot(moment.sun).abs() / PI;
            }
            let share = 4.0 / directions.len() as f32;
            for (direction, &sky) in directions.iter().zip(sky) {
                let slope = normal.dot(*direction);
                on[(slope > 0.0) as usize] += sky * slope.abs() * share;
            }
            // Seen along its normal is seen from behind.
            let leaves = |here: usize| (on[here] * (1.0 - sails.through) + on[1 - here] * sails.through) * sails.albedo;
            [leaves(1), leaves(0)]
        })
    }

    /// The light on a surface, read the way Bevy's shader does.
    pub fn read(&self, light: &[[Vec3; 6]], at: Vec3, normal: Vec3) -> Vec3 {
        let grid = &self.baked.grid;
        let place = (at - grid.low) / grid.cell - 0.5;
        let last = Vec3::from_array(grid.size.map(|n| n as f32 - 1.0));
        let place = place.clamp(Vec3::ZERO, last);
        let (low, part) = (place.floor(), place.fract());
        let mut sum = Vec3::ZERO;
        for corner in 0..8 {
            let step = Vec3::new((corner & 1) as f32, (corner >> 1 & 1) as f32, (corner >> 2) as f32);
            let weights = part * step + (1.0 - part) * (1.0 - step);
            let weight = weights.x * weights.y * weights.z;
            let [x, y, z] = (low + step).min(last).to_array().map(|c| c as usize);
            let boxed = &light[(z * grid.size[1] + y) * grid.size[0] + x];
            for axis in 0..3 {
                let face = axis + if normal[axis] >= 0.0 { 3 } else { 0 };
                sum += boxed[face] * normal[axis] * normal[axis] * weight;
            }
        }
        debug_assert_eq!(FACES.len(), 6);
        sum
    }
}

fn eight(b: usize, half: [usize; 3], size: [usize; 3]) -> impl Iterator<Item = usize> {
    let at = [b % half[0], b / half[0] % half[1], b / half[0] / half[1]];
    (0..8).filter_map(move |i| {
        let [x, y, z] = [at[0] * 2 + (i & 1), at[1] * 2 + (i >> 1 & 1), at[2] * 2 + (i >> 2)];
        (x < size[0] && y < size[1] && z < size[2]).then_some((z * size[1] + y) * size[0] + x)
    })
}
