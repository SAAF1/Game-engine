//! Moves pieces in a slice of a rolling box until the real ones exist in `eng-ocean`, only to have something to draw. Taken
//! from the prototype in `docs/research/deep-water/prototype/`. It goes when they come.

use super::{Cells, Moment, Piece};
use bevy::math::{UVec3, Vec3};
use std::{array, f32::consts::TAU};

const G: f32 = 9.81;
/// Pushes are worked out on the faces of cells: these are the places of `u[a][i]`, in cells.
const FACES: [[f32; 3]; 3] = [[0.0, 0.5, 0.5], [0.5, 0.0, 0.5], [0.5, 0.5, 0.0]];
const ROUNDS: usize = 30;
const FLIP: f32 = 0.97;

/// From -0.5 to 0.5.
fn chance(x: u32) -> f32 {
    let x = x.wrapping_mul(0x9e37_79b9);
    let x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    let x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    ((x ^ (x >> 16)) >> 8) as f32 / 16_777_216.0 - 0.5
}

/// From one corner to the opposite one, metres.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub low: Vec3,
    pub high: Vec3,
}

const fn block(low: [f32; 3], high: [f32; 3]) -> Block {
    Block { low: Vec3::from_array(low), high: Vec3::from_array(high) }
}

pub const SIZE: Vec3 = Vec3::new(10.0, 5.6, 6.4);
/// Height of the upper floor.
pub const FLOOR: f32 = 2.0;
/// Its two sides.
pub const SIDES: [f32; 2] = [1.4, 8.4];
/// Two walls, the floor in four parts around a hole, the hole's rim, the lower floor, a post.
pub const BLOCKS: [Block; 12] = [
    block([1.2, 0.0, 0.0], [1.4, 2.8, 6.4]),
    block([8.4, 0.0, 0.0], [8.6, 2.8, 6.4]),
    block([1.4, 1.8, 0.0], [6.0, 2.0, 6.4]),
    block([7.0, 1.8, 0.0], [8.4, 2.0, 6.4]),
    block([6.0, 1.8, 0.0], [7.0, 2.0, 2.6]),
    block([6.0, 1.8, 3.6], [7.0, 2.0, 6.4]),
    block([5.8, 1.8, 2.4], [6.0, 2.2, 3.8]),
    block([7.0, 1.8, 2.4], [7.2, 2.2, 3.8]),
    block([6.0, 1.8, 2.4], [7.0, 2.2, 2.6]),
    block([6.0, 1.8, 3.6], [7.0, 2.2, 3.8]),
    block([0.0, 0.0, 0.0], [10.0, 0.4, 6.4]),
    block([4.0, 2.0, 1.6], [4.4, 5.6, 2.0]),
];
/// Small openings in the walls, at the upper floor.
const OPENINGS: [Block; 4] = [
    block([8.3, 2.0, 1.0], [8.7, 2.2, 1.4]),
    block([8.3, 2.0, 4.6], [8.7, 2.2, 5.0]),
    block([1.1, 2.0, 1.0], [1.5, 2.2, 1.4]),
    block([1.1, 2.0, 4.6], [1.5, 2.2, 5.0]),
];

#[derive(Clone, Copy)]
struct Parcel {
    x: [f32; 3],
    v: [f32; 3],
    air: f32,
    dense: f32,
    slot: u32,
    name: u32,
}

pub struct StandIn {
    n: [usize; 3],
    h: f32,
    pub solid: Vec<bool>,
    fill: Vec<f32>,
    /// What presses, and what moves crowded pieces apart.
    q: Vec<f32>,
    sq: Vec<f32>,
    /// What a cell's own water weighs on it, and how firmly that rests on something.
    ph: Vec<f32>,
    sup: Vec<f32>,
    sh: [Vec<f32>; 3],
    u: [Vec<f32>; 3],
    uo: [Vec<f32>; 3],
    m: [Vec<f32>; 3],
    act: Vec<usize>,
    mark: Vec<bool>,
    parcels: Vec<Parcel>,
    free: Vec<u32>,
    slots: u32,
    named: u32,
    k: u32,
    time: f32,
    /// Cubic metres in a piece.
    vol: f32,
}

