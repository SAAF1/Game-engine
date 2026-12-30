//! What is in every cell, kept from step to step, so that only what changed has to be looked at. A hull has hundreds of
//! thousands of cells and water in few of them.

use super::Moment;
use bevy::math::{IVec3, UVec3};
use eng_ocean::pieces::{Kind, Piece, Tank, Water};

/// Beads look this many cells beyond the water.
const BEYOND: u32 = 3;
/// A floor not more than this many cells wide is an edge if it falls off by more than as many on one side and at all on
/// the other: the top of a rail, or the rim of a hatch. So is a strip of one cell between a wall and a deep drop: cells
/// round up, there is hardly any floor to see.
const NARROW: i32 = 2;
/// So many cells above it water goes over the edge.
const OVER: u32 = 4;

/// Cells and what in them is wall. In the space of the pieces, whose zero is the low corner.
#[derive(Clone, Debug)]
pub struct Room {
    pub cells: UVec3,
    pub cell: f32,
    /// x fastest and z slowest.
    pub solid: Vec<bool>,
    /// Right above an edge. Water goes over it but can't lie there.
    edge: Vec<bool>,
}

impl Room {
    pub fn of(tank: &Tank) -> Self {
        let cells = UVec3::from_array(tank.cells().count.map(|count| count as u32));
        let solid = (0..tank.cells().len()).map(|cell| tank.kind(cell) == Kind::Wall).collect();
        Self::new(cells, tank.settings().cell, solid)
    }

    pub fn new(cells: UVec3, cell: f32, solid: Vec<bool>) -> Self {
        let mut room = Self { cells, cell, solid, edge: Vec::new() };
        let mut edge = vec![false; room.solid.len()];
        for i in (0..room.solid.len()).filter(|i| room.is_edge(room.at(*i))) {
            let at = room.at(i);
            for y in at.y..(at.y + OVER).min(cells.y) {
                let above = room.index(at.with_y(y));
                if room.solid[above] {
                    break;
                }
                edge[above] = true;
            }
        }
        room.edge = edge;
        room
    }

    fn at(&self, index: usize) -> UVec3 {
        let (index, cells) = (index as u32, self.cells);
        UVec3::new(index % cells.x, index / cells.x % cells.y, index / (cells.x * cells.y))
    }

    /// Is this free cell the first above a narrow floor?
    fn is_edge(&self, at: UVec3) -> bool {
        let at = at.as_ivec3();
        let solid = |at: IVec3| {
            // Nothing is known outside, so nothing falls off there.
            let inside = at.cmpge(IVec3::ZERO).all() && at.cmplt(self.cells.as_ivec3()).all();
            !inside || self.solid[self.index(at.as_uvec3())]
        };
        // How many cells to the side it drops, if nothing stands before that, and whether it is deep there.
        let drop = |side: IVec3| {
            let next = (1..=NARROW).find(|i| solid(at + side * *i) || !solid(at + side * *i - IVec3::Y))?;
            let free = (0..=NARROW).take_while(|down| !solid(at + side * next - IVec3::Y * *down)).count() as i32;
            (free > 1).then_some((next, free > NARROW))
        };
        let narrow = |side: IVec3| {
            let sides = drop(side).zip(drop(-side));
            let ledge = |side: IVec3| drop(side) == Some((1, true)) && solid(at - side);
            sides.is_some_and(|((one, deep), (other, too))| (deep || too) && one + other <= NARROW + 1)
                || ledge(side)
                || ledge(-side)
        };
        !solid(at) && solid(at - IVec3::Y) && (narrow(IVec3::X) || narrow(IVec3::Z))
    }

    /// How surely water lies in a cell, given how surely it rests there.
    pub fn lies(&self, cell: usize, rests: f32) -> f32 {
        if self.edge[cell] { 0.0 } else { rests }
    }

    pub fn index(&self, at: UVec3) -> usize {
        (at.x + self.cells.x * (at.y + self.cells.y * at.z)) as usize
    }
}

/// Cells from the first to before the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub low: UVec3,
    pub high: UVec3,
}

impl Part {
    const NONE: Self = Self { low: UVec3::MAX, high: UVec3::ZERO };

    pub fn is_empty(&self) -> bool {
        self.low.cmpge(self.high).any()
    }

    fn with(self, other: Self) -> Self {
        Self { low: self.low.min(other.low), high: self.high.max(other.high) }
    }
}

pub struct Field {
    pub room: Room,
    pub waters: Vec<Water>,
    filled: Vec<u32>,
    /// Where water is now, with some room around it.
    now: Part,
    /// That, and where it was before.
    pub changed: Part,
    /// Water that still runs together has no level.
    pub only_at_rest: bool,
}

