//! Light that isn't straight from the sun or a lamp, inside things that shut it out. See the README.
//!
//! All light here is what a white matte surface would glow with: lux divided by pi, in cd/m2.

mod bvh;
mod cracks;
mod lit;
mod patches;
mod rooms;

pub use bvh::{Bvh, Triangle};
pub use cracks::Crack;
pub use lit::{Asked, Belongs, FACES, Lamp, Lit, OFF, Packed, Settings, Solver, exact, light};
pub use rooms::MOST;

use glam::{Vec2, Vec3};

/// Runs `make` for every number below `count` on half of the processors: the other half has a picture to draw meanwhile.
/// The result doesn't depend on how many there are.
pub(crate) fn all<T: Send>(count: usize, make: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
    let next = std::sync::atomic::AtomicUsize::new(0);
    const BLOCK: usize = 32;
    let mut parts: Vec<(usize, Vec<T>)> = std::thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            loop {
                let from = next.fetch_add(BLOCK, std::sync::atomic::Ordering::Relaxed);
                if from >= count {
                    return done;
                }
                done.push((from, (from..(from + BLOCK).min(count)).map(&make).collect()));
            }
        };
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        workers.into_iter().flat_map(|worker| worker.join().expect("no ray panics")).collect()
    });
    parts.sort_by_key(|(from, _)| *from);
    parts.into_iter().flat_map(|(_, part)| part).collect()
}

/// Evenly spread points in a square, different for every `seed`.
pub(crate) fn point(i: usize, seed: usize) -> Vec2 {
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
pub(crate) fn matte(normal: Vec3, at: Vec2) -> Vec3 {
    let (side, up) = normal.any_orthonormal_pair();
    let (radius, turn) = (at.x.sqrt(), at.y * std::f32::consts::TAU);
    (side * radius * turn.cos() + up * radius * turn.sin() + normal * (1.0 - at.x).sqrt()).normalize()
}

/// Any direction, all equally often.
pub(crate) fn anywhere(at: Vec2) -> Vec3 {
    let (y, turn) = (1.0 - 2.0 * at.x, at.y * std::f32::consts::TAU);
    let radius = (1.0 - y * y).max(0.0).sqrt();
    Vec3::new(radius * turn.cos(), y, radius * turn.sin())
}
