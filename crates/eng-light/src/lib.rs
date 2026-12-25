//! Bounced light for something that moves as a whole, such as a ship.
//!
//! What a spot can see never changes, so [`bake`] finds it once: how much of the sky in each direction, and which
//! patches of the ship. [`Lamp::light`] then follows the sun, the sky and the sails, without tracing the ship again
//! except for the sun. All light here is "what a white matte surface would glow with": lux divided by pi, in cd/m2.

pub mod bake;
pub mod bvh;
pub mod lamp;
pub mod model;
pub mod sky;
pub mod truth;

pub use bake::{Baked, Grid, bake};
pub use lamp::{Lamp, Moment, Sails};

use glam::{Vec2, Vec3};

/// The six ways a surface can face, in the order Bevy's irradiance volumes store them.
pub const FACES: [Vec3; 6] = [Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z, Vec3::X, Vec3::Y, Vec3::Z];

/// Runs `make` for every number below `count` on all processors. The result doesn't depend on how many there are.
pub fn all<T: Send>(count: usize, make: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    const BLOCK: usize = 64;
    let mut parts: Vec<(usize, Vec<T>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let from = next.fetch_add(BLOCK, std::sync::atomic::Ordering::Relaxed);
                        if from >= count {
                            return done;
                        }
                        done.push((from, (from..(from + BLOCK).min(count)).map(&make).collect()));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect()
    });
    parts.sort_by_key(|(from, _)| *from);
    parts.into_iter().flat_map(|(_, part)| part).collect()
}

/// Evenly spread points in a square, different for every `seed`.
pub fn point(i: usize, seed: usize) -> Vec2 {
    let hash = |mut x: u32| {
        x = (x ^ (x >> 16)).wrapping_mul(0x45d9f3b);
        x = (x ^ (x >> 16)).wrapping_mul(0x45d9f3b);
        (x ^ (x >> 16)) as f64 / 4294967296.0
    };
    let (a, b) = (hash(seed as u32 ^ 0x9e3779b9), hash(seed as u32 ^ 0x7f4a7c15));
    let i = i as f64 + 0.5;
    Vec2::new((a + i * 0.7548776662466927).fract() as f32, (b + i * 0.5698402909980532).fract() as f32)
}

/// A direction around `normal`, more often where a matte surface gathers more light.
pub fn matte(normal: Vec3, at: Vec2) -> Vec3 {
    let (side, up) = normal.any_orthonormal_pair();
    let (radius, turn) = (at.x.sqrt(), at.y * std::f32::consts::TAU);
    (side * radius * turn.cos() + up * radius * turn.sin() + normal * (1.0 - at.x).sqrt()).normalize()
}

/// Evenly spread directions.
pub fn sphere(count: usize) -> Vec<Vec3> {
    (0..count)
        .map(|i| {
            let y = 1.0 - (2 * i + 1) as f32 / count as f32;
            let turn = i as f32 * 2.399_963_2;
            let radius = (1.0 - y * y).sqrt();
            Vec3::new(radius * turn.cos(), y, radius * turn.sin())
        })
        .collect()
}

/// Finds the nearest of some directions quickly.
pub struct Nearest {
    table: Vec<u16>,
}

impl Nearest {
    const SIDE: usize = 96;

    pub fn new(directions: &[Vec3]) -> Self {
        let table = (0..Self::SIDE * Self::SIDE * 6)
            .map(|i| {
                let (face, u, v) = (i / Self::SIDE / Self::SIDE, i % Self::SIDE, i / Self::SIDE % Self::SIDE);
                let [u, v] = [u, v].map(|c| (c as f32 + 0.5) / Self::SIDE as f32 * 2.0 - 1.0);
                let normal = FACES[face];
                let look = normal + normal.zxy() * u + normal.yzx() * v;
                let look = look.normalize();
                let best = directions.iter().enumerate().max_by(|a, b| a.1.dot(look).total_cmp(&b.1.dot(look)));
                best.unwrap().0 as u16
            })
            .collect();
        Self { table }
    }

    pub fn of(&self, look: Vec3) -> usize {
        let size = look.abs();
        let axis = size.max_position();
        let face = axis + if look[axis] > 0.0 { 3 } else { 0 };
        let (normal, scaled) = (FACES[face], look / size[axis]);
        let cell = |c: f32| (((c + 1.0) / 2.0 * Self::SIDE as f32) as usize).min(Self::SIDE - 1);
        let (u, v) = (cell(scaled.dot(normal.zxy())), cell(scaled.dot(normal.yzx())));
        self.table[(face * Self::SIDE + v) * Self::SIDE + u] as usize
    }
}

use glam::Vec3Swizzles;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_direction_is_found() {
        let directions = sphere(128);
        let nearest = Nearest::new(&directions);
        assert!(directions.iter().enumerate().all(|(i, d)| nearest.of(*d) == i));
    }

    #[test]
    fn matte_directions_gather_by_angle() {
        let mean = (0..4096).map(|i| matte(Vec3::Y, point(i, 1))).sum::<Vec3>() / 4096.0;
        assert!((mean - Vec3::Y * 2.0 / 3.0).length() < 0.01, "{mean}");
    }
}
