//! How many beads each piece gets. The nearer, the more. The water stays the same, only its grain changes.

use super::Piece;
use bevy::math::Vec3;

/// Beads are counted and moved in fours.
pub const HANDFUL: u32 = 4;
/// Of beads for a piece.
pub const MOST: u32 = 64;

/// How many a piece at this distance would like. It goes on smoothly.
fn wish(metres: f32) -> f32 {
    (64.0 * (4.0 / metres.max(0.1)).powf(1.6)).clamp(2.0, 64.0)
}

/// Each entry is four beads: the slot in the low 20 bits, which four in the next 4, how many fours its piece has, less
/// one, in the next 4. Not more than `room` beads in all, except that every piece keeps at least four.
pub fn handfuls(pieces: &[Piece], eye: Vec3, wishes: f32, room: u32) -> Vec<u32> {
    let fours = |piece: &Piece, share: f32| {
        // A piece's own number between 0 and 1 spreads the jumps out.
        let own = piece.name.wrapping_mul(0x9e37_79b9) as f32 / u32::MAX as f32;
        let wish = (wish(piece.place.distance(eye)) * wishes).min(MOST as f32) * share / HANDFUL as f32;
        ((wish + own) as u32).clamp(1, MOST / HANDFUL)
    };
    let count = |share| pieces.iter().map(|piece| fours(piece, share)).sum::<u32>() * HANDFUL;
    let (mut low, mut share) = (0.0, 1.0);
    if count(share) > room {
        for _ in 0..10 {
            let middle = (low + share) / 2.0;
            if count(middle) > room { share = middle } else { low = middle }
        }
        share = low;
    }
    let entry = |piece: &Piece| {
        let (slot, fours) = (piece.slot, fours(piece, share));
        (0..fours).map(move |i| slot | i << 20 | (fours - 1) << 24)
    };
    pieces.iter().flat_map(entry).collect()
}
