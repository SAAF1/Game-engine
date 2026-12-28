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

/// One line of squares, along x or along z, while water runs along it.
#[derive(Clone, Default)]
struct Line {
    depth: Vec<f64>,
    /// Depth times speed along the line and to its side.
    run: Vec<f64>,
    side: Vec<f64>,
    foam: Vec<f64>,
    floor: Vec<f64>,
    speed: Vec<f64>,
    /// How much depth, surface and speed change within each square.
    slopes: Vec<[f64; 3]>,
    /// Depth and speed half a go later.
    later: Vec<[f64; 2]>,
    /// What crosses the edge before each square and the one after the last: water, and the push on either side.
    edges: Vec<[f64; 3]>,
    doors: Vec<Door>,
    /// What comes in with the water at each edge: its speed to the side and its foam.
    brings: Vec<[f64; 2]>,
}

/// One side of an edge: depth, speed across the edge and height of the floor.
#[derive(Clone, Copy)]
struct Side {
    depth: f64,
    speed: f64,
    floor: f64,
}

/// How much something changes within a square, from how much it differs from the one before and to the one after. Never
/// makes a new high or low (van Leer 1977).
#[inline(always)]
fn slope(before: f64, after: f64) -> f64 {
    if before * after <= 0.0 {
        return 0.0;
    }
    let most = 2.0 * before.abs().min(after.abs());
    (0.5 * (before + after).abs()).min(most) * before.signum()
}

