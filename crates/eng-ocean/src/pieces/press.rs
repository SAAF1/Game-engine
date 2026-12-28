//! The cells push on each other: by how deep they stand, and so that none gets fuller than full.

use super::{BLACK, Felt, GAIN, OUT, ROOM, THIN, Tank, WALL, least, most};
use eng_core::Vec4;

/// A cell that is at least this full can press on others.
const FULL: f32 = 0.25;
/// Water in a cell that is less full than this counts as this full when it is pushed.
const LIGHTEST: f32 = 0.3;
/// What a floor takes from water that runs over it: this part of its speed for each time its own depth that it runs.
/// An eighth of Darcy's factor, which is about 0.03 for planks.
const RUBS: f32 = 0.004;
/// How much of the last pressure is a good beginning, and by how much each round overshoots.
const KEEPS: f32 = 0.8;
const EAGER: f32 = 1.6;
/// How much of the room that is missing pieces get in a step, and the most, in parts of a cell's room.
const MAKES_ROOM: f32 = 0.5;
const MOST_ROOM: f32 = 0.6;

/// A cell that presses and its six neighbours: below and above it along x, y and z.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Row {
    /// Rows of the neighbours, 0 for those that don't press back.
    near: [u32; 6],
    /// How easily each is pushed away: 0 for walls.
    eases: [f32; 6],
    /// The pressure it needs if no neighbour presses, times the sum of the above, and one over that sum.
    pub(super) needs: f32,
    per_ease: f32,
    /// The same for room.
    wants: f32,
    cell: u32,
}

impl Row {
    pub(super) fn ease(&self, axis: usize, side: usize) -> f32 {
        self.eases[2 * axis + side]
    }
}

impl Tank {
    pub(super) fn press(&mut self, felt: &Felt, dt: f32) {
        self.rest(felt, dt);
        self.gather(dt);
        self.lean();
        self.solve();
        self.apply(dt);
    }

    /// What water that lies does by its own height. Without this a layer thinner than a cell would never run downhill.
    fn rest(&mut self, felt: &Felt, dt: f32) {
        let strides = self.cells.strides();
        let cell = self.settings.cell;
        let half = 0.5 * cell * eng_core::Vec3::from_array(self.cells.count.map(|count| count as f32));
        let pull = felt.at((self.cells.corner + half).as_dvec3()).as_vec3().to_array();
        // Down is the axis nearest to the pull.
        let mut down = 1;
        for axis in [0, 2] {
            if pull[axis].abs() > pull[down].abs() {
                down = axis;
            }
        }
        let (stride, falls) = (strides[down], pull[down] < 0.0);
        self.down = (down, falls);
        let Self { active, nodes, changes, flags, outside, stood, .. } = self;
        let mut lies = |i: usize| {
            let below = if falls { i.checked_sub(stride) } else { Some(i + stride).filter(|i| *i < flags.len()) };
            let Some(below) = below.filter(|_| flags[i] & WALL == 0) else { return };
            let under = &nodes[below];
            let rests = if flags[below] & WALL > 0 { 1.0 } else { (under.fill * under.rests - 0.5) * 2.5 };
            let rests = least(most(rests, 0.0), 1.0);
            nodes[i].rests = rests;
            changes[i].weight = pull[down].abs() * cell * least(nodes[i].fill, 1.0) * rests;
        };
        // From the bottom up.
        if falls {
            active.iter().for_each(|i| lies(*i as usize));
        } else {
            active.iter().rev().for_each(|i| lies(*i as usize));
        }
        for i in stood.iter().map(|i| *i as usize) {
            changes[i].weight = outside[i][1];
        }
        let faster = dt / cell;
        for i in active.iter().map(|i| *i as usize) {
            for axis in 0..3 {
                if nodes[i].mass[axis] <= 0.0 || i < strides[axis] {
                    continue;
                }
                let j = i - strides[axis];
                let walls = [flags[i], flags[j]].map(|flags| flags & WALL > 0);
                if walls[0] || walls[1] {
                    nodes[i].speed[axis] = 0.0;
                    if walls[0] && walls[1] {
                        nodes[i].mass[axis] = 0.0;
                    }
                    continue;
                }
                let less = changes[j].weight - changes[i].weight;
                if axis == down {
                    if nodes[i].fill > THIN && nodes[j].fill > THIN {
                        let upper = if falls { i } else { j };
                        nodes[i].speed[axis] += faster * less * nodes[upper].rests;
                    }
                    continue;
                }
                let speed = nodes[i].speed[axis] + faster * less;
                let below = if falls { i.checked_sub(stride) } else { Some(i + stride) };
                let floor = below.and_then(|below| flags.get(below)).is_some_and(|flags| flags & WALL > 0);
                let rubs = if floor {
                    let depth = most(0.5 * (nodes[i].fill + nodes[j].fill) * cell, 0.005);
                    1.0 + dt * RUBS * speed.abs() / depth
                } else {
                    1.0
                };
                nodes[i].speed[axis] = speed / rubs;
            }
        }
    }

