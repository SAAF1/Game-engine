//! `<name>.pieces.ron`: the single pieces of a model, and what holds what. Only the simulation reads it.

use crate::check::{Check, check_pose, check_shape, ensure};
use crate::*;
use std::collections::{HashMap, HashSet};

/// The word for the ground in a file. No piece may be called so.
pub const GROUND: &str = "ground";

/// One solid thing, as pieces that hold on to each other. Metres, in the model's own space, forward is -Z.
///
/// What moves, such as a wheel, is a model of its own on a joint, so it isn't in here. Nor are ropes.
#[derive(Clone, Debug, PartialEq)]
pub struct PieceList {
    /// A piece's number is its place in here, from 0.
    pub pieces: Vec<Piece>,
    pub fastenings: Vec<Fastening>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    /// No other piece has it. Such as `floor/3`.
    pub name: String,
    /// The exact material, by the name of its file in `assets/materials`: `oak`, never a kind such as `wood`.
    pub of: String,
    /// One or more of `Box`, `Sphere`, `Capsule`, `Cylinder` and `Hull`. A bent plank has several.
    pub solid: Vec<(Pose, Shape)>,
    /// Which way the grain runs, with length 1. `None` for what has no grain.
    #[serde(default)]
    pub grain: Option<DVec3>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeldBy {
    Ground,
    /// The number of a piece.
    Piece(u32),
}

/// One face where a piece touches another, or the ground, and what it bears there. Two pieces may touch at several faces.
/// How much it bears when pressed isn't here: that follows from `area` and what the two are made of.
#[derive(Clone, Debug, PartialEq)]
pub struct Fastening {
    /// The number of a piece.
    pub a: u32,
    pub b: HeldBy,
    /// What people call it, such as `mortar`. Only for reports: nothing reckons with it.
    pub by: String,
    /// The middle of the face. Pieces a few millimetres apart touch too: then it is half-way between them.
    pub at: DVec3,
    /// Square to the face, out of `a` and into `b`, with length 1.
    pub toward: DVec3,
    /// Of the face, m2.
    pub area: f64,
    /// What it takes to pull the two apart, N. All nails of the face together. 0 for what only lies there: it pushes and
    /// never pulls.
    pub pull: f64,
    /// What it takes to push one sideways off the other, N, without friction.
    pub slide: f64,
}

/// As the file has it: names instead of numbers.
#[derive(Deserialize)]
#[serde(rename = "PieceList", deny_unknown_fields)]
struct Written {
    pieces: Vec<Piece>,
    fastenings: Vec<WrittenFastening>,
}

#[derive(Deserialize)]
#[serde(rename = "Fastening", deny_unknown_fields)]
struct WrittenFastening {
    a: String,
    b: String,
    by: String,
    at: DVec3,
    toward: DVec3,
    area: f64,
    pull: f64,
    slide: f64,
}

impl PieceList {
    /// The picture keeps a piece's number in 16 bits.
    pub const MOST: usize = 65_536;

    /// Spreads numbers that follow each other, so that neighbours differ. Odd, so that it can be turned back.
    const SPREAD: u32 = 40_503;
    /// Times `SPREAD` it is 1, counted in 16 bits.
    const BACK: u32 = 30_599;

    /// How a corner of the picture carries the number of its piece: between 0 and 1, and it also serves as the piece's
    /// random number. The cooker writes the same.
    pub fn in_corner(number: u32) -> f32 {
        ((number.wrapping_mul(Self::SPREAD) & 0xffff) as f32 + 0.5) / Self::MOST as f32
    }

    /// The number of the piece that a corner belongs to. Every number comes back exactly.
    pub fn number_at(in_corner: f32) -> u32 {
        // Always below 65,536, whatever comes in.
        ((in_corner * Self::MOST as f32) as u32 & 0xffff).wrapping_mul(Self::BACK) & 0xffff
    }

