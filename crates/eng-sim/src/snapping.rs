//! Sticks that snap where they were hit, and the marks of blows that didn't get that far: `docs/specs/BREAKING.md`, rules 2
//! and 3. A break is a short note. What is left of the stick follows from it, and is cut again when a save is loaded.

use crate::blows::LEAST;
use crate::letting_go::Stored;
use crate::pieces::{Kit, weigh};
use crate::*;
use eng_assets::{Fastening, HeldBy};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

mod front;
mod knocked;
mod section;
pub(crate) use front::Met;
pub(crate) use knocked::{Flies, Knocked, Pressed, Pushed};
pub(crate) use section::Fill;

/// Of which kind a break is. Others, such as for glass or sheet metal, get their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BreakKind {
    /// A stick broke across its long direction.
    Snap,
    /// Something brittle cracked through where a blow landed, however long it is.
    Crack,
}

/// Where and how a piece broke. All in the space of the thing it was made in.
///
/// Both ends are torn: `splinters` says how far, `slant` and `pulled` which way, and whoever draws them takes all else from
/// `seed`, so that they fit each other.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapped {
    pub kind: BreakKind,
    pub piece: PieceName,
    /// What it broke into, the lower end first.
    pub into: [PieceName; 2],
    /// How far from the low end of the whole piece, along its long direction, m.
    pub along: f64,
    /// How far the break leans from square, radians.
    pub slant: f64,
    /// The side that was pulled, with length 1. The longest splinters are there.
    pub pulled: DVec3,
    /// How long they are, m.
    pub splinters: f64,
    pub seed: u64,
    /// The notches that it broke at, from either side. What blows had cut through already is smooth, and only the rest is
    /// torn.
    #[serde(default, skip_serializing_if = "is_torn_only")]
    pub notches: [Option<Scar>; 2],
}

fn is_torn_only(notches: &[Option<Scar>; 2]) -> bool {
    *notches == [None; 2]
}

/// A piece, or a stretch of one, that blows have left marks on or torn: all that it takes to draw it. In the space of the
/// thing it is in.
#[derive(Clone, Debug, PartialEq)]
pub struct Worn {
    pub piece: PieceName,
    /// Which solids of the thing's [`Parts`] it is.
    pub parts: Range<u32>,
    /// The solids of the whole piece, as it was made.
    pub made: Arc<Vec<(Pose, Shape)>>,
    /// Along the piece, then square to it, each with length 1.
    pub axes: [DVec3; 3],
    /// Where the whole piece begins on each of them, and how far it goes, m.
    pub low: [f64; 3],
    pub size: [f64; 3],
    /// From where to where this goes, like [`Snapped::along`].
    pub reach: [f64; 2],
    /// How it broke at either end, if it did.
    pub ends: [Option<Snapped>; 2],
    pub scars: Vec<Scar>,
    pub inside: blows::Inside,
    /// Whether something bends it, so that it has to be drawn with a bend: see [`Frame::bent`].
    pub bends: bool,
}

/// A break in the step in which it happened, see [`Frame::snapped`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnapReport {
    pub snapped: Snapped,
    /// In the world.
    pub place: DVec3,
    /// The way the blow went, in the world, with length 1.
    pub direction: DVec3,
    /// Who or what did it, if anybody knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Name>,
    /// Its material.
    pub of: String,
    /// The push at which it broke, N.
    pub load: f64,
    /// What the bend set free, without what tearing took.
    #[serde(default, skip_serializing_if = "Stored::is_nothing")]
    pub stored: Stored,
}

/// How many scars a piece keeps. One more goes into the nearest of them.
const SCARS: usize = 4;
/// A scar knows its depth in so many strips side by side.
pub(crate) const STRIPS: usize = 8;

/// A notch across a piece that blows have left. The next one there starts at its bottom.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scar {
    /// Like [`Snapped::along`].
    pub along: f64,
    /// Out of the face it is in, with length 1, in the thing's own space.
    pub face: DVec3,
    /// How deep it is, m, in strips of the same width from one side of the face to the other.
    pub deep: [f64; STRIPS],
}

impl Scar {
    pub fn deepest(&self) -> f64 {
        self.deep.iter().copied().fold(0.0, f64::max)
    }

    /// How far along the piece it is open to either side, m.
    pub fn open(&self) -> f64 {
        0.01 + self.deepest() / 2.0
    }
}

/// Where something that a thing was made with isn't part of it any more, in the thing's own space.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    /// What was there.
    pub piece: PieceName,
    /// Its middle.
    pub place: DVec3,
    /// The way through, along which the piece was thinnest. With length 1, like the next.
    pub through: DVec3,
    pub along: DVec3,
    /// How far it goes along that, and square to it, m.
    pub long: f64,
    pub wide: f64,
}

/// A piece as something long: which way it runs and how big it is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stick {
    /// Along it, then square to it, each with length 1.
    pub axes: [DVec3; 3],
    /// Where it begins on each of them, and how far it goes, m.
    pub low: [f64; 3],
    pub size: [f64; 3],
    /// What of that box it fills, for a bend along each of the two axes square to it.
    pub fills: [Fill; 2],
}

