//! Draws moving pieces of water as beads joined to one skin, on the graphics card. See `README.md`.
//!
//! The processor moves the pieces and nothing is read back. It needs only `wgpu`, so tests and measurements run it
//! without Bevy.

mod drawer;
mod handfuls;
mod level;
mod stand_in;
#[cfg(test)]
mod tests;
pub mod timing;

use bevy::math::Vec3;

/// A couple of litres that move together, in metres from a corner of the box of cells.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub place: Vec3,
    pub speed: Vec3,
    pub millilitres: u32,
    /// How white it is, 0 to 1.
    pub air: f32,
    /// How much it moves as one with the water around it, 0 to 1.
    pub dense: f32,
    /// Stays the same as long as the piece lives, and is then given to another.
    pub slot: u32,
    /// Never given to another.
    pub name: u32,
}

/// What the pieces moved through, x fastest and z slowest.
#[derive(Clone, Debug, Default)]
pub struct Cells {
    pub speed: Vec<Vec3>,
    /// The share of a cell that is water.
    pub full: Vec<f32>,
    /// How firmly its water rests on something, 0 to 1.
    pub rests: Vec<f32>,
}

/// All there is to draw after a step.
#[derive(Clone, Debug)]
pub struct Moment {
    pub pieces: Vec<Piece>,
    pub cells: Cells,
    /// What everything feels, m/s².
    pub pull: Vec3,
    /// Since the last one.
    pub seconds: f32,
}
