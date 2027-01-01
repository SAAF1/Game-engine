//! A net of points that hangs, fills and flaps like cloth. It is for the eye: no simulation reads it. See the README.

mod line;
mod pole;
mod rope;
mod stiff;
mod thread;

pub use line::{Line, LineKind};
pub use pole::Pole;
pub use rope::{Floor, Rope};

use eng_core::{DT, DVec3, GRAVITY};
use thread::{Piece, Thread};

/// Points of one net. A sail has 285.
pub const MOST: usize = 10_000;

/// kg/m3
const AIR: f64 = 1.225;
/// Push of the air on a flat plate that faces it, in units of `AIR / 2 * speed^2 * area`. Published for square plates.
const FACE_ON: f64 = 1.17;
/// Drag along both sides of the cloth together, in the same units.
const ALONG: f64 = 0.02;
/// Cloth that moves takes air along, which can weigh more than itself. So thick is that air, in shorter sides of the
/// cloth. A stiff square plate takes 0.45 and waves less. Points on an edge take as much as the others: if they were
/// light, a sail that fills with a jerk would stretch much further.
const TAKEN_ALONG: f64 = 0.3;

#[derive(Debug, thiserror::Error)]
pub enum ClothError {
    #[error("{0}")]
    Invalid(String),
}

/// A piece of cloth as it lies flat.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    /// How many points there are across and down, at least 2 each. Point `(a, d)` is number `d * points[0] + a`.
    pub points: [usize; 2],
    /// Metres across and down, from the first point to the last.
    pub size: [f64; 2],
    /// kg/m2
    pub weight: f64,
    /// How hard it is to bend, N m: a strip 1 m wide needs this moment for a curve of 1 m radius.
    pub bend: f64,
    /// How hard it is to pull askew, N/m.
    pub shear: f64,
}

impl Sheet {
    /// Plain canvas.
    pub fn canvas(points: [usize; 2], size: [f64; 2]) -> Self {
        Self { points, size, weight: 0.5, bend: 0.001, shear: 200.0 }
    }

    fn check(&self) -> Result<(), ClothError> {
        let refuse = |why: String| Err(ClothError::Invalid(why));
        let [across, down] = self.points;
        if across < 2 || down < 2 || across.saturating_mul(down) > MOST {
            return refuse(format!("a cloth has 2 or more points each way and {MOST} at most, not {across} x {down}"));
        }
        let more_than_0 = [("width", self.size[0]), ("height", self.size[1]), ("weight", self.weight)];
        if let Some((name, value)) = more_than_0.into_iter().find(|(_, v)| !(v.is_finite() && *v > 0.0)) {
            return refuse(format!("the {name} of a cloth must be more than 0, not {value}"));
        }
        let at_least_0 = [("bend", self.bend), ("shear", self.shear)];
        if let Some((name, value)) = at_least_0.into_iter().find(|(_, v)| !(v.is_finite() && *v >= 0.0)) {
            return refuse(format!("the {name} of a cloth can't be {value}"));
        }
        Ok(())
    }
}

/// What acts on a net during one step. Ask for it anew in every step.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    /// m/s2
    pub gravity: DVec3,
    /// Even pressure, Pa. It pushes along `(next point across - point) x (next point down - point)`.
    pub pressure: f64,
    /// Velocity of the air at a place, m/s. It pushes on what moves differently. Without it there is no air.
    pub air: Option<&'a dyn Fn(DVec3) -> DVec3>,
    pub poles: &'a [Pole],
    /// What is below or beside a place, if anything is near. Only a [`Rope`] lies on it: cloth only knows poles.
    pub floor: Option<&'a dyn Fn(DVec3) -> Option<Floor>>,
    /// How often a step goes over all threads. More is truer and slower. A [`Rope`] takes that many small steps instead.
    pub rounds: usize,
}

impl Default for Around<'_> {
    fn default() -> Self {
        Self { gravity: DVec3::new(0.0, -GRAVITY, 0.0), pressure: 0.0, air: None, poles: &[], floor: None, rounds: 8 }
    }
}