impl Stick {
    pub fn of(piece: &eng_assets::Piece) -> Self {
        let turn = DMat3::from_quat(piece.solid.first().map_or(DQuat::IDENTITY, |(pose, _)| pose.rotation));
        let own = [turn.x_axis, turn.y_axis, turn.z_axis];
        let around = |axis: DVec3| {
            let ends = piece.solid.iter().map(|(pose, shape)| reaches(pose, shape, axis));
            ends.fold((f64::INFINITY, f64::NEG_INFINITY), |all, one| (all.0.min(one.0), all.1.max(one.1)))
        };
        let long = |axis: &DVec3| {
            let (low, high) = around(*axis);
            high - low
        };
        let longest = || own.into_iter().reduce(|a, b| if long(&b) > long(&a) * (1.0 + 1e-9) { b } else { a });
        let first = piece.grain.or_else(longest).unwrap_or(DVec3::X).normalize();
        let first = first * first[first.abs().max_position()].signum();
        // The two of its own axes that lie least along the first, made square to it.
        let along = own.map(|axis| axis.dot(first).abs());
        let most = (0..3).fold(0, |most, i| if along[i] > along[most] { i } else { most });
        let second = own[(most + 1) % 3].reject_from_normalized(first).normalize();
        let axes = [first, second, first.cross(second)];
        let ends = axes.map(around);
        let (low, size) = (ends.map(|(low, _)| low), ends.map(|(low, high)| high - low));
        Self { axes, low, size, fills: section::fills(piece, &axes, &low, &size) }
    }

    /// Long enough to break across: a stick, or a thin sheet.
    pub fn is_long(&self) -> bool {
        let [long, one, other] = self.size;
        long >= 2.0 * one.max(other) || long >= 10.0 * one.min(other)
    }

    /// From its low corner, m.
    pub fn place(&self, at: DVec3) -> [f64; 3] {
        [0, 1, 2].map(|i| self.axes[i].dot(at) - self.low[i])
    }
}

/// From where to where a solid goes along a direction.
fn reaches(pose: &Pose, shape: &Shape, axis: DVec3) -> (f64, f64) {
    let (middle, own) = (pose.position.dot(axis), pose.rotation.inverse() * axis);
    let half = match shape {
        Shape::Box { half } => half.as_dvec3().dot(own.abs()),
        Shape::Sphere { radius } => f64::from(*radius),
        Shape::Capsule { half_height, radius } => f64::from(*half_height) * own.y.abs() + f64::from(*radius),
        _ => {
            let ends = corners(shape).into_iter().map(|corner| corner.dot(own));
            return ends.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), end| {
                (low.min(middle + end), high.max(middle + end))
            });
        }
    };
    (middle - half, middle + half)
}

/// The corners of a solid. What is round gets some.
pub(crate) fn corners(shape: &Shape) -> Vec<DVec3> {
    let sides = |signs: [f64; 2], half: DVec3| signs.map(|x| signs.map(|y| signs.map(|z| DVec3::new(x, y, z) * half)));
    let ball = |radius: f64, up: f64| {
        let rings = (-3..=3).map(|ring| f64::from(ring) * std::f64::consts::FRAC_PI_6);
        rings.flat_map(move |lean| {
            (0..12).map(move |i| {
                let (z, x) = (f64::from(i) * std::f64::consts::FRAC_PI_6).sin_cos();
                let side = if lean < 0.0 { -up } else { up };
                DVec3::new(x * lean.cos(), lean.sin(), z * lean.cos()) * radius + DVec3::Y * side
            })
        })
    };
    match shape {
        Shape::Box { half } => sides([-1.0, 1.0], half.as_dvec3()).into_iter().flatten().flatten().collect(),
        Shape::Hull { points } => points.iter().map(|point| point.as_dvec3()).collect(),
        Shape::Sphere { radius } => ball(f64::from(*radius), 0.0).collect(),
        Shape::Capsule { half_height, radius } => {
            let (up, radius) = (f64::from(*half_height), f64::from(*radius));
            let middle = ball(radius, -up).skip(36).take(12).chain(ball(radius, up).skip(36).take(12));
            ball(radius, up).chain(middle).collect()
        }
        _ => Vec::new(),
    }
}

/// Sorts pieces, each of which is there once and below `all`. Ticking them off on a list of all is quicker, unless they are
/// few.
fn put_in_order(pieces: &mut Vec<u32>, all: u32) {
    if pieces.len() < all as usize / 16 {
        return pieces.sort_unstable();
    }
    let mut among = vec![false; all as usize];
    pieces.iter().for_each(|piece| among[*piece as usize] = true);
    pieces.clear();
    pieces.extend((0..).zip(&among).filter(|(_, among)| **among).map(|(piece, _)| piece));
}

/// What of a solid lies on the near side of a plane. `None` if nothing worth having does. `axis` has length 1.
fn cut(pose: &Pose, shape: &Shape, axis: DVec3, at: f64) -> Option<(Pose, Shape)> {
    /// What is thinner isn't worth a solid, m.
    const THIN: f64 = 1e-3;
    let (low, high) = reaches(pose, shape, axis);
    if high <= at + 1e-9 {
        return Some((*pose, shape.clone()));
    }
    if low >= at - THIN {
        return None;
    }
    let (own, at) = (pose.rotation.inverse() * axis, at - pose.position.dot(axis));
    if let Shape::Box { half } = shape
        && own.abs().max_element() > 1.0 - 1e-9
    {
        let side = own.abs().max_position();
        let mut half = half.as_dvec3();
        let keeps = (half[side] + at) / 2.0;
        let middle = own * (at - keeps);
        half[side] = keeps;
        let pose = Pose { position: pose.position + pose.rotation * middle, ..*pose };
        return Some((pose, Shape::Box { half: half.as_vec3() }));
    }
    let (right, up) = own.any_orthonormal_pair();
    let outline = outline(shape, [own, right, up], at).into_iter().map(|(x, y)| right * x + up * y + own * at);
    let near = corners(shape).into_iter().filter(|corner| corner.dot(own) <= at);
    let points = near.chain(outline).map(|point| point.as_vec3()).collect();
    Some((*pose, Shape::Hull { points }))
}

