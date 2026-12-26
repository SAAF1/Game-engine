//! Validated camera mode definitions and RON preset bank (`BTreeMap`-backed).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{CameraError, parse_ron, to_ron_pretty};
use crate::obstacle::BoomArmConfig;
use crate::shake::ShakeConfig;
use crate::spline::SplineRail;
use crate::spring::SpringParams;

fn validate_fov(fov_deg: f64, field: &str) -> Result<(), CameraError> {
    if !fov_deg.is_finite() {
        return Err(CameraError::non_finite(field));
    }
    if fov_deg <= 1.0 || fov_deg >= 179.0 {
        return Err(CameraError::out_of_range(field, "must be strictly in (1, 179) degrees"));
    }
    Ok(())
}

fn validate_pitch_limits(min_pitch: f64, max_pitch: f64, prefix: &str) -> Result<(), CameraError> {
    const LIMIT: f64 = std::f64::consts::FRAC_PI_2 - 0.01;
    if !min_pitch.is_finite() {
        return Err(CameraError::non_finite(format!("{prefix}.min_pitch_rad")));
    }
    if !max_pitch.is_finite() {
        return Err(CameraError::non_finite(format!("{prefix}.max_pitch_rad")));
    }
    if min_pitch < -LIMIT || max_pitch > LIMIT || min_pitch > max_pitch {
        return Err(CameraError::out_of_range(
            format!("{prefix}.pitch_limits"),
            "must satisfy -pi/2 < min_pitch_rad <= max_pitch_rad < pi/2",
        ));
    }
    Ok(())
}

/// 35mm-style third-person over-the-shoulder camera with velocity look-ahead.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverShoulderConfig {
    pub fov_deg: f64,
    pub pivot_height_m: f64,
    pub shoulder_right_m: f64,
    pub boom_distance_m: f64,
    pub min_pitch_rad: f64,
    pub max_pitch_rad: f64,
    pub look_ahead_time_s: f64,
    pub max_look_ahead_m: f64,
    pub position_spring: SpringParams,
    pub rotation_omega: f64,
}

impl Default for OverShoulderConfig {
    fn default() -> Self {
        Self {
            fov_deg: 42.0,
            pivot_height_m: 1.65,
            shoulder_right_m: 0.45,
            boom_distance_m: 3.0,
            min_pitch_rad: -1.15,
            max_pitch_rad: 1.15,
            look_ahead_time_s: 0.30,
            max_look_ahead_m: 2.0,
            position_spring: SpringParams::critically_damped(14.0),
            rotation_omega: 18.0,
        }
    }
}

impl OverShoulderConfig {
    pub fn validate(&self, field: &str) -> Result<(), CameraError> {
        validate_fov(self.fov_deg, &format!("{field}.fov_deg"))?;
        validate_pitch_limits(self.min_pitch_rad, self.max_pitch_rad, field)?;
        for (name, val) in [
            ("pivot_height_m", self.pivot_height_m),
            ("shoulder_right_m", self.shoulder_right_m),
            ("boom_distance_m", self.boom_distance_m),
            ("look_ahead_time_s", self.look_ahead_time_s),
            ("max_look_ahead_m", self.max_look_ahead_m),
            ("rotation_omega", self.rotation_omega),
        ] {
            if !val.is_finite() {
                return Err(CameraError::non_finite(format!("{field}.{name}")));
            }
        }
        if self.boom_distance_m <= 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.boom_distance_m"), "must be > 0"));
        }
        if self.look_ahead_time_s < 0.0 || self.max_look_ahead_m < 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.look_ahead"), "must be >= 0"));
        }
        if self.rotation_omega <= 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.rotation_omega"), "must be > 0"));
        }
        self.position_spring.validate(&format!("{field}.position_spring"))?;
        Ok(())
    }
}

/// Moving/rolling deck camera that tracks deck heave and heading while stabilizing toward world horizon.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckHorizonConfig {
    pub fov_deg: f64,
    pub pivot_height_m: f64,
    pub shoulder_right_m: f64,
    pub boom_distance_m: f64,
    pub min_pitch_rad: f64,
    pub max_pitch_rad: f64,
    /// Fraction of deck roll passed through to the camera (`0.0` = pure world horizon, `1.0` = deck-locked).
    pub roll_follow: f64,
    /// Fraction of deck pitch passed through to the camera (`0.0` = pure world horizon, `1.0` = deck-locked).
    pub pitch_follow: f64,
    /// Analytical spring smoothing the horizon roll/pitch angle.
    pub horizon_spring: SpringParams,
    pub position_spring: SpringParams,
    pub rotation_omega: f64,
}

