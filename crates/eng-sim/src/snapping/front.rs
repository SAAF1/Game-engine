//! Which pieces a blow meets that is wider than one of them, and how much of the striker each gets.

use super::{Whole, around};
use crate::blows::Blow;
use eng_core::DVec3;
use eng_physics::Parts;
use std::collections::BTreeSet;
use std::f64::consts::PI;

/// A flat front meets at once what lies no deeper than this behind the first piece, m.
const LEVEL: f64 = 0.03;
/// What lies closer behind another than this lies beside it, m.
const BESIDE: f64 = 1e-3;
/// How high an edge is, next to nothing, m.
const EDGE: f64 = 1e-3;

/// One piece that a blow meets, where, and with how much of the striker.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Met {
    pub unit: u32,
    pub place: DVec3,
    pub blow: Blow,
}

impl Whole {
    /// All that a blow meets at once. `first` is the piece nearest to its middle. If that is all, it gets the blow as it is.
    /// `again` if the striker has made a hole there before: then a ball is only as wide as what it still has in its way.
    pub fn meets(&self, there: &Parts, first: u32, place: DVec3, blow: Blow, again: bool) -> Vec<Met> {
        let alone = vec![Met { unit: first, place, blow }];
        let flies = blow.velocity.normalize_or_zero();
        // A ball counts as a square with its area, along the first piece.
        let (edge, wide, high) = if blow.is_ball() {
            let side = blow.wide * (PI / 4.0).sqrt();
            let sides = self.corners_of(first).1.map(|side| side.0.reject_from(flies));
            (if sides[0].length() > 0.5 { sides[0] } else { sides[1] }, side, side)
        } else {
            (blow.edge.reject_from(flies), blow.wide, blow.high.max(EDGE))
        };
        let Some(along) = edge.try_normalize() else { return alone };
        let up = flies.cross(along);
        let half = [wide / 2.0, high / 2.0];
        let reach = half[0].hypot(half[1]);
        let near = |part: &u32| {
            let (low, high) = self.parts.bounds_of(*part);
            let far = (low + high) / 2.0 - place;
            far.reject_from_normalized(flies).length() <= reach + low.distance(high) / 2.0
        };
        // Passes over only what holds none that is near.
        let close = there.by_place().filter(|(all, _)| {
            let (far, half) = ((all.low + all.high) / 2.0 - place, (all.high - all.low) / 2.0);
            [along, up].iter().all(|way| far.dot(*way).abs() <= half.dot(way.abs()) + reach + all.biggest / 2.0 + 1e-9)
        });
        let close = close.flat_map(|(_, parts)| parts);
        let units: BTreeSet<_> = close.filter(near).filter_map(|part| self.unit_of(part)).collect();
        let mut met: Vec<_> = units
            .into_iter()
            .filter_map(|unit| {
                let (corners, sides) = self.corners_of(unit);
                let on = |corner: DVec3| ((corner - place).dot(along), (corner - place).dot(up));
                let shared = clip(around(corners.map(on).to_vec()), half);
                let (area, (x, y)) = middle(&shared)?;
                let at = place + along * x + up * y;
                let ends = shared.iter().map(|corner| corner.0);
                let wide = ends.clone().fold(f64::NEG_INFINITY, f64::max) - ends.fold(f64::INFINITY, f64::min);
                let (enters, leaves) = passes(at, flies, &sides)?;
                Some(Meets { unit, at, area, wide, enters, leaves, sides })
            })
            .collect();
        let flat = blow.high > 0.0;
        let nearest = met.iter().map(|met| met.enters).filter(|_| flat).reduce(f64::min);
        let begins = met.iter().find(|met| met.unit == first).map(|met| met.enters).or(nearest);
        let again = again && blow.is_ball();
        let Some(begins) = begins else { return if flat || again { vec![] } else { alone } };
        met.retain(|met| (met.enters - begins).abs() <= LEVEL && met.leaves > met.enters);
        // What something else covers isn't met.
        let covered = |one: &Meets| {
            let before = |other: &&Meets| other.unit != one.unit && other.enters < one.enters - BESIDE;
            met.iter().filter(before).any(|other| passes(one.at, flies, &other.sides).is_some())
        };
        let free: Vec<_> = met.iter().filter(|one| !covered(one)).collect();
        if free.len() < 2 && !flat && !again {
            return alone;
        }
        let all: f64 = free.iter().map(|met| met.area).sum();
        let whole = if again { wide * high } else { all };
        let share = |met: &&Meets| {
            if blow.is_ball() {
                // Smaller balls that together weigh as much and cover as much.
                let (mass, wide) = (blow.mass * met.area / all, blow.wide * (met.area / whole).sqrt());
                let blow = Blow { mass, wide, blunt: wide / 2.0, ..blow };
                return Met { unit: met.unit, place: met.at + flies * met.enters, blow };
            }
            let (mut wide, mut edge) = (met.wide, along);
            let mut high = if blow.high > 0.0 { met.area / met.wide } else { 0.0 };
            if high > wide {
                (wide, high, edge) = (high, wide, up);
            }
            let (wide, mass) = (wide.max(1e-4), blow.mass * met.area / all);
            let blow = Blow { mass, wide, high, blunt: blow.blunt.min(wide / 2.0), edge, ..blow };
            Met { unit: met.unit, place: met.at + flies * met.enters, blow }
        };
        free.iter().map(share).collect()
    }

