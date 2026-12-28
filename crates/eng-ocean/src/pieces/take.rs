//! Each piece takes its new speed from the cells around it, and moves.

use super::{BESIDE, Form, GAIN, OUT, Push, ROOM, SPEED, TOUCHED, Tank, WALL, give::Among, least, most};
use eng_core::{DVec3, Vec3, Vec4, WATER_DENSITY};

/// A piece is taken for part of the water around it if its cell is at least this full.
const JOINED: f32 = 0.7;
/// Water that is thrown about harder than this gets white, m/s², and by how much for each m/s.
const ROUGH: f32 = 21.0;
const WHITENS: f32 = 0.25;
/// What part of its air a piece loses in a second.
const CLEARS: f32 = 0.5;
/// How far crowded pieces move at most in a step, in cells.
const APART: f32 = 0.4;
/// Pieces stay this far from walls, metres, and go at most so many cells at once.
const OFF: f32 = 1e-3;
const STRIDE: f32 = 0.45;
/// Millilitres that stick to each square metre of wall, and how many of them at one touch.
const STICKS: f32 = 200.0;
const TOUCH: u32 = 1;
/// Steps after which a wet wall has dried by one millilitre.
const DRIES: usize = 450;

impl Tank {
    pub(super) fn take(&mut self, dt: f32) {
        let (cell, strides) = (self.settings.cell, self.cells.strides());
        let [_, row, layer] = strides;
        let pairs = [0, row, layer, layer + row];
        let per_metre = 1.0 / cell;
        let lively = self.settings.lively;
        let corner = self.cells.corner;
        let sticks = (STICKS * cell * cell) as u16;
        let (nodes, changes, flags) = (&self.nodes[..], &self.changes[..], &self.flags[..]);
        let (mut force, mut turn) = (DVec3::ZERO, DVec3::ZERO);
        let (mut gone, mut stuck) = (0, 0);
        let (steps, mut seen) = (self.steps, 0);
        self.left.clear();
        let left = &mut self.left;
        let (wets, slots_left) = (&mut self.wet, &mut self.slots_left);
        self.pieces.retain_mut(|piece| {
            let among = Among::new(piece.place, per_metre, strides);
            let (mut shared, mut gain, mut room) = ([0.0; 3], [0.0; 3], [0.0; 3]);
            // It takes long and changes slowly, so half of the pieces look at a time. In long runs, which a
            // processor guesses right.
            let looks = ((seen / 1024) ^ steps) & 1 == 0;
            seen += 1;
            let mut stretch = [[0.0; 3]; 3];
            let beside = flags[among.cell] & BESIDE > 0;
            let deep = looks && super::deep(nodes, flags, strides, among.cell);
            let shut = |face: usize, lane: usize| (flags[face] | flags[face - strides[lane]]) & WALL > 0;
            for lane in 0..3 {
                let (x, others) = among.shares(lane);
                let low = among.low + among.up[lane];
                let mut sum = Vec4::ZERO;
                // Its own two faces across this axis.
                let own = if beside { [0, strides[lane]].map(|up| shut(among.cell + up, lane)) } else { [true; 2] };
                for (n, (pair, other)) in pairs.into_iter().zip(others).enumerate() {
                    let mut x = x;
                    if own != [true; 2] {
                        // What goes through a hole isn't held up by the wall around it.
                        for side in 0..2 {
                            let along = [side, n & 1, n >> 1][lane];
                            if !own[along] && shut(low + pair + side, lane) {
                                x[side] = 0.0;
                            }
                        }
                    }
                    let [a, b] = &changes[low + pair..low + pair + 2] else { unreachable!() };
                    sum += a.faces[lane] * (other * x[0]) + b.faces[lane] * (other * x[1]);
                }
                room[lane] = sum[ROOM];
                if looks && !deep {
                    let near = |corner: usize| changes[low + pairs[corner >> 1] + (corner & 1)].faces[lane];
                    let near: [Vec4; 8] = std::array::from_fn(near);
                    for axis in 0..3 {
                        // The four pairs of corners along this axis, and how near the piece is to each.
                        let [side, up] = [(axis + 1) % 3, (axis + 2) % 3];
                        let [first, second] =
                            [side, up].map(|of| if of == lane { among.faces[of] } else { among.middles[of] });
                        for n in 0..4 {
                            let corner = ((n & 1) << side) | ((n >> 1) << up);
                            let (a, b) = (near[corner], near[corner | (1 << axis)]);
                            let both = a[TOUCHED] * b[TOUCHED];
                            stretch[axis][lane] += both * first[n & 1] * second[n >> 1] * (b[SPEED] - a[SPEED]);
                        }
                    }
                }
                if sum[TOUCHED] > 1e-6 {
                    shared[lane] = sum[SPEED] / sum[TOUCHED];
                    gain[lane] = sum[GAIN] / sum[TOUCHED];
                }
            }
            let [shared, gain, room] = [shared, gain, room].map(Vec3::from_array);
            let node = &nodes[among.cell];
            let joined = most(least(node.fill / JOINED, 1.0), node.rests);
            let own = 1.0 - (1.0 - lively) * joined;
            let before = piece.speed;
            let speed = (before + gain) * own + shared * (1.0 - own);
            let room = room.to_array().map(|room| least(most(room, -APART), APART) * cell / dt);
            let moves = speed + (shared - speed) * joined + Vec3::from_array(room);
            piece.speed = speed;
            piece.rests = joined;
            for (old, new) in piece.stretch.iter_mut().zip(stretch).filter(|_| looks) {
                let new = Vec3::from_array(new) * per_metre;
                *old = if deep { Vec3::ZERO } else { *old + (new - *old) * joined };
            }
            let rough = (speed - before).length();
            let air = least(piece.air + most(rough - ROUGH * dt, 0.0) * WHITENS, 1.0);
            piece.air = air * (1.0 - CLEARS * dt);

            let walls = travel(piece, moves, dt, cell, strides, flags);
            let changed = f64::from(piece.amount) * (piece.speed - before).as_dvec3();
            force -= changed;
            turn -= (piece.place + corner).as_dvec3().cross(changed);

            let at = (piece.place * per_metre).to_array();
            let here = at[0] as usize + row * (at[1] as usize) + layer * (at[2] as usize);
            if walls > 0 && wets[here] < sticks * walls {
                let much = piece.amount.min(TOUCH);
                wets[here] += much as u16;
                piece.amount -= much;
                stuck += u64::from(much);
            }
            if flags[here] & OUT > 0 {
                gone += u64::from(piece.amount);
                left.push(*piece);
                slots_left.push(piece.slot);
                return false;
            }
            if piece.amount == 0 {
                slots_left.push(piece.slot);
            }
            piece.amount > 0
        });
        self.book.shift(gone, Form::Pieces, Form::Sea);
        self.book.shift(stuck, Form::Pieces, Form::Wet);
        // Each cell has its turn.
        let mut dried = 0;
        for wet in wets.iter_mut().skip(self.steps as usize % DRIES).step_by(DRIES).filter(|wet| **wet > 0) {
            *wet -= 1;
            dried += 1;
        }
        self.book.shift(dried, Form::Wet, Form::Gone);
        // From millilitres times m/s in a step to newtons.
        let scale = WATER_DENSITY * 1e-6 / f64::from(dt);
        self.push = Push { force: force * scale, turn: turn * scale };
    }
}

