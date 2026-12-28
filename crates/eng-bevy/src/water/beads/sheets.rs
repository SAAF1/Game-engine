//! Pieces that fall side by side are one sheet: each becomes a flat patch that reaches over to its neighbours. The farther
//! apart they fall, the thinner it is, until it tears.

use super::{Moment, field::Field};
use bevy::math::{UVec3, Vec3};
use eng_ocean::pieces::Piece;

/// Pieces farther apart than this don't hold together, metres.
const REACH: f32 = 0.55;
/// Of each block of `REACH` this many pieces are looked at. Where there are more, one can't see each of them.
const ENOUGH: usize = 6;
/// Half the size of a patch, metres. Its far corners must stay within what `move.wgsl` allows.
const WIDEST: f32 = 0.3;
const NARROWEST: f32 = 0.035;
/// Half the way a piece goes in this many seconds is water of its own.
const DRAWN: f32 = 0.07;
/// How much of what a patch was stays in a step, so that it turns but never jumps.
const KEEPS: f32 = 0.8;

/// How a piece lies in its sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Patch {
    /// From its middle to its edge: sideways, and along the way it goes.
    pub across: Vec3,
    pub along: Vec3,
    /// 0 if it is no part of a sheet, 1 if it is wholly.
    pub holds: f32,
}

/// The patches of the last step, by the pieces' slots.
#[derive(Default)]
pub struct Sheets(Vec<(u32, Patch)>);

/// The pieces in blocks.
struct Blocks {
    count: UVec3,
    first: Vec<u32>,
    pieces: Vec<u32>,
}

impl Blocks {
    fn of(pieces: &[Piece], field: &Field) -> Self {
        let count = (field.room.cells.as_vec3() * field.room.cell / REACH).as_uvec3() + 1;
        let mut blocks = Self { count, first: vec![0; count.element_product() as usize + 1], pieces: Vec::new() };
        let of: Vec<usize> = pieces.iter().map(|piece| blocks.index((piece.place / REACH).as_uvec3())).collect();
        of.iter().for_each(|block| blocks.first[block + 1] += 1);
        (1..blocks.first.len()).for_each(|i| blocks.first[i] += blocks.first[i - 1]);
        let mut next = blocks.first.clone();
        blocks.pieces = vec![0; pieces.len()];
        for (i, block) in of.into_iter().enumerate() {
            blocks.pieces[next[block] as usize] = i as u32;
            next[block] += 1;
        }
        blocks
    }

    fn index(&self, at: UVec3) -> usize {
        let at = at.min(self.count - 1);
        (at.x + self.count.x * (at.y + self.count.y * at.z)) as usize
    }

    /// Those that may be within reach.
    fn around(&self, place: Vec3) -> impl Iterator<Item = usize> {
        let at = (place / REACH).as_uvec3();
        let (low, high) = (at.saturating_sub(UVec3::ONE), (at + 1).min(self.count - 1));
        let rows = (low.z..=high.z).flat_map(move |z| (low.y..=high.y).map(move |y| (y, z)));
        rows.flat_map(move |(y, z)| (low.x..=high.x).map(move |x| UVec3::new(x, y, z))).flat_map(|at| {
            let block = self.index(at);
            let all = &self.pieces[self.first[block] as usize..self.first[block + 1] as usize];
            all.iter().step_by(all.len().div_ceil(ENOUGH).max(1)).map(|i| *i as usize)
        })
    }
}

