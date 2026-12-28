//! Waves and buoyancy as pure math. Knows nothing about physics engines or rendering.

pub mod basin;
mod buoyancy;
mod chop;
mod gerstner;
mod hull;
pub mod lumps;
mod many;
pub mod pieces;
mod spectrum;

pub use buoyancy::buoyancy;
pub use chop::{CHOP_SIDE, Chop, ChopPoint, ChopTile, SHORTEST_CHOP};
pub use gerstner::GerstnerOcean;
pub use hull::{Afloat, hull_water};
pub use spectrum::SHORTEST_FELT;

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
/// [`SeaState::from_ron`] rejects seas that would fold over themselves.
/// A file has to give one of the two. `(waves: [])` is a calm.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "SeaFile")]
pub struct SeaState {
    /// Waves written by hand. The sum of k * amplitude * steepness must be below 1.
    pub waves: Vec<Wave>,
    /// Or a wind that makes the waves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wind: Option<WindSea>,
}

/// What a sea file may say. A misspelled name must not turn into a calm.
#[derive(Deserialize)]
#[serde(rename = "SeaState", deny_unknown_fields)]
struct SeaFile {
    #[serde(default, deserialize_with = "given")]
    waves: Option<Vec<Wave>>,
    wind: Option<WindSea>,
}

/// So that files say `waves: [..]` and not `waves: Some([..])`.
fn given<'de, D: serde::Deserializer<'de>>(waves: D) -> Result<Option<Vec<Wave>>, D::Error> {
    Vec::deserialize(waves).map(Some)
}

impl TryFrom<SeaFile> for SeaState {
    type Error = OceanError;

    fn try_from(file: SeaFile) -> Result<Self, OceanError> {
        if file.waves.is_none() && file.wind.is_none() {
            return Err(OceanError::Invalid("a sea needs `waves` or `wind`. For a calm, write `waves: []`".into()));
        }
        Ok(Self { waves: file.waves.unwrap_or_default(), wind: file.wind })
    }
}

/// A sea raised by a steady wind over deep water, with swell from elsewhere. The same values always give
/// the same waves. [`WindSea::waves`] move ships, [`WindSea::density`] has the shorter ones that only pictures show.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindSea {
    /// Mean wind over 10 minutes, 10 m above the water, without gusts, m/s. JONSWAP takes it as it is.
    pub wind_speed_10m: f64,
    /// Where the wind blows to, degrees clockwise from north (-Z), like [`Wave::heading_deg`].
    pub heading_deg: f64,
    /// Metres of open water the wind has blown over. More makes higher and longer waves.
    pub fetch: f64,
    /// Which of all possible seas with this wind.
    pub seed: u64,
    /// `steepness` of every wave: 0 = round crests, 1 = as sharp as real deep water.
    pub sharpness: f64,
    /// How far the longest waves gather into long, high rows. 0 = as measured in a wind, 1 = as even as swell
    /// from far away. The height of the whole sea and every shorter wave stay as they are.
    #[serde(default, skip_serializing_if = "nothing")]
    pub rows: f64,
    #[serde(default)]
    pub swell: Vec<SwellTrain>,
}

/// So that a sea without rows is written as it always was.
fn nothing(rows: &f64) -> bool {
    *rows == 0.0
}

/// Long waves from a distant storm.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwellTrain {
    /// Significant height, metres: the average of the highest third.
    pub height: f64,
    /// Seconds between the main crests.
    pub period: f64,
    pub heading_deg: f64,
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
    /// Lets the water around the hull act as her shape says, see [`hull_water`]. The two drags are added to that,
    /// so set them to 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slices: Option<Slices>,
}

/// The hull from bow to stern in even slices across her length. In body space: -z is ahead.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slices {
    /// Where the foremost slice begins and the last one ends, z.
    pub bow: f64,
    pub stern: f64,
    /// As many as there are columns along her, so that none is empty.
    pub count: usize,
}

/// From this drag on, per second, a step turns the speed around instead of only taking it away, and the hull blows up.
pub const DRAG_LIMIT: f64 = 2.0 / DT;

impl Slices {
    /// What is wrong with it, if anything.
    pub fn problem(&self) -> Option<&'static str> {
        let fine = self.bow.is_finite() && self.stern.is_finite() && self.bow < self.stern;
        match (fine, self.count) {
            (false, _) => Some("`bow` must be less than `stern`, both finite"),
            (_, 0 | 1001..) => Some("`count` must be from 1 to 1000"),
            _ => None,
        }
    }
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
