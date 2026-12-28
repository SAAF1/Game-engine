//! Loose water: pieces of a few litres in a [`Tank`], a box of cells with walls that moves about. A wave over an edge, a
//! puddle, a stream through a hole and a flooded room are all the same pieces with the same rules.
//!
//! It knows neither what holds the water nor weather. Metres, seconds, +Y up in the box's own space. Amounts are whole
//! millilitres, so a sum of them is exact. One step is give, press, take: each piece gives its water and speed to the
//! cells around it, the cells work out a pressure that only pushes and lets none be fuller than full, and each piece
//! takes its new speed from them. That is FLIP of Zhu and Bridson 2005 (Animating sand as a fluid), with the one-sided
//! pressure of Narain and others 2010 (Free-flowing granular materials with two-way solid coupling).
//!
//! It gives the same bits on every machine: one fixed order, and nothing but sums, products, quotients and roots.

mod book;
mod climb;
mod door;
#[allow(clippy::needless_range_loop)] // Axes index many arrays at once.
mod give;
#[allow(clippy::needless_range_loop)]
mod press;
#[allow(clippy::needless_range_loop)]
mod take;

pub use crate::basin::Felt;
pub use book::{Book, Form};
pub use climb::Climb;
pub use door::{Door, Outside};

use eng_core::{DVec3, Vec3, Vec4};
use press::Row;
use serde::{Deserialize, Serialize};

/// What fills a cell of a [`Tank`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Air and water.
    #[default]
    Free,
    Wall,
    /// Beyond an opening: pieces that get here leave.
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Side of a cell, metres.
    pub cell: f32,
    /// Water in a piece, millilitres. Four of them should fill a cell.
    pub piece: u32,
    /// Most pieces at once. Water that finds no room stays where it was.
    pub most: usize,
    /// How often pressure is worked out again in a step, and how often the room that crowded pieces need.
    pub rounds: u32,
    pub room_rounds: u32,
    /// What part of its own speed a piece in water keeps. The rest it shares with those around it.
    pub lively: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { cell: 0.2, piece: 2000, most: 40_000, rounds: 30, room_rounds: 15, lively: 0.97 }
    }
}

/// The cells of a box: x runs fastest, then y, then z.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cells {
    pub count: [usize; 3],
    /// The low corner in the box's space.
    pub corner: Vec3,
}

impl Cells {
    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn len(&self) -> usize {
        self.count.iter().product()
    }

    /// From one cell to the next along each axis.
    fn strides(&self) -> [usize; 3] {
        [1, self.count[0], self.count[0] * self.count[1]]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    /// From the low corner of the cells.
    pub place: Vec3,
    pub speed: Vec3,
    /// Millilitres of water.
    pub amount: u32,
    /// How white it is, 0 to 1.
    pub air: f32,
    /// 0 alone in the air, 1 in water that rests on something.
    pub rests: f32,
    /// Never used twice.
    pub id: u32,
    /// Below [`Settings::most`], its own as long as it lives, and then another's.
    pub slot: u32,
    /// How it stretches and spins: how much faster water runs a metre further along x, y and z, 1/s. Alone in the air it
    /// keeps what it had. Zero where [`Water::deep`], for nobody sees it there.
    pub stretch: [Vec3; 3],
}

/// The water in a cell after a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Water {
    /// In its middle.
    pub speed: Vec3,
    /// 1 is full. It can be a little more.
    pub full: f32,
    /// How surely it lies on something, 0 to 1.
    pub rests: f32,
    /// Where the surface above it is, metres from the low corner of the cells along the axis nearest to the pull, see
    /// [`Tank::down`]. It counts all water right above and below it.
    pub level: f32,
    /// How white the pieces in it were, 0 to 1, and 0 without any.
    pub air: f32,
    /// As good as full, with nothing but such cells and walls at its six sides: no air is near.
    pub deep: bool,
}

/// Water that comes in at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Put {
    /// The middle of it in the box's space, and half its size.
    pub place: Vec3,
    pub half: Vec3,
    pub speed: Vec3,
    /// Millilitres.
    pub amount: u32,
    pub air: f32,
    /// How many seconds it has been coming for: that far along their way the pieces are spread. 0 for all at once.
    pub over: f32,
}

/// What the water does to the box: newtons, and newton metres around the origin of its space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub force: DVec3,
    pub turn: DVec3,
}

/// The water at a place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Here {
    /// How much stands above and below it, metres.
    pub depth: f32,
    pub speed: Vec3,
}