/// What crosses an edge in a second, and how it pushes the water before it and after it. `press` is how hard water is
/// pressed on the floor, m/s².
#[inline(always)]
fn cross(press: f64, a: Side, b: Side) -> [f64; 3] {
    let tops = [a.floor + a.depth, b.floor + b.depth];
    // The height of the threshold between them.
    let sill = a.floor.max(b.floor).min(tops[0].min(tops[1]));
    let deep = [(tops[0] - sill).min(a.depth), (tops[1] - sill).min(b.depth)];
    let wave = [(press * deep[0]).sqrt(), (press * deep[1]).sqrt()];
    // The fastest news to either side. Into the dry a front runs twice as fast as a wave.
    let dry = [deep[0] <= THIN, deep[1] <= THIN];
    let first = if dry[0] { b.speed - 2.0 * wave[1] } else { (a.speed - wave[0]).min(b.speed - wave[1]) }.min(0.0);
    let last = if dry[1] { a.speed + 2.0 * wave[0] } else { (a.speed + wave[0]).max(b.speed + wave[1]) }.max(0.0);
    let runs = [deep[0] * a.speed, deep[1] * b.speed];
    let half = 0.5 * press;
    let push = [runs[0] * a.speed + half * deep[0] * deep[0], runs[1] * b.speed + half * deep[1] * deep[1]];
    let wide = last - first;
    let (water, push) = if wide > 1e-12 {
        (
            (last * runs[0] - first * runs[1] + first * last * (deep[1] - deep[0])) / wide,
            (last * push[0] - first * push[1] + first * last * (runs[1] - runs[0])) / wide,
        )
    } else {
        (0.0, 0.0)
    };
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
        let solid = f64::from(SOLID);
        let felt = |edge: usize| {
            let share = edge as f64 / count as f64;
            let [pull, press] = [0, 1].map(|k| ends[0][k] + (ends[1][k] - ends[0][k]) * share);
            // How much the floor seems to rise from one square to the next, and the press.
            (-pull / press * size, press)
        };
        self.speed.clear();
        self.speed.extend(self.depth.iter().zip(&self.run).map(|(d, run)| if *d > THIN { run / d } else { 0.0 }));
        let (depth, speed, floor) = (&self.depth, &self.speed, &self.floor);

        // Second order: how water changes within each square. Not beside a wall or the dry.
        self.slopes.clear();
        self.slopes.resize(count, [0.0; 3]);
        self.later.clear();
        self.later.extend(depth.iter().zip(speed).map(|(depth, speed)| [*depth, *speed]));
        for i in 1..count.max(1) - 1 {
            let near = [i - 1, i, i + 1];
            if near.iter().any(|i| depth[*i] <= THIN || floor[*i] >= solid) {
                continue;
            }
            let ((before, press), (after, _)) = (felt(i), felt(i + 1));
            let tops = near.map(|i| floor[i] + depth[i]);
            self.slopes[i] = [
                slope(depth[i] - depth[i - 1], depth[i + 1] - depth[i]),
                slope(tops[1] - tops[0] + before, tops[2] - tops[1] + after),
                slope(speed[i] - speed[i - 1], speed[i + 1] - speed[i]),
            ];
            let [deeper, higher, faster] = self.slopes[i];
            let (d, v) = (depth[i], speed[i]);
            let thinner = d - 0.5 * part * (v * deeper + d * faster);
            if thinner > 0.5 * deeper.abs() {
                self.later[i] = [thinner, v - 0.5 * part * (v * faster + press * higher)];
            } else {
                self.slopes[i] = [0.0; 3];
            }
        }

        self.edges.clear();
        for edge in 0..=count {
            let (rises, press) = felt(edge);
            // Either side of the edge, half a go later, seen from the floor in the middle of the square before it.
            let side = |i: usize, way: f64, lifted: f64| {
                let [deeper, higher, faster] = self.slopes[i];
                let [depth, speed] = self.later[i];
                let (depth, speed) = (depth + way * 0.5 * deeper, speed + way * 0.5 * faster);
                Side { depth, speed, floor: lifted + way * 0.5 * (higher - deeper) }
            };
            let wet = |i: usize| depth[i] > 0.0;
            let mirrored = |side: Side| Side { speed: -side.speed, ..side };
            let walls = [edge == 0 || floor[edge - 1] >= solid, edge == count || floor[edge] >= solid];
            self.edges.push(match walls {
                [true, true] => [0.0; 3],
                // A wall is the same water coming the other way.
                [true, false] if wet(edge) => {
                    let b = side(edge, -1.0, 0.0);
                    [0.0, 0.0, cross(press, mirrored(b), b)[2]]
                }
                [false, true] if wet(edge - 1) => {
                    let a = side(edge - 1, 1.0, 0.0);
                    [0.0, cross(press, a, mirrored(a))[1], 0.0]
                }
                [false, false] if wet(edge - 1) || wet(edge) => {
                    let lifted = floor[edge] - floor[edge - 1] + rises;
                    cross(press, side(edge - 1, 1.0, 0.0), side(edge, -1.0, lifted))
                }
                _ => [0.0; 3],
            });
        }

        self.brings.clear();
        self.brings.resize(count + 1, [0.0; 2]);
        for door in &self.doors {
            let edge = door.edge;
            let i = if door.after { edge - 1 } else { edge };
            let press = felt(edge).1;
            // As if the way out were always ahead.
            let way = if door.after { 1.0 } else { -1.0 };
            let inside = Side { depth: depth[i], speed: way * speed[i], floor: floor[i] };
            let level = door.level.max(door.sill);
            let outside = Side { depth: level - door.sill, speed: way * door.speed[0], floor: door.sill };
            let top = inside.floor + inside.depth;
            if top <= door.sill && outside.depth <= 0.0 {
                continue;
            }
            let [water, push, _] = cross(press, inside, outside);
            let [_, wall, _] = cross(press, inside, Side { speed: -inside.speed, ..inside });
            // Through a hole that is all under water it is pressed (Torricelli).
            let most = 0.6 * (door.lid - door.sill) * (2.0 * press * (top.max(door.sill) - level).abs()).sqrt();
            // Over an edge, with all the water behind it that it needs, it runs as over a weir.
            let from = if water > 0.0 { inside } else { outside };
            let high = from.floor + from.depth - door.sill + from.speed * from.speed / (2.0 * press);
            let most = most.min(0.544 * press.sqrt() * high.max(0.0).powi(3).sqrt());
            let share = door.share * if water.abs() > most { most / water.abs() } else { 1.0 };
            let water = water * share;
            let edge = &mut self.edges[edge];
            edge[0] += way * water;
            edge[if door.after { 1 } else { 2 }] += way * (push - wall) * share;
            if water < 0.0 {
                self.brings[door.edge][0] += -water * door.speed[1];
                self.brings[door.edge][1] += -water * door.foam;
            }
            flows[door.number] -= water * weight;
        }

        // No square gives more than it has.
        for i in 0..count {
            let gives = (self.edges[i + 1][0].max(0.0) + (-self.edges[i][0]).max(0.0)) * part;
            if gives > self.depth[i] {
                let most = self.depth[i] / gives;
                if self.edges[i + 1][0] > 0.0 {
                    self.edges[i + 1][0] *= most;
                }
                if self.edges[i][0] < 0.0 {
                    self.edges[i][0] *= most;
                }
            }
        }

        // By now it is known how much really passes.
        let mut book = [0.0; 2];
        for (n, door) in self.doors.iter().enumerate() {
            if self.doors[..n].iter().any(|other| other.edge == door.edge) {
                continue;
            }
            let out = self.edges[door.edge][0] * if door.after { part } else { -part };
            book[usize::from(out > 0.0)] += out.abs();
        }

        let mut came = [0.0; 2];
        for i in 0..count {
            if self.floor[i] >= solid {
                came = [0.0; 2];
                continue;
            }
            if self.edges[i][0] > 0.0 && self.brings[i] != [0.0; 2] {
                came = self.brings[i];
            }
            let water = self.edges[i + 1][0];
            // What it carries. `i + 1` still has what it had.
            let from = if water > 0.0 { i } else { (i + 1).min(count - 1) };
            let each = if water != 0.0 && self.depth[from] > 0.0 { water / self.depth[from] } else { 0.0 };
            let mut goes = [self.side[from] * each, self.foam[from] * each];
            if water < 0.0 && self.brings[i + 1] != [0.0; 2] {
                goes = self.brings[i + 1].map(|brings| -brings);
            }
            let press = 0.5 * (felt(i).1 + felt(i + 1).1);
            let [_, higher, _] = self.slopes[i];
            self.run[i] += (self.edges[i][2] + self.edges[i + 1][1] - press * self.later[i][0] * higher) * part;
            self.depth[i] = (self.depth[i] + (self.edges[i][0] - water) * part).max(0.0);
            self.side[i] += (came[0] - goes[0]) * part;
            self.foam[i] += (came[1] - goes[1]) * part;
            came = goes;
        }
        book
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
        // It can spread by one row to either side.
        let wide = [self.rows[0].saturating_sub(1), (self.rows[1] + 1).min(rows)];
        // Two rows more, so that every edge that matters is within.
        let (lines, first, step, count) = if along {
            let from = wide[0].saturating_sub(1);
            (0..across, from * across, across, (wide[1] + 1).min(rows) - from)
        } else {
            (self.rows[0]..self.rows[1], 0, 1, across)
        };
        for number in lines {
            let first = if along { first + number } else { number * across };
            let squares = (0..count).map(|k| first + k * step);
            let (runs, sides) = if along { (1, 0) } else { (0, 1) };
            line.doors.clear();
            for number in &self.doors[runs][number] {
                let (opening, outside) = (self.openings[*number], outside.get(*number).unwrap_or(&Outside::DRY));
                let square = [opening.square % across, opening.square / across][runs];
                let from = if along { first / across } else { 0 };
                // Those further along are out of reach of any water, or this row would be among those looked at.
                let after = opening.out[runs] > 0;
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
            let waits = line.doors.iter().any(|door| door.level > door.sill);
            if !waits && squares.clone().all(|i| self.depth[i] == 0.0) {
                continue;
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
                let (x, z) = if along { (number as f64, (first / across) as f64 + k) } else { (k, number as f64) };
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