/// Across a cell from corner to corner. Keeps the cell from being pulled askew.
#[derive(Clone, Debug)]
struct Slant {
    ends: [usize; 2],
}

/// Three points in a row that want to be straight.
#[derive(Clone, Debug)]
struct Fold {
    points: [usize; 3],
    /// How far it gives, m/N, over the square of a step.
    gives: f64,
}

/// A cloth that moves.
#[derive(Clone, Debug)]
pub struct Net {
    across: usize,
    places: Vec<DVec3>,
    /// Where the points were one step ago. The difference is their speed.
    before: Vec<DVec3>,
    /// Where held points have to be.
    held: Vec<Option<DVec3>>,
    /// kg of cloth at each point.
    weights: Vec<f64>,
    /// kg of air that each point takes along.
    taken_along: f64,
    threads: Vec<Thread>,
    slants: Vec<Slant>,
    /// Metres, and how far each gives, m/N over the square of a step.
    slant: (f64, f64),
    folds: Vec<Fold>,
    /// Only kept to save time.
    pieces: Vec<Piece>,
}

impl Net {
    /// A cloth at rest, with each point `(across, down)` where `place` says. Its threads are as long as in the flat
    /// sheet, so a cloth that starts narrower than it is hangs slack.
    pub fn new(sheet: &Sheet, place: impl Fn(usize, usize) -> DVec3) -> Result<Self, ClothError> {
        sheet.check()?;
        let [across, down] = sheet.points;
        let places: Vec<DVec3> = (0..across * down).map(|i| place(i % across, i / across)).collect();
        if let Some(i) = places.iter().position(|p| !p.is_finite()) {
            return Err(ClothError::Invalid(format!("point ({}, {}) of a cloth is nowhere", i % across, i / across)));
        }
        let cell = [sheet.size[0] / (across - 1) as f64, sheet.size[1] / (down - 1) as f64];
        // A point on an edge has half as much cloth around it, in a corner a quarter.
        let share = |n: usize, count: usize| if n == 0 || n == count - 1 { 0.5 } else { 1.0 };
        let area = cell[0] * cell[1];
        let weights = (0..places.len())
            .map(|i| sheet.weight * area * share(i % across, across) * share(i / across, down))
            .collect();

        let rows = (0..down).map(|d| Thread { first: d * across, next: 1, count: across, length: cell[0] });
        let columns = (0..across).map(|a| Thread { first: a, next: across, count: down, length: cell[1] });
        let mut slants = Vec::new();
        let mut folds = Vec::new();
        for i in 0..places.len() {
            let (a, d) = (i % across, i / across);
            if sheet.shear > 0.0 && a + 1 < across && d + 1 < down {
                slants.push(Slant { ends: [i, i + across + 1] });
                slants.push(Slant { ends: [i + 1, i + across] });
            }
            let mut fold = |next: usize, step: f64, wide: f64| {
                let gives = step * step * step / (sheet.bend * wide * DT * DT);
                folds.push(Fold { points: [i, i + next, i + 2 * next], gives });
            };
            if sheet.bend > 0.0 && a + 2 < across {
                fold(1, cell[0], cell[1] * share(d, down));
            }
            if sheet.bend > 0.0 && d + 2 < down {
                fold(across, cell[1], cell[0] * share(a, across));
            }
        }
        let long = (cell[0] * cell[0] + cell[1] * cell[1]).sqrt();
        // Of a cell pulled askew, one slant gets longer and the other shorter.
        let gives = 2.0 * area / (sheet.shear * long * long * DT * DT);
        Ok(Self {
            across,
            before: places.clone(),
            held: vec![None; places.len()],
            places,
            weights,
            taken_along: AIR * TAKEN_ALONG * sheet.size[0].min(sheet.size[1]) * area,
            threads: rows.chain(columns).collect(),
            slants,
            slant: (long, gives),
            folds,
            pieces: Vec::new(),
        })
    }

    /// Where the points are, numbered as in [`Sheet::points`].
    pub fn places(&self) -> &[DVec3] {
        &self.places
    }

