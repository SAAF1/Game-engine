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
    pub(super) squares: Squares,
    pub(super) floor: Vec<f64>,
    /// What the floor takes up, m/s. None at first.
    pub soaks: f64,
    /// Drag of a rough floor and what lies on it: this part of the square of the speed, for each metre of depth.
    pub drag: f64,
    /// The mean height of the floor. What the holder's turning does is worked out there.
    middle: f64,
    /// Metres.
    pub(super) depth: Vec<f64>,
    /// Depth times speed along x and z, m²/s.
    pub(super) run: [Vec<f32>; 2],
    /// Metres of the depth that are white.
    pub(super) foam: Vec<f32>,
    /// Rows along x with water in them: from the first up to, but without, the second.
    rows: [usize; 2],
    steps: u64,
    book: Book,
    pub(super) openings: Vec<Opening>,
    /// Those that lie along each line of squares, first for lines along x and then for those along z.
    doors: [Vec<Vec<usize>>; 2],
    /// What came in through each in the last step, m³/s. Less than zero if it went out.
    pub(super) flows: Vec<f64>,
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
    /// What goes out, m²/s. Less than 0 if it comes in.
    goes: f32,
    /// How much of the wall's push it takes away, m³/s², and how much of the edge it lies open for. None while no water
    /// reaches it.
    yields: f32,
    wide: f32,
}

/// How many squares are worked out at once. Loops over so many copied numbers are ones that compilers turn into a few
/// instructions, which makes all of this four times as fast.
const WIDE: usize = 8;
type Wide = [f32; WIDE];

fn take(list: &[f32], at: usize) -> &Wide {
    list[at..at + WIDE].try_into().expect("as many as asked for")
}

fn put(list: &mut [f32], at: usize, new: &Wide) {
    list[at..at + WIDE].copy_from_slice(new);
}

/// One line of squares, along x or along z, while water runs along it. Depths are kept in full; how much crosses each edge
/// is worked out in half the digits. What one square loses the other gets, so nothing is lost by that.
///
/// All lists are a little longer than the line, and what follows its last square is a wall.
#[derive(Clone, Default)]
struct Line {
    depth: Vec<f64>,
    /// Depth times speed along the line and to its side, and depth that is white.
    run: Vec<f32>,
    side: Vec<f32>,
    foam: Vec<f32>,
    /// These four begin with a wall: depth, floor, speed, and 1 where water can be.
    deep: Vec<f32>,
    ground: Vec<f32>,
    speed: Vec<f32>,
    open: Vec<f32>,
    /// And these: speed to the side, white part, and what part of what leaves each square there really is.
    aside: Vec<f32>,
    white: Vec<f32>,
    has: Vec<f32>,
    /// At each edge: how much the floor seems to rise to the next square, and how hard water is pressed on it.
    rises: Vec<f32>,
    press: Vec<f32>,
    /// How much the surface rises within each square, and its depth half a go later.
    higher: Vec<f32>,
    later: Vec<f32>,
    /// What stands on either side of each edge, half a go later.
    before: Sides,
    after: Sides,
    /// What crosses the edge before each square and the one after the last: water, the push on either side, and what the
    /// water carries.
    water: Vec<f32>,
    push_before: Vec<f32>,
    push_after: Vec<f32>,
    carries_side: Vec<f32>,
    carries_foam: Vec<f32>,
    doors: Vec<Door>,
}

/// One side of every edge: depth, speed across the edge and height of the floor.
#[derive(Clone, Default)]
struct Sides {
    depth: Vec<f32>,
    speed: Vec<f32>,
    floor: Vec<f32>,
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
    let each = 1.0 / most(last - first, 1e-9);
    let water = (last * runs[0] - first * runs[1] + first * last * (deep[1] - deep[0])) * each;
    let push = (last * push[0] - first * push[1] + first * last * (runs[1] - runs[0])) * each;
    // Less what holds level water still.
    let before = half * (a.depth * a.depth - (a.depth + deep[0]) * (sill - a.floor)) - push;
    let after = push - half * (b.depth * b.depth - (b.depth + deep[1]) * (sill - b.floor));
    [water, before, after]
}

