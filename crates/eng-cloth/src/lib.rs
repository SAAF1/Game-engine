//! A net of points that hangs, fills and flaps like cloth. It is for the eye: no simulation reads it. See the README.

use eng_core::{DVec3, GRAVITY};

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
}

/// A round pole with round ends. No point of a cloth may be inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pole {
    pub from: DVec3,
    pub to: DVec3,
    pub radius: f64,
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
    /// How often a step goes over all threads. More is truer and slower.
    pub rounds: usize,
}

impl Default for Around<'_> {
    fn default() -> Self {
        Self { gravity: DVec3::new(0.0, -GRAVITY, 0.0), pressure: 0.0, air: None, poles: &[], rounds: 8 }
    }
}

/// A cloth that moves.
#[derive(Clone, Debug)]
pub struct Net {
    places: Vec<DVec3>,
}

impl Net {
    /// A cloth at rest, with each point `(across, down)` where `place` says. Its threads are as long as in the flat
    /// sheet, so a cloth that starts narrower than it is hangs slack.
    pub fn new(_sheet: &Sheet, _place: impl Fn(usize, usize) -> DVec3) -> Result<Self, ClothError> {
        todo!()
    }

    /// Where the points are, numbered as in [`Sheet::points`].
    pub fn places(&self) -> &[DVec3] {
        &self.places
    }

    /// Ties a point to a place. Call it again to carry the point along.
    pub fn hold(&mut self, _point: usize, _place: DVec3) {
        todo!()
    }

    /// The point flies free again, with the speed it was carried at.
    pub fn let_go(&mut self, _point: usize) {
        todo!()
    }

    /// Moves the cloth by one step of [`eng_core::DT`].
    pub fn step(&mut self, _around: &Around) {
        todo!()
    }
}
