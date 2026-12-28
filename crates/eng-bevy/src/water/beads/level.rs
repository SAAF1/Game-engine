//! Lying water as squares of one smooth surface, from how full the cells are.

use super::Moment;
use bevy::math::UVec3;
use half::f16;

/// Bytes of a square, see `level.wgsl`.
pub const SQUARE: u64 = 80;
/// Water that rests less than this has no level.
const LIES: f32 = 0.2;

/// Water standing on one floor of one column.
#[derive(Clone, Copy, Debug)]
struct Stand {
    column: usize,
    floor: f32,
    top: f32,
    rests: f32,
    air: f32,
    speed: [f32; 2],
}

/// The columns' waters, and where those of each column begin.
fn stands(moment: &Moment, cells: UVec3, cell: f32, solid: &[bool]) -> (Vec<Stand>, Vec<usize>) {
    let [nx, ny, nz] = cells.to_array().map(|n| n as usize);
    let (full, rests) = (&moment.cells.full, &moment.cells.rests);
    let mut air = vec![[0.0f32; 2]; solid.len()];
    for piece in &moment.pieces {
        let at = (piece.place / cell).as_uvec3().min(cells - 1);
        let to = &mut air[at.x as usize + nx * (at.y as usize + ny * at.z as usize)];
        to[0] += piece.air;
        to[1] += 1.0;
    }
    let (mut all, mut first) = (Vec::new(), Vec::with_capacity(nx * nz + 1));
    for z in 0..nz {
        for x in 0..nx {
            first.push(all.len());
            let at = |y: usize| x + nx * (y + ny * z);
            let mut y = 1;
            while y < ny {
                if solid[at(y)] || !solid[at(y - 1)] || full[at(y)] <= 0.01 {
                    y += 1;
                    continue;
                }
                let floor = y;
                let (mut deep, mut white, mut count) = (0.0, 0.0, 0.0);
                while y < ny && !solid[at(y)] && full[at(y)] > 0.01 {
                    deep += full[at(y)].min(1.0);
                    white += air[at(y)][0];
                    count += air[at(y)][1];
                    y += 1;
                }
                let speed = moment.cells.speed[at(y - 1)];
                let floor_at = floor as f32 * cell;
                all.push(Stand {
                    column: x + nx * z,
                    floor: floor_at,
                    top: floor_at + deep * cell,
                    rests: rests[at(floor)],
                    air: white / f32::max(count, 1.0),
                    speed: [speed.x, speed.z],
                });
            }
        }
    }
    first.push(all.len());
    (all, first)
}

/// As the shader reads them. Neighbours agree on what lies between them, so there are no gaps.
pub fn squares(moment: &Moment, cells: UVec3, cell: f32, solid: &[bool]) -> Vec<u8> {
    let (all, first) = stands(moment, cells, cell, solid);
    let [nx, ny, nz] = cells.to_array().map(|n| n as i32);
    let mut out = Vec::with_capacity(all.len() * SQUARE as usize);
    for own in all.iter().filter(|stand| stand.rests > LIES) {
        let (x, z) = (own.column as i32 % nx, own.column as i32 / nx);
        // Height, depth, how much it lies, air and how many there are, for the columns around.
        let mut around = [[0.0f32; 5]; 9];
        for (i, to) in around.iter_mut().enumerate() {
            let (x, z) = (x + i as i32 % 3 - 1, z + i as i32 / 3 - 1);
            if x < 0 || z < 0 || x >= nx || z >= nz {
                continue;
            }
            let column = (x + nx * z) as usize;
            let near = |stand: &&Stand| (stand.top - own.top).abs() < 0.6 && stand.rests > LIES;
            let there = all[first[column]..first[column + 1]].iter().find(near);
            let level = ((own.floor / cell).round() as i32).clamp(0, ny - 1);
            *to = match there {
                Some(there) => [there.top, there.top - there.floor, there.rests, there.air, 1.0],
                None if solid[(x + nx * (level + ny * z)) as usize] => continue,
                None => [own.floor, 0.0, 0.0, own.air, 1.0],
            };
        }
        let mean = |of: &[usize]| {
            let mut sum = [0.0f32; 5];
            of.iter().for_each(|i| sum.iter_mut().zip(around[*i]).for_each(|(sum, one)| *sum += one));
            sum.map(|part| part / sum[4])
        };
        const POINTS: [&[usize]; 9] =
            [&[0, 1, 3, 4], &[1, 4], &[1, 2, 4, 5], &[3, 4], &[4], &[4, 5], &[3, 4, 6, 7], &[4, 7], &[4, 5, 7, 8]];
        let points = POINTS.map(mean);
        let four = |part: usize, least: f32, most: f32| {
            let share = |i: usize| ((points[i][part] - least) / (most - least)).clamp(0.0, 1.0);
            u32::from_le_bytes([0, 2, 6, 8].map(|i| (share(i) * 255.0) as u8))
        };
        let mut words = [0u32; SQUARE as usize / 4];
        let numbers = [x as f32 * cell, own.floor, z as f32 * cell, cell, own.speed[0], own.speed[1]];
        words[..6].copy_from_slice(&numbers.map(f32::to_bits));
        words[6] = four(2, LIES, 0.8);
        words[7] = four(3, 0.0, 1.0);
        for (word, point) in words[8..17].iter_mut().zip(points) {
            let [high, deep] = [point[0] - own.floor, point[1]].map(|part| f16::from_f32(part).to_bits() as u32);
            *word = high | deep << 16;
        }
        out.extend(words.iter().flat_map(|word| word.to_ne_bytes()));
    }
    out
}