/// Where a plane square to the first axis, at `at` on it, cuts a solid: the corners of that on the other two. All as seen from
/// the solid.
fn outline(shape: &Shape, [own, right, up]: [DVec3; 3], at: f64) -> Vec<(f64, f64)> {
    let (near, far): (Vec<_>, Vec<_>) = corners(shape).into_iter().partition(|corner| corner.dot(own) <= at);
    // It is around all places where a line between two corners meets the plane.
    let meets = near.iter().flat_map(|a| {
        far.iter().map(move |b| {
            let (from, to) = (a.dot(own), b.dot(own));
            let place = *a + (*b - *a) * ((at - from) / (to - from));
            (place.dot(right), place.dot(up))
        })
    });
    around(meets.collect())
}

/// The corners of the smallest outline around some places.
fn around(mut places: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    places.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let half = |places: &mut dyn Iterator<Item = (f64, f64)>| {
        let mut line: Vec<(f64, f64)> = Vec::new();
        for next in places {
            while let [.., a, b] = line[..] {
                // Less than a hair of a bend isn't a corner.
                if (b.0 - a.0) * (next.1 - a.1) - (b.1 - a.1) * (next.0 - a.0) > 1e-10 {
                    break;
                }
                line.pop();
            }
            line.push(next);
        }
        line.pop();
        line
    };
    let mut line = half(&mut places.iter().copied());
    line.extend(half(&mut places.iter().rev().copied()));
    line
}

/// What is between two breaks of a piece, or a break and its end.
#[derive(Clone)]
struct Stretch {
    piece: u32,
    /// See [`PieceName::stretch`].
    number: u32,
    /// Like [`Snapped::along`].
    from: f64,
    to: f64,
    /// Its solids, in [`Whole::parts`].
    solids: Range<u32>,
    weight: (f64, DVec3),
    holds: Vec<u32>,
    /// See [`Kit::beside`].
    beside: Vec<u32>,
    /// What it broke into.
    into: Option<[u32; 2]>,
    /// Which of [`Whole::breaks`] are its two ends, if they are any.
    ends: [Option<u32>; 2],
}

/// All that was made from one list at once, wherever its pieces are by now, with every break and scar. Its pieces have the
/// numbers of the list. Behind them come the stretches, in the order in which they came to be.
#[derive(Clone)]
pub(crate) struct Whole {
    pub kit: Arc<Kit>,
    made_in: Name,
    /// The solids of all pieces and of all stretches there ever were.
    parts: Parts,
    stretches: Vec<Stretch>,
    numbers: Stretches,
    /// What each broken piece broke into.
    broken: BTreeMap<u32, [u32; 2]>,
    /// On which piece or stretch both ends of each fastening are now. The ground is none of them. It is the list's own
    /// until something breaks, for whatever comes off a thing is made as if it were a whole of its own.
    on: Arc<Vec<[u32; 2]>>,
    /// What broke but is still in the body of its thing. All else that ever broke is in none, so nobody needs to look at it.
    torn: BTreeSet<u32>,
    pub breaks: Vec<Snapped>,
    scars: BTreeMap<u32, Vec<Scar>>,
    /// How near to cracking through blows have brought a piece. At 1 it does.
    cracks: BTreeMap<u32, f64>,
    /// What [`Self::worn`] last said of each that has the same scars as then, and whether something bent it.
    told: BTreeMap<u32, (bool, Arc<Worn>)>,
}

/// What a save says about one.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Marked {
    made_in: Name,
    pub list: String,
    breaks: Vec<Snapped>,
    /// Of pieces and stretches, by their numbers.
    scars: BTreeMap<u32, Vec<Scar>>,
    /// The same of those that blows have nearly cracked.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    cracks: BTreeMap<u32, f64>,
}

/// What a thing that lets go of some of its pieces falls into.
pub(crate) struct Apart {
    /// In order of their numbers. None if nothing holds it up any more.
    pub stays: Vec<u32>,
    /// What hangs together, by the lowest number in each.
    pub loose: Vec<Vec<u32>>,
}

impl Whole {
    pub fn new(kit: Arc<Kit>, made_in: Name) -> Self {
        Self {
            on: kit.on.clone(),
            parts: kit.parts.clone(),
            kit,
            made_in,
            stretches: Vec::new(),
            numbers: Stretches::default(),
            broken: BTreeMap::new(),
            torn: BTreeSet::new(),
            breaks: Vec::new(),
            scars: BTreeMap::new(),
            cracks: BTreeMap::new(),
            told: BTreeMap::new(),
        }
    }

    /// `None` if there is nothing to say.
    pub fn marked(&self, list: &str) -> Option<Marked> {
        let Self { made_in, breaks, scars, cracks, .. } = self;
        let marked = !(breaks.is_empty() && scars.is_empty() && cracks.is_empty());
        marked.then(|| Marked {
            made_in: *made_in,
            list: list.into(),
            breaks: breaks.clone(),
            scars: scars.clone(),
            cracks: cracks.clone(),
        })
    }

