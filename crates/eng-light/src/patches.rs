//! What rays end on, put together in pieces: patches of surfaces and of the sky. Thousands of rays see the same few steps
//! of a stair, so the sun, the lamps and each bounce are asked about once for the patch and not for every ray.

use crate::{
    Asked, FACES, Lit, all,
    bvh::{Bvh, Triangle},
    cracks::squeezes,
    lit::{FAR, Lamp, Seen, cube},
};
use glam::{IVec3, Vec3};
use std::collections::HashMap;

/// Pieces along each side of a face, when the sky is cut as a cubemap is.
const SIDE: usize = 16;
const SKY_PIECES: usize = 6 * SIDE * SIDE;
/// Spots of a patch from which the sun and lamps are looked for.
const SPOTS: usize = 6;

/// How much a point sees of a patch, in each of its six directions.
pub(crate) struct Share {
    patch: u32,
    weights: [f32; 6],
}

#[derive(Default)]
pub(crate) struct Patches {
    surfaces: Vec<Patch>,
    /// What each glows with: the pieces of the sky, then for each surface what the sun and lamps make of it.
    direct: Vec<Vec3>,
}

/// A piece of surface as wide as a hand is long or a few times that, all of it facing one way, in one room.
struct Patch {
    color: Vec3,
    through: Vec3,
    /// Places and which way they face. The first is the one nearest to the middle of all.
    spots: Vec<(Vec3, Vec3)>,
    outdoors: bool,
}

/// The rays of one point that end in one piece.
struct Bundle {
    key: u64,
    triangle: u32,
    /// One of the places, with which way it faces.
    spot: (Vec3, Vec3),
    weights: [f32; 6],
}

fn piece(way: Vec3) -> usize {
    let size = way.abs();
    let axis = size.max_position();
    let face = axis * 2 + usize::from(way[axis] < 0.0);
    let on = |axis: usize| {
        let along = way[axis % 3] / size.max_element();
        (((along + 1.0) * 0.5 * SIDE as f32) as usize).min(SIDE - 1)
    };
    (face * SIDE + on(axis + 1)) * SIDE + on(axis + 2)
}

/// Mean light of each piece of the sky.
fn skies(sky: &(dyn Fn(Vec3) -> Vec3 + Sync)) -> Vec<Vec3> {
    all(SKY_PIECES, |i| {
        let (face, a, b) = (i / SIDE / SIDE, i / SIDE % SIDE, i % SIDE);
        let axis = face / 2;
        let at = |cell: usize, part: f32| (cell as f32 + part) * 2.0 / SIDE as f32 - 1.0;
        let sum: Vec3 = [(0.25, 0.25), (0.25, 0.75), (0.75, 0.25), (0.75, 0.75)]
            .into_iter()
            .map(|(p, q)| {
                let mut way = FACES[face];
                way[(axis + 1) % 3] = at(a, p);
                way[(axis + 2) % 3] = at(b, q);
                sky(way.normalize())
            })
            .sum();
        sum * 0.25
    })
}

