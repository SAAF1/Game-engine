//! A slice of a rolling deck with a hold under it, and a wave that comes over its left side: what the pictures and the
//! timing look at. Only for trials.

use super::Moment;
use bevy::math::{DVec3, Vec3};
use eng_ocean::pieces::{Cells, Felt, Kind, Put, Settings, Tank};
use std::f32::consts::TAU;

const G: f32 = 9.81;
/// It turns around this place, metres from the corner.
const PIVOT: Vec3 = Vec3::new(4.9, FLOOR - 1.0, 0.0);

/// From -0.5 to 0.5.
fn chance(x: u32) -> f32 {
    let x = x.wrapping_mul(0x9e37_79b9);
    let x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    let x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    ((x ^ (x >> 16)) >> 8) as f32 / 16_777_216.0 - 0.5
}

/// From one corner to the opposite one, metres.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub low: Vec3,
    pub high: Vec3,
}

const fn block(low: [f32; 3], high: [f32; 3]) -> Block {
    Block { low: Vec3::from_array(low), high: Vec3::from_array(high) }
}

pub const SIZE: Vec3 = Vec3::new(10.0, 5.6, 6.4);
/// Height of the upper floor.
pub const FLOOR: f32 = 2.0;
/// Its two sides.
pub const SIDES: [f32; 2] = [1.4, 8.4];
/// Two walls, the floor in four parts around a hole, the hole's rim, the lower floor, a post.
pub const BLOCKS: [Block; 12] = [
    block([1.2, 0.0, 0.0], [1.4, 2.8, 6.4]),
    block([8.4, 0.0, 0.0], [8.6, 2.8, 6.4]),
    block([1.4, 1.8, 0.0], [6.0, 2.0, 6.4]),
    block([7.0, 1.8, 0.0], [8.4, 2.0, 6.4]),
    block([6.0, 1.8, 0.0], [7.0, 2.0, 2.6]),
    block([6.0, 1.8, 3.6], [7.0, 2.0, 6.4]),
    block([5.8, 1.8, 2.4], [6.0, 2.2, 3.8]),
    block([7.0, 1.8, 2.4], [7.2, 2.2, 3.8]),
    block([6.0, 1.8, 2.4], [7.0, 2.2, 2.6]),
    block([6.0, 1.8, 3.6], [7.0, 2.2, 3.8]),
    block([0.0, 0.0, 0.0], [10.0, 0.4, 6.4]),
    block([4.0, 2.0, 1.6], [4.4, 5.6, 2.0]),
];
/// Small openings in the walls, at the upper floor.
const OPENINGS: [Block; 4] = [
    block([8.3, 2.0, 1.0], [8.7, 2.2, 1.4]),
    block([8.3, 2.0, 4.6], [8.7, 2.2, 5.0]),
    block([1.1, 2.0, 1.0], [1.5, 2.2, 1.4]),
    block([1.1, 2.0, 4.6], [1.5, 2.2, 5.0]),
];

pub struct Tray {
    pub tank: Tank,
    time: f32,
    count: u32,
}

impl Tray {
    /// `litres` are in a piece.
    pub fn new(litres: f32) -> Self {
        let settings = Settings { piece: (litres * 1000.0).round() as u32, ..Settings::default() };
        let count = (SIZE / settings.cell).round().to_array().map(|count| count as usize);
        let inside =
            |blocks: &[Block], at: Vec3| blocks.iter().any(|b| at.cmpgt(b.low).all() && at.cmplt(b.high).all());
        let tank = Tank::new(settings, Cells { count, corner: -PIVOT }, |cell| {
            let at = Vec3::from_array(cell.map(|c| (c as f32 + 0.5) * settings.cell));
            let beside = at.x < SIDES[0] - 0.3 || at.x > SIDES[1] + 0.3;
            if cell[1] == 0 || cell[2] == 0 || cell[2] + 1 == count[2] {
                Kind::Wall
            } else if beside && at.y < 1.3 || cell[0] == 0 || cell[0] + 1 == count[0] || cell[1] + 1 == count[1] {
                Kind::Out
            } else if inside(&BLOCKS, at) && !inside(&OPENINGS, at) {
                Kind::Wall
            } else {
                Kind::Free
            }
        });
        Self { tank, time: 0.0, count: 1 }
    }

