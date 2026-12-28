//! The water of [`Basin`]: how it moves in one step.
//!
//! Finite volumes: each edge between two squares works out what crosses it, and what one square loses the other gets, so
//! none is ever lost. Edges are solved after Harten, Lax and van Leer 1983, with floors taken into account as in Chen and
//! Noelle 2017 (A new hydrostatic reconstruction scheme based on subcell reconstructions), which keeps level water
//! still over any floor and lets a thin layer run down a steep one.

use super::{Held, SOLID, Square, Squares};
use eng_core::{DQuat, DVec3, GRAVITY, Motion};
use serde::{Deserialize, Serialize};

/// Water crosses at most this part of a square in one go. A step is cut into as many as that takes.
const REACH: f64 = 0.7;
/// Thinner than this it has no speed, metres.
const THIN: f64 = 1e-6;
/// How syrupy water is, m²/s. Only matters to a film, which it stops.
const VISCOSITY: f64 = 1.2e-6;
/// Water that would float off the floor is still pressed on it with this, m/s².
const LEAST_PRESS: f64 = 0.5;
/// Seconds until most of the foam has gone from water that lies still.
const FOAM_LASTS: f64 = 3.5;

/// What loose things in a holder feel, in its own space: gravity, less how the holder itself is hurled about.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Felt {
    /// At the origin of the holder's space, m/s². `(0, -9.81, 0)` in one that stands upright and still.
    pub pull: DVec3,
    /// How fast it turns, rad/s, and how fast that changes, rad/s².
    pub turns: DVec3,
    pub turns_faster: DVec3,
}

impl Felt {
    /// In a holder that doesn't move.
    pub fn still(rotation: DQuat) -> Self {
        let pull = rotation.inverse() * DVec3::new(0.0, -GRAVITY, 0.0);
        Self { pull, turns: DVec3::ZERO, turns_faster: DVec3::ZERO }
    }

    /// In a holder that had one motion and `dt` seconds later another. `Motion::linear` is that of its origin.
    pub fn between(rotation: DQuat, before: &Motion, after: &Motion, dt: f64) -> Self {
        let back = rotation.inverse();
        let faster = (after.linear - before.linear) / dt;
        Self {
            pull: back * (DVec3::new(0.0, -GRAVITY, 0.0) - faster),
            turns: back * after.angular,
            turns_faster: back * ((after.angular - before.angular) / dt),
        }
    }

    /// At a place in the holder's space, for something that rests there.
    pub fn at(&self, place: DVec3) -> DVec3 {
        self.pull - self.turns_faster.cross(place) - self.turns.cross(self.turns.cross(place))
    }
}

/// Where all the water of a [`Basin`] came from and went, cubic metres since it was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Book {
    pub came: f64,
    pub left: f64,
    /// What wetted the floor. It is counted in `left` too.
    pub soaked: f64,
}

/// Where water can come in and go out: a hole in a wall, or its top edge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    /// The square inside, and which way out is along x or z: one is 1 or -1, the other 0. Next to it is a wall or the
    /// border.
    pub square: usize,
    pub out: [i8; 2],
    /// Heights of its lower and upper edge in the holder's space. The top of a wall has no upper edge: `f32::INFINITY`.
    pub sill: f32,
    pub lid: f32,
    /// What part of the square's side it takes up, 0 to 1.
    pub share: f32,
}

/// Water that stands outside of an [`Opening`], as seen from the holder.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outside {
    /// How high, in the holder's space.
    pub level: f64,
    /// Along the holder's x and z, m/s.
    pub speed: [f64; 2],
    /// What part of it is white.
    pub foam: f64,
}

impl Outside {
    pub const DRY: Self = Self { level: f64::MIN, speed: [0.0; 2], foam: 0.0 };
}

