//! Pure-Rust, zero-Bevy, `libm`-only deterministic Weather & Sea-State Scheduler (`eng-weather-sched`).
//!
//! Coordinates maritime weather regimes, smooth $C^2$ transitions, physically-lagged Beaufort sea state,
//! diurnal solar/lunar astronomy, seeded Poisson lightning & 343 m/s thunder events, and per-surface-zone
//! wetness & puddle depth — with 100% bit-exact cross-platform determinism and RON save/restore invariance.

#![forbid(unsafe_code)]

pub mod astro;
pub mod lightning;
pub mod regime;
pub mod rng;
pub mod timeline;
pub mod wetness;

pub use astro::{AstroState, GeoLocation, SYNODIC_MONTH_DAYS, evaluate_astro, kasten_czeplak_transmittance, solar_declination_rad};
pub use lightning::{
    LightningConfig, LightningScheduler, LightningSnapshot, LightningStrike, MAX_PENDING_THUNDER, SPEED_OF_SOUND_M_S,
    ThunderEvent,
};
pub use regime::{
    BEAUFORT_TABLE, GRAVITY_M_S2, KOSCHMIEDER_CONST, SeaLagConfig, SeaState, WeatherParameters, WeatherRegime,
    beaufort_to_sea_state, lerp_angle_deg, shortest_angle_delta_deg, smoothstep_c2, visibility_to_extinction,
    wrap_deg_360,
};
pub use rng::{DeterministicRng, splitmix64};
pub use timeline::{ProceduralConfig, ScheduleMode, WeatherConfig, WeatherKeyframe};
pub use wetness::{
    EvaporationConfig, SURFACE_ZONE_COUNT, SurfaceWetnessState, SurfaceZone, ZoneProfile, ZoneWetness,
};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use timeline::{ProceduralState, ResolvedKeyframe};

/// Built-in validated `.weather.ron` presets shipped with the crate.
pub const PRESETS: [(&str, &str); 2] = [
    ("north_atlantic_front", include_str!("../presets/north_atlantic_front.weather.ron")),
    ("trade_winds_passage", include_str!("../presets/trade_winds_passage.weather.ron")),
];

/// Validation, stepping, and serialization errors.
#[derive(Debug, Error)]
pub enum WeatherError {
    #[error("invalid weather config: {0}")]
    InvalidConfig(String),
    #[error("invalid step delta: {0}")]
    InvalidStep(String),
    #[error("invalid saved weather state: {0}")]
    InvalidState(String),
    #[error("failed to parse RON: {0}")]
    ParseError(String),
    #[error("failed to serialize RON: {0}")]
    SerializeError(String),
}

/// Complete read-only snapshot of weather, sea state, astronomy, lightning, and surface wetness at one instant.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeatherSnapshot {
    /// Elapsed simulation time in seconds.
    pub time_s: f64,
    /// Current dominant weather regime.
    pub regime: WeatherRegime,
    /// Instantaneous blended atmospheric target parameters (wind, rain, fog, pressure, humidity).
    pub atmosphere: WeatherParameters,
    /// Koschmieder fog/haze extinction coefficient $\sigma_{\text{ext}} = -\ln(0.05) / V$ ($\text{m}^{-1}$).
    pub fog_extinction: f64,
    /// Physically-lagged ocean sea state (wave height, period, heading, effective Beaufort).
    pub sea: SeaState,
    /// Deterministic diurnal solar & lunar astronomical state.
    pub astro: AstroState,
    /// Lightning flash envelope, newly fired strike, and arriving acoustic thunder event.
    pub lightning: LightningSnapshot,
    /// Per-surface-zone wetness (`0..1`) and standing puddle depth (`mm`).
    pub wetness: SurfaceWetnessState,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum ScheduleState {
    Scripted { keyframes: Vec<ResolvedKeyframe>, cursor: usize },
    Procedural(ProceduralState),
}

/// Deterministic, fully serializable weather & sea-state scheduler.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherScheduler {
    time_s: f64,
    tick_count: u64,
    location: GeoLocation,
    sea_lag: SeaLagConfig,
    lightning_cfg: LightningConfig,
    evaporation_cfg: EvaporationConfig,
    schedule: ScheduleState,
    regime: WeatherRegime,
    atmosphere: WeatherParameters,
    sea: SeaState,
    lightning: LightningScheduler,
    wetness: SurfaceWetnessState,
    last_lightning: LightningSnapshot,
}