    /// Reads and checks a `<name>.pieces.ron`.
    pub fn load(path: &Path) -> Result<Self, AssetError> {
        let fail = |message: String| AssetError { path: path.to_owned(), message };
        Self::read(&std::fs::read_to_string(path).map_err(|e| fail(e.to_string()))?).map_err(fail)
    }

    /// Reads and checks the text of such a file.
    pub fn read(text: &str) -> Result<Self, String> {
        let Written { pieces, fastenings } = parse(text)?;
        let numbers = numbers(&pieces)?;
        let fastenings = fastenings
            .into_iter()
            .enumerate()
            .map(|(i, WrittenFastening { a, b, by, at, toward, area, pull, slide })| {
                let number = |name: &str| {
                    let known = numbers.get(name).copied();
                    known.ok_or_else(|| format!("fastenings[{i}], `{a}` on `{b}`: no piece is called `{name}`"))
                };
                ensure(a != GROUND, || {
                    format!("fastenings[{i}], `{a}` on `{b}`: `a` has to be a piece; write the ground as `b`")
                })?;
                let held_by = if b == GROUND { HeldBy::Ground } else { HeldBy::Piece(number(&b)?) };
                Ok(Fastening { a: number(&a)?, b: held_by, by, at, toward, area, pull, slide })
            })
            .collect::<Result<_, String>>()?;
        let list = Self { pieces, fastenings };
        list.check()?;
        Ok(list)
    }

    /// The number of the piece with this name. Looks through all of them.
    pub fn number(&self, name: &str) -> Option<u32> {
        self.pieces.iter().position(|piece| piece.name == name).map(|i| i as u32)
    }

    /// All solids of all pieces as one shape.
    pub fn shape(&self) -> Shape {
        Shape::Compound { parts: self.pieces.iter().flat_map(|piece| piece.solid.iter().cloned()).collect() }
    }

    /// Checks each piece and each fastening. [`PieceList::read`] has done it already. Doesn't ask whether they fit
    /// together: whether all hangs on something, and whether the two really touch where a fastening says so.
    pub fn check(&self) -> Check {
        numbers(&self.pieces)?;
        self.pieces.iter().try_for_each(check_piece)?;
        let mut seen = HashSet::new();
        for (i, fastening) in self.fastenings.iter().enumerate() {
            self.check_fastening(fastening).map_err(|problem| format!("fastenings[{i}], {problem}"))?;
            let Fastening { a, b, at, .. } = fastening;
            let pair = match *b {
                HeldBy::Piece(b) => (*a.min(&b), HeldBy::Piece(b.max(*a))),
                HeldBy::Ground => (*a, HeldBy::Ground),
            };
            // Adding 0 makes -0 the same place as 0.
            let place = (*at + DVec3::ZERO).to_array().map(f64::to_bits);
            ensure(seen.insert((pair, place)), || {
                format!("fastenings[{i}], {}: the same two are fastened twice at {at}", self.pair(*a, *b))
            })?;
        }
        Ok(())
    }

    fn check_fastening(&self, &Fastening { a, b, ref by, at, toward, area, pull, slide }: &Fastening) -> Check {
        let pair = self.pair(a, b);
        for number in std::iter::once(a).chain(if let HeldBy::Piece(b) = b { Some(b) } else { None }) {
            ensure((number as usize) < self.pieces.len(), || {
                format!("{pair}: there is no piece {number}, only {}", self.pieces.len())
            })?;
        }
        ensure(b != HeldBy::Piece(a), || format!("{pair}: a piece can't be fastened to itself"))?;
        ensure(!by.trim().is_empty(), || format!("{pair}: `by` is empty; say what holds them, such as \"mortar\""))?;
        ensure(at.is_finite(), || format!("{pair}: `at` is {at}, not a finite place"))?;
        ensure(one_long(toward), || format!("{pair}: `toward` is {toward}; it must have length 1"))?;
        ensure(area.is_finite() && area > 0.0, || format!("{pair}: `area` is {area}; it must be above 0"))?;
        for (what, force) in [("pull", pull), ("slide", slide)] {
            ensure(force.is_finite() && force >= 0.0, || {
                format!("{pair}: `{what}` is {force}; it must be a finite number of newtons, 0 or more")
            })?;
        }
        Ok(())
    }