impl Default for DeckHorizonConfig {
    fn default() -> Self {
        Self {
            fov_deg: 50.0,
            pivot_height_m: 1.70,
            shoulder_right_m: 0.35,
            boom_distance_m: 3.6,
            min_pitch_rad: -1.10,
            max_pitch_rad: 1.10,
            roll_follow: 0.12,
            pitch_follow: 0.20,
            horizon_spring: SpringParams::critically_damped(6.0),
            position_spring: SpringParams::critically_damped(12.0),
            rotation_omega: 14.0,
        }
    }
}

impl DeckHorizonConfig {
    pub fn validate(&self, field: &str) -> Result<(), CameraError> {
        validate_fov(self.fov_deg, &format!("{field}.fov_deg"))?;
        validate_pitch_limits(self.min_pitch_rad, self.max_pitch_rad, field)?;
        for (name, val) in [
            ("pivot_height_m", self.pivot_height_m),
            ("shoulder_right_m", self.shoulder_right_m),
            ("boom_distance_m", self.boom_distance_m),
            ("roll_follow", self.roll_follow),
            ("pitch_follow", self.pitch_follow),
            ("rotation_omega", self.rotation_omega),
        ] {
            if !val.is_finite() {
                return Err(CameraError::non_finite(format!("{field}.{name}")));
            }
        }
        if self.boom_distance_m <= 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.boom_distance_m"), "must be > 0"));
        }
        if !(0.0..=1.0).contains(&self.roll_follow) {
            return Err(CameraError::out_of_range(format!("{field}.roll_follow"), "must be in [0, 1]"));
        }
        if !(0.0..=1.0).contains(&self.pitch_follow) {
            return Err(CameraError::out_of_range(format!("{field}.pitch_follow"), "must be in [0, 1]"));
        }
        if self.rotation_omega <= 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.rotation_omega"), "must be > 0"));
        }
        self.horizon_spring.validate(&format!("{field}.horizon_spring"))?;
        self.position_spring.validate(&format!("{field}.position_spring"))?;
        Ok(())
    }
}

/// Spherical orbit camera around a target pivot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitConfig {
    pub fov_deg: f64,
    pub pivot_height_m: f64,
    pub min_distance_m: f64,
    pub max_distance_m: f64,
    pub min_pitch_rad: f64,
    pub max_pitch_rad: f64,
    pub position_spring: SpringParams,
    pub rotation_omega: f64,
}

impl Default for OrbitConfig {
    fn default() -> Self {
        Self {
            fov_deg: 50.0,
            pivot_height_m: 1.5,
            min_distance_m: 2.0,
            max_distance_m: 12.0,
            min_pitch_rad: -1.35,
            max_pitch_rad: 1.35,
            position_spring: SpringParams::critically_damped(12.0),
            rotation_omega: 16.0,
        }
    }
}

impl OrbitConfig {
    pub fn validate(&self, field: &str) -> Result<(), CameraError> {
        validate_fov(self.fov_deg, &format!("{field}.fov_deg"))?;
        validate_pitch_limits(self.min_pitch_rad, self.max_pitch_rad, field)?;
        for (name, val) in [
            ("pivot_height_m", self.pivot_height_m),
            ("min_distance_m", self.min_distance_m),
            ("max_distance_m", self.max_distance_m),
            ("rotation_omega", self.rotation_omega),
        ] {
            if !val.is_finite() {
                return Err(CameraError::non_finite(format!("{field}.{name}")));
            }
        }
        if self.min_distance_m <= 0.0 || self.max_distance_m < self.min_distance_m {
            return Err(CameraError::out_of_range(
                format!("{field}.distance"),
                "must satisfy 0 < min_distance_m <= max_distance_m",
            ));
        }
        if self.rotation_omega <= 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.rotation_omega"), "must be > 0"));
        }
        self.position_spring.validate(&format!("{field}.position_spring"))?;
        Ok(())
    }
}

/// Narrow-FOV spyglass / telephoto sighting camera with deterministic hand sway.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpyglassConfig {
    pub wide_fov_deg: f64,
    pub narrow_fov_deg: f64,
    pub eye_height_m: f64,
    pub forward_offset_m: f64,
    pub min_pitch_rad: f64,
    pub max_pitch_rad: f64,
    pub sway_amplitude_rad: f64,
    pub sway_freq_hz: f64,
    pub roll_follow: f64,
    pub position_spring: SpringParams,
    pub rotation_omega: f64,
}