fn mix(hash: u64, more: u32) -> u64 {
    let hash = (hash ^ u64::from(more)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    hash ^ (hash >> 29)
}

/// The same for all places that belong to one patch.
fn key(lit: &Lit, triangle: &Triangle, at: Vec3, normal: Vec3, wide: f32) -> u64 {
    let cell = (at / wide).floor().as_ivec3();
    let facing = (normal * 1.5).round().as_ivec3();
    // Two rooms may share a floor, and the wall between them is thinner than a patch.
    let room = lit.room_at(at, normal);
    let whole = |v: IVec3| v.to_array().map(|x| x as u32);
    let bits = |v: Vec3| v.to_array().map(f32::to_bits);
    let parts = [whole(cell), whole(facing), bits(triangle.color), bits(triangle.through)];
    parts.into_iter().flatten().fold(mix(1, u32::from(room)), mix)
}

impl Patches {
    /// Puts the rays of all points together. `rays` tells where a point is and what it sees in which directions.
    pub fn find<'a, R: Iterator<Item = (Vec3, Seen)>>(
        triangles: &[Triangle],
        bvh: &Bvh,
        lit: &Lit,
        points: usize,
        rays: impl Fn(usize) -> Option<(Vec3, R)> + Sync + 'a,
    ) -> (Self, Vec<Vec<Share>>) {
        let wide = lit.spacing.max_element() * 0.5;
        let found: Vec<(Vec<Share>, Vec<Bundle>)> = all(points, |i| {
            let Some((from, rays)) = rays(i) else { return default() };
            let (mut skies, mut ends) = (Vec::new(), Vec::new());
            for (along, seen) in rays {
                match seen.end() {
                    None => skies.push((piece(along) as u32, along)),
                    Some((triangle, distance)) => {
                        let spot = (from + along * distance, bvh.toward(triangle, along));
                        let key = key(lit, &triangles[triangle as usize], spot.0, spot.1, wide);
                        ends.push((key, triangle, spot, along));
                    }
                }
            }
            skies.sort_by_key(|(piece, _)| *piece);
            // Which of several is first says which spot is kept, so their order stays.
            ends.sort_by_key(|(key, ..)| *key);
            let shares = (skies.chunk_by(|a, b| a.0 == b.0))
                .map(|same| Share { patch: same[0].0, weights: weights(same.iter().map(|(_, along)| *along)) })
                .collect();
            let bundles = (ends.chunk_by(|a, b| a.0 == b.0))
                .map(|same| {
                    let (key, triangle, spot, _) = same[same.len() / 2];
                    Bundle { key, triangle, spot, weights: weights(same.iter().map(|(.., along)| *along)) }
                })
                .collect();
            (shares, bundles)
        });
        let mut numbers: HashMap<u64, u32> = HashMap::new();
        let mut surfaces: Vec<Patch> = Vec::new();
        // The middle of what was seen of each, and how often it was.
        let mut middles: Vec<(Vec3, u32)> = Vec::new();
        let mut shares = Vec::with_capacity(points);
        for (mut own, bundles) in found {
            own.reserve_exact(bundles.len());
            for Bundle { key, triangle, spot, weights } in bundles {
                let number = *numbers.entry(key).or_insert_with(|| {
                    let Triangle { color, through, .. } = triangles[triangle as usize];
                    let outdoors = lit.room_at(spot.0, spot.1) == lit.outdoors();
                    surfaces.push(Patch { color, through, spots: Vec::new(), outdoors });
                    middles.push((Vec3::ZERO, 0));
                    surfaces.len() as u32 - 1
                });
                let (patch, (sum, count)) = (&mut surfaces[number as usize], &mut middles[number as usize]);
                *sum += spot.0;
                *count += 1;
                if patch.spots.len() < SPOTS {
                    patch.spots.push(spot);
                } else if let Some(old) = patch.spots.get_mut(mix(key, *count) as usize % *count as usize) {
                    // Each is kept as often as any other.
                    *old = spot;
                }
                own.push(Share { patch: SKY_PIECES as u32 + number, weights });
            }
            shares.push(own);
        }
        for (patch, (sum, count)) in surfaces.iter_mut().zip(middles) {
            let middle = sum / count as f32;
            patch.spots.sort_by(|a, b| a.0.distance_squared(middle).total_cmp(&b.0.distance_squared(middle)));
        }
        (Self { surfaces, direct: Vec::new() }, shares)
    }

    /// The share of what a point sees in each of its six directions that is outdoors.
    pub fn out(&self, shares: &[Share]) -> [f32; 6] {
        let (mut out, mut all) = ([0.0; 6], [1e-6; 6]);
        for Share { patch, weights } in shares {
            let outdoors = (*patch as usize).checked_sub(SKY_PIECES).is_none_or(|i| self.surfaces[i].outdoors);
            for (face, weight) in weights.iter().enumerate() {
                all[face] += weight;
                out[face] += if outdoors { *weight } else { 0.0 };
            }
        }
        std::array::from_fn(|face| out[face] / all[face])
    }

    /// Asks the sky, the sun and the lamps again.
    pub fn shine(&mut self, asked: &Asked, bvh: &Bvh) {
        let surfaces = &self.surfaces;
        self.direct = skies(asked.sky);
        self.direct.extend(all(surfaces.len(), |i| {
            let Patch { color, through, spots, outdoors } = &surfaces[i];
            let shaded = Asked { sun: None, ..*asked };
            let sum: Vec3 = (spots.iter())
                .map(|spot| {
                    // The sun is so bright that what comes through a crack would colour a whole room.
                    let crack = !outdoors && asked.sun.is_some_and(|(way, _)| squeezes(bvh, *spot, way));
                    direct(if crack { &shaded } else { asked }, bvh, *spot, *color, *through)
                })
                .sum();
            sum / spots.len() as f32
        }));
    }

    /// What each piece glows with once the light of the rooms has fallen on it too. Outside of them it is `open`.
    pub fn glow(&self, lit: &Lit, high: Vec3, open: &[Vec3; 6]) -> Vec<Vec3> {
        let falls = |at: Vec3, normal: Vec3| {
            let inside = at.cmpgt(lit.low).all() && at.cmplt(high).all();
            if inside { lit.at(at, normal) } else { cube(open, normal) }
        };
        // Points on both sides of a sheet count right beside it, and then it would light itself.
        let aside = lit.spacing.max_element();
        let (skies, surfaces) = self.direct.split_at(SKY_PIECES);
        let mut glows = skies.to_vec();
        glows.extend(all(surfaces.len(), |i| {
            let Patch { color, through, spots, .. } = &self.surfaces[i];
            let (at, normal) = spots[0];
            surfaces[i]
                + if *through == Vec3::ZERO {
                    color * falls(at, normal)
                } else {
                    color * falls(at + normal * aside, normal) + through * falls(at - normal * aside, -normal)
                }
        }));
        glows
    }
}