    /// The two of a fastening, for a message.
    fn pair(&self, a: u32, b: HeldBy) -> String {
        let name = |number: u32| match self.pieces.get(number as usize) {
            Some(piece) => format!("`{}`", piece.name),
            None => format!("piece {number}"),
        };
        match b {
            HeldBy::Ground => format!("{} on `{GROUND}`", name(a)),
            HeldBy::Piece(b) => format!("{} on {}", name(a), name(b)),
        }
    }
}

/// Refuses words that mean nothing, also inside a pose or a shape, where serde would skip them.
fn parse(text: &str) -> Result<Written, String> {
    let fail =
        |e: ron::error::SpannedError| format!("line {}, column {}: {}", e.span.start.line, e.span.start.col, e.code);
    // As in a scenario, `Some(..)` may be left out.
    let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    let mut source = ron::Deserializer::from_str_with_options(text, &options).map_err(fail)?;
    let mut unknown = Vec::new();
    let written = serde_ignored::deserialize(&mut source, |field| unknown.push(field.to_string()))
        .map_err(|e| fail(source.span_error(e)))?;
    source.end().map_err(|e| fail(source.span_error(e)))?;
    ensure(unknown.is_empty(), || format!("unknown fields, counted from 0: {}", unknown.join(", ")))?;
    Ok(written)
}

/// Which piece has which number. Refuses a list in which that isn't clear.
fn numbers(pieces: &[Piece]) -> Result<HashMap<String, u32>, String> {
    ensure(!pieces.is_empty(), || "the list has no pieces".into())?;
    ensure(pieces.len() <= PieceList::MOST, || {
        format!("the list has {} pieces; at most {} fit", pieces.len(), PieceList::MOST)
    })?;
    let mut numbers = HashMap::with_capacity(pieces.len());
    for (i, Piece { name, .. }) in pieces.iter().enumerate() {
        ensure(!name.trim().is_empty(), || format!("pieces[{i}] has no name"))?;
        ensure(name != GROUND, || format!("pieces[{i}] is called `{GROUND}`; that word means the ground, rename it"))?;
        if let Some(first) = numbers.insert(name.clone(), i as u32) {
            return Err(format!("pieces[{first}] and pieces[{i}] are both called `{name}`; rename one"));
        }
    }
    Ok(numbers)
}

fn check_piece(Piece { name, of, solid, grain }: &Piece) -> Check {
    ensure(!of.trim().is_empty(), || format!("piece `{name}`: `of` is empty; name its material, such as \"oak\""))?;
    ensure(!solid.is_empty(), || format!("piece `{name}`: `solid` is empty, so nothing could hit it"))?;
    for (i, (pose, shape)) in solid.iter().enumerate() {
        let place = format!("piece `{name}`, solid[{i}]");
        let simple = matches!(
            shape,
            Shape::Box { .. }
                | Shape::Sphere { .. }
                | Shape::Capsule { .. }
                | Shape::Cylinder { .. }
                | Shape::Hull { .. }
        );
        ensure(simple, || {
            format!("{place}: a solid is made of Box, Sphere, Capsule, Cylinder and Hull, nothing else")
        })?;
        check_pose(pose, &place)?;
        check_shape(shape, &place)?;
    }
    ensure(grain.is_none_or(one_long), || {
        format!("piece `{name}`: `grain` is {}; it must have length 1", grain.unwrap_or_default())
    })
}

/// NaN isn't.
fn one_long(way: DVec3) -> bool {
    (way.length() - 1.0).abs() < 1e-3
}