impl Default for SpyglassConfig {
    fn default() -> Self {
        Self {
            wide_fov_deg: 20.0,
            narrow_fov_deg: 8.0,
            eye_height_m: 1.65,
            forward_offset_m: 0.15,
            min_pitch_rad: -1.25,
            max_pitch_rad: 1.25,
            sway_amplitude_rad: 0.0035,
            sway_freq_hz: 0.65,
            roll_follow: 0.0,
            position_spring: SpringParams::critically_damped(24.0),
            rotation_omega: 22.0,
        }
    }
}

impl SpyglassConfig {
    pub fn validate(&self, field: &str) -> Result<(), CameraError> {
        validate_fov(self.wide_fov_deg, &format!("{field}.wide_fov_deg"))?;
        validate_fov(self.narrow_fov_deg, &format!("{field}.narrow_fov_deg"))?;
        if self.narrow_fov_deg > self.wide_fov_deg {
            return Err(CameraError::out_of_range(
                format!("{field}.narrow_fov_deg"),
                "must be <= wide_fov_deg",
            ));
        }
        validate_pitch_limits(self.min_pitch_rad, self.max_pitch_rad, field)?;
        for (name, val) in [
            ("eye_height_m", self.eye_height_m),
            ("forward_offset_m", self.forward_offset_m),
            ("sway_amplitude_rad", self.sway_amplitude_rad),
            ("sway_freq_hz", self.sway_freq_hz),
            ("roll_follow", self.roll_follow),
            ("rotation_omega", self.rotation_omega),
        ] {
            if !val.is_finite() {
                return Err(CameraError::non_finite(format!("{field}.{name}")));
            }
        }
        if self.sway_amplitude_rad < 0.0 || self.sway_freq_hz < 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.sway"), "must be >= 0"));
        }
        if !(0.0..=1.0).contains(&self.roll_follow) {
            return Err(CameraError::out_of_range(format!("{field}.roll_follow"), "must be in [0, 1]"));
        }
        if self.rotation_omega <= 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.rotation_omega"), "must be > 0"));
        }
        self.position_spring.validate(&format!("{field}.position_spring"))?;
        Ok(())
    }
}

/// High-speed chase camera with velocity-aligned trailing, speed-scaled FOV, and turn banking.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightChaseConfig {
    pub base_fov_deg: f64,
    pub max_fov_deg: f64,
    pub min_speed_mps: f64,
    pub max_speed_mps: f64,
    pub chase_distance_m: f64,
    pub height_offset_m: f64,
    pub look_ahead_m: f64,
    pub bank_factor: f64,
    pub max_bank_rad: f64,
    pub position_spring: SpringParams,
    pub rotation_omega: f64,
}

impl Default for FlightChaseConfig {
    fn default() -> Self {
        Self {
            base_fov_deg: 55.0,
            max_fov_deg: 82.0,
            min_speed_mps: 5.0,
            max_speed_mps: 60.0,
            chase_distance_m: 8.5,
            height_offset_m: 2.4,
            look_ahead_m: 6.0,
            bank_factor: 0.35,
            max_bank_rad: 0.45,
            position_spring: SpringParams::new(8.0, 0.92),
            rotation_omega: 10.0,
        }
    }
}

impl FlightChaseConfig {
    pub fn validate(&self, field: &str) -> Result<(), CameraError> {
        validate_fov(self.base_fov_deg, &format!("{field}.base_fov_deg"))?;
        validate_fov(self.max_fov_deg, &format!("{field}.max_fov_deg"))?;
        if self.max_fov_deg < self.base_fov_deg {
            return Err(CameraError::out_of_range(format!("{field}.max_fov_deg"), "must be >= base_fov_deg"));
        }
        for (name, val) in [
            ("min_speed_mps", self.min_speed_mps),
            ("max_speed_mps", self.max_speed_mps),
            ("chase_distance_m", self.chase_distance_m),
            ("height_offset_m", self.height_offset_m),
            ("look_ahead_m", self.look_ahead_m),
            ("bank_factor", self.bank_factor),
            ("max_bank_rad", self.max_bank_rad),
            ("rotation_omega", self.rotation_omega),
        ] {
            if !val.is_finite() {
                return Err(CameraError::non_finite(format!("{field}.{name}")));
            }
        }
        if self.min_speed_mps < 0.0 || self.max_speed_mps <= self.min_speed_mps {
            return Err(CameraError::out_of_range(
                format!("{field}.speed_range"),
                "must satisfy 0 <= min_speed_mps < max_speed_mps",
            ));
        }
        if self.chase_distance_m <= 0.0 || self.look_ahead_m < 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.chase_distance_m"), "must be > 0"));
        }
        if !(0.0..=1.0).contains(&self.bank_factor) || self.max_bank_rad < 0.0 || self.max_bank_rad > 1.4 {
            return Err(CameraError::out_of_range(format!("{field}.bank"), "invalid bank_factor or max_bank_rad"));
        }
        if self.rotation_omega <= 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.rotation_omega"), "must be > 0"));
        }
        self.position_spring.validate(&format!("{field}.position_spring"))?;
        Ok(())
    }
}

