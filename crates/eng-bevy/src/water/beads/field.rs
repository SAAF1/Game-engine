//! What is in every cell, kept from step to step, so that only what changed has to be looked at. A hull has hundreds of
//! thousands of cells and water in few of them.

use super::Moment;
use bevy::math::UVec3;
use eng_ocean::pieces::{Kind, Tank, Water};

/// Beads look this many cells beyond the water.
const BEYOND: u32 = 3;

/// Cells and what in them is wall. In the space of the pieces, whose zero is the low corner.
#[derive(Clone, Debug)]
pub struct Room {
    pub cells: UVec3,
    pub cell: f32,
    /// x fastest and z slowest.
    pub solid: Vec<bool>,
}

impl Room {
    pub fn of(tank: &Tank) -> Self {
        let cells = UVec3::from_array(tank.cells().count.map(|count| count as u32));
        let solid = (0..tank.cells().len()).map(|cell| tank.kind(cell) == Kind::Wall).collect();
        Self { cells, cell: tank.settings().cell, solid }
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
}

impl Field {
    pub fn new(room: Room) -> Self {
        let waters = vec![Water::default(); room.solid.len()];
        Self { room, waters, filled: Vec::new(), now: Part::NONE, changed: Part::NONE }
    }

    pub fn take(&mut self, moment: &Moment) {
        self.filled.drain(..).for_each(|cell| self.waters[cell as usize] = Water::default());
        let mut now = Part::NONE;
        let cells = self.room.cells;
        for (cell, water) in &moment.waters {
            self.waters[*cell as usize] = *water;
            self.filled.push(*cell);
            if water.full > 0.0 {
                let at = UVec3::new(cell % cells.x, cell / cells.x % cells.y, cell / (cells.x * cells.y));
                now = now.with(Part { low: at, high: at + 1 });
            }
        }
        if !now.is_empty() {
            now = Part { low: now.low.saturating_sub(UVec3::splat(BEYOND)), high: (now.high + BEYOND).min(cells) };
        }
        self.changed = self.now.with(now);
        self.now = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Vec3;

    #[test]
    fn what_was_there_goes_when_it_is_gone() {
        let room = Room { cells: UVec3::new(20, 10, 30), cell: 0.2, solid: vec![false; 6000] };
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
}