impl StandIn {
    pub fn new(litres: f32) -> Self {
        let h = 0.2;
        let n = SIZE.to_array().map(|size| (size / h).round() as usize);
        let count = n[0] * n[1] * n[2];
        let zero = || vec![0.0; count];
        let inside =
            |blocks: &[Block], at: Vec3| blocks.iter().any(|b| at.cmpgt(b.low).all() && at.cmplt(b.high).all());
        let solid = (0..count)
            .map(|i| {
                let cell = [i % n[0], i / n[0] % n[1], i / (n[0] * n[1])];
                let at = Vec3::from_array(cell.map(|c| (c as f32 + 0.5) * h));
                (0..3).any(|a| cell[a] == 0 || cell[a] + 1 == n[a]) || inside(&BLOCKS, at) && !inside(&OPENINGS, at)
            })
            .collect();
        Self {
            n,
            h,
            solid,
            fill: zero(),
            q: zero(),
            sq: zero(),
            ph: zero(),
            sup: zero(),
            sh: array::from_fn(|_| zero()),
            u: array::from_fn(|_| zero()),
            uo: array::from_fn(|_| zero()),
            m: array::from_fn(|_| zero()),
            act: Vec::new(),
            mark: vec![false; count],
            parcels: Vec::new(),
            free: Vec::new(),
            slots: 0,
            named: 0,
            k: 1,
            time: 0.0,
            vol: litres / 1000.0,
        }
    }

    pub fn cells(&self) -> UVec3 {
        UVec3::from_array(self.n.map(|n| n as u32))
    }

    pub fn cell(&self) -> f32 {
        self.h
    }

    pub fn seconds(&self) -> f32 {
        self.time
    }

    fn strides(&self) -> [usize; 3] {
        [1, self.n[0], self.n[0] * self.n[1]]
    }

    fn cell_of(&self, x: [f32; 3]) -> usize {
        let [x, y, z] = x.map(|x| (x / self.h) as usize);
        x + self.n[0] * (y + self.n[1] * z)
    }

    /// The eight samples around a place and their shares, for samples that lie at (i + off) cells.
    fn around(&self, x: [f32; 3], off: [f32; 3]) -> [(usize, f32); 8] {
        let s = self.strides();
        let mut b = 0;
        let mut f = [0.0; 3];
        for a in 0..3 {
            let t = (x[a] / self.h - off[a]).clamp(0.0, self.n[a] as f32 - 1.001);
            b += s[a] * t as usize;
            f[a] = t.fract();
        }
        array::from_fn(|k| {
            let on = [k & 1, k >> 1 & 1, k >> 2];
            let share = (0..3).map(|a| if on[a] == 1 { f[a] } else { 1.0 - f[a] }).product();
            (b + on[0] + on[1] * s[1] + on[2] * s[2], share)
        })
    }

    /// A sixtieth of a second. Water comes over the left wall once, for a second and a half.
    pub fn step(&mut self) -> Moment {
        let dt = 1.0 / 60.0;
        let w = TAU / 7.0;
        let lean = 0.21 * (w * self.time + 0.6).sin();
        let turning = 0.21 * w * (w * self.time + 0.6).cos();
        let pull = [-G * lean.sin(), -G * lean.cos(), 0.0];
        self.pour(dt);
        self.push(pull, turning, dt);
        self.time += dt;
        self.k = self.k.wrapping_add(1);
        self.moment(Vec3::from_array(pull), dt)
    }

    fn pour(&mut self, dt: f32) {
        const V: f32 = 4.2;
        const EZ: f32 = 0.2;
        let mut z = 0.3f32;
        while z < 6.1 {
            let s = ((self.time - 0.3 - 0.15 * (z * 0.9).sin()) / 1.5).clamp(0.0, 1.0);
            let high = 0.75 * (TAU / 2.0 * s).sin() * (0.8 + 0.2 * (z * 2.3 + self.time * 3.0).sin());
            if high > 0.02 {
                let comes = (high * EZ * V * dt / self.vol + chance(self.k) + 0.5) as usize;
                self.k += 1;
                for _ in 0..comes {
                    self.k += 7;
                    let any = |i: u32| chance(self.k + i);
                    let up = any(0) + 0.5;
                    let x = [SIDES[0] - 0.05 - (any(1) + 0.5) * V * dt, FLOOR + 0.82 + up * high, z + any(2) * EZ];
                    let sideways = any(5) * 0.9 + 0.5 * (z * 1.7).sin();
                    let v = [V * (0.85 + 0.35 * up) + any(3) * 0.8, 1.0 - s + any(4) * 0.8, sideways];
                    let slot = self.free.pop().unwrap_or_else(|| {
                        self.slots += 1;
                        self.slots - 1
                    });
                    self.named += 1;
                    self.parcels.push(Parcel { x, v, air: 0.25 + 0.5 * up * up, dense: 0.0, slot, name: self.named });
                }
            }
            z += EZ;
        }
    }

