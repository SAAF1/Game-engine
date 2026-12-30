//! Water that runs up the outside of the box and comes in over an edge. Until then it is drawn, but it weighs nothing and
//! the book counts it as sea.

use super::*;

/// Pieces that set out together, in the box's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climb {
    /// The middle of where they begin, and half its size.
    pub place: Vec3,
    pub half: Vec3,
    pub speed: Vec3,
    /// How much faster than that the fastest of them are. The others lie anywhere between.
    pub faster: Vec3,
    /// The height of the edge, and what they gain when they pass it.
    pub edge: f32,
    pub inward: Vec3,
    /// Millilitres.
    pub amount: u32,
    pub air: f32,
}

/// What a climbing piece still has to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Way {
    edge: f32,
    inward: Vec3,
    over: bool,
}

impl Tank {
    /// Lets water climb. What doesn't get in by its own speed falls back.
    pub fn climb(&mut self, climb: &Climb, dt: f32) {
        let count = climb.amount / self.settings.piece;
        for n in 0..count {
            if self.pieces.len() + self.climbing.len() >= self.settings.most
                || !(climb.speed + climb.faster).is_finite()
            {
                break;
            }
            let id = self.next;
            self.next = self.next.wrapping_add(1);
            let part = |k: u32| random(id.wrapping_mul(5).wrapping_add(k));
            let within = climb.half * Vec3::new(part(0), part(1), part(2)).map(|part| 2.0 * part - 1.0);
            let speed = climb.speed + climb.faster * part(4);
            let place = climb.place + within - speed * dt * part(3) - self.cells.corner;
            let amount = climb.amount / count + u32::from(n < climb.amount % count);
            let slot = self.slots_left.pop().expect("as many slots as pieces");
            let piece = Piece { place, speed, amount, air: climb.air, id, slot, ..Piece::default() };
            let edge = climb.edge - self.cells.corner.y;
            self.climbing.push(piece);
            self.ways.push(Way { edge, inward: climb.inward, over: false });
        }
    }

    /// Those that climb now, like [`Self::pieces`].
    pub fn climbing(&self) -> &[Piece] {
        &self.climbing
    }

    /// Those that came over an edge in the last step, as they came in. They are among [`Self::pieces`] now.
    pub fn climbed(&self) -> &[Piece] {
        &self.climbed
    }

    pub(super) fn rise(&mut self, felt: &Felt, dt: f32) {
        self.climbed.clear();
        for i in (0..self.climbing.len()).rev() {
            let (piece, way) = (&mut self.climbing[i], &mut self.ways[i]);
            piece.speed += felt.pull.as_vec3() * dt;
            piece.place += piece.speed * dt;
            if !way.over && piece.place.y > way.edge {
                way.over = true;
                piece.speed += way.inward;
            }
            let (piece, way) = (*piece, *way);
            let cell = self.cell(piece.place);
            let falls = piece.speed.y < 0.0 && piece.place.y < way.edge;
            let comes = way.over && cell.is_some_and(|cell| self.flags[cell] & (WALL | OUT) == 0);
            if !falls && cell.is_some() && !comes {
                continue;
            }
            self.climbing.swap_remove(i);
            self.ways.swap_remove(i);
            if comes && !falls {
                self.book.shift(piece.amount.into(), Form::Sea, Form::Pieces);
                self.pieces.push(piece);
                self.climbed.push(piece);
            } else {
                self.slots_left.push(piece.slot);
            }
        }
    }
}
