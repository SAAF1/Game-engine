//! From footprints to legs: where the hips, knees, ankles and soles of someone are. A formula, with no memory: the same
//! moment gives the same picture, whatever was drawn before it. Metres, in the world, +Y up.

use bevy::math::{DQuat, DVec3};

/// Lengths of someone's legs. They stand up straight on level ground with their knees all but stretched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    /// How high the joints of the hips are, and how far each is beside the middle.
    pub hip: f64,
    pub aside: f64,
    /// From hip to knee, and from knee to ankle.
    pub thigh: f64,
    pub shin: f64,
    /// How high the ankle is above the sole, and how far behind the sole's middle.
    pub ankle: f64,
    pub behind: f64,
    /// From the middle of the sole back to the heel, and ahead to where the toes bend and to their tips.
    pub heel: f64,
    pub ball: f64,
    pub tip: f64,
}

/// A place for a sole. -Z is where the toes point, +Y up out of the ground there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sole {
    pub place: DVec3,
    pub turn: DQuat,
}

/// What one foot does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// Where it stands, or stood last.
    pub from: Sole,
    /// While it is in the air: where it will come down, and how far it is on its way, 0 to 1.
    pub to: Option<(Sole, f64)>,
}

/// One leg. The sole is flat from heel to ball, and bends there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub hip: DVec3,
    pub knee: DVec3,
    pub ankle: DVec3,
    /// Points on the underside of the foot.
    pub heel: DVec3,
    pub ball: DVec3,
    pub tip: DVec3,
}

/// Left, then right. `place` is the point on the ground below them and `faces` where they look: -Z, and +Y up.
pub fn legs(build: &Build, place: DVec3, faces: DQuat, feet: &[Step; 2]) -> [Leg; 2] {
    todo!()
}

#[cfg(test)]
mod expected;