/// Moves a piece until walls stop it, one axis after the other. Returns how many walls it touched.
#[inline(always)]
fn travel(piece: &mut super::Piece, moves: Vec3, dt: f32, cell: f32, strides: [usize; 3], flags: &[u8]) -> u16 {
    let per_metre = 1.0 / cell;
    let mut moves = moves.to_array();
    let mut place = piece.place.to_array();
    let mut at = place.map(|x| (x * per_metre) as usize);
    let ahead: [usize; 3] = std::array::from_fn(|axis| ((place[axis] + moves[axis] * dt) * per_metre) as usize);
    if at == ahead && moves.iter().zip(place).all(|(moves, x)| x + moves * dt > 0.0) {
        for axis in 0..3 {
            place[axis] += moves[axis] * dt;
        }
        piece.place = Vec3::from_array(place);
        return 0;
    }
    let mut speed = piece.speed.to_array();
    let mut walls = 0;
    let fastest = most(most(moves[0].abs(), moves[1].abs()), moves[2].abs());
    let count = ((fastest * dt / (STRIDE * cell)) as u32 + 1).min(1000);
    let short = dt / count as f32;
    'way: for _ in 0..count {
        for axis in 0..3 {
            let next = place[axis] + moves[axis] * short;
            let there = (next * per_metre) as usize;
            if there == at[axis] {
                place[axis] = next;
                continue;
            }
            let was = std::mem::replace(&mut at[axis], there);
            let flag = flags[at[0] + strides[1] * at[1] + strides[2] * at[2]];
            if flag & WALL == 0 {
                place[axis] = next;
                if flag & OUT > 0 {
                    break 'way;
                }
                continue;
            }
            at[axis] = was;
            let edge = if moves[axis] > 0.0 { (was + 1) as f32 * cell - OFF } else { was as f32 * cell + OFF };
            // Rounding must not carry it over.
            if (edge * per_metre) as usize == was {
                place[axis] = edge;
            }
            if speed[axis] * moves[axis] > 0.0 {
                speed[axis] = 0.0;
            }
            moves[axis] = 0.0;
            walls += 1;
        }
    }
    piece.place = Vec3::from_array(place);
    piece.speed = Vec3::from_array(speed);
    walls
}