    /// Breaks it again the way it was.
    pub fn again(kit: Arc<Kit>, marked: Marked) -> Result<(Name, Self), String> {
        let mut whole = Self::new(kit, marked.made_in);
        for snapped in marked.breaks {
            let unit = whole.unit(snapped.piece).ok_or("something broke that was never there")?;
            if whole.snap(unit, snapped)? != Some(snapped.into) {
                return Err("something broke into other stretches".into());
            }
        }
        if marked
            .scars
            .keys()
            .chain(marked.cracks.keys())
            .any(|unit| *unit as usize >= whole.first_stretch() + whole.stretches.len())
        {
            return Err("something has scars or cracks that was never there".into());
        }
        if marked.cracks.values().any(|worn| !(0.0..1.0).contains(worn)) {
            return Err("something has cracked through and is still whole".into());
        }
        (whole.scars, whole.cracks) = (marked.scars, marked.cracks);
        Ok((marked.made_in, whole))
    }

    fn first_stretch(&self) -> usize {
        self.kit.list.pieces.len()
    }

    fn stretch(&self, unit: u32) -> Option<&Stretch> {
        self.stretches.get((unit as usize).checked_sub(self.first_stretch())?)
    }

    /// The piece that this is, or is a stretch of.
    pub fn piece(&self, unit: u32) -> u32 {
        self.stretch(unit).map_or(unit, |stretch| stretch.piece)
    }

    pub fn name(&self, unit: u32) -> PieceName {
        let (piece, stretch) = self.stretch(unit).map_or((unit, 0), |stretch| (stretch.piece, stretch.number));
        PieceName { made_in: self.made_in, piece, stretch }
    }

    /// Also of one that has broken.
    pub fn unit(&self, name: PieceName) -> Option<u32> {
        if name.stretch == 0 {
            return ((name.piece as usize) < self.first_stretch()).then_some(name.piece);
        }
        let mut open = vec![name.piece];
        while let Some(into) = open.pop().map(|unit| self.into(unit)) {
            for part in into.into_iter().flatten() {
                if self.stretch(part).is_some_and(|stretch| stretch.number == name.stretch) {
                    return Some(part);
                }
                open.push(part);
            }
        }
        None
    }

    fn into(&self, unit: u32) -> Option<[u32; 2]> {
        self.stretch(unit).map_or_else(|| self.broken.get(&unit).copied(), |stretch| stretch.into)
    }

    pub fn has_broken(&self, unit: u32) -> bool {
        self.into(unit).is_some()
    }

    /// Whatever is left of this, in order along it.
    pub fn left_of(&self, unit: u32, found: &mut Vec<u32>) {
        match self.into(unit) {
            Some(into) => into.into_iter().for_each(|part| self.left_of(part, found)),
            None => found.push(unit),
        }
    }

    /// The pieces and stretches with this name in the list.
    pub fn called(&self, name: &str) -> Option<Vec<u32>> {
        let mut found = Vec::new();
        self.left_of(self.kit.number(name)?, &mut found);
        Some(found)
    }

    /// From where to where it goes along the whole piece.
    pub fn reach(&self, unit: u32) -> (f64, f64) {
        self.stretch(unit).map_or_else(|| (0.0, self.kit.stick(unit).size[0]), |stretch| (stretch.from, stretch.to))
    }

    fn solids_of(&self, unit: u32) -> Range<u32> {
        self.stretch(unit).map_or_else(|| self.kit.solids_of(unit), |stretch| stretch.solids.clone())
    }

    /// Which piece or stretch a part of a shape belongs to.
    pub fn unit_of(&self, part: u32) -> Option<u32> {
        // Their solids are in the order in which they came to be.
        let stretch = || {
            let at = self.stretches.partition_point(|stretch| stretch.solids.end <= part);
            self.stretches.get(at).filter(|stretch| stretch.solids.contains(&part)).map(|_| at)
        };
        self.kit.piece_of(part).or_else(|| Some((self.first_stretch() + stretch()?) as u32))
    }

    pub fn has(&self, there: &Parts, unit: u32) -> bool {
        self.solids_of(unit).next().is_some_and(|part| there.has(part))
    }

    /// Whether this is everything, and none of it has broken.
    pub fn is_all(&self, there: &Parts) -> bool {
        self.stretches.is_empty() && self.broken.is_empty() && there.len() == self.parts.len()
    }

    /// What all in this thing is called: pieces in the order of the list, then what broke, in the order in which it did.
    pub fn names_in(&self, there: &Parts) -> Vec<PieceName> {
        let whole = |piece| PieceName { made_in: self.made_in, piece, stretch: 0 };
        let mut names: Vec<PieceName> =
            Vec::with_capacity(there.len().min(self.first_stretch()) + self.stretches.len());
        // The solids of what broke come after all others, and those of one piece after each other.
        for piece in there.numbers().map_while(|part| self.kit.piece_of(part)) {
            if names.last().is_none_or(|last| last.piece != piece) {
                names.push(whole(piece));
            }
        }
        let stretches = (self.first_stretch() as u32..).take(self.stretches.len());
        names.extend(stretches.filter(|unit| self.has(there, *unit)).map(|unit| self.name(unit)));
        names
    }

    /// The shape of these.
    pub fn shape(&self, units: &[u32]) -> Parts {
        self.parts.only(&units.iter().flat_map(|unit| self.solids_of(*unit)).collect::<Vec<_>>())
    }

    /// A shape from a save, with its solids again.
    pub fn known(&self, there: &Parts) -> Result<Parts, String> {
        there.known_as(&self.parts)
    }