    #[allow(clippy::too_many_lines, clippy::needless_range_loop)]
    fn push(&mut self, pull: [f32; 3], turning: f32, dt: f32) {
        let (h, st, n) = (self.h, self.strides(), self.n);
        let ih3 = 1.0 / (h * h * h);
        let old = std::mem::take(&mut self.act);
        for &i in &old {
            self.fill[i] = 0.0;
            self.q[i] *= 0.8;
            self.ph[i] = 0.0;
            self.sup[i] = 0.0;
            self.sq[i] = 0.0;
            self.mark[i] = false;
            for a in 0..3 {
                self.u[a][i] = 0.0;
                self.uo[a][i] = 0.0;
                self.m[a][i] = 0.0;
                self.sh[a][i] = 0.0;
            }
        }
        // Pieces give to the cells.
        let mut act = Vec::with_capacity(old.len() + 1000);
        for p in 0..self.parcels.len() {
            let q = self.parcels[p];
            let near = self.around(q.x, [0.5; 3]);
            let open: f32 = near.iter().filter(|(i, _)| !self.solid[*i]).map(|(_, w)| w).sum();
            if open < 1e-4 {
                continue;
            }
            let mut touch = |i: usize, mark: &mut Vec<bool>| {
                if !mark[i] {
                    mark[i] = true;
                    act.push(i);
                }
            };
            for (i, w) in near {
                if !self.solid[i] {
                    self.fill[i] += w * self.vol * ih3 / open;
                }
                touch(i, &mut self.mark);
            }
            for a in 0..3 {
                for (i, w) in self.around(q.x, FACES[a]) {
                    let m = w * self.vol * ih3;
                    self.u[a][i] += m * q.v[a];
                    self.m[a][i] += m;
                    touch(i, &mut self.mark);
                }
            }
        }
        for &i in &old {
            if !self.mark[i] {
                self.q[i] = 0.0;
            }
        }
        act.sort_unstable();
        for a in 0..3 {
            for &i in &act {
                let m = self.m[a][i];
                let v = if m > 1e-7 { self.u[a][i] / m } else { 0.0 };
                if m <= 1e-7 {
                    self.m[a][i] = 0.0;
                }
                self.u[a][i] = v;
                self.uo[a][i] = v;
            }
        }
        // What everything feels, with a box that turns round z.
        let pivot = [4.9, FLOOR - 1.0];
        for a in 0..3 {
            for &i in &act {
                if self.m[a][i] <= 0.0 {
                    continue;
                }
                let (x, y) = (i % n[0], i / n[0] % n[1]);
                let r = [x as f32 * h - pivot[0], y as f32 * h - pivot[1]];
                let turned = match a {
                    0 => turning * turning * r[0] + 2.0 * turning * self.uo[1][i],
                    1 => turning * turning * r[1] - 2.0 * turning * self.uo[0][i],
                    _ => 0.0,
                };
                self.u[a][i] += dt * (pull[a] + turned);
            }
        }
        for &i in &act {
            if self.solid[i] || i < st[1] {
                continue;
            }
            let b = i - st[1];
            self.sup[i] = if self.solid[b] { 1.0 } else { ((self.fill[b] * self.sup[b] - 0.5) * 2.5).clamp(0.0, 1.0) };
        }
        for &i in &act {
            self.ph[i] = (-pull[1]).max(0.0) * h * self.fill[i].min(1.0) * self.sup[i];
        }
        for a in 0..3 {
            for &i in &act {
                if self.m[a][i] <= 0.0 || i < st[a] {
                    continue;
                }
                let j = i - st[a];
                if self.solid[i] || self.solid[j] {
                    self.u[a][i] = 0.0;
                    if self.solid[i] && self.solid[j] {
                        self.m[a][i] = 0.0;
                    }
                    continue;
                }
                let push = dt * (self.ph[j] - self.ph[i]) / h;
                if a == 1 {
                    if self.fill[i] > 0.004 && self.fill[j] > 0.004 {
                        self.u[1][i] += push * self.sup[i];
                    }
                    continue;
                }
                self.u[a][i] += push;
                if i >= st[1] && self.solid[i - st[1]] {
                    let deep = (0.5 * (self.fill[i] + self.fill[j]) * h).max(0.005);
                    self.u[a][i] /= 1.0 + dt * 0.008 * self.u[a][i].abs() / deep;
                }
            }
        }
        // Nothing may get fuller than full. It only pushes, never pulls.
        let between = |f: f32, g: f32| (0.5 * (f + g)).max(0.3);
        let mut full = Vec::new();
        for &i in &act {
            let f = self.fill[i];
            if self.solid[i] || f < 0.25 {
                self.q[i] = 0.0;
                continue;
            }
            let need = if f < 1.0 { (1.0 - 1.0 / f) / dt } else { 0.0 };
            let beside = (0..3).flat_map(|a| [i - st[a], i + st[a]]).filter(|j| !self.solid[*j]);
            let d: f32 = beside.map(|j| 1.0 / between(f, self.fill[j])).sum();
            if d > 0.0 {
                full.push((i, need, d));
            }
        }
        let k = dt / h;
        for a in 0..3 {
            for &i in &act {
                if i < st[a] || self.solid[i] || self.solid[i - st[a]] {
                    continue;
                }
                let j = i - st[a];
                let more = self.q[j] - self.q[i];
                if more != 0.0 {
                    self.u[a][i] += k * more / between(self.fill[i], self.fill[j]);
                    self.m[a][i] = self.m[a][i].max(1e-6);
                }
            }
        }
        let order = |round: usize, r: usize, count: usize| if round & 1 == 0 { r } else { count - 1 - r };
        for round in 0..ROUNDS {
            let eager = if round + 3 < ROUNDS { 1.6 } else { 1.0 };
            for r in 0..full.len() {
                let (i, need, d) = full[order(round, r, full.len())];
                let out: f32 = (0..3).map(|a| self.u[a][i + st[a]] - self.u[a][i]).sum::<f32>() / h;
                let more = (eager * (need - out) * h * h / (dt * d)).max(-self.q[i]);
                if more == 0.0 {
                    continue;
                }
                self.q[i] += more;
                for a in 0..3 {
                    for (face, beside, way) in [(i, i - st[a], -1.0), (i + st[a], i + st[a], 1.0)] {
                        if !self.solid[beside] {
                            self.u[a][face] += way * k * more / between(self.fill[i], self.fill[beside]);
                            self.m[a][face] = self.m[a][face].max(1e-6);
                        }
                    }
                }
            }
        }
        // Crowded pieces are moved apart, which gives them no speed.
        for round in 0..ROUNDS / 2 {
            for r in 0..full.len() {
                let (i, ..) = full[order(round, r, full.len())];
                let out: f32 = (0..3).map(|a| self.sh[a][i + st[a]] - self.sh[a][i]).sum();
                if self.fill[i] < 1.0 && self.sq[i] == 0.0 && out == 0.0 {
                    continue;
                }
                let open = (0..3).flat_map(|a| [i - st[a], i + st[a]]).filter(|j| !self.solid[*j]).count();
                if open == 0 {
                    continue;
                }
                let want = ((self.fill[i] - 1.0) * 0.5).min(0.6);
                let more = (1.6 * (want - out) / open as f32).max(-self.sq[i]);
                self.sq[i] += more;
                for a in 0..3 {
                    if !self.solid[i - st[a]] {
                        self.sh[a][i] -= more;
                    }
                    if !self.solid[i + st[a]] {
                        self.sh[a][i + st[a]] += more;
                    }
                }
            }
        }
        self.act = act;
        self.carry(pull, dt);
    }