impl Field {
    pub fn new(room: Room) -> Self {
        let waters = vec![Water::default(); room.solid.len()];
        Self { room, waters, filled: Vec::new(), now: Part::NONE, changed: Part::NONE, only_at_rest: true }
    }

    pub fn take(&mut self, moment: &Moment) {
        self.filled.drain(..).for_each(|cell| self.waters[cell as usize] = Water::default());
        let mut now = Part::NONE;
        let cells = self.room.cells;
        for (cell, water) in &moment.waters {
            let rests = self.room.lies(*cell as usize, water.rests);
            self.waters[*cell as usize] = Water { rests, ..*water };
            self.filled.push(*cell);
            if water.full > 0.0 {
                let at = self.room.at(*cell as usize);
                now = now.with(Part { low: at, high: at + 1 });
            }
        }
        if !now.is_empty() {
            now = Part { low: now.low.saturating_sub(UVec3::splat(BEYOND)), high: (now.high + BEYOND).min(cells) };
        }
        self.changed = self.now.with(now);
        self.now = now;
    }

    pub fn cell_of(&self, piece: &Piece) -> usize {
        self.room.index((piece.place / self.room.cell).as_uvec3())
    }

    pub fn lies(&self, piece: &Piece) -> f32 {
        self.room.lies(self.cell_of(piece), piece.rests)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Vec3;

    #[test]
    fn what_was_there_goes_when_it_is_gone() {
        let room = Room::new(UVec3::new(20, 10, 30), 0.2, vec![false; 6000]);
        let mut field = Field::new(room);
        let at = |cell: Option<UVec3>| {
            let full = Water { full: 0.5, ..Water::default() };
            let waters = cell.map(|at| (at.x + 20 * (at.y + 10 * at.z), full)).into_iter().collect();
            Moment { pieces: vec![], waters, pull: Vec3::ZERO, seconds: 0.1 }
        };
        field.take(&at(Some(UVec3::new(10, 1, 10))));
        assert_eq!(field.changed, Part { low: UVec3::new(7, 0, 7), high: UVec3::new(14, 5, 14) });
        field.take(&at(Some(UVec3::new(10, 1, 20))));
        assert_eq!(field.changed, Part { low: UVec3::new(7, 0, 7), high: UVec3::new(14, 5, 24) }, "the old place too");
        assert_eq!(field.waters.iter().filter(|water| water.full > 0.0).count(), 1);
        field.take(&at(None));
        assert_eq!(field.changed, Part { low: UVec3::new(7, 0, 17), high: UVec3::new(14, 5, 24) });
        field.take(&at(None));
        assert!(field.changed.is_empty());
    }

    #[test]
    fn water_goes_over_a_wall_but_lies_on_a_floor() {
        let cells = UVec3::new(12, 10, 8);
        // A floor, a wall two cells thick and four high on it, and a step along one side.
        let solid = |at: UVec3| at.y == 0 || ((5..7).contains(&at.x) && at.y < 5) || (at.x >= 10 && at.y < 2);
        let all = (0..8).flat_map(|z| (0..10).flat_map(move |y| (0..12).map(move |x| UVec3::new(x, y, z))));
        let room = Room::new(cells, 0.2, all.map(solid).collect());
        let lies = |x, y| room.lies(room.index(UVec3::new(x, y, 4)), 1.0);
        assert_eq!([5, 6].map(|x| lies(x, 5)), [0.0; 2], "on the wall");
        assert_eq!([lies(5, 8), lies(5, 9)], [0.0, 1.0], "above it");
        assert_eq!([2, 4, 7, 9].map(|x| lies(x, 1)), [1.0; 4], "on the floor beside it");
        assert_eq!(lies(10, 2), 1.0, "on a step");
    }

    #[test]
    fn water_goes_over_the_rim_of_a_hatch() {
        // A deck open between 5 and 8, with rims one cell high. On one side a strip of deck is left inside the rim.
        let solid = |at: UVec3| {
            let deck = at.y == 4 && !(5..8).contains(&at.x);
            at.y == 0 || deck || (at.y == 5 && (at.x == 3 || at.x == 8))
        };
        let all = (0..8).flat_map(|z| (0..12).flat_map(move |y| (0..12).map(move |x| UVec3::new(x, y, z))));
        let room = Room::new(UVec3::new(12, 12, 8), 0.2, all.map(solid).collect());
        let lies = |x, y| room.lies(room.index(UVec3::new(x, y, 4)), 1.0);
        assert_eq!([lies(8, 6), lies(4, 5)], [0.0; 2], "on the rim, and on the strip inside it");
        assert_eq!([lies(1, 5), lies(2, 5), lies(9, 5), lies(6, 1)], [1.0; 4], "on deck and below");
    }
}
