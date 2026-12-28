//! Loose water held by something that moves, such as the open top of a hull or a tilted tray.
//!
//! [`Basin`] works it out: the full shallow water equations on squares, with momentum, so water sloshes, runs with a
//! front, climbs what is in its way and comes back. It is given heights and what the holder feels, and knows nothing
//! else about it. [`Held`] is all that whoever draws the water, or floats something in it, needs to know.

mod flow;
mod trade;

pub use flow::{Basin, Book, Felt, Opening, Outside};
pub use trade::{Holder, Spills};

use serde::{Deserialize, Serialize};

/// The floor of a square that no water can enter: a solid thing, or outside the walls.
pub const SOLID: f32 = 100.0;

/// Where a grid of squares lies, in the holder's own space: metres, +Y up, forward is -Z.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Squares {
    /// How many along x and along z.
    pub count: [usize; 2],
    /// Side of a square, metres.
    pub size: f32,
    /// x and z of the corner with the lowest of both.
    pub corner: [f32; 2],
}

/// The water on one square.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Square {
    /// Metres of water above the floor. Never below zero.
    pub depth: f32,
    /// Share of the water that is white, 0 to 1. It travels with the water.
    pub foam: f32,
    /// m/s along the holder's x and z.
    pub speed: [f32; 2],
}

/// All the loose water in one holder, as it was after the last two steps.
///
/// Lists run along x first: square `(x, z)` is number `z * count[0] + x`, see [`Squares::index`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Held {
    pub squares: Squares,
    /// Height of the floor in the middle of each square, in the holder's space. [`SOLID`] is a wall.
    pub floor: Vec<f32>,
    /// The step before the last one, and the last one.
    pub steps: [Vec<Square>; 2],
    /// When those two were, seconds.
    pub times: [f64; 2],
    /// Cubic metres after the last step. Zero means there is nothing to draw.
    pub volume: f64,
}

impl Squares {
    pub fn len(&self) -> usize {
        self.count[0] * self.count[1]
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn index(&self, x: usize, z: usize) -> usize {
        z * self.count[0] + x
    }

    /// x and z of the middle of a square, in the holder's space.
    pub fn middle(&self, x: usize, z: usize) -> [f32; 2] {
        [self.corner[0] + (x as f32 + 0.5) * self.size, self.corner[1] + (z as f32 + 0.5) * self.size]
    }
}

impl Held {
    /// Dry squares over this floor.
    pub fn dry(squares: Squares, floor: Vec<f32>, time: f64) -> Self {
        assert_eq!(floor.len(), squares.len(), "one floor height per square");
        let still = vec![Square::default(); squares.len()];
        Self { squares, floor, steps: [still.clone(), still], times: [time; 2], volume: 0.0 }
    }

    /// How far `time` lies between the two steps, 0 to 1.
    pub fn share(&self, time: f64) -> f32 {
        let [before, last] = self.times;
        if last > before { ((time - before) / (last - before)).clamp(0.0, 1.0) as f32 } else { 1.0 }
    }

    /// The water on one square at `time`, blended between the two steps.
    pub fn at(&self, index: usize, time: f64) -> Square {
        let (a, b, share) = (self.steps[0][index], self.steps[1][index], self.share(time));
        let mix = |a: f32, b: f32| a * (1.0 - share) + b * share;
        Square {
            depth: mix(a.depth, b.depth),
            foam: mix(a.foam, b.foam),
            speed: [mix(a.speed[0], b.speed[0]), mix(a.speed[1], b.speed[1])],
        }
    }

    /// Made-up water that rolls from side to side and runs from end to end, for testing whatever
    /// draws it. Not a simulation: only its shape and size are plausible, and its volume changes.
    ///
    /// 7 by 25 m, pointed at both ends, with a post and a raised frame of 0.25 m in the way. It
    /// piles up to about 0.9 m against the low side and leaves the high side dry.
    pub fn made_up(time: f64) -> Self {
        let squares = Squares { count: [35, 125], size: 0.2, corner: [-3.5, -12.5] };
        let mut floor = vec![SOLID; squares.len()];
        for z in 0..squares.count[1] {
            for x in 0..squares.count[0] {
                let [across, along] = squares.middle(x, z);
                let end = along / 12.5;
                let half = 3.5 * (1.0 - end * end * end * end).max(0.0);
                let post = across.abs() < 0.3 && (along + 3.0).abs() < 0.3;
                if across.abs() > half || post {
                    continue;
                }
                let inner = across.abs() < 0.8 && (along - 3.0).abs() < 1.2;
                let frame = across.abs() < 1.0 && (along - 3.0).abs() < 1.4 && !inner;
                // Higher in the middle and towards the ends.
                floor[squares.index(x, z)] =
                    0.12 * (1.0 - (across / 3.5) * (across / 3.5)) + 0.5 * end * end + if frame { 0.25 } else { 0.0 };
            }
        }
        let mut held = Self::dry(squares, floor, time);
        held.times = [time - eng_core::DT, time];
        for step in 0..2 {
            held.volume = 0.0;
            for z in 0..squares.count[1] {
                for x in 0..squares.count[0] {
                    let index = squares.index(x, z);
                    let water = made_up(squares.middle(x, z), held.floor[index], held.times[step]);
                    held.volume += f64::from(water.depth * squares.size * squares.size);
                    held.steps[step][index] = water;
                }
            }
        }
        held
    }
}

fn made_up([across, along]: [f32; 2], floor: f32, time: f64) -> Square {
    if floor >= SOLID {
        return Square::default();
    }
    // One roll in 7 s, one run from end to end in 11 s.
    let (roll, run) = ((time * 0.9) as f32, (time * 0.57) as f32);
    let (tilt, slope) = (0.22 * libm::sinf(roll), 0.03 * libm::sinf(run));
    // A front with a steep face runs ahead of it.
    let front = 3.0 * libm::sinf(roll - 0.6);
    let behind = (front - across) * libm::cosf(roll - 0.6).signum();
    let step = 0.12 / (1.0 + libm::expf(-behind * 5.0));
    let ripple = 0.02 * libm::sinf(across * 4.0 + along * 1.7 + time as f32 * 6.0);
    let depth = (0.03 + across * tilt + along * slope + step + ripple - floor).max(0.0);
    if depth == 0.0 {
        return Square::default();
    }
    Square {
        depth,
        foam: (libm::expf(-(behind - 0.2) * (behind - 0.2) * 3.0) + 0.1).min(1.0),
        speed: [2.6 * libm::cosf(roll - 0.6), 1.2 * libm::cosf(run)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn made_up_water_is_fit_to_be_drawn() {
        let mut deepest = 0.0_f32;
        for tenth in 0..220 {
            let time = f64::from(tenth) * 0.1;
            let held = Held::made_up(time);
            assert_eq!((held.floor.len(), held.steps[1].len()), (35 * 125, 35 * 125));
            assert!(held.volume > 0.5 && held.volume < 60.0, "{} m³", held.volume);
            for (square, floor) in held.steps[1].iter().zip(&held.floor) {
                assert!(square.depth >= 0.0 && (0.0..=1.0).contains(&square.foam));
                assert!(*floor < SOLID || square.depth == 0.0);
                deepest = deepest.max(square.depth);
            }
            assert_eq!(held.at(2000, time), held.steps[1][2000]);
            assert_eq!(held.at(2000, held.times[0]), held.steps[0][2000]);
        }
        assert!((0.6..1.3).contains(&deepest), "{deepest}");
    }
}
