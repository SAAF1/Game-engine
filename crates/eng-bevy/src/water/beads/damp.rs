//! Which spots of an object the loose water has wetted. Only for the eye: the water in the simulation doesn't know of it.
//!
//! Wet is what water touches or stands in now, and what sticks to the walls by the simulation's own count. It runs down
//! upright walls and dries.

use super::{field::Room, hand::Wave};
use crate::surface::{News, Shown, Soaked, dry};
use bevy::{math::UVec3, prelude::*};
use std::sync::Arc;

/// Steps between two looks at it.
const EACH: u32 = 3;
/// Millilitres on the walls of a cell that make them as wet as they get from a touch, and how wet that is.
const FILM: f32 = 4.0;
const TOUCHED: f32 = 0.75;
/// A cell this full wets all that stands in it.
const FULL: f32 = 0.12;
/// Seconds in which water gets into dry wood, in which the wettest spot dries, and in which it has run down a cell.
const WETS: f32 = 0.15;
const DRIES: f32 = 75.0;
const RUNS: f32 = 0.7;
/// What runs down leaves this part of itself behind in each cell, and drier spots don't run.
const LEAVES: f32 = 0.05;
const STAYS: f32 = 0.45;

#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Wall,
    /// Right beside a wall, also over a corner.
    Beside,
    Air,
}

/// Of one object.
pub struct Damp {
    room: Arc<super::hand::Held>,
    spots: Vec<Spot>,
    /// 0 to 1.
    wet: Vec<f32>,
    /// The cells that are.
    all: Vec<u32>,
    /// What the card has had so far lies between these.
    low: UVec3,
    high: UVec3,
    steps: u32,
    news: Option<Arc<News>>,
    count: u32,
    picture: Option<Handle<Image>>,
}

fn spots(room: &Room) -> Vec<Spot> {
    let mut spots = vec![Spot::Air; room.solid.len()];
    for i in (0..spots.len()).filter(|i| room.solid[*i]) {
        spots[i] = Spot::Wall;
        around(room.cells, i, |near| {
            if !room.solid[near] {
                spots[near] = Spot::Beside;
            }
        });
    }
    spots
}

/// The cells around this one that there are, itself too.
fn around(cells: UVec3, index: usize, mut each: impl FnMut(usize)) {
    let [nx, ny, nz] = cells.to_array().map(|n| n as usize);
    let (x, y, z) = (index % nx, index / nx % ny, index / (nx * ny));
    for z in z.saturating_sub(1)..(z + 2).min(nz) {
        for y in y.saturating_sub(1)..(y + 2).min(ny) {
            for x in x.saturating_sub(1)..(x + 2).min(nx) {
                each(x + nx * (y + ny * z));
            }
        }
    }
}

impl Damp {
    pub fn new(held: Arc<super::hand::Held>) -> Self {
        let count = held.room.solid.len();
        Self {
            spots: spots(&held.room),
            wet: vec![0.0; count],
            all: Vec::new(),
            low: held.room.cells,
            high: UVec3::ZERO,
            steps: 0,
            news: None,
            count: 0,
            picture: None,
            room: held,
        }
    }

    pub fn of(&self, held: &Arc<super::hand::Held>) -> bool {
        Arc::ptr_eq(&self.room, held)
    }

    /// Goes on by one step, or begins anew with this one.
    pub fn take(&mut self, wave: &Wave, fresh: bool) {
        if fresh {
            self.all.drain(..).for_each(|cell| self.wet[cell as usize] = 0.0);
        }
        self.steps += 1;
        // Only some steps come with what sticks to the walls.
        let Some(sticks) = &wave.sticks else { return };
        let passed = EACH as f32 * wave.moment.seconds;
        let row = self.room.room.cells.x as usize;
        let mut kept = Vec::with_capacity(self.all.len());
        for cell in std::mem::take(&mut self.all) {
            let i = cell as usize;
            self.wet[i] = (self.wet[i] - passed / DRIES).max(0.0);
            if self.wet[i] > 0.0 {
                kept.push(cell);
            }
        }
        self.all = kept;
        let soaks = if fresh { 1.0 } else { (passed / WETS).min(1.0) };
        for (cell, amount) in sticks {
            self.soak(*cell as usize, (f32::from(*amount) / FILM).min(1.0) * TOUCHED, soaks);
        }
        for (cell, water) in wave.moment.waters.iter().filter(|(_, water)| water.full > FULL) {
            self.soak(*cell as usize, (water.full * 4.0).min(1.0), soaks);
        }
        // From the ones that were wet before, so it goes one cell at a time.
        for i in 0..self.all.len() {
            let from = self.all[i] as usize;
            let Some(to) = from.checked_sub(row) else { continue };
            if self.wet[from] > STAYS && [from, to].iter().all(|cell| self.spots[*cell] == Spot::Beside) {
                self.soak(to, self.wet[from] - LEAVES, passed / RUNS);
            }
        }
        self.tell();
    }