impl Line {
    /// Ready to be told of `count` squares.
    fn begin(&mut self, count: usize) {
        self.depth.clear();
        self.doors.clear();
        let long = (count + 1).next_multiple_of(WIDE) + WIDE + 2;
        for list in [&mut self.run, &mut self.side, &mut self.foam] {
            list.clear();
        }
        // The rest is written before it is read.
        let (a, b) = (&mut self.before, &mut self.after);
        for list in [
            &mut self.deep,
            &mut self.ground,
            &mut self.speed,
            &mut self.open,
            &mut self.aside,
            &mut self.white,
            &mut self.has,
            &mut self.rises,
            &mut self.press,
            &mut self.higher,
            &mut self.later,
            &mut a.depth,
            &mut a.speed,
            &mut a.floor,
            &mut b.depth,
            &mut b.speed,
            &mut b.floor,
            &mut self.water,
            &mut self.push_before,
            &mut self.push_after,
            &mut self.carries_side,
            &mut self.carries_foam,
        ] {
            if list.len() < long {
                list.resize(long, 0.0);
            }
        }
        (self.ground[0], self.open[0], self.deep[0]) = (0.0, 0.0, 0.0);
    }

    /// Lets the water run for `part` seconds per metre of a square. `ends` is the pull along the line and the press on the
    /// floor at its first and last edge, `size` that of a square. Adds what comes in at each opening to
    /// `flows`, times `weight`. Returns what came in and what left, as depths of a square.
    fn go(&mut self, ends: [[f64; 2]; 2], size: f64, part: f64, flows: &mut [f64], weight: f64) -> [f64; 2] {
        let count = self.depth.len();
        // Up to the end of the last whole block there are walls.
        let long = (count + 1).next_multiple_of(WIDE);
        self.depth.resize(long, 0.0);
        for list in [&mut self.run, &mut self.side, &mut self.foam] {
            list.resize(long, 0.0);
        }
        let short = part as f32;
        for at in count + 1..long + 2 {
            (self.deep[at], self.ground[at], self.open[at]) = (0.0, 0.0, 0.0);
        }
        let from = ends[0].map(|end| end as f32);
        let steps = [0, 1].map(|k| ((ends[1][k] - ends[0][k]) / count as f64) as f32);
        for (edge, (rises, press)) in self.rises[..=long].iter_mut().zip(&mut self.press[..=long]).enumerate() {
            let [pull, presses] = [from[0] + steps[0] * edge as f32, from[1] + steps[1] * edge as f32];
            (*rises, *press) = (-pull / presses * size as f32, presses);
        }
        for at in (0..long).step_by(WIDE) {
            self.speeds(at);
        }
        for list in [&mut self.speed, &mut self.aside, &mut self.white] {
            (list[0], list[long + 1]) = (0.0, 0.0);
        }
        (self.has[0], self.has[long + 1]) = (1.0, 1.0);
        for at in (0..long).step_by(WIDE) {
            self.within(at, short);
        }
        for at in (0..long).step_by(WIDE) {
            self.edges(at);
        }
        if !self.doors.is_empty() {
            self.through();
        }
        for at in (0..long).step_by(WIDE) {
            self.no_more_than_there_is(at, short);
        }
        for at in (0..long).step_by(WIDE) {
            self.carry(at);
        }
        let book = self.brought(part, flows, weight);
        for at in (0..long).step_by(WIDE) {
            self.change(at, short);
        }
        for ((depth, water), open) in self.depth[..count].iter_mut().zip(self.water.windows(2)).zip(&self.open[1..]) {
            // What leaves through an opening is gone, also where the wall that it is in fills the next square.
            let comes = (f64::from(water[0]) - f64::from(water[1])) * f64::from(*open);
            *depth += comes * part;
            *depth = if *depth > 0.0 { *depth } else { 0.0 };
        }
        book
    }