    #[allow(clippy::needless_range_loop)]
    fn carry(&mut self, pull: [f32; 3], dt: f32) {
        let h = self.h;
        let mut parcels = std::mem::take(&mut self.parcels);
        for q in &mut parcels {
            let c = self.cell_of(q.x);
            let dense = (self.fill[c] * 1.4).min(1.0).max(self.sup[c]);
            let own = 1.0 - (1.0 - FLIP) * dense;
            let mut goes = [0.0; 3];
            let mut jerk = 0.0;
            for a in 0..3 {
                let (mut there, mut change, mut share, mut room) = (0.0, 0.0, 0.0, 0.0);
                for (i, w) in self.around(q.x, FACES[a]) {
                    room += w * self.sh[a][i] * h;
                    if self.m[a][i] > 0.0 {
                        there += w * self.u[a][i];
                        change += w * (self.u[a][i] - self.uo[a][i]);
                        share += w;
                    }
                }
                if share > 1e-6 {
                    there /= share;
                    change /= share;
                }
                let v = there * (1.0 - own) + (q.v[a] + change) * own;
                jerk += (v - q.v[a] - pull[a] * dt).powi(2);
                q.v[a] = v;
                goes[a] = v + (there - v) * dense + room.clamp(-0.4 * h, 0.4 * h) / dt;
            }
            q.air = (q.air + (jerk.sqrt() - 0.35).max(0.0) * 0.25).min(1.0) * (1.0 - dt * 0.5);
            q.dense = dense;
            let fastest = goes.iter().fold(0.0f32, |most, v| most.max(v.abs()));
            let parts = (fastest * dt / (0.45 * h)).ceil().max(1.0);
            for _ in 0..parts as usize {
                for a in 0..3 {
                    let old = q.x[a];
                    let to = (old + goes[a] * dt / parts).clamp(1.01 * h, (self.n[a] as f32 - 1.01) * h);
                    q.x[a] = to;
                    if self.solid[self.cell_of(q.x)] {
                        let edge = if goes[a] > 0.0 {
                            (to / h).floor() * h - 1e-3
                        } else {
                            ((to / h).floor() + 1.0) * h + 1e-3
                        };
                        q.x[a] = if (edge - old).abs() < h { edge } else { old };
                        if q.v[a] * goes[a] > 0.0 {
                            q.v[a] = 0.0;
                        }
                        goes[a] = 0.0;
                    }
                }
            }
        }
        // Outside and low it is gone.
        let gone = |x: [f32; 3]| (x[0] < SIDES[0] - 0.25 || x[0] > SIDES[1] + 0.2) && x[1] < 1.3;
        self.free.extend(parcels.iter().filter(|q| gone(q.x)).map(|q| q.slot));
        parcels.retain(|q| !gone(q.x));
        self.parcels = parcels;
    }