/// Without a memory of what it was.
fn patch(piece: &Piece, others: impl Iterator<Item = Piece>, before: Vec3) -> Patch {
    let goes = piece.speed.try_normalize().unwrap_or(Vec3::NEG_Y);
    let right = goes.any_orthonormal_vector();
    let up = goes.cross(right);
    let (mut sideways, mut along, mut all) = (Vec3::ZERO, 0.0, 0.0);
    for other in others.filter(|other| other.id != piece.id) {
        let off = other.place - piece.place;
        let near = 1.0 - off.length_squared() / (REACH * REACH);
        if near <= 0.0 {
            continue;
        }
        let together = 1.0 / (1.0 + 0.4 * (other.speed - piece.speed).length_squared());
        let counts = near * near * together;
        let (x, y) = (off.dot(right), off.dot(up));
        sideways += counts * Vec3::new(x * x, x * y, y * y);
        along += counts * off.dot(goes) * off.dot(goes);
        all += counts;
    }
    // One neighbour halfway is enough.
    let sure = (all / 0.2).min(1.0);
    let Vec3 { x: a, y: b, z: c } = sideways / all.max(1e-6);
    // The way they lie farthest apart, and how far.
    let middle = (a + c) / 2.0;
    let more = ((a - c) / 2.0).hypot(b);
    let (sin, cos) = (0.5 * f32::atan2(2.0 * b, a - c)).sin_cos();
    let mut across = right * cos + up * sin;
    if across.dot(before) < 0.0 {
        across = -across;
    }
    let half = |square: f32| (0.8 * square.sqrt() * sure).clamp(NARROWEST, WIDEST);
    // Between only two of them a sheet is as wide as they are apart. In a crowd it isn't flat.
    let flat = 1.0 - (middle - more) / (middle + more).max(1e-6);
    Patch {
        across: across * half(middle + more),
        along: goes * half(along / all.max(1e-6)).max((DRAWN * piece.speed.length()).min(WIDEST)),
        holds: sure * flat.clamp(0.0, 1.0).sqrt(),
    }
}

impl Sheets {
    /// For each piece in turn.
    pub fn take(&mut self, moment: &Moment, field: &Field) -> Vec<Patch> {
        let blocks = Blocks::of(&moment.pieces, field);
        let slots = moment.pieces.iter().map(|piece| piece.slot as usize + 1).max().unwrap_or(0);
        self.0.resize(slots.max(self.0.len()), (u32::MAX, Patch::default()));
        (moment.pieces.iter())
            .map(|piece| {
                let (id, before) = self.0[piece.slot as usize];
                let water = &field.waters[field.cell_of(piece)];
                let loose = (1.0 - field.lies(piece) * 2.0).max(0.0) * ((0.8 - water.full) * 3.0).clamp(0.0, 1.0);
                let mut now = Patch::default();
                if loose > 0.0 {
                    let before = if id == piece.id { before.across } else { Vec3::ZERO };
                    now = patch(piece, blocks.around(piece.place).map(|i| moment.pieces[i]), before);
                    now.holds *= loose;
                }
                if id == piece.id && before.holds > 0.0 && now.holds > 0.0 {
                    let mix = |old: Vec3, new: Vec3| new.lerp(old, KEEPS);
                    now = Patch {
                        across: mix(before.across, now.across),
                        along: mix(before.along, now.along),
                        holds: now.holds + (before.holds - now.holds) * KEEPS,
                    };
                }
                self.0[piece.slot as usize] = (piece.id, now);
                now
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn falls(id: u32, place: Vec3) -> Piece {
        Piece { id, slot: id, place, speed: Vec3::NEG_Y * 2.0, amount: 2000, ..Piece::default() }
    }

    #[test]
    fn a_row_that_falls_is_one_sheet_until_it_is_too_thin() {
        let row = |apart: f32| (0..5).map(move |i| falls(i, Vec3::new(1.0 + i as f32 * apart, 1.0, 1.0)));
        let of = |apart: f32| patch(&row(apart).nth(2).unwrap(), row(apart), Vec3::X);
        let near = of(0.3);
        assert!(near.across.x > 0.15, "it reaches half way to the next: {near:?}");
        assert!(near.across.with_x(0.0).length() < 1e-3 && near.holds > 0.9, "{near:?}");
        let far = of(0.5);
        assert!(far.across.x < 0.6 * near.across.x && far.holds < 0.6 && of(0.6).holds == 0.0, "{far:?}");
    }

    #[test]
    fn a_ball_of_pieces_is_no_sheet() {
        let ball = (0..27).map(|i| falls(i, 0.2 * UVec3::new(i % 3, i / 3 % 3, i / 9).as_vec3()));
        let middle = falls(13, Vec3::splat(0.2));
        assert!(patch(&middle, ball, Vec3::X).holds < 0.3);
    }
}
