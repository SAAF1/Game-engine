//! How many beads each piece gets: the nearer, the more. Water that lies or can't be seen needs none. The water stays
//! the same, only its grain changes.

use super::{Moment, drawer::View};
use bevy::math::UVec3;
use eng_ocean::pieces::Piece;

/// Beads are counted and moved in fours.
pub const HANDFUL: u32 = 4;
/// Of beads for a piece.
pub const MOST: u32 = 64;
/// Which water needs no beads, see `Spares`.
#[derive(Clone, Copy, Debug)]
pub struct Without {
    /// What lies, because it has a level.
    pub lying: bool,
    /// What is inside full water.
    pub hidden: bool,
}

/// How many a piece would like. It goes on smoothly.
fn wish(piece: &Piece, eye: View, without: Without) -> f32 {
    let off = piece.place - eye.eye;
    let ahead = eye.at - eye.eye;
    if off.dot(ahead) < -0.3 * ahead.length() {
        return 0.0;
    }
    let near = 4.0 / off.length().max(0.1);
    let falls = if without.lying { 1.25 * (1.0 - piece.rests) } else { 1.0 - 0.85 * piece.rests };
    (64.0 * near * near.sqrt()).clamp(2.0, 64.0) * falls.min(1.0)
}

/// Each entry is four beads: the slot in the low 20 bits, which four in the next 4, how many fours its piece has, less
/// one, in the next 4. Not more than about `room` beads in all, except that every piece that is seen keeps four.
pub fn handfuls(
    moment: &Moment,
    (cells, cell): (UVec3, f32),
    view: View,
    without: Without,
    wishes: f32,
    room: u32,
) -> Vec<u32> {
    const FOURS: f32 = (MOST / HANDFUL) as f32;
    let wished: Vec<f32> = (moment.pieces.iter())
        .map(|piece| {
            let at = (piece.place / cell).as_uvec3();
            let hidden = without.hidden && moment.waters[(at.x + cells.x * (at.y + cells.y * at.z)) as usize].deep;
            let wish = if hidden { 0.0 } else { wish(piece, view, without) };
            if without.lying && wish < 1.0 { 0.0 } else { (wish * wishes / HANDFUL as f32).clamp(1.0, FOURS) }
        })
        .collect();
    // Everyone keeps one four, and what they want above that is shared out.
    let more: f32 = wished.iter().map(|wish| (wish - 1.0).max(0.0)).sum();
    let count = wished.iter().filter(|wish| **wish > 0.0).count() as f32;
    let share = ((room as f32 / HANDFUL as f32 - count) / more.max(1.0)).clamp(0.0, 1.0);
    let mut out = Vec::with_capacity(room as usize / HANDFUL as usize + 1000);
    for (piece, wish) in moment.pieces.iter().zip(wished).filter(|(_, wish)| *wish > 0.0) {
        // A piece's own number between 0 and 1 spreads the jumps out.
        let own = piece.id.wrapping_mul(0x9e37_79b9) as f32 / u32::MAX as f32;
        let fours = ((1.0 + (wish - 1.0) * share + own) as u32).clamp(1, MOST / HANDFUL);
        out.extend((0..fours).map(|i| piece.slot | i << 20 | (fours - 1) << 24));
    }
    out
}