/// Keyframe cinematic spline playback configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplineRailConfig {
    pub rail: SplineRail,
    pub playback_speed: f64,
    pub start_time: f64,
}

impl SplineRailConfig {
    pub fn validate(&self, field: &str) -> Result<(), CameraError> {
        self.rail.validate()?;
        if !self.playback_speed.is_finite() {
            return Err(CameraError::non_finite(format!("{field}.playback_speed")));
        }
        if !self.start_time.is_finite() {
            return Err(CameraError::non_finite(format!("{field}.start_time")));
        }
        Ok(())
    }
}

/// Active camera behavior mode.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CameraMode {
    OverShoulder(OverShoulderConfig),
    DeckHorizonLock(DeckHorizonConfig),
    Orbit(OrbitConfig),
    Spyglass(SpyglassConfig),
    FlightChase(FlightChaseConfig),
    SplineRail(SplineRailConfig),
}

impl CameraMode {
    pub fn validate(&self) -> Result<(), CameraError> {
        match self {
            Self::OverShoulder(c) => c.validate("over_shoulder"),
            Self::DeckHorizonLock(c) => c.validate("deck_horizon_lock"),
            Self::Orbit(c) => c.validate("orbit"),
            Self::Spyglass(c) => c.validate("spyglass"),
            Self::FlightChase(c) => c.validate("flight_chase"),
            Self::SplineRail(c) => c.validate("spline_rail"),
        }
    }
}

/// Complete validated rig configuration (mode + boom-arm + FOV spring + shake).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraRigConfig {
    pub mode: CameraMode,
    #[serde(default)]
    pub boom: BoomArmConfig,
    #[serde(default = "default_fov_spring")]
    pub fov_spring: SpringParams,
    #[serde(default)]
    pub shake: ShakeConfig,
}

fn default_fov_spring() -> SpringParams {
    SpringParams::critically_damped(14.0)
}

impl CameraRigConfig {
    pub fn from_ron(text: &str) -> Result<Self, CameraError> {
        let cfg: Self = parse_ron(text)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn to_ron(&self) -> Result<String, CameraError> {
        self.validate()?;
        to_ron_pretty(self)
    }

    pub fn validate(&self) -> Result<(), CameraError> {
        self.mode.validate()?;
        self.boom.validate("boom")?;
        self.fov_spring.validate("fov_spring")?;
        self.shake.validate("shake")?;
        Ok(())
    }
}

/// Deterministic `BTreeMap`-backed library of named RON camera presets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraPresetBank {
    pub presets: BTreeMap<String, CameraRigConfig>,
}

impl CameraPresetBank {
    pub fn from_ron(text: &str) -> Result<Self, CameraError> {
        let bank: Self = parse_ron(text)?;
        bank.validate()?;
        Ok(bank)
    }

    pub fn to_ron(&self) -> Result<String, CameraError> {
        self.validate()?;
        to_ron_pretty(self)
    }

    pub fn validate(&self) -> Result<(), CameraError> {
        if self.presets.is_empty() {
            return Err(CameraError::out_of_range("presets", "preset bank must not be empty"));
        }
        for (name, cfg) in &self.presets {
            if name.trim().is_empty() {
                return Err(CameraError::out_of_range("presets", "preset name must be non-empty"));
            }
            cfg.validate()?;
        }
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&CameraRigConfig, CameraError> {
        self.presets.get(name).ok_or_else(|| CameraError::UnknownPreset { name: name.to_owned() })
    }
}