impl WeatherScheduler {
    /// Constructs a validated scheduler from a [`WeatherConfig`].
    pub fn new(config: WeatherConfig) -> Result<Self, WeatherError> {
        config.validate()?;
        let (schedule, regime, atmosphere) = match config.schedule {
            ScheduleMode::Scripted(frames) => {
                let mut resolved = Vec::with_capacity(frames.len());
                for (i, kf) in frames.iter().enumerate() {
                    resolved.push(ResolvedKeyframe { time_s: kf.time_s, regime: kf.regime, params: kf.resolve(i)? });
                }
                let first = resolved[0];
                (ScheduleState::Scripted { keyframes: resolved, cursor: 0 }, first.regime, first.params)
            }
            ScheduleMode::Procedural(proc_cfg) => {
                let state = ProceduralState::new(config.seed, proc_cfg);
                let (r, p) = state.current();
                (ScheduleState::Procedural(state), r, p)
            }
        };

        let sea = SeaState::from_parameters(&atmosphere);
        let lightning = LightningScheduler::new(config.seed);
        let last_lightning = lightning.current_snapshot();
        let wetness = SurfaceWetnessState::from_initial_wetness(config.initial_wetness);

        Ok(Self {
            time_s: 0.0,
            tick_count: 0,
            location: config.location,
            sea_lag: config.sea_lag,
            lightning_cfg: config.lightning,
            evaporation_cfg: config.evaporation,
            schedule,
            regime,
            atmosphere,
            sea,
            lightning,
            wetness,
            last_lightning,
        })
    }

    /// Loads and validates a scheduler directly from a `.weather.ron` configuration string.
    pub fn from_config_ron(ron_str: &str) -> Result<Self, WeatherError> {
        Self::new(WeatherConfig::from_ron(ron_str)?)
    }

    /// Loads one of the built-in [`PRESETS`] by name.
    pub fn from_preset(name: &str) -> Result<Self, WeatherError> {
        let (_, text) = PRESETS
            .iter()
            .find(|(k, _)| *k == name)
            .ok_or_else(|| WeatherError::InvalidConfig(format!("unknown weather preset `{name}`")))?;
        Self::from_config_ron(text)
    }