    /// Never drier.
    fn soak(&mut self, cell: usize, target: f32, most: f32) {
        let wet = &mut self.wet[cell];
        if target <= *wet || self.spots[cell] == Spot::Wall {
            return;
        }
        if *wet == 0.0 {
            self.all.push(cell as u32);
        }
        *wet = target.min(*wet + most);
    }

    /// Walls get what lies beside them, and so does the air above: a surface is somewhere between the middles of two
    /// cells, and the card mixes them.
    fn tell(&mut self) {
        let cells = self.room.room.cells;
        let at = |i: u32| UVec3::new(i % cells.x, i / cells.x % cells.y, i / (cells.x * cells.y));
        for cell in &self.all {
            self.low = self.low.min(at(*cell).saturating_sub(UVec3::ONE));
            self.high = self.high.max((at(*cell) + 2).min(cells));
        }
        if self.high == UVec3::ZERO {
            return;
        }
        let size = self.high - self.low;
        let mut wet = vec![0u8; size.element_product() as usize];
        for cell in &self.all {
            let own = (self.wet[*cell as usize] * 255.0) as u8;
            around(cells, *cell as usize, |near| {
                if near == *cell as usize || self.spots[near] != Spot::Beside {
                    let at = at(near as u32) - self.low;
                    let to = &mut wet[(at.x + size.x * (at.y + size.y * at.z)) as usize];
                    *to = own.max(*to);
                }
            });
        }
        self.news = Some(Arc::new(News { low: self.low, size, wet }));
        self.count += 1;
    }

    /// `into` is from where Bevy has things to metres in the box.
    pub fn show(&mut self, into: Mat4, images: &mut Assets<Image>) -> Soaked {
        let Some(news) = &self.news else { return Soaked::default() };
        let Room { cells, cell, .. } = self.room.room;
        let picture = self.picture.get_or_insert_with(|| images.add(dry(cells))).clone();
        let into = Mat4::from_scale(1.0 / (cells.as_vec3() * cell)) * into;
        Soaked { shown: Some(Shown { picture, into, news: news.clone(), count: self.count }) }
    }
}

/// What sticks to the walls around each cell, millilitres, for the steps that [`Damp`] looks at.
pub fn sticks(wet: &[u16], time: f64) -> Option<Vec<(u32, u16)>> {
    let turn = (time / eng_core::DT).round() as i64 % i64::from(EACH) == 0;
    turn.then(|| wet.iter().enumerate().filter(|(_, wet)| **wet > 0).map(|(i, wet)| (i as u32, *wet)).collect())
}

#[cfg(test)]
mod tests {
    use super::super::{Moment, hand::Held};
    use super::*;
    use eng_ocean::pieces::Water;

    #[test]
    fn water_wets_a_wall_runs_down_it_and_dries() {
        let cells = UVec3::new(5, 8, 5);
        let index = |x: u32, y: u32| (x + cells.x * (y + cells.y * 2)) as usize;
        // A floor, and a wall at one side.
        let solid = (0..200).map(|i| i / 5 % 8 == 0 || i % 5 == 0).collect();
        let held =
            Arc::new(Held { name: "a box".into(), room: Room::new(cells, 0.2, solid), corner: Vec3::ZERO, slots: 1 });
        let mut damp = Damp::new(held.clone());
        let mut step = |waters: Vec<(u32, Water)>, sticks| {
            let moment = Moment { pieces: vec![], waters, pull: Vec3::NEG_Y, seconds: 1.0 / 60.0 };
            damp.take(
                &Wave { held: held.clone(), moment, sticks: Some(sticks), wind: Vec3::ZERO, rises: Vec::new() },
                false,
            );
            [index(1, 6), index(1, 5), index(1, 1), index(3, 6), index(3, 5)].map(|cell| damp.wet[cell])
        };
        let water = Water { full: 0.5, ..Default::default() };
        let mut now = [0.0; 5];
        for _ in 0..5 {
            now = step(vec![(index(1, 6) as u32, water), (index(3, 6) as u32, water)], vec![(index(1, 1) as u32, 2)]);
        }
        assert!(now[0] > 0.95 && now[1] > 0.2 && now[1] < 0.5, "{now:?}");
        assert!((now[2] - 0.5 * TOUCHED).abs() < 0.02 && now[3] > 0.95 && now[4] == 0.0, "{now:?}");
        for _ in 0..200 {
            now = step(vec![], vec![]);
        }
        assert!(now[1] > 0.7 && now[2] > 0.4 && now[4] == 0.0, "{now:?}");
        for _ in 0..2000 {
            now = step(vec![], vec![]);
        }
        assert_eq!(now, [0.0; 5]);
    }
}
