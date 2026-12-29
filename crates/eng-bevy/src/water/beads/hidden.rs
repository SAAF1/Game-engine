//! Which water stands behind walls and decks from where the eye is. It gets no beads: nobody can see them, and each costs
//! the graphics card its four corners in three passes before the picture's depth throws it away.

use super::field::Room;
use bevy::math::{IVec3, UVec3, Vec3};
use eng_ocean::pieces::Piece;

/// Beads may be this far to the side of their piece's cell, in cells.
const ASIDE: f32 = 1.4;
/// Cells right before the eye that hide nothing. They are coarser than the wood, and the eye may be close to it.
const CLOSE: f32 = 1.5;

/// Remembers for each cell what was found, until the eye is elsewhere.
#[derive(Default)]
pub struct Hidden {
    /// In cells.
    eye: Vec3,
    known: Vec<Option<bool>>,
}

impl Hidden {
    /// `eye` in metres from the corner of the room.
    pub fn look_from(&mut self, room: &Room, eye: Vec3) {
        let eye = eye / room.cell;
        if self.known.len() != room.solid.len() || eye.distance(self.eye) > 0.5 {
            *self = Self { eye, known: vec![None; room.solid.len()] };
        }
    }

    /// Whether the eye can see neither the piece nor anything right beside it. When in doubt it can.
    pub fn hides(&mut self, room: &Room, piece: &Piece) -> bool {
        let at = piece.place / room.cell;
        if at.cmplt(Vec3::ZERO).any() || at.cmpge(room.cells.as_vec3()).any() {
            return false;
        }
        let cell = at.as_uvec3();
        let index = room.index(cell);
        *self.known[index].get_or_insert_with(|| hidden(room, cell, self.eye))
    }
}

fn hidden(room: &Room, cell: UVec3, eye: Vec3) -> bool {
    let middle = cell.as_vec3() + 0.5;
    if room.solid[room.index(cell)] {
        return false;
    }
    let corners = (0..8).map(|i| Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32) * 2.0 - 1.0);
    // A corner behind the wall that the water stands at doesn't count.
    let beside = corners.map(|corner| middle + corner * ASIDE).filter(|spot| clear(room, middle, *spot, 0.0));
    !std::iter::once(middle).chain(beside).any(|spot| clear(room, spot, eye, CLOSE))
}

/// Whether nothing solid is on the way, but for the last cells of it.
fn clear(room: &Room, from: Vec3, to: Vec3, but: f32) -> bool {
    const STEP: f32 = 0.4;
    let cells = room.cells.as_ivec3();
    let way = to - from;
    let long = way.length();
    let steps = ((long - but) / STEP).ceil().max(0.0) as u32;
    for i in 1..=steps {
        let at: IVec3 = (from + way * (i as f32 * STEP / long).min(1.0)).floor().as_ivec3();
        if at.cmplt(IVec3::ZERO).any() || at.cmpge(cells).any() {
            // Nothing stands outside.
            return true;
        }
        if room.solid[room.index(at.as_uvec3())] {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_on_deck_shows_from_the_hold_only_through_the_hatch() {
        let cells = UVec3::new(20, 20, 20);
        let solid = (0..8000u32).map(|cell| {
            let hatch = cell % 20 < 5 && cell / 400 < 5;
            cell / 20 % 20 == 10 && !hatch
        });
        let room = Room::new(cells, 0.2, solid.collect());
        let hides = |eye: Vec3, at: Vec3| {
            let mut hidden = Hidden::default();
            hidden.look_from(&room, eye);
            hidden.hides(&room, &Piece { place: at, ..Piece::default() })
        };
        let (hold, deck) = (Vec3::new(1.5, 0.8, 1.5), Vec3::new(1.5, 3.6, 1.5));
        let (lies_far, lies_at_the_hatch) = (Vec3::new(3.3, 2.3, 3.3), Vec3::new(1.1, 2.3, 0.5));
        assert!(hides(hold, lies_far), "on deck, from below");
        assert!(!hides(hold, lies_at_the_hatch), "at the hatch, from below");
        assert!(!hides(hold, Vec3::new(3.3, 0.1, 3.3)), "in the hold, from there");
        assert!(!hides(deck, lies_far) && !hides(deck, lies_at_the_hatch), "on deck, from there");
        assert!(hides(deck, Vec3::new(3.3, 0.5, 3.3)), "in the hold, from the deck");
    }
}
