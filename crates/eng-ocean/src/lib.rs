//! Waves and buoyancy as pure math. Knows nothing about physics engines or rendering.

mod buoyancy;
mod gerstner;

pub use buoyancy::buoyancy;
pub use gerstner::GerstnerOcean;

use eng_core::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterSample {
    pub height: f64,
    pub normal: DVec3,
    pub velocity: DVec3,
}

pub trait WaterSurface: Send + Sync {
    /// The surface directly above or below world (x, z) at time `t`.
    /// Implementations must undo Gerstner's sideways displacement.
    fn sample(&self, x: f64, z: f64, t: f64) -> WaterSample;

    /// The mean over an upright stretch at world (x, z), reaching from `from` to `to` metres under the surface.
    /// Unless a sea knows better, nothing changes with depth.
    fn below(&self, x: f64, z: f64, t: f64, from: f64, to: f64) -> WaterBelow {
        let _ = (from, to);
        let WaterSample { normal, velocity, .. } = self.sample(x, z, t);
        WaterBelow { velocity, wave_pressure: DVec3::new(-normal.x / normal.y, 0.0, -normal.z / normal.y) }
    }
}

/// How waves move and press the water under the surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterBelow {
    pub velocity: DVec3,
    /// How the pressure of the waves changes with the place, as metres of water per metre. Water pushes a
    /// volume `V` in it with `WATER_DENSITY * GRAVITY * V * (up - wave_pressure)`.
    pub wave_pressure: DVec3,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Wave {
    pub amplitude: f64,
    pub wavelength: f64,
    /// Direction of travel, degrees clockwise from north (-Z).
    pub heading_deg: f64,
    /// Sideways motion relative to `amplitude`: 0 = plain sine, 1 = full circular motion.
    pub steepness: f64,
    /// Radians.
    pub phase: f64,
}

/// Loaded from `*.sea.ron`. The renderer uses the same values and the same formula.
/// [`SeaState::from_ron`] rejects seas that would fold: the sum of k * amplitude * steepness must be below 1.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SeaState {
    pub waves: Vec<Wave>,
}

/// A vertical column of hull, in body space.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct FloatColumn {
    pub bottom: DVec3,
    pub height: f64,
    pub area: f64,
}

/// Drag is per second: each column resists with drag * (hull mass / column count) * relative speed.
/// Drag fades in evenly while less than a tenth of the column's length is wet, and is 0 when it is dry.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HullFloat {
    pub columns: Vec<FloatColumn>,
    pub drag_vertical: f64,
    pub drag_horizontal: f64,
}

#[derive(Debug, thiserror::Error)]
pub enum OceanError {
    #[error("{0}")]
    Invalid(String),
}

/// Water at a constant height. Also the calm sea of the physics gates.
#[derive(Clone, Copy, Debug, Default)]
pub struct FlatWater {
    pub height: f64,
}

impl WaterSurface for FlatWater {
    fn sample(&self, _x: f64, _z: f64, _t: f64) -> WaterSample {
        WaterSample { height: self.height, normal: DVec3::Y, velocity: DVec3::ZERO }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn m1_sea_file_parses() {
        let text = include_str!("../../../scenarios/m1.sea.ron");
        assert_eq!(SeaState::from_ron(text).unwrap().waves.len(), 3);
    }
}
