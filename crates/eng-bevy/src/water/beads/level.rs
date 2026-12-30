//! Lying water as squares of one smooth surface, from how full the cells are.

use super::field::Field;
use half::f16;
use std::collections::BTreeMap;

/// Bytes of a square, see `level.wgsl`.
pub const SQUARE: u64 = 80;
/// Water that rests less than this has no level.
const LIES: f32 = 0.45;
/// The same if the field takes any.
const HARDLY: f32 = 0.2;
/// Of the columns around one of dry floor so many must have water for it to be a shore, or a drop would have a rim.
const SHORE: usize = 3;

fn least(field: &Field) -> f32 {
    if field.only_at_rest { LIES } else { HARDLY }
}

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
fn stands(field: &Field) -> (Vec<Stand>, Vec<usize>) {
    let (solid, waters, cell) = (&field.room.solid, &field.waters, field.room.cell);
    let [nx, ny, nz] = field.room.cells.to_array().map(|n| n as usize);
    let lies = least(field);
    let part = field.changed;
    let (mut all, mut first) = (Vec::new(), Vec::with_capacity(nx * nz + 1));
    for z in 0..nz {
        for x in 0..nx {
            first.push(all.len());
            if !(part.low.x as usize..part.high.x as usize).contains(&x)
                || !(part.low.z as usize..part.high.z as usize).contains(&z)
            {
                continue;
            }
            let at = |y: usize| x + nx * (y + ny * z);
            let (mut y, top) = (part.low.y.max(1) as usize, part.high.y as usize);
            while y < top {
                if solid[at(y)] || !solid[at(y - 1)] || waters[at(y)].full <= 0.01 {
                    y += 1;
                    continue;
                }
                let floor = y;
                let (mut deep, mut white, mut count) = (0.0, 0.0, 0.0);
                // What falls onto it is not a part of it.
                while y < top
                    && !solid[at(y)]
                    && waters[at(y)].full > 0.01
                    && (y == floor || waters[at(y)].rests > lies)
                {
                    deep += waters[at(y)].full.min(1.0);
                    white += waters[at(y)].air * waters[at(y)].full;
                    count += waters[at(y)].full;
                    y += 1;
                }
                let speed = waters[at(y - 1)].speed;
                let floor_at = floor as f32 * cell;
                all.push(Stand {
                    column: x + nx * z,
                    floor: floor_at,
                    top: floor_at + deep * cell,
                    rests: waters[at(floor)].rests,
                    air: white / f32::max(count, 0.01),
                    speed: [speed.x, speed.z],
                });
            }
        }
    }
    first.push(all.len());
    (all, first)
}

/// The dry floor around the waters, over which they become thinner until they end.
fn shores(field: &Field, all: &[Stand], first: &[usize]) -> Vec<Stand> {
    let (solid, cell) = (&field.room.solid, field.room.cell);
    let [nx, ny, nz] = field.room.cells.to_array().map(|n| n as i32);
    let lies = least(field);
    let mut out = BTreeMap::new();
    for own in all.iter().filter(|stand| stand.rests > lies) {
        let (x, z) = (own.column as i32 % nx, own.column as i32 / nx);
        let level = ((own.floor / cell).round() as i32).clamp(1, ny - 1);
        for i in 0..9 {
            let (x, z) = (x + i % 3 - 1, z + i / 3 - 1);
            if x < 0 || z < 0 || x >= nx || z >= nz {
                continue;
            }
            let column = (x + nx * z) as usize;
            let at = |y: i32| (x + nx * (y + ny * z)) as usize;
            let near = |stand: &Stand| (stand.top - own.top).abs() < 0.6 && stand.rests > lies;
            if solid[at(level)] || !solid[at(level - 1)] || all[first[column]..first[column + 1]].iter().any(near) {
                continue;
            }
            let (_, wet) =
                out.entry((column, level)).or_insert((Stand { column, top: own.floor, rests: 0.0, ..*own }, 0));
            *wet += 1;
        }
    }
    let wants = if field.only_at_rest { SHORE } else { 1 };
    out.into_values().filter(|(_, wet)| *wet >= wants).map(|(stand, _)| stand).collect()
}

/// As the shader reads them. Neighbours agree on what lies between them, so there are no gaps.
pub fn squares(field: &Field) -> Vec<u8> {
    let (all, first) = stands(field);
    let lies = least(field);
    let (solid, cell) = (&field.room.solid, field.room.cell);
    let [nx, ny, nz] = field.room.cells.to_array().map(|n| n as i32);
    let mut out = Vec::with_capacity(all.len() * SQUARE as usize);
    let edge = shores(field, &all, &first);
    for own in all.iter().filter(|stand| stand.rests > lies).chain(&edge) {
        let (x, z) = (own.column as i32 % nx, own.column as i32 / nx);
        // Height, depth, how much it lies, air, how many there are and speed, for the columns around.
        let mut around = [[0.0f32; 7]; 9];
        for (i, to) in around.iter_mut().enumerate() {
            let (x, z) = (x + i as i32 % 3 - 1, z + i as i32 / 3 - 1);
            if x < 0 || z < 0 || x >= nx || z >= nz {
                continue;
            }
            let column = (x + nx * z) as usize;
            let near = |stand: &&Stand| (stand.top - own.top).abs() < 0.6 && stand.rests > lies;
            let there = all[first[column]..first[column + 1]].iter().find(near);
            let level = ((own.floor / cell).round() as i32).clamp(0, ny - 1);
            *to = match there {
                Some(there) => {
                    [there.top, there.top - there.floor, there.rests, there.air, 1.0, there.speed[0], there.speed[1]]
                }
                None if solid[(x + nx * (level + ny * z)) as usize] => continue,
                None => [own.floor, 0.0, 0.0, own.air, 1.0, own.speed[0], own.speed[1]],
            };
        }
        let mean = |of: &[usize]| {
            let mut sum = [0.0f32; 7];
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
        let numbers = [x as f32 * cell, own.floor, z as f32 * cell, cell];
        words[..4].copy_from_slice(&numbers.map(f32::to_bits));
        words[4] = four(2, lies, 0.8);
        words[5] = four(3, 0.0, 1.0);
        let two = |a: f32, b: f32| f16::from_f32(a).to_bits() as u32 | (f16::from_f32(b).to_bits() as u32) << 16;
        for (word, point) in words[6..15].iter_mut().zip(points) {
            *word = two(point[0] - own.floor, point[1]);
        }
        for (word, i) in words[15..19].iter_mut().zip([0, 2, 6, 8]) {
            *word = two(points[i][5], points[i][6]);
        }
        out.extend(words.iter().flat_map(|word| word.to_ne_bytes()));
    }
    out
}