    /// Ties a point to a place. Call it again to carry the point along.
    pub fn hold(&mut self, point: usize, place: DVec3) {
        self.held[point] = Some(place);
    }

    /// The point flies free again, with the speed it was carried at.
    pub fn let_go(&mut self, point: usize) {
        self.held[point] = None;
    }

    /// Moves the cloth by one step of [`eng_core::DT`].
    pub fn step(&mut self, around: &Around) {
        let along = if around.air.is_some() { self.taken_along } else { 0.0 };
        // How easily each point moves, 1/kg. A held one doesn't.
        let light: Vec<f64> = (self.held.iter().zip(&self.weights))
            .map(|(held, weight)| if held.is_some() { 0.0 } else { 1.0 / (weight + along) })
            .collect();
        let move_on = |i: usize| self.places[i] * 2.0 - self.before[i] + self.push(i, light[i], around);
        let mut places: Vec<DVec3> = (0..light.len()).map(|i| self.held[i].unwrap_or_else(|| move_on(i))).collect();
        let start = &self.places;
        for fold in &self.folds {
            fold.straighten(&mut places, &light);
        }
        for slant in &self.slants {
            slant.pull_in(self.slant, &mut places, &light);
        }
        let near = pole::near(around.poles, start, &places, &light);
        for _ in 0..around.rounds {
            for thread in &self.threads {
                thread.pull_in(|_| thread.length, &mut places, &light, &mut self.pieces);
            }
            for &(i, pole) in &near {
                places[i] = around.poles[pole].keep_out(start[i], places[i]);
            }
        }
        pole::keep_all_out(around.poles, start, &mut places, &light);
        self.before = std::mem::replace(&mut self.places, places);
    }

    /// How far gravity, pressure and air move a point in one step.
    fn push(&self, i: usize, light: f64, around: &Around) -> DVec3 {
        let (across, count, here) = (self.across, self.places.len(), self.places[i]);
        // Across and down between the neighbours. On an edge the point stands in for the one that isn't there, so it
        // gets half the area, and in a corner a quarter.
        let right = self.places[if i % across + 1 < across { i + 1 } else { i }];
        let left = self.places[if i.is_multiple_of(across) { i } else { i - 1 }];
        let below = self.places[if i + across < count { i + across } else { i }];
        let above = self.places[if i >= across { i - across } else { i }];
        let area = (right - left).cross(below - above) / 4.0;
        // Gravity pulls the cloth, not the air that goes along.
        let mut force = area * around.pressure + around.gravity * self.weights[i];
        if let Some(air) = around.air {
            let felt = air(here) - (here - self.before[i]) / DT;
            let size = area.length();
            let facing = if size > 0.0 { area / size } else { DVec3::ZERO };
            let through = facing * felt.dot(facing);
            let strength = AIR / 2.0 * felt.length() * size;
            // Never more than takes the point along at once: light cloth in a great wind would be thrown back.
            let most = 1.0 / (light * DT);
            force += through * (strength * FACE_ON).min(most) + (felt - through) * (strength * ALONG).min(most);
        }
        force * light * DT * DT
    }
}

impl Slant {
    /// Once a step, before the rounds. In the rounds it would fight the threads: light points move further by it than
    /// 8 rounds can bring back, and a flag of 1 m got threads twice as long.
    fn pull_in(&self, (long, gives): (f64, f64), places: &mut [DVec3], light: &[f64]) {
        let [a, b] = self.ends;
        let between = places[b] - places[a];
        let length = between.length();
        if length == 0.0 {
            return;
        }
        let along = between * ((length - long) / (length * (light[a] + light[b] + gives)));
        places[a] += along * light[a];
        places[b] -= along * light[b];
    }
}

impl Fold {
    /// Once a step is enough: bending is weak beside everything else.
    fn straighten(&self, places: &mut [DVec3], light: &[f64]) {
        let [a, b, c] = self.points;
        let off = places[a] - places[b] * 2.0 + places[c];
        let push = off / (light[a] + 4.0 * light[b] + light[c] + self.gives);
        places[a] -= push * light[a];
        places[b] += push * (2.0 * light[b]);
        places[c] -= push * light[c];
    }
}