    pub fn seconds(&self) -> f32 {
        self.time
    }

    /// A sixtieth of a second. Water comes over the left side once, for a second and a half.
    pub fn step(&mut self) -> Moment {
        let dt = 1.0 / 60.0;
        let often = TAU / 7.0;
        let (sine, cosine) = (often * self.time + 0.6).sin_cos();
        let lean = 0.21 * sine;
        let pull = Vec3::new(-G * lean.sin(), -G * lean.cos(), 0.0);
        let turns = DVec3::Z * f64::from(0.21 * often * cosine);
        let turns_faster = DVec3::Z * f64::from(-0.21 * often * often * sine);
        self.pour(dt);
        self.tank.step(&Felt { pull: pull.as_dvec3(), turns, turns_faster }, dt);
        self.time += dt;
        Moment::of(&self.tank, pull, dt)
    }

    fn pour(&mut self, dt: f32) {
        const V: f32 = 4.2;
        const EZ: f32 = 0.2;
        let amount = self.tank.settings().piece;
        let mut z = 0.3f32;
        while z < 6.1 {
            let s = ((self.time - 0.3 - 0.15 * (z * 0.9).sin()) / 1.5).clamp(0.0, 1.0);
            let high = 0.75 * (TAU / 2.0 * s).sin() * (0.8 + 0.2 * (z * 2.3 + self.time * 3.0).sin());
            if high > 0.02 {
                let comes = high * EZ * V * dt * 1e6 / amount as f32 + chance(self.count) + 0.5;
                self.count += 1;
                for _ in 0..comes as usize {
                    self.count += 7;
                    let any = |i: u32| chance(self.count + i);
                    let up = any(0) + 0.5;
                    let place =
                        Vec3::new(SIDES[0] - 0.05 - (any(1) + 0.5) * V * dt, FLOOR + 0.82 + up * high, z + any(2) * EZ);
                    let sideways = any(5) * 0.9 + 0.5 * (z * 1.7).sin();
                    let speed = Vec3::new(V * (0.85 + 0.35 * up) + any(3) * 0.8, 1.0 - s + any(4) * 0.8, sideways);
                    let air = 0.1 + 0.5 * up * up;
                    self.tank.put(&Put { place: place - PIVOT, half: Vec3::ZERO, speed, amount, air, over: 0.0 });
                }
            }
            z += EZ;
        }
    }
}

/// Corners of triangles around the blocks: place and normal.
pub fn boxes() -> Vec<f32> {
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    let mut out = Vec::new();
    for block in BLOCKS {
        for a in 0..3 {
            for side in [1.0, -1.0] {
                for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let to = axes[a] * side + axes[(a + 1) % 3] * u + axes[(a + 2) % 3] * v;
                    let place = (block.low + block.high) / 2.0 + (block.high - block.low) / 2.0 * to;
                    out.extend(place.to_array().into_iter().chain((axes[a] * side).to_array()));
                }
            }
        }
    }
    out
}

/// Where to look from, near and farther.
pub const VIEWS: [(&str, [f32; 3], [f32; 3]); 8] = [
    ("rail-near", [2.6, 3.0, 4.2], [1.4, 2.7, 3.2]),
    ("rail-far", [6.2, 3.8, 5.8], [1.8, 2.6, 2.6]),
    ("post-near", [4.5, 2.9, 3.0], [4.2, 2.3, 1.8]),
    ("post-far", [7.8, 3.7, 4.6], [4.0, 2.3, 1.6]),
    ("hatch-near", [5.7, 3.1, 3.9], [6.6, 1.9, 3.0]),
    ("hatch-far", [3.2, 4.2, 5.4], [6.6, 1.9, 3.0]),
    ("below-near", [5.6, 1.3, 4.0], [6.5, 1.35, 3.1]),
    ("below-far", [3.0, 1.45, 5.7], [6.5, 1.1, 3.0]),
];