    /// A thing's shape with what is left of each piece that broke since it was made.
    pub fn now(&self, there: &Parts) -> Parts {
        let broken = self.torn.iter().copied().filter(|unit| self.has(there, *unit));
        let (mut gone, mut left) = (Vec::new(), Vec::new());
        for unit in broken {
            gone.extend(self.solids_of(unit));
            self.left_of(unit, &mut left);
        }
        if gone.is_empty() {
            return there.clone();
        }
        there.swapped(&self.parts, &gone, &left.into_iter().flat_map(|unit| self.solids_of(unit)).collect::<Vec<_>>())
    }

    /// A thing has this shape no more, but one that [`Self::now`] gave.
    pub fn caught_up(&mut self, before: &Parts) {
        // Some broke once more before this. Those were never in a body as they were in between.
        let mut left = Vec::new();
        self.torn.iter().filter(|unit| self.has(before, **unit)).for_each(|unit| self.left_of(*unit, &mut left));
        let left: BTreeSet<_> = left.into_iter().collect();
        let torn = std::mem::take(&mut self.torn);
        self.torn = torn.into_iter().filter(|unit| !self.ends_in(*unit, &left)).collect();
    }

    /// Whether what is left of this is among them.
    fn ends_in(&self, unit: u32, left: &BTreeSet<u32>) -> bool {
        self.into(unit).map_or_else(|| left.contains(&unit), |[first, _]| self.ends_in(first, left))
    }

    pub fn has_broken_any(&self) -> bool {
        !self.breaks.is_empty()
    }

    /// The same as [`Self::caught_up`] after loading: these are the shapes of all things that hold any of it.
    pub fn still_has(&mut self, things: &[&Parts]) {
        let torn = std::mem::take(&mut self.torn);
        self.torn = torn.into_iter().filter(|unit| things.iter().any(|there| self.has(there, *unit))).collect();
    }

    /// A part that only the thing with this piece in it can have in its body. If it broke off just now, that is still one of
    /// what it broke off.
    pub fn told_by(&self, unit: u32) -> Option<u32> {
        let is_of = |torn: &u32| {
            let mut left = Vec::new();
            self.left_of(*torn, &mut left);
            left.contains(&unit)
        };
        let piece = self.piece(unit);
        // The first is the one that is still in a body: what broke off it has a higher number.
        let torn = self.torn.iter().copied().filter(|torn| self.piece(*torn) == piece).find(is_of);
        self.solids_of(torn.unwrap_or(unit)).next()
    }

    /// Whether all of it was knocked out of something: not one whole piece is in it.
    pub fn is_bit(&self, there: &Parts) -> bool {
        // The solids of what broke come after all others.
        there.numbers().next().is_some_and(|part| self.kit.piece_of(part).is_none())
    }

    pub fn weight(&self, unit: u32) -> (f64, DVec3) {
        self.stretch(unit).map_or_else(|| self.kit.weight(unit), |stretch| stretch.weight)
    }

    /// kg as physics takes it, and the middle of the weight.
    pub fn weigh_body(&self, units: &[u32], kind: BodyKind) -> (f64, DVec3) {
        let (mass, center) = weigh(units.iter().map(|unit| self.weight(*unit)));
        (pieces::movable(mass, kind), center)
    }

    /// The numbers of its fastenings.
    pub fn holds(&self, unit: u32) -> &[u32] {
        self.stretch(unit).map_or_else(|| self.kit.holds(unit), |stretch| &stretch.holds)
    }

    /// The piece that each of them goes to, also if that has broken since.
    fn beside(&self, unit: u32) -> &[u32] {
        self.stretch(unit).map_or_else(|| self.kit.beside(unit), |stretch| &stretch.beside)
    }

    /// The piece, or the stretch of it on which this fastening is.
    fn unit_at(&self, piece: u32, number: u32) -> u32 {
        let is_first = self.kit.list.fastenings[number as usize].a == piece;
        self.on[number as usize][usize::from(!is_first)]
    }

    /// Both ends of a fastening. The second is the ground if it is `None`.
    pub fn ends(&self, number: u32) -> (u32, Option<u32>) {
        let Fastening { a, b, .. } = &self.kit.list.fastenings[number as usize];
        let b = if let HeldBy::Piece(b) = b { Some(self.unit_at(*b, number)) } else { None };
        (self.unit_at(*a, number), b)
    }

    /// Whether both ends of a fastening are in the same thing, or it is on the ground.
    pub fn is_held(&self, there: &Parts, fixed: bool, number: u32) -> bool {
        let (a, b) = self.ends(number);
        self.has(there, a) && b.map_or(fixed, |b| self.has(there, b))
    }