    fn moment(&self, pull: Vec3, seconds: f32) -> Moment {
        let pieces = self.parcels.iter().map(|q| Piece {
            place: q.x.into(),
            speed: q.v.into(),
            millilitres: (self.vol * 1e6).round() as u32,
            air: q.air,
            dense: q.dense,
            slot: q.slot,
            name: q.name,
        });
        let st = self.strides();
        let mut cells =
            Cells { speed: vec![Vec3::ZERO; self.fill.len()], full: self.fill.clone(), rests: self.sup.clone() };
        for &i in &self.act {
            if self.solid[i] || self.fill[i] <= 0.0 {
                continue;
            }
            cells.speed[i] = Vec3::from_array(array::from_fn(|a| {
                let faces = [i, i + st[a]].map(|j| if self.m[a][j] > 0.0 { (self.u[a][j], 1.0) } else { (0.0, 0.0) });
                (faces[0].0 + faces[1].0) / f32::max(faces[0].1 + faces[1].1, 1.0)
            }));
        }
        Moment { pieces: pieces.collect(), cells, pull, seconds }
    }
}

/// Corners of triangles around the blocks: place and normal.
pub fn boxes() -> Vec<f32> {
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    let mut out = Vec::new();
    for block in BLOCKS {
        for a in 0..3 {
            for side in [1.0, -1.0] {
                for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let to = axes[a] * side + axes[(a + 1) % 3] * u + axes[(a + 2) % 3] * v;
                    let place = (block.low + block.high) / 2.0 + (block.high - block.low) / 2.0 * to;
                    out.extend(place.to_array().into_iter().chain((axes[a] * side).to_array()));
                }
            }
        }
    }
    out
}

/// Where to look from, near and farther.
pub const VIEWS: [(&str, [f32; 3], [f32; 3]); 8] = [
    ("rail-near", [2.6, 3.0, 4.2], [1.4, 2.7, 3.2]),
    ("rail-far", [6.2, 3.8, 5.8], [1.8, 2.6, 2.6]),
    ("post-near", [4.5, 2.9, 3.0], [4.2, 2.3, 1.8]),
    ("post-far", [7.8, 3.7, 4.6], [4.0, 2.3, 1.6]),
    ("hatch-near", [5.7, 3.1, 3.9], [6.6, 1.9, 3.0]),
    ("hatch-far", [3.2, 4.2, 5.4], [6.6, 1.9, 3.0]),
    ("below-near", [5.6, 1.3, 4.0], [6.5, 1.35, 3.1]),
    ("below-far", [3.0, 1.45, 5.7], [6.5, 1.1, 3.0]),
];