/// Loose water in one holder. The whole state: save it, load it, and it goes on the same.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Basin {
    squares: Squares,
    floor: Vec<f64>,
    /// What the floor takes up, m/s. None at first.
    pub soaks: f64,
    /// Drag of a rough floor and what lies on it: this part of the square of the speed, for each metre of depth.
    pub drag: f64,
    /// The mean height of the floor. What the holder's turning does is worked out there.
    middle: f64,
    /// Metres.
    depth: Vec<f64>,
    /// Depth times speed along x and z, m²/s.
    run: [Vec<f64>; 2],
    /// Metres of the depth that are white.
    foam: Vec<f64>,
    /// Rows along x with water in them: from the first up to, but without, the second.
    rows: [usize; 2],
    steps: u64,
    book: Book,
    openings: Vec<Opening>,
    /// Those that lie along each line of squares, first for lines along x and then for those along z.
    doors: [Vec<Vec<usize>>; 2],
    /// What came in through each in the last step, m³/s. Less than zero if it went out.
    flows: Vec<f64>,
}

/// An opening at one edge of a [`Line`].
#[derive(Clone, Copy)]
struct Door {
    /// The number of the opening, and of the edge.
    number: usize,
    edge: usize,
    /// The square inside comes before the edge.
    after: bool,
    sill: f64,
    lid: f64,
    share: f64,
    level: f64,
    /// Speed of the water outside along the line and to its side.
    speed: [f64; 2],
    foam: f64,
}

/// One line of squares, along x or along z, while water runs along it. What it holds is kept in full; how much crosses
/// each edge is worked out in half the digits, several edges at once. What one square loses the other gets, so nothing is
/// lost by that.
#[derive(Clone, Default)]
struct Line {
    depth: Vec<f64>,
    /// Depth times speed along the line and to its side.
    run: Vec<f64>,
    side: Vec<f64>,
    foam: Vec<f64>,
    floor: Vec<f64>,
    /// With a wall added at either end: depth, floor, speed, and 1 where water can be.
    deep: Vec<f32>,
    ground: Vec<f32>,
    speed: Vec<f32>,
    open: Vec<f32>,
    /// At each edge: how much the floor seems to rise to the next square, and how hard water is pressed on it.
    rises: Vec<f32>,
    press: Vec<f32>,
    /// How much the surface rises within each square.
    higher: Vec<f32>,
    /// What stands on either side of each edge, half a go later.
    before: Sides,
    after: Sides,
    /// What crosses the edge before each square and the one after the last: water, and the push on either side.
    water: Vec<f32>,
    push_before: Vec<f32>,
    push_after: Vec<f32>,
    /// Depth of each square half a go later.
    later: Vec<f32>,
    doors: Vec<Door>,
    /// What comes in with the water at each edge: its speed to the side and its foam.
    brings: Vec<[f64; 2]>,
}

/// One side of every edge: depth, speed across the edge and height of the floor.
#[derive(Clone, Default)]
struct Sides {
    depth: Vec<f32>,
    speed: Vec<f32>,
    floor: Vec<f32>,
}

impl Sides {
    fn clear(&mut self, count: usize) {
        for list in [&mut self.depth, &mut self.speed, &mut self.floor] {
            list.clear();
            list.resize(count, 0.0);
        }
    }
}

/// One side of an edge.
#[derive(Clone, Copy)]
struct Side {
    depth: f32,
    speed: f32,
    floor: f32,
}