    /// What is nearest to a place in the thing's own space, by the boxes around its solids. Of several, the one whose
    /// middle is nearest, and then the lowest.
    pub fn nearest(&self, there: &Parts, place: DVec3) -> Option<u32> {
        let far = |part: u32| {
            let (low, high) = self.parts.bounds_of(part);
            (place.distance(place.clamp(low, high)), place.distance((low + high) / 2.0))
        };
        let nearer = |a: &(f64, f64), b: &(f64, f64)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1));
        let mut nearest: Option<((f64, f64), u32)> = None;
        for (all, parts) in there.by_place() {
            if nearest.is_some_and(|(far, _)| place.distance(place.clamp(all.low, all.high)) > far.0) {
                continue;
            }
            let here = parts.map(|part| (far(part), part)).min_by(|(a, _), (b, _)| nearer(a, b));
            nearest = nearest.into_iter().chain(here).min_by(|(a, _), (b, _)| nearer(a, b));
        }
        self.unit_of(nearest?.1)
    }

    /// Which of a thing's pieces still hang together without the fastenings in `lost`. Of what is `fixed`, whatever hangs
    /// on to the ground stays. Of all else the heaviest does, and of two as heavy the one with the lowest piece.
    ///
    /// Every fastening holds both ways, also one that only lies there. So what has nothing below it stays up as long as
    /// something lies on it that stands elsewhere.
    pub fn fall_apart(&self, there: &Parts, lost: &BTreeSet<u32>, fixed: bool) -> Apart {
        let mut holds = vec![true; self.kit.list.fastenings.len()];
        lost.iter().for_each(|fastening| holds[*fastening as usize] = false);
        // Pieces that nobody has come to yet.
        let all = (self.first_stretch() + self.stretches.len()) as u32;
        let mut open: Vec<bool> = (0..all).map(|unit| self.has(there, unit)).collect();
        let mut stays = Vec::new();
        if fixed {
            for (number, piece) in self.kit.grounded.iter().filter(|(number, _)| holds[*number as usize]) {
                self.follow(self.unit_at(*piece, *number), &mut open, &holds, &mut stays);
            }
            put_in_order(&mut stays, all);
        }
        let mut loose = Vec::new();
        for unit in 0..all {
            let mut group = Vec::new();
            self.follow(unit, &mut open, &holds, &mut group);
            if !group.is_empty() {
                put_in_order(&mut group, all);
                loose.push(group);
            }
        }
        if !fixed && !loose.is_empty() {
            let mut heaviest = (0, 0.0);
            for (place, group) in loose.iter().enumerate() {
                let (mass, _) = weigh(group.iter().map(|unit| self.weight(*unit)));
                // The order in which equal pieces are added up may change the last digits.
                if mass > heaviest.1 * (1.0 + 1e-9) {
                    heaviest = (place, mass);
                }
            }
            stays = loose.remove(heaviest.0);
        }
        Apart { stays, loose }
    }

    /// Adds a piece and all that hangs on it to `found`, as far as it is still open.
    fn follow(&self, from: u32, open: &mut [bool], holds: &[bool], found: &mut Vec<u32>) {
        let mut next = found.len();
        if std::mem::take(&mut open[from as usize]) {
            found.push(from);
        }
        while let Some(unit) = found.get(next).copied() {
            next += 1;
            for number in self.holds(unit).iter().filter(|number| holds[**number as usize]) {
                let [a, b] = self.on[*number as usize];
                let other = if a == unit { b } else { a };
                // The ground isn't among them.
                if open.get_mut(other as usize).is_some_and(std::mem::take) {
                    found.push(other);
                }
            }
        }
    }

    /// Breaks a piece or a stretch in two at [`Snapped::along`], and gives the names of both. `None` if it can't break
    /// there: it isn't long and bent, or one of the two would be next to nothing.
    pub fn snap(&mut self, unit: u32, mut snapped: Snapped) -> Result<Option<[PieceName; 2]>, String> {
        let (piece, (from, to)) = (self.piece(unit), self.reach(unit));
        let (stick, at) = (*self.kit.stick(piece), snapped.along);
        let least = self.least(unit);
        if !(stick.is_long() || snapped.kind == BreakKind::Crack)
            || self.has_broken(unit)
            || !(from + least..=to - least).contains(&at)
        {
            return Ok(None);
        }
        let (axis, plane) = (stick.axes[0], stick.low[0] + at);
        let solids: Vec<_> = self.solids_of(unit).filter_map(|part| self.parts.solid(part)).cloned().collect();
        let halves = [(axis, plane), (-axis, -plane)]
            .map(|(axis, at)| solids.iter().filter_map(|(pose, shape)| cut(pose, shape, axis, at)).collect::<Vec<_>>());
        if halves.iter().any(Vec::is_empty) {
            return Ok(None);
        }
        let counts = halves.each_ref().map(|half| half.len() as u32);
        // What is too thin for a solid isn't cut off.
        let Ok((parts, first)) = self.parts.with(halves.concat()) else { return Ok(None) };
        let density = self.kit.material(piece).density;
        let names = self.numbers.split(self.name(unit));
        let place = |number: &u32| stick.place(self.kit.list.fastenings[*number as usize].at)[0];
        let holds = self.holds(unit).iter().copied().zip(self.beside(unit).iter().copied());
        let (below, above): (Vec<_>, Vec<_>) = holds.partition(|(number, _)| place(number) <= at);
        let begins = [first, first + counts[0]];
        let number = (self.first_stretch() + self.stretches.len()) as u32;
        let scars = self.scars.remove(&unit).unwrap_or_default();
        let mut notches = scars.iter().filter(|scar| (scar.along - at).abs() <= scar.open()).copied();
        let first_notch = notches.next();
        let behind = notches.find(|scar| first_notch.is_some_and(|first| scar.face.dot(first.face) < -0.5));
        // From a save it has them already.
        if is_torn_only(&snapped.notches) {
            snapped.notches = [first_notch, behind];
        }
        let ends = self.stretch(unit).map_or([None; 2], |stretch| stretch.ends);
        let this = Some(self.breaks.len() as u32);
        for (i, holds) in [below, above].into_iter().enumerate() {
            let (holds, beside): (Vec<u32>, Vec<u32>) = holds.into_iter().unzip();
            let on = Arc::make_mut(&mut self.on);
            for hold in &holds {
                on[*hold as usize].iter_mut().filter(|end| **end == unit).for_each(|end| *end = number + i as u32);
            }
            let solids = begins[i]..begins[i] + counts[i];
            let weight = weigh(solids.clone().map(|part| (parts.volume(part) * density, parts.center(part))));
            let (from, to) = [(from, at), (at, to)][i];
            // The one that it broke at has become its end.
            let scars = scars.iter().filter(|scar| scar.along > from && scar.along < to);
            let scars: Vec<_> = scars.filter(|scar| (scar.along - at).abs() > scar.open()).copied().collect();
            if !scars.is_empty() {
                self.scars.insert(number + i as u32, scars);
            }
            self.stretches.push(Stretch {
                piece,
                number: names[i].stretch,
                from,
                to,
                solids,
                weight,
                holds,
                beside,
                into: None,
                ends: [[ends[0], this], [this, ends[1]]][i],
            });
        }
        let into = Some([number, number + 1]);
        match (unit as usize).checked_sub(self.first_stretch()) {
            Some(stretch) => self.stretches[stretch].into = into,
            None => self.broken.extend(into.map(|into| (unit, into))),
        }
        self.parts = parts;
        self.torn.insert(unit);
        self.cracks.remove(&unit);
        self.told.remove(&unit);
        snapped.into = names;
        self.breaks.push(snapped);
        Ok(Some(names))
    }

    /// All in this thing that has marks or broke off something.
    /// Also what is `bent` by something.
    pub fn worn(&mut self, there: &Parts, bent: &BTreeSet<PieceName>) -> Vec<Arc<Worn>> {
        let mut told = std::mem::take(&mut self.told);
        let stretches = (self.first_stretch() as u32..).zip(&self.stretches);
        let left = stretches.filter(|(_, stretch)| stretch.into.is_none()).map(|(unit, _)| unit);
        let bends = |unit: u32| bent.contains(&self.name(unit));
        let from = PieceName { made_in: self.made_in, piece: 0, stretch: 0 };
        let bent =
            bent.range(from..).take_while(|name| name.made_in == self.made_in).filter_map(|name| self.unit(*name));
        let scarred = self.scars.range(..self.first_stretch() as u32).map(|(unit, _)| *unit);
        let whole = scarred.chain(bent).filter(|unit| self.stretch(*unit).is_none());
        let marked = whole.filter(|unit| !self.has_broken(*unit)).collect::<BTreeSet<_>>().into_iter();
        let units = marked.chain(left).filter(|unit| self.has(there, *unit));
        let all = units
            .map(|unit| {
                let bends = bends(unit);
                // Nothing else of it ever changes.
                if let Some((_, before)) = told.get(&unit).filter(|(before, _)| *before == bends) {
                    return before.clone();
                }
                let (piece, (from, to)) = (self.piece(unit), self.reach(unit));
                let Stick { axes, low, size, .. } = *self.kit.stick(piece);
                let ends = self.stretch(unit).map_or([None; 2], |stretch| stretch.ends);
                let worn = Arc::new(Worn {
                    piece: self.name(unit),
                    parts: self.solids_of(unit),
                    made: self.kit.solids[piece as usize].clone(),
                    axes,
                    low,
                    size,
                    reach: [from, to],
                    ends: ends.map(|end| end.map(|end| self.breaks[end as usize])),
                    scars: self.scars.get(&unit).cloned().unwrap_or_default(),
                    inside: self.kit.material(piece).inside,
                    bends,
                });
                told.insert(unit, (bends, worn.clone()));
                worn
            })
            .collect();
        self.told = told;
        all
    }

    /// The shortest stretch that this breaks into, m.
    pub fn least(&self, unit: u32) -> f64 {
        let stick = self.kit.stick(self.piece(unit));
        (stick.size[1].min(stick.size[2]) / 2.0).max(0.005)
    }

    /// How much of each strip is left at a place, as a share of its thickness. Seen along one of the two directions that
    /// are square to the piece, 1 or 2.
    fn strips(&self, unit: u32, along: f64, way: usize) -> [f64; STRIPS] {
        let stick = self.kit.stick(self.piece(unit));
        let mut left = [1.0_f64; STRIPS];
        for scar in self.scars.get(&unit).into_iter().flatten() {
            if scar.face.dot(stick.axes[way]).abs() > 0.5 && (scar.along - along).abs() <= scar.open() {
                left.iter_mut()
                    .zip(scar.deep)
                    .for_each(|(left, deep)| *left = (*left - deep / stick.size[way]).max(0.0));
            }
        }
        left
    }

    /// The share of its section that is left at a place.
    pub fn left(&self, unit: u32, along: f64) -> f64 {
        [1, 2].map(|way| self.strips(unit, along, way).iter().sum::<f64>() / STRIPS as f64).iter().product()
    }

    /// How strong it still is there against a push along `way`, as a share of what it was.
    pub fn bears(&self, unit: u32, along: f64, way: usize) -> f64 {
        let squares = self.strips(unit, along, way).iter().map(|left| left * left).sum::<f64>();
        squares / STRIPS as f64 * self.strips(unit, along, 3 - way).iter().sum::<f64>() / STRIPS as f64
    }

    /// What a blow meets there: how deep each strip is already where the blow comes in, and how deep from behind, m, and
    /// where the scar is that it goes on with.
    pub fn notch(&self, unit: u32, along: f64, face: DVec3) -> ([f64; STRIPS], [f64; STRIPS], Option<f64>) {
        let (mut before, mut behind, mut at) = ([0.0_f64; STRIPS], [0.0_f64; STRIPS], None);
        let deeper = |all: &mut [f64; STRIPS], scar: &Scar| {
            all.iter_mut().zip(scar.deep).for_each(|(all, deep)| *all = all.max(deep));
        };
        for scar in self.scars.get(&unit).into_iter().flatten() {
            if (scar.along - along).abs() > scar.open() {
                continue;
            }
            match scar.face.dot(face) {
                same if same > 0.5 => {
                    deeper(&mut before, scar);
                    at = Some(scar.along);
                }
                same if same < -0.5 => deeper(&mut behind, scar),
                _ => {}
            }
        }
        (before, behind, at)
    }

    pub fn scars(&self, unit: u32) -> &[Scar] {
        self.scars.get(&unit).map_or(&[], |scars| scars)
    }

    /// Adds to what blows have done to something brittle, and gives all of it.
    pub fn wear_out(&mut self, unit: u32, by: f64) -> f64 {
        let worn = self.cracks.entry(unit).or_default();
        *worn += by;
        let now = *worn;
        if now >= 1.0 {
            self.cracks.remove(&unit);
        }
        now
    }

    pub fn has_scars(&self) -> bool {
        !self.scars.is_empty()
    }

    /// As if nothing had marked it since it had only these.
    pub fn unmark(&mut self, unit: u32, scars: Vec<Scar>) {
        self.told.remove(&unit);
        self.scars.insert(unit, scars);
        self.scars.retain(|_, scars| !scars.is_empty());
    }

    /// Leaves a mark.
    pub fn mark(&mut self, unit: u32, new: Scar) {
        self.told.remove(&unit);
        let scars = self.scars.entry(unit).or_default();
        let joins = |into: &mut Scar, new: &Scar| {
            if new.deepest() > into.deepest() {
                into.along = new.along;
            }
            into.deep.iter_mut().zip(new.deep).for_each(|(deep, new)| *deep = deep.max(new));
        };
        let same = |scar: &Scar, new: &Scar| scar.face.dot(new.face) > 0.5;
        let apart = |a: &Scar, b: &Scar| (a.along - b.along).abs();
        if let Some(scar) = scars.iter_mut().find(|scar| same(scar, &new) && apart(scar, &new) <= scar.open()) {
            return joins(scar, &new);
        }
        scars.push(new);
        if scars.len() > SCARS {
            // Five on four faces, so at least two are on one.
            let pairs = (0..scars.len()).flat_map(|a| (0..a).map(move |b| (b, a)));
            let pairs = pairs.filter(|(a, b)| same(&scars[*a], &scars[*b]));
            let gap = |(a, b): &(usize, usize)| apart(&scars[*a], &scars[*b]);
            if let Some((a, b)) = pairs.min_by(|x, y| gap(x).total_cmp(&gap(y))) {
                let gone = scars.remove(b);
                joins(&mut scars[a], &gone);
            }
        }
    }

    /// Where pieces were that this thing hasn't any more.
    pub fn openings(&self, there: &Parts) -> Vec<Opening> {
        let all = (0..(self.first_stretch() + self.stretches.len()) as u32).filter(|unit| !self.has_broken(*unit));
        let gone = all.filter(|unit| !self.has(there, *unit));
        let opening = |unit: u32| {
            let stick = self.kit.stick(self.piece(unit));
            let (from, to) = self.reach(unit);
            let (thin, wide) = if stick.size[1] <= stick.size[2] { (1, 2) } else { (2, 1) };
            Opening {
                piece: self.name(unit),
                place: self.weight(unit).1,
                through: stick.axes[thin],
                along: stick.axes[0],
                long: to - from,
                wide: stick.size[wide],
            }
        };
        gone.map(opening).collect()
    }
}