    /// Serializes the full scheduler state to RON for bit-exact save/restore continuation.
    pub fn save_ron(&self) -> Result<String, WeatherError> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| WeatherError::SerializeError(e.to_string()))
    }

    /// Restores and strictly validates a saved scheduler state from RON.
    pub fn restore_ron(ron_str: &str) -> Result<Self, WeatherError> {
        let sched: Self = ron::from_str(ron_str).map_err(|e| WeatherError::ParseError(e.to_string()))?;
        sched.validate_state()?;
        Ok(sched)
    }

    /// Validates all internal state invariants (used after deserializing saved state).
    pub fn validate_state(&self) -> Result<(), WeatherError> {
        if !self.time_s.is_finite() || self.time_s < 0.0 {
            return Err(WeatherError::InvalidState(format!("time_s must be finite >= 0, got {}", self.time_s)));
        }
        self.location.validate()?;
        self.sea_lag.validate()?;
        self.lightning_cfg.validate()?;
        self.evaporation_cfg.validate()?;
        self.atmosphere.validate("state.atmosphere.")?;
        self.sea.validate()?;
        self.lightning.validate()?;
        self.wetness.validate()?;

        match &self.schedule {
            ScheduleState::Scripted { keyframes, cursor } => {
                if keyframes.is_empty() {
                    return Err(WeatherError::InvalidState("saved scripted schedule has 0 keyframes".to_owned()));
                }
                if *cursor >= keyframes.len() {
                    return Err(WeatherError::InvalidState(format!(
                        "saved cursor {cursor} out of bounds for {} keyframes",
                        keyframes.len()
                    )));
                }
                let mut prev_t: Option<f64> = None;
                for (i, kf) in keyframes.iter().enumerate() {
                    if !kf.time_s.is_finite() || kf.time_s < 0.0 {
                        return Err(WeatherError::InvalidState(format!("saved keyframe[{i}].time_s invalid")));
                    }
                    if let Some(pt) = prev_t
                        && kf.time_s <= pt
                    {
                        return Err(WeatherError::InvalidState(format!("saved keyframes not strictly sorted at {i}")));
                    }
                    kf.params.validate(&format!("saved_keyframe[{i}]."))?;
                    prev_t = Some(kf.time_s);
                }
            }
            ScheduleState::Procedural(proc_state) => {
                proc_state.validate()?;
            }
        }
        Ok(())
    }

    /// Current elapsed simulation time in seconds.
    #[inline]
    pub fn time_s(&self) -> f64 {
        self.time_s
    }

    /// Total fixed ticks executed.
    #[inline]
    pub fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// Advances the entire weather simulation by fixed timestep `dt_s` (seconds).
    ///
    /// Zero heap allocations per call. Returns the current tick's [`LightningSnapshot`] (flash + any
    /// strike/thunder events); call [`Self::snapshot`] whenever a full [`WeatherSnapshot`] (including
    /// astronomical directions) is needed.
    #[inline]
    pub fn step(&mut self, dt_s: f64) -> Result<LightningSnapshot, WeatherError> {
        if !dt_s.is_finite() || dt_s <= 0.0 || dt_s > 86_400.0 {
            return Err(WeatherError::InvalidStep(format!("dt_s must be finite in (0, 86400], got {dt_s}")));
        }

        self.time_s += dt_s;
        self.tick_count = self.tick_count.wrapping_add(1);

        // 1. Evaluate current regime & smooth C^2 target atmosphere
        match &mut self.schedule {
            ScheduleState::Scripted { keyframes, cursor } => {
                let n = keyframes.len();
                while *cursor + 1 < n && self.time_s >= keyframes[*cursor + 1].time_s {
                    *cursor += 1;
                }
                let idx = *cursor;
                if self.time_s <= keyframes[0].time_s {
                    self.regime = keyframes[0].regime;
                    self.atmosphere = keyframes[0].params;
                } else if idx + 1 >= n {
                    self.regime = keyframes[n - 1].regime;
                    self.atmosphere = keyframes[n - 1].params;
                } else {
                    let a = &keyframes[idx];
                    let b = &keyframes[idx + 1];
                    let span = b.time_s - a.time_s;
                    let frac = ((self.time_s - a.time_s) / span).clamp(0.0, 1.0);
                    self.regime = if frac < 0.5 { a.regime } else { b.regime };
                    self.atmosphere = a.params.blend_c2(&b.params, frac);
                }
            }
            ScheduleState::Procedural(proc_state) => {
                let (r, p) = proc_state.step(dt_s);
                self.regime = r;
                self.atmosphere = p;
            }
        }

        // 2. Integrate physically-lagged sea state toward wind target
        self.sea.step(&self.atmosphere, &self.sea_lag, dt_s);

        // 3. Advance deterministic Poisson storm & lightning scheduler
        let light = self.lightning.step(self.time_s, dt_s, self.atmosphere.storm_intensity, &self.lightning_cfg);
        self.last_lightning = light;

        // 4. Lightweight solar irradiance proxy for wetness evaporation (matches `evaluate_astro` solar_irradiance)
        let solar_irr = quick_solar_irradiance(&self.location, self.time_s, self.atmosphere.cloud_cover);

        // 5. Integrate 5-zone surface wetness & puddle depth
        self.wetness.step(
            self.atmosphere.rain_mm_h,
            self.atmosphere.wind_speed_10m,
            self.sea.wave_height_m,
            self.atmosphere.humidity,
            solar_irr,
            &self.evaporation_cfg,
            dt_s,
        );

        Ok(light)
    }

    /// Convenience helper: advances by `dt_s` and returns the complete [`WeatherSnapshot`].
    pub fn step_snapshot(&mut self, dt_s: f64) -> Result<WeatherSnapshot, WeatherError> {
        let _ = self.step(dt_s)?;
        Ok(self.snapshot())
    }

    /// Builds a complete read-only [`WeatherSnapshot`] at the current simulation instant.
    pub fn snapshot(&self) -> WeatherSnapshot {
        let astro = evaluate_astro(&self.location, self.time_s, self.atmosphere.cloud_cover);
        WeatherSnapshot {
            time_s: self.time_s,
            regime: self.regime,
            atmosphere: self.atmosphere,
            fog_extinction: visibility_to_extinction(self.atmosphere.visibility_m),
            sea: self.sea,
            astro,
            lightning: self.last_lightning,
            wetness: self.wetness,
        }
    }
}

/// Fast `libm`-only solar irradiance matching `evaluate_astro` exactly (avoids lunar/azimuth math inside inner tick).
#[inline]
fn quick_solar_irradiance(location: &GeoLocation, elapsed_s: f64, cloud_cover: f64) -> f64 {
    let mut solar_hour = libm::fmod(location.start_solar_hour + elapsed_s / 3600.0, 24.0);
    if solar_hour < 0.0 {
        solar_hour += 24.0;
    }
    let mut doy = 1.0 + libm::fmod(location.day_of_year - 1.0 + elapsed_s / 86_400.0, 365.0);
    if doy < 1.0 {
        doy += 365.0;
    }
    let lat_rad = location.latitude_deg * (std::f64::consts::PI / 180.0);
    let decl = solar_declination_rad(doy);
    let h = (solar_hour - 12.0) * (std::f64::consts::PI / 12.0);
    let sin_sun = (libm::sin(lat_rad) * libm::sin(decl) + libm::cos(lat_rad) * libm::cos(decl) * libm::cos(h))
        .clamp(-1.0, 1.0);
    if sin_sun <= 0.0 {
        return 0.0;
    }
    let clear = (sin_sun * libm::exp(0.14 - 0.14 / sin_sun.max(0.04))).clamp(0.0, 1.0);
    (clear * kasten_czeplak_transmittance(cloud_cover)).clamp(0.0, 1.0)
}