    /// How far on something that flies into a piece there is through it, m.
    pub fn leaves(&self, unit: u32, place: DVec3, way: DVec3) -> f64 {
        passes(place, way, &self.corners_of(unit).1).map_or(0.0, |(_, leaves)| leaves.max(0.0))
    }

    /// Which ways the sides of a piece face.
    pub fn sides_of(&self, unit: u32) -> [DVec3; 3] {
        self.corners_of(unit).1.map(|side| side.0)
    }

    /// The corners of the box around a piece, and from where to where it goes along each of its directions.
    pub(super) fn corners_of(&self, unit: u32) -> ([DVec3; 8], [(DVec3, f64, f64); 3]) {
        let (stick, (from, to)) = (self.kit.stick(self.piece(unit)), self.reach(unit));
        let side = |i: usize| (stick.axes[i], stick.low[i], stick.low[i] + stick.size[i]);
        let sides = [(stick.axes[0], stick.low[0] + from, stick.low[0] + to), side(1), side(2)];
        let corner = |n: usize| {
            let ends = sides.iter().enumerate();
            ends.map(|(i, (axis, low, high))| *axis * if n >> i & 1 == 0 { *low } else { *high }).sum()
        };
        (std::array::from_fn(corner), sides)
    }
}

struct Meets {
    unit: u32,
    at: DVec3,
    area: f64,
    wide: f64,
    enters: f64,
    leaves: f64,
    sides: [(DVec3, f64, f64); 3],
}

/// How far on a line gets into a box and out again, m. `None` if it passes by.
fn passes(from: DVec3, way: DVec3, sides: &[(DVec3, f64, f64); 3]) -> Option<(f64, f64)> {
    let (mut enters, mut leaves) = (f64::NEG_INFINITY, f64::INFINITY);
    for (axis, low, high) in sides {
        let (at, speed) = (from.dot(*axis), way.dot(*axis));
        if speed.abs() < 1e-9 {
            if !(*low..=*high).contains(&at) {
                return None;
            }
            continue;
        }
        let (a, b) = ((low - at) / speed, (high - at) / speed);
        (enters, leaves) = (enters.max(a.min(b)), leaves.min(a.max(b)));
    }
    (enters < leaves).then_some((enters, leaves))
}

/// What of an outline lies in a rectangle around the middle.
fn clip(mut outline: Vec<(f64, f64)>, half: [f64; 2]) -> Vec<(f64, f64)> {
    for (way, half) in [((1.0, 0.0), half[0]), ((-1.0, 0.0), half[0]), ((0.0, 1.0), half[1]), ((0.0, -1.0), half[1])] {
        let over = |(x, y): (f64, f64)| x * way.0 + y * way.1 - half;
        let mut left = Vec::with_capacity(outline.len() + 1);
        for (i, a) in outline.iter().enumerate() {
            let b = outline[(i + 1) % outline.len()];
            let (from, to) = (over(*a), over(b));
            if from <= 0.0 {
                left.push(*a);
            }
            if (from < 0.0 && to > 0.0) || (from > 0.0 && to < 0.0) {
                let part = from / (from - to);
                left.push((a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part));
            }
        }
        outline = left;
    }
    outline
}

/// The area of an outline, m2, and its middle. `None` if it is next to nothing.
fn middle(outline: &[(f64, f64)]) -> Option<(f64, (f64, f64))> {
    let start = *outline.first()?;
    let (mut area, mut x, mut y) = (0.0, 0.0, 0.0);
    for two in outline.windows(2) {
        let [a, b] = [two[0], two[1]].map(|at| (at.0 - start.0, at.1 - start.1));
        let part = (a.0 * b.1 - a.1 * b.0) / 2.0;
        (area, x, y) = (area + part, x + part * (a.0 + b.0) / 3.0, y + part * (a.1 + b.1) / 3.0);
    }
    (area.abs() > 1e-8).then(|| (area.abs(), (start.0 + x / area, start.1 + y / area)))
}