/// The parts of a step, for whoever times them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Give,
    Press,
    Take,
}

/// What a cell holds during a step. Speeds are those through its three low faces, everything else is about its middle.
/// Amounts are parts of what fits in.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C, align(32))]
struct Node {
    speed: [f32; 3],
    fill: f32,
    mass: [f32; 3],
    /// How surely it lies on something, 0 to 1.
    rests: f32,
}

/// What a step changes, side by side as pieces read it.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C, align(64))]
struct Change {
    /// For each low face its speed, how much of that is new, how far crowded pieces are moved through it, in cells, and
    /// 1 if water can touch it, else 0. In this order so that all four are worked on at once.
    faces: [Vec4; 3],
    /// What its own depth presses with, m²/s².
    weight: f32,
    /// Of the pieces in it: how much water, in parts of a cell, and that times how white it is.
    water: f32,
    white: f32,
}

const SPEED: usize = 0;
const GAIN: usize = 1;
const ROOM: usize = 2;
const TOUCHED: usize = 3;

/// Less than this part of a cell doesn't count as water that stands or rests on other water.
const THIN: f32 = 0.004;
/// Under a cell this full nothing can be seen. In a room that rolls the cells deep down go up and down by a fifth.
const HIDES: f32 = 0.75;

const WALL: u8 = 1;
const OUT: u8 = 2;
/// One of the eight cells from here on up is a wall.
const NEAR: u8 = 4;
/// The cell lies at the edge of a wall: beside a face of it that is open is one that a wall shuts.
const BESIDE: u8 = 8;
/// Every other cell, like on a chess board.
const BLACK: u8 = 16;

/// Steps between two sortings of the pieces.
const SORTS: u32 = 8;

/// A box with water in it.
#[derive(Clone)]
pub struct Tank {
    settings: Settings,
    cells: Cells,
    flags: Vec<u8>,
    pieces: Vec<Piece>,
    left: Vec<Piece>,
    /// See [`Tank::climb`]. The two go together.
    climbing: Vec<Piece>,
    ways: Vec<climb::Way>,
    climbed: Vec<Piece>,
    /// Millilitres that stick to the walls around each cell.
    wet: Vec<u16>,
    book: Book,
    push: Push,
    /// The axis nearest to the pull, and whether down is towards its low end.
    down: (usize, bool),
    /// Pressure from the last step, to begin the next one with.
    pressed: Vec<f32>,
    steps: u32,
    next: u32,
    /// Slots that nobody has. The last one is given out first.
    slots_left: Vec<u32>,
    doors: Vec<Door>,
    /// Millilitres that have come to each door and are less than a piece.
    owed: Vec<f32>,
    /// For each cell beyond the box what the water there presses with and what its own height does, m²/s², and those cells
    /// where it isn't 0.
    outside: Vec<[f32; 2]>,
    stood: Vec<u32>,

    // Room to work in. Nothing of it matters after a step.
    nodes: Vec<Node>,
    changes: Vec<Change>,
    /// Cells with water around them, one bit each, and as a list.
    marks: Vec<u64>,
    active: Vec<u32>,
    /// The [`BLACK`] ones and then the others.
    rows: Vec<Row>,
    /// Faces that water outside pushes on, their axis, and how much.
    leans: Vec<(u32, u32, f32)>,
    press: Vec<f32>,
    /// The row of each cell, 0 for none.
    slots: Vec<u32>,
    counts: Vec<u32>,
    sorted: Vec<Piece>,
}

