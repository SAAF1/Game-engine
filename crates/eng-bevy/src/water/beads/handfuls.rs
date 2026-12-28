//! How many beads each piece gets: the nearer, the more. Water that lies or can't be seen needs none. The water stays
//! the same, only its grain changes.

use super::{Moment, field::Field};
use bevy::math::Vec3;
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

/// Who gets how many.
#[derive(Clone, Copy, Debug)]
pub struct Asks {
    pub eye: Vec3,
    /// 1 long.
    pub ahead: Vec3,
    pub without: Without,
    /// How many times as many as usual everyone wishes for.
    pub wishes: f32,
    /// About how many there may be in all.
    pub room: u32,
}

/// How many a piece would like. It goes on smoothly.
fn wish(piece: &Piece, asks: &Asks) -> f32 {
    let off = piece.place - asks.eye;
    if off.dot(asks.ahead) < -0.3 {
        return 0.0;
    }
    let near = 4.0 / off.length().max(0.1);
    let falls = if asks.without.lying { 1.25 * (1.0 - piece.rests) } else { 1.0 - 0.85 * piece.rests };
    (64.0 * near * near.sqrt()).clamp(2.0, 64.0) * falls.min(1.0)
}

/// Each entry is four beads: the slot in the low 20 bits, which four in the next 4, how many fours its piece has, less
/// one, in the next 4. Not more than about `Asks::room` in all, except that every piece that is seen keeps four.
pub fn handfuls(moment: &Moment, field: &Field, asks: &Asks) -> Vec<u32> {
    const FOURS: f32 = (MOST / HANDFUL) as f32;
    let Asks { without, room, .. } = *asks;
    let wished: Vec<f32> = (moment.pieces.iter())
        .map(|piece| {
            let at = (piece.place / field.room.cell).as_uvec3();
            let hidden = without.hidden && field.waters[field.room.index(at)].deep;
            let wish = if hidden { 0.0 } else { wish(piece, asks) };
            if without.lying && wish < 1.0 { 0.0 } else { (wish * asks.wishes / HANDFUL as f32).clamp(1.0, FOURS) }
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