    /// Lists the cells that could press.
    fn gather(&mut self, dt: f32) {
        let strides = self.cells.strides();
        let cell = self.settings.cell;
        for row in self.rows.drain(..).skip(1) {
            self.slots[row.cell as usize] = 0;
        }
        self.rows.push(Row::default());
        // Those of one colour have none of their own as neighbours, so a processor can work on several at once.
        for colour in [BLACK, 0] {
            for i in &self.active {
                let at = *i as usize;
                if self.flags[at] & (WALL | OUT | BLACK) == colour && self.nodes[at].fill >= FULL {
                    self.slots[at] = self.rows.len() as u32;
                    self.rows.push(Row { cell: *i, ..Row::default() });
                }
            }
        }
        self.press.clear();
        self.press.push(0.0);
        for row in &mut self.rows[1..] {
            let i = row.cell as usize;
            let fill = self.nodes[i].fill;
            let (mut eases, mut parts) = (0.0, 0.0);
            for axis in 0..3 {
                let sides = [i - strides[axis], i + strides[axis]];
                for (side, near) in sides.into_iter().enumerate() {
                    if self.flags[near] & WALL == 0 {
                        let ease = 1.0 / most(0.5 * (fill + self.nodes[near].fill), LIGHTEST);
                        row.near[2 * axis + side] = self.slots[near];
                        row.eases[2 * axis + side] = ease;
                        eases += ease;
                    }
                }
                parts += self.nodes[sides[1]].speed[axis] - self.nodes[i].speed[axis];
            }
            // How fast it may still fill up.
            let need = if fill < 1.0 { (1.0 - 1.0 / fill) / dt } else { 0.0 };
            row.needs = (need - parts / cell) * cell * cell / dt;
            row.per_ease = if eases > 0.0 { 1.0 / eases } else { 0.0 };
            row.wants = least(MAKES_ROOM * (fill - 1.0), MOST_ROOM);
            self.press.push(KEEPS * self.pressed[i]);
            self.pressed[i] = 0.0;
        }
    }

    fn solve(&mut self) {
        let rounds = self.settings.rounds;
        let (rows, press) = (&self.rows, &mut self.press[..]);
        for round in 0..rounds {
            let eager = if round + 3 < rounds { EAGER } else { 1.0 };
            let mut go = |n: usize| {
                let row = &rows[n];
                let sum = pushed(row, press);
                press[n] = most(press[n] + eager * ((row.needs + sum) * row.per_ease - press[n]), 0.0);
            };
            (1..rows.len()).for_each(&mut go);
        }
    }

    fn apply(&mut self, dt: f32) {
        let strides = self.cells.strides();
        let faster = dt / self.settings.cell;
        for (row, press) in self.rows.iter().zip(&self.press).skip(1) {
            let i = row.cell as usize;
            self.pressed[i] = *press;
            if *press > 0.0 {
                for axis in 0..3 {
                    // No piece looks at a face that none gave anything to.
                    for (at, ease) in [(i, -row.eases[2 * axis]), (i + strides[axis], row.eases[2 * axis + 1])] {
                        if self.nodes[at].mass[axis] > 0.0 {
                            self.nodes[at].speed[axis] += faster * press * ease;
                        }
                    }
                }
            }
        }
        for (face, axis, push) in &self.leans {
            let (face, axis) = (*face as usize, *axis as usize);
            if self.nodes[face].mass[axis] > 0.0 {
                self.nodes[face].speed[axis] += faster * push;
            }
        }
        // The same once more for room. It moves pieces without giving them speed.
        self.press.fill(0.0);
        let (rows, press) = (&self.rows, &mut self.press[..]);
        for _ in 0..self.settings.room_rounds {
            let mut go = |n: usize| {
                let row = &rows[n];
                let (mut sum, mut open) = (0.0, 0.0);
                for side in 0..6 {
                    sum += press[row.near[side] as usize];
                    open += if row.eases[side] > 0.0 { 1.0 } else { 0.0 };
                }
                if open > 0.0 && (row.wants + sum > 0.0 || press[n] > 0.0) {
                    press[n] = most(press[n] + EAGER * ((row.wants + sum) / open - press[n]), 0.0);
                }
            };
            (1..rows.len()).for_each(&mut go);
        }
        for (row, press) in self.rows.iter().zip(&self.press).skip(1) {
            if *press > 0.0 {
                let i = row.cell as usize;
                for axis in 0..3 {
                    for (side, at, room) in [(0, i, -*press), (1, i + strides[axis], *press)] {
                        if row.eases[2 * axis + side] > 0.0 && self.nodes[at].mass[axis] > 0.0 {
                            self.changes[at].faces[axis][ROOM] += room;
                        }
                    }
                }
            }
        }
        for i in self.active.iter().map(|i| *i as usize) {
            for axis in 0..3 {
                let (speed, touched) = (self.nodes[i].speed[axis], self.nodes[i].mass[axis] > 0.0);
                let face = &mut self.changes[i].faces[axis];
                *face = if touched {
                    Vec4::new(speed, speed - face[GAIN], face[ROOM], 1.0)
                } else {
                    Vec4::new(0.0, 0.0, face[ROOM], 0.0)
                };
            }
        }
    }
}

#[inline(always)]
fn pushed(row: &Row, press: &[f32]) -> f32 {
    let of = |side: usize| row.eases[side] * press[row.near[side] as usize];
    (of(0) + of(1)) + (of(2) + of(3)) + (of(4) + of(5))
}