impl Tank {
    /// `kind` tells what is in the cell with these numbers along x, y and z. The outermost ones hold no water: those that
    /// are called free are taken for [`Kind::Out`].
    pub fn new(settings: Settings, cells: Cells, kind: impl Fn([usize; 3]) -> Kind) -> Self {
        let [across, high, long] = cells.count;
        assert!(cells.count.iter().all(|count| *count >= 3) && cells.len() < u32::MAX as usize, "{cells:?}");
        let mut flags = Vec::with_capacity(cells.len());
        for z in 0..long {
            for y in 0..high {
                for x in 0..across {
                    let edge = x == 0 || y == 0 || z == 0 || x + 1 == across || y + 1 == high || z + 1 == long;
                    let kind = match kind([x, y, z]) {
                        Kind::Wall => WALL,
                        Kind::Out => OUT,
                        Kind::Free => {
                            if edge {
                                OUT
                            } else {
                                0
                            }
                        }
                    };
                    flags.push(if (x + y + z).is_multiple_of(2) { kind | BLACK } else { kind });
                }
            }
        }
        let all = cells.len();
        let [_, row, layer] = cells.strides();
        for i in 0..all.saturating_sub(1 + row + layer) {
            let corners = [0, 1, row, row + 1, layer, layer + 1, layer + row, layer + row + 1];
            if corners.iter().any(|corner| flags[i + corner] & WALL > 0) {
                flags[i] |= NEAR;
            }
        }
        for z in 1..long - 1 {
            for y in 1..high - 1 {
                for x in 1..across - 1 {
                    let i = x + row * y + layer * z;
                    let steps = [1, row, layer];
                    let walls = |face: usize, step: usize| [face, face - step].map(|cell| flags[cell] & WALL > 0);
                    let edge = (0..3).any(|lane| {
                        let step = steps[lane];
                        let (across, up) = (steps[(lane + 1) % 3], steps[(lane + 2) % 3]);
                        [i, i + step].into_iter().any(|face| {
                            let around = (0..9).map(|n| face - across - up + n % 3 * across + n / 3 * up);
                            walls(face, step) == [false; 2]
                                && around
                                    .into_iter()
                                    .any(|near| matches!(walls(near, step), [true, false] | [false, true]))
                        })
                    });
                    if edge {
                        flags[i] |= BESIDE;
                    }
                }
            }
        }
        let free = |i: usize| flags[i] & (WALL | OUT) == 0;
        let mut doors = Vec::new();
        for inside in (0..all).filter(|i| free(*i)) {
            for (axis, stride) in [1, row, layer].into_iter().enumerate() {
                // Every free cell has six neighbours.
                for (outside, high) in [(inside - stride, false), (inside + stride, true)] {
                    if flags[outside] & OUT > 0 {
                        doors.push(Door { inside, outside, axis, high });
                    }
                }
            }
        }
        // As many cells as pieces can touch, or all of them.
        let busy = all.min(settings.most * 27);
        Self {
            settings,
            cells,
            flags,
            pieces: Vec::with_capacity(settings.most),
            left: Vec::with_capacity(settings.most),
            climbing: Vec::new(),
            ways: Vec::new(),
            climbed: Vec::new(),
            wet: vec![0; all],
            book: Book::default(),
            push: Push::default(),
            down: (1, true),
            pressed: vec![0.0; all],
            steps: 0,
            next: 0,
            slots_left: (0..settings.most as u32).rev().collect(),
            owed: vec![0.0; doors.len()],
            doors,
            outside: vec![[0.0; 2]; all],
            stood: Vec::new(),
            nodes: vec![Node::default(); all],
            changes: vec![Change::default(); all],
            marks: vec![0; all / 64 + 2],
            active: Vec::with_capacity(busy),
            rows: Vec::with_capacity(busy + 1),
            leans: Vec::new(),
            press: Vec::with_capacity(busy + 1),
            slots: vec![0; all],
            counts: vec![0; all + 1],
            sorted: Vec::with_capacity(settings.most),
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn cells(&self) -> &Cells {
        &self.cells
    }

    /// Their places count from [`Cells::corner`].
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// Those that left in the last step. The book already counts them as gone.
    pub fn left(&self) -> &[Piece] {
        &self.left
    }

    /// Millilitres on the walls around each cell.
    pub fn wet(&self) -> &[u16] {
        &self.wet
    }

    pub fn book(&self) -> &Book {
        &self.book
    }

    /// What the water did to the box in the last step.
    pub fn push(&self) -> Push {
        self.push
    }

    /// Cells that were pressed on in the last step.
    pub fn full(&self) -> usize {
        self.rows.len().saturating_sub(1)
    }

    /// Takes water in as pieces of about the usual size and returns how much, millilitres: what lies in a wall or beyond
    /// the box, or finds no room, stays with the caller. Gather less than a piece before you put it in.
    pub fn put(&mut self, put: &Put) -> u32 {
        let count = (put.amount / self.settings.piece).max(1);
        let mut came = 0;
        if put.amount == 0 {
            return 0;
        }
        for n in 0..count {
            if self.pieces.len() + self.climbing.len() >= self.settings.most {
                break;
            }
            let id = self.next;
            self.next = self.next.wrapping_add(1);
            let part = |k: u32| 2.0 * random(id.wrapping_mul(4).wrapping_add(k)) - 1.0;
            let way = put.speed * put.over * 0.5 * (part(3) + 1.0);
            let place = put.place + put.half * Vec3::new(part(0), part(1), part(2)) + way - self.cells.corner;
            // The first ones take what doesn't go into equal parts.
            let amount = put.amount / count + u32::from(n < put.amount % count);
            if self.cell(place).is_none_or(|cell| self.flags[cell] & (WALL | OUT) > 0) || !put.speed.is_finite() {
                continue;
            }
            let slot = self.slots_left.pop().expect("as many slots as pieces");
            self.pieces.push(Piece { place, speed: put.speed, amount, air: put.air, id, slot, ..Piece::default() });
            came += amount;
        }
        self.book.shift(came.into(), Form::Sea, Form::Pieces);
        came
    }

    /// Takes up to so many millilitres out, the lowest first and none from above this height in the box's space, and
    /// returns how much that was.
    pub fn draw(&mut self, amount: u32, highest: f32) -> u32 {
        let highest = highest - self.cells.corner.y;
        let mut rest = amount;
        while rest > 0 {
            let height = |n: &usize| self.pieces[*n].place.y;
            let low = (0..self.pieces.len()).filter(|n| height(n) <= highest);
            let Some(n) = low.min_by(|a, b| height(a).total_cmp(&height(b))) else { break };
            let much = rest.min(self.pieces[n].amount);
            rest -= much;
            self.pieces[n].amount -= much;
            if self.pieces[n].amount == 0 {
                self.slots_left.push(self.pieces.remove(n).slot);
            }
        }
        self.book.shift((amount - rest).into(), Form::Pieces, Form::Sea);
        amount - rest
    }

    /// The water at a place in the box's space, as the last step found it.
    pub fn at(&self, place: Vec3) -> Here {
        let Some(cell) = self.cell(place - self.cells.corner) else { return Here::default() };
        let (depth, _) = self.column(cell);
        if depth == 0.0 {
            return Here::default();
        }
        Here { depth, speed: self.speed(cell) }
    }

    /// How much water stands right above and below this cell, metres, and the lowest cell of it along that axis.
    fn column(&self, cell: usize) -> (f32, usize) {
        let stride = self.cells.strides()[self.down.0];
        // From here both ways until there is no water.
        let fill = |i: &usize| self.nodes[*i].fill;
        let wet = |i: &usize| *i < self.nodes.len() && fill(i) > THIN;
        let up = std::iter::successors(Some(cell), |i| Some(i + stride)).take_while(wet);
        let down = std::iter::successors(cell.checked_sub(stride), |i| i.checked_sub(stride)).take_while(wet);
        let (mut sum, mut lowest) = (0.0, cell);
        for i in up.chain(down) {
            sum += least(fill(&i), 1.0);
            lowest = lowest.min(i);
        }
        (sum * self.settings.cell, lowest)
    }

    /// The axis nearest to the pull in the last step, and whether the pull is towards its low end.
    pub fn down(&self) -> (usize, bool) {
        self.down
    }

    /// What is in the cell with this number.
    pub fn kind(&self, cell: usize) -> Kind {
        match self.flags[cell] & (WALL | OUT) {
            0 => Kind::Free,
            WALL => Kind::Wall,
            _ => Kind::Out,
        }
    }

    /// The numbers of the cells that water was in or next to in the last step, upwards, and what is there. All others are
    /// empty.
    pub fn waters(&self) -> impl Iterator<Item = (usize, Water)> {
        self.active.iter().map(|cell| (*cell as usize, self.water(*cell as usize)))
    }

    /// In the middle of a cell.
    fn speed(&self, cell: usize) -> Vec3 {
        let node = &self.nodes[cell];
        let strides = self.cells.strides();
        Vec3::from_array(std::array::from_fn(|axis| {
            let Some(next) = self.nodes.get(cell + strides[axis]) else { return 0.0 };
            let mass = node.mass[axis] + next.mass[axis];
            if mass > 0.0 {
                (node.speed[axis] * node.mass[axis] + next.speed[axis] * next.mass[axis]) / mass
            } else {
                0.0
            }
        }))
    }

    fn water(&self, cell: usize) -> Water {
        let node = &self.nodes[cell];
        let strides = self.cells.strides();
        let (depth, lowest) = self.column(cell);
        let (axis, low) = self.down;
        let along = |cell: usize| (cell / strides[axis] % self.cells.count[axis]) as f32 * self.settings.cell;
        let level = if low {
            along(lowest) + depth
        } else {
            // It hangs from the other end.
            let filled = (0..).map(|n| lowest + n * strides[axis]);
            let wet = |i: &usize| self.nodes.get(*i).is_some_and(|node| node.fill > THIN);
            along(lowest) + filled.take_while(wet).count() as f32 * self.settings.cell - depth
        };
        let change = &self.changes[cell];
        let air = if change.water > 0.0 { change.white / change.water } else { 0.0 };
        let deep = deep(&self.nodes, &self.flags, strides, cell);
        Water { speed: self.speed(cell), full: node.fill, rests: node.rests, level, air, deep }
    }

    /// The cell around a place that counts from the low corner.
    fn cell(&self, place: Vec3) -> Option<usize> {
        let at = place / self.settings.cell;
        let [across, high, long] = self.cells.count;
        let inside = at.x >= 0.0 && at.y >= 0.0 && at.z >= 0.0;
        // Casting cuts off, and what is too large stays large.
        let [x, y, z] = [at.x as usize, at.y as usize, at.z as usize];
        (inside && x < across && y < high && z < long).then(|| x + across * (y + high * z))
    }

    /// Moves everything on by `dt` seconds.
    pub fn step(&mut self, felt: &Felt, dt: f32) {
        self.step_in_parts(felt, dt, |_| {});
    }

    /// The same, and tells after each part that it is done.
    pub fn step_in_parts(&mut self, felt: &Felt, dt: f32, mut done: impl FnMut(Part)) {
        self.rise(felt, dt);
        if self.steps.is_multiple_of(SORTS) {
            self.sort();
        }
        self.give(felt, dt);
        done(Part::Give);
        self.press(felt, dt);
        done(Part::Press);
        self.take(dt);
        self.clear_outside();
        self.steps = self.steps.wrapping_add(1);
        done(Part::Take);
    }

    /// By cell, so that neighbours in the box are neighbours in memory.
    fn sort(&mut self) {
        let (cell, [_, row, layer]) = (1.0 / self.settings.cell, self.cells.strides());
        let at = |piece: &Piece| {
            let at = piece.place * cell;
            at.x as usize + row * (at.y as usize) + layer * (at.z as usize)
        };
        self.counts.fill(0);
        for piece in &self.pieces {
            self.counts[at(piece) + 1] += 1;
        }
        let mut sum = 0;
        for count in &mut self.counts {
            sum += *count;
            *count = sum;
        }
        self.sorted.clear();
        self.sorted.resize(self.pieces.len(), Piece::default());
        for piece in &self.pieces {
            let place = &mut self.counts[at(piece)];
            self.sorted[*place as usize] = *piece;
            *place += 1;
        }
        std::mem::swap(&mut self.pieces, &mut self.sorted);
    }

    /// A number that is the same for the same water, on every machine.
    pub fn check(&self) -> u64 {
        let mut sum = 0xcbf2_9ce4_8422_2325_u64;
        let mut add = |bits: u32| sum = (sum ^ u64::from(bits)).wrapping_mul(0x0100_0000_01b3);
        for piece in self.pieces.iter().chain(&self.climbing) {
            for x in piece.place.to_array().into_iter().chain(piece.speed.to_array()) {
                add(x.to_bits());
            }
            for part in [piece.amount, piece.air.to_bits(), piece.id] {
                add(part);
            }
        }
        self.wet.iter().for_each(|wet| add((*wet).into()));
        sum
    }
}

/// Whether this cell is as good as full and has only such cells and walls around it.
#[inline(always)]
fn deep(nodes: &[Node], flags: &[u8], strides: [usize; 3], cell: usize) -> bool {
    let shut = |i: usize| flags[i] & WALL > 0 || nodes[i].fill >= HIDES;
    nodes[cell].fill >= HIDES
        && strides.iter().all(|stride| cell >= *stride && cell + stride < nodes.len())
        && strides.iter().all(|stride| shut(cell - stride) && shut(cell + stride))
}

/// 0 to 1, a different one for each number.
fn random(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9e37_79b9);
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    ((x ^ (x >> 16)) >> 8) as f32 / 16_777_216.0
}

/// `f32::min` and `f32::max` may return either zero, by machine. These don't.
fn least(a: f32, b: f32) -> f32 {
    if b < a { b } else { a }
}

fn most(a: f32, b: f32) -> f32 {
    if b > a { b } else { a }
}