// Without what the standard ones do about numbers that aren't any, which costs more than all the rest.
#[inline(always)]
fn least(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline(always)]
fn most(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

/// How much something changes within a square, from how much it differs from the one before and to the one after. Never
/// makes a new high or low (van Leer 1977).
#[inline(always)]
fn slope(before: f32, after: f32) -> f32 {
    let steepest = 2.0 * least(before.abs(), after.abs());
    let slope = least(0.5 * (before + after).abs(), steepest).copysign(before);
    if before * after > 0.0 { slope } else { 0.0 }
}

/// What crosses an edge in a second, and how it pushes the water before it and after it. `press` is how hard water is
/// pressed on the floor, m/s².
#[inline(always)]
fn cross(press: f32, a: Side, b: Side) -> [f32; 3] {
    const FILM: f32 = THIN as f32;
    let tops = [a.floor + a.depth, b.floor + b.depth];
    // The height of the threshold between them.
    let sill = least(most(a.floor, b.floor), least(tops[0], tops[1]));
    let deep = [least(tops[0] - sill, a.depth), least(tops[1] - sill, b.depth)];
    let wave = [(press * deep[0]).sqrt(), (press * deep[1]).sqrt()];
    // The fastest news to either side. Into the dry a front runs twice as fast as a wave.
    let first = least(a.speed - wave[0], b.speed - wave[1]);
    let first = least(if deep[0] <= FILM { b.speed - 2.0 * wave[1] } else { first }, 0.0);
    let last = most(a.speed + wave[0], b.speed + wave[1]);
    let last = most(if deep[1] <= FILM { a.speed + 2.0 * wave[0] } else { last }, 0.0);
    let runs = [deep[0] * a.speed, deep[1] * b.speed];
    let half = 0.5 * press;
    let push = [runs[0] * a.speed + half * deep[0] * deep[0], runs[1] * b.speed + half * deep[1] * deep[1]];
    // Never nothing, so that it can be divided by. Where it would be, so is all that is divided.
    let wide = most(last - first, 1e-9);
    let water = (last * runs[0] - first * runs[1] + first * last * (deep[1] - deep[0])) / wide;
    let push = (last * push[0] - first * push[1] + first * last * (runs[1] - runs[0])) / wide;
    // Less what holds level water still.
    let before = half * (a.depth * a.depth - (a.depth + deep[0]) * (sill - a.floor)) - push;
    let after = push - half * (b.depth * b.depth - (b.depth + deep[1]) * (sill - b.floor));
    [water, before, after]
}

impl Line {
    /// Lets the water run for `part` seconds per metre of a square. `ends` is the pull along the line and the press on the
    /// floor at its first and last edge, `size` that of a square. Adds what comes in at each opening to
    /// `flows`, times `weight`. Returns what came in and what left, as depths of a square.
    fn go(&mut self, ends: [[f64; 2]; 2], size: f64, part: f64, flows: &mut [f64], weight: f64) -> [f64; 2] {
        let count = self.depth.len();
        self.edges(ends, size as f32, part as f32);
        self.through(flows, weight);
        self.no_more_than_there_is(part);

        // By now it is known how much really passes.
        let mut book = [0.0; 2];
        for (n, door) in self.doors.iter().enumerate() {
            if self.doors[..n].iter().any(|other| other.edge == door.edge) {
                continue;
            }
            let out = f64::from(self.water[door.edge]) * if door.after { part } else { -part };
            book[usize::from(out > 0.0)] += out.abs();
        }

        let mut came = [0.0; 2];
        for i in 0..count {
            if self.open[i + 1] == 0.0 {
                came = [0.0; 2];
                continue;
            }
            let [comes, goes] = [self.water[i], self.water[i + 1]].map(f64::from);
            if comes > 0.0 && self.brings[i] != [0.0; 2] {
                came = self.brings[i];
            }
            // What it carries. `i + 1` still has what it had.
            let from = if goes > 0.0 { i } else { (i + 1).min(count - 1) };
            let each = if goes != 0.0 && self.depth[from] > 0.0 { goes / self.depth[from] } else { 0.0 };
            let mut carries = [self.side[from] * each, self.foam[from] * each];
            if goes < 0.0 && self.brings[i + 1] != [0.0; 2] {
                carries = self.brings[i + 1].map(|brings| -brings);
            }
            let press = 0.5 * (self.press[i] + self.press[i + 1]);
            let pushed = self.push_after[i] + self.push_before[i + 1] - press * self.later[i] * self.higher[i];
            self.run[i] += f64::from(pushed) * part;
            self.depth[i] = (self.depth[i] + (comes - goes) * part).max(0.0);
            self.side[i] += (came[0] - carries[0]) * part;
            self.foam[i] += (came[1] - carries[1]) * part;
            came = carries;
        }
        book
    }

    /// What crosses each edge. All loops here are plain enough for the compiler to do several squares at once.
    fn edges(&mut self, ends: [[f64; 2]; 2], size: f32, part: f32) {
        const FILM: f32 = THIN as f32;
        let count = self.depth.len();
        let (squares, edges) = (count + 2, count + 1);
        let from = ends[0].map(|end| end as f32);
        let steps = [0, 1].map(|k| ((ends[1][k] - ends[0][k]) / count as f64) as f32);
        for list in [&mut self.deep, &mut self.ground, &mut self.speed, &mut self.open] {
            list.clear();
            list.resize(squares, 0.0);
        }
        for list in [&mut self.rises, &mut self.press, &mut self.water, &mut self.push_before, &mut self.push_after] {
            list.clear();
            list.resize(edges, 0.0);
        }
        for list in [&mut self.higher, &mut self.later] {
            list.clear();
            list.resize(count, 0.0);
        }
        self.before.clear(edges);
        self.after.clear(edges);

        for (edge, (rises, press)) in self.rises.iter_mut().zip(&mut self.press).enumerate() {
            let [pull, presses] = [from[0] + steps[0] * edge as f32, from[1] + steps[1] * edge as f32];
            (*rises, *press) = (-pull / presses * size, presses);
        }
        {
            let (depth, run, floor) = (&self.depth[..count], &self.run[..count], &self.floor[..count]);
            let (deep, ground) = (&mut self.deep[1..][..count], &mut self.ground[1..][..count]);
            let (speed, open) = (&mut self.speed[1..][..count], &mut self.open[1..][..count]);
            for i in 0..count {
                let (d, r) = (depth[i] as f32, run[i] as f32);
                (deep[i], ground[i]) = (d, floor[i] as f32);
                speed[i] = if d > FILM { r / most(d, FILM) } else { 0.0 };
                open[i] = if ground[i] < SOLID { 1.0 } else { 0.0 };
            }
        }

        // Second order: how water changes within each square. Not beside a wall or the dry.
        {
            let [d0, d1, d2] = [0, 1, 2].map(|at| &self.deep[at..][..count]);
            let [f0, f1, f2] = [0, 1, 2].map(|at| &self.ground[at..][..count]);
            let [v0, v1, v2] = [0, 1, 2].map(|at| &self.speed[at..][..count]);
            let [o0, o1, o2] = [0, 1, 2].map(|at| &self.open[at..][..count]);
            let [rise, next] = [0, 1].map(|at| &self.rises[at..][..count]);
            let [press, press_next] = [0, 1].map(|at| &self.press[at..][..count]);
            // Seen from an edge, the square before it lies on its left.
            let left = &mut self.before;
            let (left_d, left_v, left_f) =
                (&mut left.depth[1..][..count], &mut left.speed[1..][..count], &mut left.floor[1..][..count]);
            let right = &mut self.after;
            let (right_d, right_v, right_f) =
                (&mut right.depth[..count], &mut right.speed[..count], &mut right.floor[..count]);
            let (higher, later) = (&mut self.higher[..count], &mut self.later[..count]);
            for i in 0..count {
                let wet = least(least(d0[i], d1[i]), d2[i]) > FILM;
                let all = o0[i] * o1[i] * o2[i] > 0.0;
                let (d, v) = (d1[i], v1[i]);
                let tops = [f0[i] + d0[i], f1[i] + d, f2[i] + d2[i]];
                let deeper = slope(d - d0[i], d2[i] - d);
                let rises = slope(tops[1] - tops[0] + rise[i], tops[2] - tops[1] + next[i]);
                let faster = slope(v - v0[i], v2[i] - v);
                let thinner = d - 0.5 * part * (v * deeper + d * faster);
                let smooth = if wet & all & (thinner > 0.5 * deeper.abs()) { 1.0 } else { 0.0 };
                let (deeper, rises, faster) = (deeper * smooth, rises * smooth, faster * smooth);
                let depth = d - 0.5 * part * (v * deeper + d * faster);
                let speed = v - 0.5 * part * (v * faster + 0.5 * (press[i] + press_next[i]) * rises);
                (higher[i], later[i]) = (rises, depth);
                (left_d[i], left_v[i]) = (depth + 0.5 * deeper, speed + 0.5 * faster);
                (right_d[i], right_v[i]) = (depth - 0.5 * deeper, speed - 0.5 * faster);
                // Seen from the floor in the middle of the square before the edge.
                left_f[i] = 0.5 * (rises - deeper);
                right_f[i] = f1[i] - f0[i] + rise[i] - 0.5 * (rises - deeper);
            }
        }

        let (a, b) = (&self.before, &self.after);
        let (ad, av, af) = (&a.depth[..edges], &a.speed[..edges], &a.floor[..edges]);
        let (bd, bv, bf) = (&b.depth[..edges], &b.speed[..edges], &b.floor[..edges]);
        let [o0, o1] = [0, 1].map(|at| &self.open[at..][..edges]);
        let press = &self.press[..edges];
        let (water, push_before, push_after) =
            (&mut self.water[..edges], &mut self.push_before[..edges], &mut self.push_after[..edges]);
        for i in 0..edges {
            // A wall is the same water coming the other way.
            let (left, right) = (o0[i] > 0.0, o1[i] > 0.0);
            let a = Side {
                depth: if left { ad[i] } else { bd[i] },
                speed: if left { av[i] } else { -bv[i] },
                floor: if left { af[i] } else { bf[i] },
            };
            let b = Side {
                depth: if right { bd[i] } else { ad[i] },
                speed: if right { bv[i] } else { -av[i] },
                floor: if right { bf[i] } else { af[i] },
            };
            let [passes, before, after] = cross(press[i], a, b);
            water[i] = passes * o0[i] * o1[i];
            push_before[i] = before * o0[i];
            push_after[i] = after * o1[i];
        }
    }

    /// Adds what passes through the openings.
    fn through(&mut self, flows: &mut [f64], weight: f64) {
        self.brings.clear();
        self.brings.resize(self.water.len(), [0.0; 2]);
        for door in &self.doors {
            let edge = door.edge;
            let i = if door.after { edge - 1 } else { edge };
            let press = self.press[edge];
            // As if the way out were always ahead.
            let way = if door.after { 1.0 } else { -1.0 };
            let inside =
                Side { depth: self.depth[i] as f32, speed: way * self.speed[i + 1], floor: self.floor[i] as f32 };
            let sill = door.sill as f32;
            let level = door.level.max(door.sill) as f32;
            let outside = Side { depth: level - sill, speed: way * door.speed[0] as f32, floor: sill };
            let top = inside.floor + inside.depth;
            if top <= sill && outside.depth <= 0.0 {
                continue;
            }
            let [water, push, _] = cross(press, inside, outside);
            let [_, wall, _] = cross(press, inside, Side { speed: -inside.speed, ..inside });
            // Through a hole that is all under water it is pressed (Torricelli).
            let most = 0.6 * (door.lid as f32 - sill) * (2.0 * press * (top.max(sill) - level).abs()).sqrt();
            // Over an edge, with all the water behind it that it needs, it runs as over a weir.
            let from = if water > 0.0 { inside } else { outside };
            let high = from.floor + from.depth - sill + from.speed * from.speed / (2.0 * press);
            let most = most.min(0.544 * press.sqrt() * high.max(0.0).powi(3).sqrt());
            let share = door.share as f32 * if water.abs() > most { most / water.abs() } else { 1.0 };
            let water = water * share;
            self.water[edge] += way * water;
            let pushes = if door.after { &mut self.push_before } else { &mut self.push_after };
            pushes[edge] += way * (push - wall) * share;
            let water = f64::from(water);
            if water < 0.0 {
                self.brings[edge][0] += -water * door.speed[1];
                self.brings[edge][1] += -water * door.foam;
            }
            flows[door.number] -= water * weight;
        }
    }

    /// No square gives more than it has.
    fn no_more_than_there_is(&mut self, part: f64) {
        for (i, depth) in self.depth.iter().enumerate() {
            let gives = f64::from(self.water[i + 1].max(0.0) + (-self.water[i]).max(0.0)) * part;
            if gives > *depth {
                let most = (*depth / gives) as f32 * (1.0 - 2.0 * f32::EPSILON);
                if self.water[i + 1] > 0.0 {
                    self.water[i + 1] *= most;
                }
                if self.water[i] < 0.0 {
                    self.water[i] *= most;
                }
            }
        }
    }
}

impl Basin {
    /// Dry. The floors are heights in the holder's space, one for each square, [`SOLID`] where no water can be.
    /// Water comes in and leaves only through the openings.
    pub fn new(squares: Squares, floor: &[f32], openings: Vec<Opening>) -> Self {
        assert_eq!(floor.len(), squares.len(), "one floor height per square");
        let [across, along] = squares.count;
        let mut doors = [vec![Vec::new(); along], vec![Vec::new(); across]];
        for (number, opening) in openings.iter().enumerate() {
            let (x, z) = (opening.square % across, opening.square / across);
            let next = [x as i64 + i64::from(opening.out[0]), z as i64 + i64::from(opening.out[1])];
            let border = next[0] < 0 || next[1] < 0 || next[0] >= across as i64 || next[1] >= along as i64;
            let walled = border || floor[next[1] as usize * across + next[0] as usize] >= SOLID;
            assert!(opening.out[0].abs() + opening.out[1].abs() == 1, "{opening:?} leads nowhere");
            assert!(walled && floor[opening.square] < SOLID, "{opening:?} isn't in a wall");
            if opening.out[0] != 0 { doors[0][z].push(number) } else { doors[1][x].push(number) }
        }
        let open = floor.iter().filter(|floor| **floor < SOLID);
        let middle = open.clone().map(|floor| f64::from(*floor)).sum::<f64>() / open.count().max(1) as f64;
        let none = || vec![0.0; squares.len()];
        Self {
            squares,
            floor: floor.iter().map(|floor| f64::from(*floor)).collect(),
            soaks: 0.0,
            drag: 0.008,
            middle,
            depth: none(),
            run: [none(), none()],
            foam: none(),
            rows: [0, 0],
            steps: 0,
            book: Book::default(),
            flows: vec![0.0; openings.len()],
            openings,
            doors,
        }
    }

    pub fn openings(&self) -> &[Opening] {
        &self.openings
    }

    /// What came in through each opening in the last step, m³/s. Less than zero if it went out.
    pub fn flows(&self) -> &[f64] {
        &self.flows
    }

    pub fn squares(&self) -> Squares {
        self.squares
    }

    pub fn book(&self) -> Book {
        self.book
    }

    pub fn is_dry(&self) -> bool {
        self.rows[0] == self.rows[1]
    }

    /// Cubic metres.
    pub fn volume(&self) -> f64 {
        self.wet().map(|i| self.depth[i]).sum::<f64>() * self.area()
    }

    fn area(&self) -> f64 {
        f64::from(self.squares.size) * f64::from(self.squares.size)
    }

    fn wet(&self) -> std::ops::Range<usize> {
        self.rows[0] * self.squares.count[0]..self.rows[1] * self.squares.count[0]
    }

    /// Water from anywhere: cubic metres on one square, how fast it goes along x and z, and what part of it is white.
    /// Returns false, and takes none, where the square is solid.
    pub fn add(&mut self, index: usize, volume: f64, speed: [f64; 2], foam: f64) -> bool {
        if self.floor[index] >= f64::from(SOLID) || !(volume > 0.0 && volume.is_finite()) {
            return false;
        }
        let depth = volume / self.area();
        self.depth[index] += depth;
        self.run[0][index] += depth * speed[0];
        self.run[1][index] += depth * speed[1];
        self.foam[index] += depth * foam.clamp(0.0, 1.0);
        self.book.came += volume;
        let row = index / self.squares.count[0];
        self.rows = if self.is_dry() { [row, row + 1] } else { [self.rows[0].min(row), self.rows[1].max(row + 1)] };
        true
    }

    /// One step of `dt` seconds. `outside` is what stands before each opening, in the same order. None may be given if all
    /// of them are dry.
    pub fn step(&mut self, felt: &Felt, outside: &[Outside], dt: f64) {
        assert!(outside.is_empty() || outside.len() == self.openings.len(), "one outside for each opening");
        self.steps += 1;
        self.flows.fill(0.0);
        let mut quick = 0.0_f64;
        for (opening, outside) in self.openings.iter().zip(outside) {
            let over = outside.level - f64::from(opening.sill);
            if over > 0.0 {
                let row = opening.square / self.squares.count[0];
                self.rows =
                    if self.is_dry() { [row, row + 1] } else { [self.rows[0].min(row), self.rows[1].max(row + 1)] };
                let speed = outside.speed[0].abs().max(outside.speed[1].abs());
                quick = quick.max(speed + (2.0 * GRAVITY * over).sqrt());
            }
        }
        if self.is_dry() {
            return;
        }
        let size = f64::from(self.squares.size);
        let parts = (dt * self.fastest(felt).max(quick) / (REACH * size)).ceil().max(1.0);
        let part = dt / parts;
        let mut line = Line::default();
        for go in 0..parts as u64 {
            // Taking turns, or one way would always be ahead of the other.
            let along_first = (self.steps + go).is_multiple_of(2);
            for along in [along_first, !along_first] {
                self.sweep(felt, outside, [part, 1.0 / parts], along, &mut line);
            }
        }
        self.settle(felt, dt);
    }

    /// The fastest any water or wave runs, m/s.
    fn fastest(&self, felt: &Felt) -> f64 {
        let [w, h] = self.squares.count;
        let corners = [[0, 0], [w - 1, 0], [0, h - 1], [w - 1, h - 1]];
        let press = corners.map(|[x, z]| self.press(felt, x as f64, z as f64)[1]);
        let press = press.into_iter().fold(0.0, f64::max);
        let mut fastest = 0.0_f64;
        for i in self.wet() {
            let depth = self.depth[i];
            if depth > THIN {
                let speed = self.run[0][i].abs().max(self.run[1][i].abs()) / depth;
                fastest = fastest.max(speed + (press * depth).sqrt());
            }
        }
        fastest
    }

    /// What is felt at a place counted in squares: along x, down on the floor, and along z.
    #[inline(always)]
    fn press(&self, felt: &Felt, x: f64, z: f64) -> [f64; 3] {
        let size = f64::from(self.squares.size);
        let [low_x, low_z] = self.squares.corner.map(f64::from);
        let at = felt.at(DVec3::new(low_x + (x + 0.5) * size, self.middle, low_z + (z + 0.5) * size));
        [at.x, (-at.y).max(LEAST_PRESS), at.z]
    }

    /// Lets water run along x, or along z, for `dt` seconds, which are the part `weight` of a step.
    fn sweep(&mut self, felt: &Felt, outside: &[Outside], [dt, weight]: [f64; 2], along: bool, line: &mut Line) {
        let [across, rows] = self.squares.count;
        let part = dt / f64::from(self.squares.size);
        let (runs, sides) = if along { (1, 0) } else { (0, 1) };
        // It can spread by one row to either side.
        let wide = [self.rows[0].saturating_sub(1), (self.rows[1] + 1).min(rows)];
        let (lines, step) = if along { (0..across, across) } else { (self.rows[0]..self.rows[1], 1) };
        let ahead = if along { self.rows } else { [0, across] };
        for number in lines {
            let start = if along { number } else { number * across };
            // From the first wet square to the last.
            let wet = |k: &usize| self.depth[start + k * step] > 0.0;
            let mut wets = match (ahead[0]..ahead[1]).find(wet) {
                Some(from) => [from, (from..ahead[1]).rev().find(wet).unwrap_or(from) + 1],
                None => [usize::MAX, 0],
            };
            let doors = &self.doors[runs][number];
            for number in doors {
                let opening = self.openings[*number];
                if outside.get(*number).is_some_and(|outside| outside.level > f64::from(opening.sill)) {
                    let square = [opening.square % across, opening.square / across][runs];
                    wets = [wets[0].min(square), wets[1].max(square + 1)];
                }
            }
            if wets[1] == 0 {
                continue;
            }
            // Two more on either side: it can spread by one, and every edge that matters is within.
            let from = wets[0].saturating_sub(2);
            let count = (wets[1] + 2).min(if along { rows } else { across }) - from;
            let first = start + from * step;
            let squares = (0..count).map(|k| first + k * step);
            line.doors.clear();
            for number in doors {
                let (opening, outside) = (self.openings[*number], outside.get(*number).unwrap_or(&Outside::DRY));
                let square = [opening.square % across, opening.square / across][runs];
                let after = opening.out[runs] > 0;
                // The others are out of reach of any water.
                if square < from || square >= from + count {
                    continue;
                }
                line.doors.push(Door {
                    number: *number,
                    edge: square - from + usize::from(after),
                    after,
                    sill: f64::from(opening.sill),
                    lid: f64::from(opening.lid),
                    share: f64::from(opening.share),
                    level: outside.level,
                    speed: [outside.speed[runs], outside.speed[sides]],
                    foam: outside.foam,
                });
            }
            for (list, all) in [
                (&mut line.depth, &self.depth),
                (&mut line.run, &self.run[runs]),
                (&mut line.side, &self.run[sides]),
                (&mut line.foam, &self.foam),
                (&mut line.floor, &self.floor),
            ] {
                list.clear();
                list.extend(squares.clone().map(|i| all[i]));
            }
            // What is felt at the first and the last edge. It changes evenly between them.
            let ends = [-0.5, count as f64 - 0.5].map(|k| {
                let k = from as f64 + k;
                let (x, z) = if along { (number as f64, k) } else { (k, number as f64) };
                let felt = self.press(felt, x, z);
                [felt[if along { 2 } else { 0 }], felt[1]]
            });
            let size = f64::from(self.squares.size);
            let [came, left] = line.go(ends, size, part, &mut self.flows, weight * size);
            self.book.came += came * self.area();
            self.book.left += left * self.area();
            for (k, i) in squares.enumerate() {
                self.depth[i] = line.depth[k];
                self.run[runs][i] = line.run[k];
                self.run[sides][i] = line.side[k];
                self.foam[i] = line.foam[k];
            }
        }
        if along {
            self.rows = wide;
        }
    }

    /// What happens within each square: drag, foam, and what the floor takes up.
    fn settle(&mut self, felt: &Felt, dt: f64) {
        let across = self.squares.count[0];
        let size = f64::from(self.squares.size);
        // What turns about its own upright axis leaves running water behind.
        let swerve = 2.0 * felt.turns.y * dt;
        let (mut soaked, mut wet) = (0.0, [usize::MAX, 0]);
        let speeds = |basin: &Self, k: usize, i: usize| basin.run[k][i] / basin.depth[i].max(0.02);
        let len = self.depth.len();
        let mut whiter = vec![0.0; self.wet().len()];
        for (white, i) in whiter.iter_mut().zip(self.wet()) {
            let depth = self.depth[i];
            if depth < 0.005 {
                continue;
            }
            // Water that runs into itself tumbles, and so does a thin layer that shoots along.
            let ahead = |k: usize, next: usize| {
                let (a, b) = (i.saturating_sub(next), (i + next).min(len - 1));
                (speeds(self, k, a) - speeds(self, k, b)) / (2.0 * size)
            };
            let meets = (ahead(0, 1) + ahead(1, across) - 1.2).max(0.0);
            let [x, z] = [self.run[0][i], self.run[1][i]];
            let speed = (x * x + z * z).sqrt() / depth;
            let shoots = (speed / (GRAVITY * depth).sqrt() - 1.8).clamp(0.0, 1.0) * (speed - 1.5).max(0.0);
            *white = (0.9 * meets + 0.35 * shoots) * dt;
        }
        for (white, i) in whiter.into_iter().zip(self.wet()) {
            let takes = (self.soaks * dt).min(self.depth[i]);
            let depth = self.depth[i] - takes;
            soaked += takes;
            if depth <= THIN {
                // Too thin to run on.
                (self.run[0][i], self.run[1][i]) = (0.0, 0.0);
            } else {
                let rest = depth / self.depth[i];
                let [x, z] = [self.run[0][i] * rest, self.run[1][i] * rest];
                let speed = (x * x + z * z).sqrt() / depth;
                let slows = 1.0 + dt * (self.drag * speed / depth + 3.0 * VISCOSITY / (depth * depth));
                (self.run[0][i], self.run[1][i]) = ((x - swerve * z) / slows, (z + swerve * x) / slows);
            }
            self.depth[i] = depth;
            let foam = self.foam[i] * (1.0 - dt / FOAM_LASTS);
            self.foam[i] = (foam + white * (depth - foam).max(0.0)).clamp(0.0, depth);
            if depth > 0.0 {
                wet = [wet[0].min(i / across), i / across + 1];
            }
        }
        self.book.soaked += soaked * self.area();
        self.book.left += soaked * self.area();
        self.rows = if wet[1] == 0 { [0, 0] } else { wet };
    }

    /// Writes the newest state, at `time`, into what whoever draws it reads. What was the last step becomes the one before.
    pub fn show(&self, held: &mut Held, time: f64) {
        held.steps.swap(0, 1);
        held.times = [held.times[1], time];
        held.volume = self.volume();
        let last = &mut held.steps[1];
        last.fill(Square::default());
        for i in self.wet() {
            let depth = self.depth[i];
            if depth > THIN {
                last[i] = Square {
                    depth: depth as f32,
                    foam: (self.foam[i] / depth) as f32,
                    speed: [0, 1].map(|k| (self.run[k][i] / depth) as f32),
                };
            }
        }
    }
}
