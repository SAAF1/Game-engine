//! Draws moving pieces of water as beads joined to one skin, on the graphics card. See `README.md`.
//!
//! The processor moves the pieces and nothing is read back. All but `engine` and `hand` needs only `wgpu`, so tests and
//! measurements run it without Bevy.

mod card;
mod damp;
mod drawer;
mod engine;
mod field;
mod hand;
mod handfuls;
mod hidden;
mod level;
mod open;
mod sheets;
mod stage;
#[cfg(test)]
mod tests;
pub mod timing;
mod tray;

pub use engine::{LooseWater, Newer};
pub(crate) use engine::{build, instead};
pub use hand::{LooseTrail, Noted};

use bevy::math::Vec3;
use eng_ocean::pieces::{Piece, Tank, Water};

/// All there is to draw after a step.
#[derive(Clone, Debug)]
pub struct Moment {
    pub pieces: Vec<Piece>,
    /// The cells that have any, by number.
    pub waters: Vec<(u32, Water)>,
    /// What everything feels, m/s².
    pub pull: Vec3,
    /// Since the last one.
    pub seconds: f32,
}

impl Moment {
    /// `pull` and `seconds` are those of the step the tank just did.
    pub fn of(tank: &Tank, pull: Vec3, seconds: f32) -> Self {
        let waters = tank.waters().map(|(cell, water)| (cell as u32, water)).collect();
        // What climbs the side outside looks the same.
        Self { pieces: [tank.pieces(), tank.climbing()].concat(), waters, pull, seconds }
    }
}
