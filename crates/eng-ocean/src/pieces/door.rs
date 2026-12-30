//! Water that stands outside: it holds back what is inside, and comes in where it stands higher.

use super::{Put, Tank, least, most};
use eng_core::{GRAVITY, Vec3};
use serde::{Deserialize, Serialize};

/// What part of an opening a stream fills that the height outside drives through it. 0.6 for sharp edges.
const NARROWS: f32 = 0.6;
/// A cell fuller than this takes no more.
const CROWDED: f32 = 1.2;

/// The face between a free cell and one beyond the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Door {
    /// The numbers of the two cells.
    pub inside: usize,
    pub outside: usize,
    /// The axis across it, and whether the way out is towards its high end.
    pub axis: usize,
    pub high: bool,
}

/// Water outside of a [`Door`], as seen from the box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outside {
    /// How far its surface is above the middle of the cell outside, straight up, metres. Less than 0 if it is below.
    pub above: f32,
    pub speed: Vec3,
    /// How white it is, 0 to 1.
    pub air: f32,
}

impl Tank {
    /// Every way out of the box, always in the same order.
    pub fn doors(&self) -> &[Door] {
        &self.doors
    }

    /// The middle of a cell, inside or outside, in the box's space.
    pub fn middle(&self, cell: usize) -> Vec3 {
        let [across, high, _] = self.cells.count;
        let at = [cell % across, cell / across % high, cell / (across * high)];
        self.cells.corner + (Vec3::from_array(at.map(|at| at as f32)) + 0.5) * self.settings.cell
    }

    /// Tells what stands outside of the door with this number during the next step, which has to follow and take `dt`
    /// seconds. Doors that nobody speaks of are dry outside. Returns how many millilitres came in.
    pub fn stand(&mut self, door: usize, outside: &Outside, dt: f32) -> u32 {
        let size = self.settings.cell;
        let Door { inside, outside: beyond, axis, high } = self.doors[door];
        // Everything in cells.
        let above = outside.above / size;
        let part = least(above + 0.5, 1.0);
        if part <= 0.0 || part.is_nan() {
            return 0;
        }
        // Like water inside that stands as high.
        let weighs = GRAVITY as f32 * size;
        let presses = most(least(above, (above - 0.3) * 2.5), 0.0) * weighs;
        if self.outside[beyond] == [0.0; 2] {
            self.stood.push(beyond as u32);
        }
        self.outside[beyond] = [presses, part * weighs];

        let fill = self.nodes[inside].fill;
        if fill > CROWDED {
            return 0;
        }
        let stands = self.above(inside) - 0.5;
        let drop = above - most(stands, 0.5 * part - 0.5);
        let falls = (2.0 * weighs * most(drop, 0.0)).sqrt();
        let out = if high { Vec3::AXES[axis] } else { -Vec3::AXES[axis] };
        let runs = most(-out.dot(outside.speed), 0.0);
        let much = most(NARROWS * falls, runs * (1.0 - least(fill, 1.0)));
        let owed = &mut self.owed[door];
        *owed += size * size * part * much * dt * 1e6;
        let piece = self.settings.piece;
        let count = (*owed / piece as f32) as u32;
        if count == 0 {
            return 0;
        }
        *owed -= (count * piece) as f32;
        // Just inside, and as high as it stands.
        let mut place = self.middle(inside) + out * (0.4 * size);
        let mut half = Vec3::splat(0.49 * size);
        half[axis] = 0.05 * size;
        let (down, low) = self.down;
        if down != axis {
            half[down] *= part;
            place[down] += 0.5 * (1.0 - part) * size * if low { -1.0 } else { 1.0 };
        }
        let speed = outside.speed - out * (most(falls, runs) - runs + most(out.dot(outside.speed), 0.0));
        self.put(&Put { place, half, speed, amount: count * piece, air: outside.air, over: 0.0 })
    }

    /// How much water stands in this cell and right above it, in cells.
    fn above(&self, cell: usize) -> f32 {
        let (axis, low) = self.down;
        let stride = self.cells.strides()[axis];
        let next = |i: &usize| if low { Some(i + stride) } else { i.checked_sub(stride) };
        let fills = std::iter::successors(Some(cell), next).map_while(|i| self.nodes.get(i)).map(|node| node.fill);
        fills.take_while(|fill| *fill > super::THIN).map(|fill| least(fill, 1.0)).sum()
    }

    /// What stands outside pushes back like the cells of a [`super::press::Row`]. Before pressure is worked out.
    pub(super) fn lean(&mut self) {
        let strides = self.cells.strides();
        self.leans.clear();
        for beyond in self.stood.iter().map(|cell| *cell as usize) {
            let presses = self.outside[beyond][0];
            for (axis, stride) in strides.into_iter().enumerate() {
                // Towards the high end from here, and towards the low one.
                for (side, near) in [(0, beyond + stride), (1, beyond.wrapping_sub(stride))] {
                    let row = self.slots.get(near).map_or(0, |row| *row as usize);
                    if row == 0 || presses == 0.0 {
                        continue;
                    }
                    let push = presses * self.rows[row].ease(axis, side);
                    self.rows[row].needs += push;
                    let (face, push) = if side == 0 { (near, push) } else { (beyond, -push) };
                    self.leans.push((face as u32, axis as u32, push));
                }
            }
        }
    }

    /// Nothing stands outside any more, until someone says so again.
    pub(super) fn clear_outside(&mut self) {
        for cell in self.stood.drain(..) {
            self.outside[cell as usize] = [0.0; 2];
            self.changes[cell as usize].weight = 0.0;
        }
    }
}
