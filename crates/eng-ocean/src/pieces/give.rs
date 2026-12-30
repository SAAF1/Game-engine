//! Each piece gives its water and its speed to the cells around it.

use super::{Change, Felt, GAIN, NEAR, Node, Tank, WALL};
use eng_core::Vec3;

/// Where a piece is among the cells.
pub(super) struct Among {
    /// Of the eight cells whose middles are around it, the lowest.
    pub low: usize,
    /// From there to the lowest of the eight faces around it, for the faces across each axis.
    pub up: [usize; 3],
    /// How much counts the lower and the upper of two faces along their own axis, and of two middles.
    pub faces: [[f32; 2]; 3],
    pub middles: [[f32; 2]; 3],
    /// The cell that it is in.
    pub cell: usize,
}

impl Among {
    #[inline(always)]
    pub fn new(place: Vec3, per_metre: f32, strides: [usize; 3]) -> Self {
        let at = (place * per_metre).to_array();
        let (mut low, mut cell, mut up, mut faces, mut middles) = (0, 0, [0; 3], [[0.0; 2]; 3], [[0.0; 2]; 3]);
        for axis in 0..3 {
            let face = at[axis] as u32;
            let past = at[axis] - face as f32;
            let half = at[axis] - 0.5;
            let middle = half as u32;
            let beyond = half - middle as f32;
            low += middle as usize * strides[axis];
            cell += face as usize * strides[axis];
            up[axis] = (face - middle) as usize * strides[axis];
            faces[axis] = [1.0 - past, past];
            middles[axis] = [1.0 - beyond, beyond];
        }
        Self { low, up, faces, middles, cell }
    }

    /// What the four pairs along x count, for the faces across `lane`, or for the middles if that is 3.
    #[inline(always)]
    pub fn shares(&self, lane: usize) -> ([f32; 2], [f32; 4]) {
        let of = |axis: usize| if axis == lane { self.faces[axis] } else { self.middles[axis] };
        let (y, z) = (of(1), of(2));
        (of(0), [y[0] * z[0], y[1] * z[0], y[0] * z[1], y[1] * z[1]])
    }
}

/// Less of a cell than this moves nothing.
const TRACE: f32 = 1e-7;

impl Tank {
    pub(super) fn give(&mut self, felt: &Felt, dt: f32) {
        for i in self.active.drain(..) {
            self.nodes[i as usize] = Node::default();
            self.changes[i as usize] = Change::default();
        }
        let (cell, strides) = (self.settings.cell, self.cells.strides());
        let [_, row, layer] = strides;
        let pairs = [0, row, layer, layer + row];
        let (per_metre, per_cell) = (1.0 / cell, 1e-6 / (cell * cell * cell));
        let [pull, turns, faster] = [felt.pull, felt.turns, felt.turns_faster].map(|of| of.as_vec3());
        let corner = self.cells.corner;
        let mut last = usize::MAX;
        for piece in &mut self.pieces {
            // Everything that isn't water pushing on water it feels by itself.
            let arm = piece.place + corner;
            let hurled = faster.cross(arm) + turns.cross(turns.cross(arm) + 2.0 * piece.speed);
            piece.speed += dt * (pull - hurled);

            let among = Among::new(piece.place, per_metre, strides);
            if among.cell != last {
                last = among.cell;
                for z in [0, layer, 2 * layer] {
                    for y in [0, row, 2 * row] {
                        mark(&mut self.marks, among.cell - 1 - row - layer + y + z);
                    }
                }
            }
            let amount = piece.amount as f32 * per_cell;
            let change = &mut self.changes[among.cell];
            change.water += amount;
            change.white += amount * piece.air;
            let speed = piece.speed.to_array();
            for (lane, speed) in speed.into_iter().enumerate() {
                let (x, others) = among.shares(lane);
                let low = among.low + among.up[lane];
                for (pair, other) in pairs.into_iter().zip(others) {
                    let [a, b] = &mut self.nodes[low + pair..low + pair + 2] else { unreachable!() };
                    let share = other * amount;
                    let [first, second] = [share * x[0], share * x[1]];
                    a.mass[lane] += first;
                    a.speed[lane] += first * speed;
                    b.mass[lane] += second;
                    b.speed[lane] += second * speed;
                }
            }
            let (x, mut others) = among.shares(3);
            let mut x = [x; 4];
            if self.flags[among.low] & NEAR > 0 {
                // None goes into walls, so the others get more.
                let mut sum = 0.0;
                for (n, pair) in pairs.into_iter().enumerate() {
                    for side in 0..2 {
                        if self.flags[among.low + pair + side] & WALL > 0 {
                            x[n][side] = 0.0;
                        }
                    }
                    sum += others[n] * (x[n][0] + x[n][1]);
                }
                others = others.map(|other| other / sum);
            }
            for ((pair, other), x) in pairs.into_iter().zip(others).zip(x) {
                let [a, b] = &mut self.nodes[among.low + pair..among.low + pair + 2] else { unreachable!() };
                a.fill += amount * other * x[0];
                b.fill += amount * other * x[1];
            }
        }
        for (word, marks) in self.marks.iter_mut().enumerate() {
            let mut bits = std::mem::take(marks);
            while bits > 0 {
                let i = word * 64 + bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let node = &mut self.nodes[i];
                if node.fill == 0.0 && node.mass == [0.0; 3] {
                    continue;
                }
                for lane in 0..3 {
                    if node.mass[lane] > TRACE {
                        node.speed[lane] /= node.mass[lane];
                    } else {
                        (node.speed[lane], node.mass[lane]) = (0.0, 0.0);
                    }
                }
                for lane in 0..3 {
                    self.changes[i].faces[lane][GAIN] = node.speed[lane];
                }
                self.active.push(i as u32);
            }
        }
    }
}

/// Three cells in a row from this one on.
#[inline(always)]
fn mark(marks: &mut [u64], from: usize) {
    let (word, bit) = (from / 64, from % 64);
    marks[word] |= 7 << bit;
    if bit > 61 {
        marks[word + 1] |= 7 >> (64 - bit);
    }
}