    /// Speeds and white part of each square.
    #[inline(always)]
    fn speeds(&mut self, at: usize) {
        const FILM: f32 = THIN as f32;
        let (deep, run) = (take(&self.deep, at + 1), take(&self.run, at));
        let (side, foam) = (take(&self.side, at), take(&self.foam, at));
        let [mut speed, mut aside, mut white] = [[0.0; WIDE]; 3];
        for i in 0..WIDE {
            let each = if deep[i] > FILM { 1.0 / most(deep[i], FILM) } else { 0.0 };
            (speed[i], aside[i], white[i]) = (run[i] * each, side[i] * each, foam[i] * each);
        }
        put(&mut self.speed, at + 1, &speed);
        put(&mut self.aside, at + 1, &aside);
        put(&mut self.white, at + 1, &white);
    }

    /// Second order: how water changes within each square. Not beside a wall or the dry.
    #[inline(always)]
    fn within(&mut self, at: usize, part: f32) {
        const FILM: f32 = THIN as f32;
        let [d0, d1, d2] = [0, 1, 2].map(|k| *take(&self.deep, at + k));
        let [f0, f1, f2] = [0, 1, 2].map(|k| *take(&self.ground, at + k));
        let [v0, v1, v2] = [0, 1, 2].map(|k| *take(&self.speed, at + k));
        let [o0, o1, o2] = [0, 1, 2].map(|k| *take(&self.open, at + k));
        let [rise, next] = [0, 1].map(|k| *take(&self.rises, at + k));
        let [press, press_next] = [0, 1].map(|k| *take(&self.press, at + k));
        let [mut higher, mut later] = [[0.0; WIDE]; 2];
        let [mut left_d, mut left_v, mut left_f, mut right_d, mut right_v, mut right_f] = [[0.0; WIDE]; 6];
        for i in 0..WIDE {
            let (d, v) = (d1[i], v1[i]);
            let tops = [f0[i] + d0[i], f1[i] + d, f2[i] + d2[i]];
            let deeper = slope(d - d0[i], d2[i] - d);
            let rises = slope(tops[1] - tops[0] + rise[i], tops[2] - tops[1] + next[i]);
            let faster = slope(v - v0[i], v2[i] - v);
            let thinner = d - 0.5 * part * (v * deeper + d * faster);
            let shallowest = least(least(d0[i], d), d2[i]) * o0[i] * o1[i] * o2[i];
            let smooth = if shallowest > FILM { 1.0 } else { 0.0 };
            let smooth = if thinner > 0.5 * deeper.abs() { smooth } else { 0.0 };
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
        put(&mut self.higher, at, &higher);
        put(&mut self.later, at, &later);
        // Seen from an edge, the square before it lies on its left.
        put(&mut self.before.depth, at + 1, &left_d);
        put(&mut self.before.speed, at + 1, &left_v);
        put(&mut self.before.floor, at + 1, &left_f);
        put(&mut self.after.depth, at, &right_d);
        put(&mut self.after.speed, at, &right_v);
        put(&mut self.after.floor, at, &right_f);
    }

    /// What crosses each edge.
    #[inline(always)]
    fn edges(&mut self, at: usize) {
        let (a, b) = (&self.before, &self.after);
        let (ad, av, af) = (*take(&a.depth, at), *take(&a.speed, at), *take(&a.floor, at));
        let (bd, bv, bf) = (*take(&b.depth, at), *take(&b.speed, at), *take(&b.floor, at));
        let [o0, o1] = [0, 1].map(|k| *take(&self.open, at + k));
        let press = *take(&self.press, at);
        let [mut water, mut before, mut after] = [[0.0; WIDE]; 3];
        for i in 0..WIDE {
            // A wall is the same water coming the other way.
            let a = Side {
                depth: if o0[i] > 0.0 { ad[i] } else { bd[i] },
                speed: if o0[i] > 0.0 { av[i] } else { -bv[i] },
                floor: if o0[i] > 0.0 { af[i] } else { bf[i] },
            };
            let b = Side {
                depth: if o1[i] > 0.0 { bd[i] } else { ad[i] },
                speed: if o1[i] > 0.0 { bv[i] } else { -av[i] },
                floor: if o1[i] > 0.0 { bf[i] } else { af[i] },
            };
            let [passes, pushes_before, pushes_after] = cross(press[i], a, b);
            water[i] = passes * o0[i] * o1[i];
            before[i] = pushes_before * o0[i];
            after[i] = pushes_after * o1[i];
        }
        put(&mut self.water, at, &water);
        put(&mut self.push_before, at, &before);
        put(&mut self.push_after, at, &after);
    }

    /// Adds what passes through the openings.
    fn through(&mut self) {
        for door in &mut self.doors {
            let edge = door.edge;
            // The one inside, in lists that begin with a wall.
            let i = if door.after { edge } else { edge + 1 };
            let press = self.press[edge];
            // As if the way out were always ahead.
            let way = if door.after { 1.0 } else { -1.0 };
            let inside = Side { depth: self.deep[i], speed: way * self.speed[i], floor: self.ground[i] };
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
            (door.yields, door.wide) = (way * (push - wall) * share, share);
            door.goes = water;
        }
        // Holes that lie above each other are in one piece of wall, which can only be taken away once.
        for door in &self.doors {
            let here = self.doors.iter().filter(|other| other.edge == door.edge);
            let wide = here.map(|other| other.wide).sum::<f32>().max(1.0);
            let pushes = if door.after { &mut self.push_before } else { &mut self.push_after };
            pushes[door.edge] += door.yields / wide;
        }
    }

    /// No square gives more than it has.
    #[inline(always)]
    fn no_more_than_there_is(&mut self, at: usize, part: f32) {
        // A little less, because it is worked out in half the digits.
        const NEARLY: f32 = 1.0 - 4.0 * f32::EPSILON;
        let [comes, goes] = [0, 1].map(|k| *take(&self.water, at + k));
        let (deep, open) = (take(&self.deep, at + 1), take(&self.open, at + 1));
        let mut has = [0.0; WIDE];
        for i in 0..WIDE {
            let gives = (most(goes[i], 0.0) + most(-comes[i], 0.0)) * part;
            let part = NEARLY * deep[i] / most(gives, 1e-20);
            // What comes in through a wall is not the wall's own.
            has[i] = if open[i] > 0.0 { least(part, 1.0) } else { 1.0 };
        }
        put(&mut self.has, at + 1, &has);
    }

    /// What the water takes along over each edge.
    #[inline(always)]
    fn carry(&mut self, at: usize) {
        let mut water = *take(&self.water, at);
        let [has, aside, white] = [&self.has, &self.aside, &self.white].map(|list| [0, 1].map(|k| *take(list, at + k)));
        let [mut side, mut foam] = [[0.0; WIDE]; 2];
        for i in 0..WIDE {
            let ahead = water[i] > 0.0;
            water[i] *= if ahead { has[0][i] } else { has[1][i] };
            side[i] = water[i] * if ahead { aside[0][i] } else { aside[1][i] };
            foam[i] = water[i] * if ahead { white[0][i] } else { white[1][i] };
        }
        put(&mut self.water, at, &water);
        put(&mut self.carries_side, at, &side);
        put(&mut self.carries_foam, at, &foam);
    }

    /// What the water that comes in through openings takes along, and what passed through each. Returns what came in and
    /// what left.
    fn brought(&mut self, part: f64, flows: &mut [f64], weight: f64) -> [f64; 2] {
        let mut book = [0.0; 2];
        for (n, door) in self.doors.iter().enumerate() {
            // The square inside may not have had as much as they would have let out.
            let inside = if door.after { door.edge } else { door.edge + 1 };
            let out = self.water[door.edge] * if door.after { 1.0 } else { -1.0 } > 0.0;
            let had = if out { self.has[inside] } else { 1.0 };
            flows[door.number] -= f64::from(door.goes * had) * weight;
            if self.doors[..n].iter().any(|other| other.edge == door.edge) {
                continue;
            }
            let way = if door.after { 1.0 } else { -1.0 };
            let out = f64::from(self.water[door.edge]) * f64::from(way) * part;
            book[usize::from(out > 0.0)] += out.abs();
            if out < 0.0 {
                let here = self.doors.iter().filter(|other| other.edge == door.edge);
                let sum =
                    |what: fn(&Door) -> f64| here.clone().map(|d| (-d.goes).max(0.0) * what(d) as f32).sum::<f32>();
                self.carries_side[door.edge] = -way * sum(|door| door.speed[1]);
                self.carries_foam[door.edge] = -way * sum(|door| door.foam);
            }
        }
        book
    }

    /// All but the depths, which change in full.
    #[inline(always)]
    fn change(&mut self, at: usize, part: f32) {
        let press = [0, 1].map(|k| *take(&self.press, at + k));
        let (after, before) = (*take(&self.push_after, at), *take(&self.push_before, at + 1));
        let (higher, later) = (*take(&self.higher, at), *take(&self.later, at));
        let [side, foam] = [&self.carries_side, &self.carries_foam].map(|list| [0, 1].map(|k| *take(list, at + k)));
        let open = *take(&self.open, at + 1);
        let mut new = [&self.run, &self.side, &self.foam].map(|list| *take(list, at));
        for i in 0..WIDE {
            let part = part * open[i];
            let press = 0.5 * (press[0][i] + press[1][i]);
            new[0][i] += (after[i] + before[i] - press * later[i] * higher[i]) * part;
            new[1][i] += (side[0][i] - side[1][i]) * part;
            new[2][i] += (foam[0][i] - foam[1][i]) * part;
        }
        put(&mut self.run, at, &new[0]);
        put(&mut self.side, at, &new[1]);
        put(&mut self.foam, at, &new[2]);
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
            depth: vec![0.0; squares.len()],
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
        self.run[0][index] += (depth * speed[0]) as f32;
        self.run[1][index] += (depth * speed[1]) as f32;
        self.foam[index] += (depth * foam.clamp(0.0, 1.0)) as f32;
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
        let press = press.into_iter().fold(0.0, f64::max) as f32;
        let mut fastest = [0.0; WIDE];
        let lists = (self.depth[self.wet()].chunks(WIDE))
            .zip(self.run[0][self.wet()].chunks(WIDE).zip(self.run[1][self.wet()].chunks(WIDE)));
        for (depths, (x, z)) in lists {
            let mut block = [[0.0; WIDE]; 3];
            depths.iter().zip(&mut block[0]).for_each(|(depth, to)| *to = *depth as f32);
            block[1][..x.len()].copy_from_slice(x);
            block[2][..z.len()].copy_from_slice(z);
            for i in 0..WIDE {
                let [depth, x, z] = block.map(|list| list[i]);
                let speed = most(x.abs(), z.abs()) / most(depth, 1e-20) + (press * depth).sqrt();
                fastest[i] = most(fastest[i], if depth > THIN as f32 { speed } else { 0.0 });
            }
        }
        f64::from(fastest.into_iter().fold(0.0, f32::max))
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
            line.begin(count);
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
                    goes: 0.0,
                    yields: 0.0,
                    wide: 0.0,
                });
            }
            for (k, i) in squares.clone().enumerate() {
                let floor = self.floor[i] as f32;
                (line.deep[k + 1], line.ground[k + 1]) = (self.depth[i] as f32, floor);
                line.open[k + 1] = if floor < SOLID { 1.0 } else { 0.0 };
                line.depth.push(self.depth[i]);
            }
            for (list, all) in
                [(&mut line.run, &self.run[runs]), (&mut line.side, &self.run[sides]), (&mut line.foam, &self.foam)]
            {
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
        let dt = dt as f32;
        // What turns about its own upright axis leaves running water behind.
        let swerve = 2.0 * felt.turns.y as f32 * dt;
        let wet = self.wet();
        // Speeds, with a dry row before the first and after the last. A film counts for little.
        let mut speeds = [0, 1].map(|_| vec![0.0_f32; wet.len() + 2 * across]);
        for (speeds, run) in speeds.iter_mut().zip(&self.run) {
            for ((speed, run), depth) in
                speeds[across..].iter_mut().zip(&run[wet.clone()]).zip(&self.depth[wet.clone()])
            {
                *speed = run / most(*depth as f32, 0.02);
            }
        }
        let mut whiter = vec![0.0_f32; wet.len()];
        {
            let around = 1.0 / (2.0 * self.squares.size);
            let all = wet.len();
            let (x, z) = (&speeds[0][across - 1..], &speeds[1][..]);
            let (x0, x1, x2) = (&x[..all], &x[1..][..all], &x[2..][..all]);
            let (z0, z1, z2) = (&z[..all], &z[across..][..all], &z[2 * across..][..all]);
            for (i, (white, depth)) in whiter.iter_mut().zip(&self.depth[wet.clone()]).enumerate() {
                // Water that runs into itself tumbles, and so does a thin layer that shoots along.
                let depth = *depth as f32;
                let meets = most((x0[i] - x2[i] + z0[i] - z2[i]) * around - 1.2, 0.0);
                let speed = (x1[i] * x1[i] + z1[i] * z1[i]).sqrt();
                let shoots = speed / (GRAVITY as f32 * most(depth, 0.005)).sqrt() - 1.8;
                let shoots = least(most(shoots, 0.0), 1.0) * most(speed - 1.5, 0.0);
                *white = if depth < 0.005 { 0.0 } else { (0.9 * meets + 0.35 * shoots) * dt };
            }
        }
        let takes = self.soaks * f64::from(dt);
        let (drag, fades) = (self.drag as f32, 1.0 - dt / FOAM_LASTS as f32);
        let [run_x, run_z] = &mut self.run;
        let runs = run_x[wet.clone()].iter_mut().zip(&mut run_z[wet.clone()]);
        let depths = self.depth[wet.clone()].iter_mut().zip(&mut self.foam[wet.clone()]);
        let mut soaked = 0.0;
        for (((x, z), (deep, foam)), white) in runs.zip(depths).zip(&whiter) {
            let had = *deep;
            let has = if had > takes { had - takes } else { 0.0 };
            soaked += had - has;
            *deep = has;
            let depth = has as f32;
            // Too thin to run on.
            let runs = if has > THIN { 1.0 } else { 0.0 };
            let each = 1.0 / most(depth, THIN as f32);
            let rest = runs * depth / most(had as f32, THIN as f32);
            let (a, b) = (*x * rest, *z * rest);
            let speed = (a * a + b * b).sqrt() * each;
            let slows = 1.0 / (1.0 + dt * each * (drag * speed + 3.0 * VISCOSITY as f32 * each));
            (*x, *z) = ((a - swerve * b) * slows, (b + swerve * a) * slows);
            let left = *foam * fades;
            *foam = least(most(left + white * most(depth - left, 0.0), 0.0), depth);
        }
        self.book.soaked += soaked * self.area();
        self.book.left += soaked * self.area();
        let mut rows = (self.rows[0]..self.rows[1])
            .filter(|row| self.depth[row * across..(row + 1) * across].iter().any(|depth| *depth > 0.0));
        self.rows = rows.next().map_or([0, 0], |first| [first, rows.next_back().unwrap_or(first) + 1]);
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
                    foam: self.foam[i] / depth as f32,
                    speed: [0, 1].map(|k| self.run[k][i] / depth as f32),
                };
            }
        }
    }
}
