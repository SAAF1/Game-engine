//! Draws moving pieces of water as beads joined to one skin, on the graphics card. See `README.md`.
//!
//! The processor moves the pieces and nothing is read back. It needs only `wgpu`, so tests and measurements run it
//! without Bevy.

mod drawer;
mod handfuls;
mod level;
#[cfg(test)]
mod tests;
pub mod timing;
mod tray;

use bevy::math::Vec3;
use eng_ocean::pieces::{Piece, Tank, Water};

/// All there is to draw after a step.
#[derive(Clone, Debug)]
pub struct Moment {
    pub pieces: Vec<Piece>,
    /// In all cells, x fastest and z slowest.
    pub waters: Vec<Water>,
    /// What everything feels, m/s².
    pub pull: Vec3,
    /// Since the last one.
    pub seconds: f32,
}

impl Moment {
    /// `pull` and `seconds` are those of the step the tank just did.
    pub fn of(tank: &Tank, pull: Vec3, seconds: f32) -> Self {
        let mut waters = vec![Water::default(); tank.cells().len()];
        tank.waters().for_each(|(cell, water)| waters[cell] = water);
        Self { pieces: tank.pieces().to_vec(), waters, pull, seconds }
    }
}