/// The six numbers of a point that sees these.
pub(crate) fn gather(shares: &[Share], glows: &[Vec3]) -> [Vec3; 6] {
    let mut faces = [Vec3::ZERO; 6];
    for Share { patch, weights } in shares {
        let glow = glows[*patch as usize];
        for (face, weight) in faces.iter_mut().zip(weights) {
            *face += glow * *weight;
        }
    }
    faces
}

fn default<T: Default>() -> T {
    T::default()
}

fn weights(ways: impl Iterator<Item = Vec3>) -> [f32; 6] {
    let mut weights = [0.0; 6];
    for way in ways {
        for axis in 0..3 {
            weights[axis * 2 + usize::from(way[axis] < 0.0)] += way[axis].abs();
        }
    }
    weights
}

/// What the sun and the lamps make of a place that faces `normal`, as seen from that side.
pub(crate) fn direct(asked: &Asked, bvh: &Bvh, (at, normal): (Vec3, Vec3), color: Vec3, through: Vec3) -> Vec3 {
    let shines = |light: Vec3, to: Vec3, reach: f32| {
        let toward = normal.dot(to);
        let (share, side) = if toward > 0.0 { (color, normal) } else { (through, -normal) };
        if light == Vec3::ZERO || share == Vec3::ZERO || bvh.blocked(at + side * 1e-3, to, reach) {
            return Vec3::ZERO;
        }
        share * light * toward.abs()
    };
    let sun = asked.sun.map_or(Vec3::ZERO, |(way, sun)| shines(sun, way, FAR));
    let lamp = |lamp: &Lamp| {
        let apart = lamp.at - at;
        let far = apart.length();
        shines(lamp.left(far * far), apart / far.max(1e-3), far)
    };
    sun + asked.lamps.iter().map(lamp).sum::<Vec3>()
}
