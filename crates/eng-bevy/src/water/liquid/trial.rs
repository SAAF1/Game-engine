//! The liquid alone in a box: a burst dam, a post in its way and a hatch in the floor with a room below.

use super::{
    Feels, Liquid, Nature, Piece, Space,
    balls::{Balls, Block},
    filled,
};
use bevy::math::Vec3;
use std::{fs, io, path::Path};
use wgpu::*;

/// Metres.
const SIZE: Vec3 = Vec3::new(6.0, 3.3, 3.0);
const FLOOR: [f32; 2] = [1.0, 1.3];
const POST: Block = Block { from: Vec3::new(2.5, 1.0, 1.45), to: Vec3::new(2.8, 3.0, 1.75), color: WOOD };
const HATCH: Block = Block { from: Vec3::new(3.7, 1.0, 1.0), to: Vec3::new(4.7, 1.3, 2.0), color: WOOD };
/// How long and high the dammed water is.
const DAM: [f32; 2] = [1.5, 1.5];

const WOOD: Vec3 = Vec3::new(0.42, 0.3, 0.2);
const DARK: Vec3 = Vec3::new(0.2, 0.15, 0.11);

/// Distance to a block, below zero inside.
fn away(block: Block, at: Vec3) -> f32 {
    let off = (at - (block.from + block.to) / 2.0).abs() - (block.to - block.from) / 2.0;
    off.max(Vec3::ZERO).length() + off.max_element().min(0.0)
}

fn walls(at: Vec3) -> f32 {
    let floor = (at.y - (FLOOR[0] + FLOOR[1]) / 2.0).abs() - (FLOOR[1] - FLOOR[0]) / 2.0;
    // The hatch goes on above and below, or its rims would count as wall.
    let hole = Block { from: HATCH.from - Vec3::Y * 9.0, to: HATCH.to + Vec3::Y * 9.0, ..HATCH };
    floor.max(-away(hole, at)).min(away(POST, at))
}

pub struct BoxTrial {
    pub liquid: Liquid,
    edge: f32,
}

impl BoxTrial {
    /// `piece` is the side of each piece's cube in metres.
    pub fn new(device: &Device, piece: f32) -> Self {
        let cell = 1.8 * piece;
        let nature = Nature { piece, step: 1.0 / (4.0 * (0.12 / piece).ceil() * 60.0), sound: 16.0, thick: 0.0005 };
        let (space, edge) = (Space::around(SIZE, cell), 2.0 * cell);
        let water = |at: Vec3| {
            at.x > edge
                && at.x < edge + DAM[0]
                && at.y > FLOOR[1]
                && at.y < FLOOR[1] + DAM[1]
                && at.z > edge
                && at.z < SIZE.z - edge
        };
        let pieces = filled(&space, piece, water);
        Self { liquid: Liquid::new(device, space, nature, &pieces, &space.walls(walls)), edge }
    }

    pub fn blocks(&self) -> Vec<Block> {
        let (low, high) = (Vec3::splat(self.edge), self.liquid.space.size() - self.edge);
        let block = |from: [f32; 3], to: [f32; 3], color| Block { from: from.into(), to: to.into(), color };
        let floor = |x: [f32; 2], z: [f32; 2]| block([x[0], FLOOR[0], z[0]], [x[1], FLOOR[1], z[1]], WOOD);
        vec![
            floor([low.x, HATCH.from.x], [low.z, high.z]),
            floor([HATCH.to.x, high.x], [low.z, high.z]),
            floor([HATCH.from.x, HATCH.to.x], [low.z, HATCH.from.z]),
            floor([HATCH.from.x, HATCH.to.x], [HATCH.to.z, high.z]),
            Block { from: Vec3::new(POST.from.x, FLOOR[1], POST.from.z), ..POST },
            block([low.x, low.y - 0.1, low.z], [high.x, low.y, high.z], DARK),
            block([low.x - 0.1, low.y - 0.1, low.z - 0.1], [high.x + 0.1, high.y - 0.4, low.z], DARK * 1.6),
            block([low.x - 0.1, low.y - 0.1, low.z], [low.x, high.y - 0.4, high.z], DARK * 1.3),
            block([high.x, low.y - 0.1, low.z], [high.x + 0.1, high.y - 0.4, high.z], DARK * 1.3),
        ]
    }

    pub fn feels() -> Feels {
        Feels { pull: Vec3::NEG_Y * 9.81, ..Default::default() }
    }

    pub fn look(&self, queue: &Queue, balls: &Balls) {
        let size = 0.62 * self.liquid.nature.piece;
        balls.look(queue, Vec3::new(5.4, 4.3, 8.0), Vec3::new(3.05, 1.35, 1.4), 0.62, size);
    }
}

/// Writes every picture of a film as `.ppm`, and returns the pieces at its end.
pub fn film(
    (device, queue): (&Device, &Queue),
    out: &Path,
    (piece, seconds, fps): (f32, f32, u32),
    size: (u32, u32),
) -> io::Result<Vec<Piece>> {
    let trial = BoxTrial::new(device, piece);
    let balls = Balls::new(device, &trial.liquid, &trial.blocks(), size);
    trial.look(queue, &balls);
    trial.liquid.feel(queue, BoxTrial::feels());
    fs::create_dir_all(out)?;
    let each = 1.0 / fps as f32 / trial.liquid.nature.step;
    let mut done = 0;
    for picture in 0..(seconds * fps as f32) as u32 {
        let until = (picture as f32 * each).round() as u32;
        let mut encoder = device.create_command_encoder(&Default::default());
        trial.liquid.move_on(&mut encoder, until - done);
        done = until;
        balls.draw(&mut encoder, trial.liquid.count());
        queue.submit([encoder.finish()]);
        let mut data = format!("P6 {} {} 255\n", size.0, size.1).into_bytes();
        data.extend(balls.picture(device, queue).chunks_exact(4).flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]));
        fs::write(out.join(format!("{picture:04}.ppm")), data)?;
    }
    Ok(trial.liquid.read(device, queue))
}