/// How much of each strip lies between two places across a piece of this width.
pub(crate) fn covered(from: f64, to: f64, wide: f64) -> [f64; STRIPS] {
    let strip = wide / STRIPS as f64;
    std::array::from_fn(|i| {
        let low = i as f64 * strip;
        ((to.min(low + strip) - from.max(low)) / strip).clamp(0.0, 1.0)
    })
}

/// Less than this of its section and it snaps of nothing.
pub(crate) fn is_through(left: f64) -> bool {
    left < LEAST
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(solids: &[(Pose, Shape)]) -> f64 {
        let parts = Parts::new(solids.to_vec()).unwrap();
        parts.numbers().map(|part| parts.volume(part)).sum()
    }

    /// Cut along any plane, both halves together are as big as before.
    #[test]
    fn nothing_is_lost_in_a_cut() {
        let turned = Pose { position: DVec3::new(1.0, 2.0, 3.0), rotation: DQuat::from_rotation_z(0.4) };
        let half = Vec3::new(1.0, 0.1, 0.2);
        let hull = Shape::Hull { points: corners(&Shape::Box { half }).iter().map(|p| p.as_vec3() * 1.5).collect() };
        for shape in [Shape::Box { half }, hull, Shape::Capsule { half_height: 1.0, radius: 0.2 }] {
            let round = matches!(shape, Shape::Capsule { .. });
            let whole = volume(&[(turned, shape.clone())]);
            for way in [DVec3::X, DVec3::Y, DVec3::new(1.0, 0.3, -0.2)] {
                let axis = turned.rotation * way.normalize();
                let at = axis.dot(turned.position) + 0.03;
                let halves = [(axis, at), (-axis, -at)].map(|(axis, at)| cut(&turned, &shape, axis, at).unwrap());
                let share = volume(&halves) / whole;
                // What is round gets corners.
                assert!((if round { 0.9 } else { 0.998 }..1.002).contains(&share), "{shape:?} {way}: {share}");
            }
        }
    }
}
