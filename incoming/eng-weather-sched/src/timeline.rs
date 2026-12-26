//! Scripted `.weather.ron` timeline and deterministic procedural Markov regime generator.

use crate::WeatherError;
use crate::astro::GeoLocation;
use crate::lightning::LightningConfig;
use crate::regime::{
    SeaLagConfig, WeatherParameters, WeatherRegime, beaufort_to_sea_state, check_finite, check_range, wrap_deg_360,
};
use crate::rng::DeterministicRng;
use crate::wetness::EvaporationConfig;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A single keyframe in a scripted weather timeline.
///
/// Any optional override field replaces the base `regime` preset value for that keyframe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherKeyframe {
    /// Simulation timestamp in seconds (`>= 0`, strictly increasing across the timeline).
    pub time_s: f64,
    /// Target weather regime at this keyframe.
    pub regime: WeatherRegime,
    /// Wind heading in degrees clockwise from north (`-Z`).
    #[serde(default = "default_heading_deg")]
    pub wind_heading_deg: f64,
    /// Optional WMO Beaufort override (`0.0..=12.0`); updates wind speed & target sea state unless overridden individually.
    #[serde(default)]
    pub beaufort_override: Option<f64>,
    #[serde(default)]
    pub wind_speed_override: Option<f64>,
    #[serde(default)]
    pub gustiness_override: Option<f64>,
    #[serde(default)]
    pub rain_mm_h_override: Option<f64>,
    #[serde(default)]
    pub visibility_m_override: Option<f64>,
    #[serde(default)]
    pub cloud_cover_override: Option<f64>,
    #[serde(default)]
    pub pressure_hpa_override: Option<f64>,
    #[serde(default)]
    pub humidity_override: Option<f64>,
    #[serde(default)]
    pub temperature_c_override: Option<f64>,
    #[serde(default)]
    pub storm_intensity_override: Option<f64>,
}

fn default_heading_deg() -> f64 {
    240.0
}

impl WeatherKeyframe {
    /// Convenience constructor using a regime's physical preset at `(time_s, wind_heading_deg)`.
    pub fn preset(time_s: f64, regime: WeatherRegime, wind_heading_deg: f64) -> Self {
        Self {
            time_s,
            regime,
            wind_heading_deg,
            beaufort_override: None,
            wind_speed_override: None,
            gustiness_override: None,
            rain_mm_h_override: None,
            visibility_m_override: None,
            cloud_cover_override: None,
            pressure_hpa_override: None,
            humidity_override: None,
            temperature_c_override: None,
            storm_intensity_override: None,
        }
    }

    /// Resolves this keyframe's regime + optional overrides into validated [`WeatherParameters`].
    pub fn resolve(&self, idx: usize) -> Result<WeatherParameters, WeatherError> {
        let ctx = format!("timeline[{idx}].");
        check_range(&ctx, "time_s", self.time_s, 0.0, 1e12)?;
        check_finite(&ctx, "wind_heading_deg", self.wind_heading_deg)?;

        let mut p = self.regime.preset_parameters(self.wind_heading_deg);
        if let Some(b) = self.beaufort_override {
            check_range(&ctx, "beaufort_override", b, 0.0, 12.0)?;
            let (w, hs, tp) = beaufort_to_sea_state(b);
            p.beaufort = b;
            p.wind_speed_10m = w;
            p.target_wave_height_m = hs;
            p.target_wave_period_s = tp;
        }
        if let Some(v) = self.wind_speed_override {
            p.wind_speed_10m = v;
        }
        if let Some(v) = self.gustiness_override {
            p.gustiness = v;
        }
        if let Some(v) = self.rain_mm_h_override {
            p.rain_mm_h = v;
        }
        if let Some(v) = self.visibility_m_override {
            p.visibility_m = v;
        }
        if let Some(v) = self.cloud_cover_override {
            p.cloud_cover = v;
        }
        if let Some(v) = self.pressure_hpa_override {
            p.pressure_hpa = v;
        }
        if let Some(v) = self.humidity_override {
            p.humidity = v;
        }
        if let Some(v) = self.temperature_c_override {
            p.temperature_c = v;
        }
        if let Some(v) = self.storm_intensity_override {
            p.storm_intensity = v;
        }
        p.validate(&ctx)?;
        Ok(p)
    }
}

/// Configuration for deterministic procedural maritime weather evolution.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProceduralConfig {
    pub initial_regime: WeatherRegime,
    /// Starting wind heading in degrees clockwise from north (`-Z`).
    pub initial_heading_deg: f64,
    /// Minimum dwell duration in a regime before starting a transition, seconds.
    pub min_dwell_s: f64,
    /// Maximum dwell duration in a regime before starting a transition, seconds.
    pub max_dwell_s: f64,
    /// Duration of each smooth $C^2$ regime-to-regime transition, seconds.
    pub transition_duration_s: f64,
    /// Optional custom regime weights (`BTreeMap` for cross-platform determinism). Empty uses maritime defaults.
    #[serde(default)]
    pub regime_weights: BTreeMap<WeatherRegime, f64>,
}

impl Default for ProceduralConfig {
    fn default() -> Self {
        Self {
            initial_regime: WeatherRegime::TradeWinds,
            initial_heading_deg: 245.0,
            min_dwell_s: 900.0,
            max_dwell_s: 2_400.0,
            transition_duration_s: 300.0,
            regime_weights: BTreeMap::new(),
        }
    }
}

impl ProceduralConfig {
    pub fn validate(&self) -> Result<(), WeatherError> {
        check_finite("procedural.", "initial_heading_deg", self.initial_heading_deg)?;
        check_range("procedural.", "min_dwell_s", self.min_dwell_s, 1.0, 604_800.0)?;
        check_range("procedural.", "max_dwell_s", self.max_dwell_s, self.min_dwell_s, 604_800.0)?;
        check_range("procedural.", "transition_duration_s", self.transition_duration_s, 1.0, 86_400.0)?;
        if !self.regime_weights.is_empty() {
            let mut sum = 0.0;
            for (regime, &w) in &self.regime_weights {
                check_range("procedural.regime_weights.", &format!("{regime:?}"), w, 0.0, 1e6)?;
                sum += w;
            }
            if sum <= 0.0 {
                return Err(WeatherError::InvalidConfig(
                    "procedural.regime_weights must have positive total weight".to_owned(),
                ));
            }
        }
        Ok(())
    }
}

/// Weather timeline source: either a scripted keyframe sequence or a deterministic procedural generator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ScheduleMode {
    Scripted(Vec<WeatherKeyframe>),
    Procedural(ProceduralConfig),
}

/// Complete validated weather scheduler configuration, loadable from `.weather.ron`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherConfig {
    /// Deterministic master seed for lightning and procedural regime evolution.
    pub seed: u64,
    #[serde(default)]
    pub location: GeoLocation,
    #[serde(default)]
    pub sea_lag: SeaLagConfig,
    #[serde(default)]
    pub lightning: LightningConfig,
    #[serde(default)]
    pub evaporation: EvaporationConfig,
    /// Initial uniform surface wetness fraction in `[0.0, 1.0]`.
    #[serde(default)]
    pub initial_wetness: f64,
    pub schedule: ScheduleMode,
}

impl WeatherConfig {
    /// Parses and strictly validates a `.weather.ron` configuration string.
    pub fn from_ron(ron_str: &str) -> Result<Self, WeatherError> {
        let cfg: Self = ron::from_str(ron_str).map_err(|e| WeatherError::ParseError(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serializes this configuration to pretty-printed RON.
    pub fn to_ron(&self) -> Result<String, WeatherError> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| WeatherError::SerializeError(e.to_string()))
    }

    /// Validates all sub-configs, keyframe ordering, and physical parameter bounds.
    pub fn validate(&self) -> Result<(), WeatherError> {
        self.location.validate()?;
        self.sea_lag.validate()?;
        self.lightning.validate()?;
        self.evaporation.validate()?;
        check_range("", "initial_wetness", self.initial_wetness, 0.0, 1.0)?;

        match &self.schedule {
            ScheduleMode::Scripted(frames) => {
                if frames.is_empty() {
                    return Err(WeatherError::InvalidConfig(
                        "scripted timeline must contain at least one keyframe".to_owned(),
                    ));
                }
                let mut prev_t: Option<f64> = None;
                for (i, kf) in frames.iter().enumerate() {
                    let _ = kf.resolve(i)?;
                    if let Some(pt) = prev_t
                        && kf.time_s <= pt
                    {
                        return Err(WeatherError::InvalidConfig(format!(
                            "timeline[{i}].time_s ({}) must be strictly greater than previous ({pt})",
                            kf.time_s
                        )));
                    }
                    prev_t = Some(kf.time_s);
                }
            }
            ScheduleMode::Procedural(proc_cfg) => {
                proc_cfg.validate()?;
            }
        }
        Ok(())
    }
}

/// Pre-resolved scripted keyframe entry for zero-allocation O(1) stepping.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResolvedKeyframe {
    pub time_s: f64,
    pub regime: WeatherRegime,
    pub params: WeatherParameters,
}

/// Internal procedural Markov state machine (fully serializable for bit-exact save/restore).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProceduralState {
    rng: DeterministicRng,
    cfg: ProceduralConfig,
    pub current_regime: WeatherRegime,
    pub next_regime: WeatherRegime,
    pub from_params: WeatherParameters,
    pub to_params: WeatherParameters,
    pub phase_elapsed_s: f64,
    pub dwell_duration_s: f64,
    pub in_transition: bool,
}

impl ProceduralState {
    pub fn new(seed: u64, cfg: ProceduralConfig) -> Self {
        let mut rng = DeterministicRng::from_seed(seed, 0x5052_4F43_5745_4154);
        let init_params = cfg.initial_regime.preset_parameters(cfg.initial_heading_deg);
        let dwell = rng.range_f64(cfg.min_dwell_s, cfg.max_dwell_s);
        Self {
            rng,
            current_regime: cfg.initial_regime,
            next_regime: cfg.initial_regime,
            from_params: init_params,
            to_params: init_params,
            phase_elapsed_s: 0.0,
            dwell_duration_s: dwell,
            in_transition: false,
            cfg,
        }
    }

    pub fn validate(&self) -> Result<(), WeatherError> {
        self.cfg.validate()?;
        if !self.rng.is_valid() {
            return Err(WeatherError::InvalidState("procedural RNG increment must be odd".to_owned()));
        }
        self.from_params.validate("procedural_state.from_params.")?;
        self.to_params.validate("procedural_state.to_params.")?;
        check_range("procedural_state.", "phase_elapsed_s", self.phase_elapsed_s, 0.0, 1e12)?;
        check_range("procedural_state.", "dwell_duration_s", self.dwell_duration_s, 1.0, 604_800.0)?;
        Ok(())
    }

    /// Advances procedural state by `dt_s` and returns `(dominant_regime, target_params)`.
    pub fn step(&mut self, dt_s: f64) -> (WeatherRegime, WeatherParameters) {
        self.phase_elapsed_s += dt_s;
        if !self.in_transition {
            if self.phase_elapsed_s >= self.dwell_duration_s {
                self.phase_elapsed_s -= self.dwell_duration_s;
                self.in_transition = true;
                self.next_regime = self.pick_next_regime(self.current_regime);
                let heading_shift = self.rng.range_f64(-45.0, 45.0);
                let next_heading = wrap_deg_360(self.from_params.wind_heading_deg + heading_shift);
                self.to_params = self.next_regime.preset_parameters(next_heading);
            } else {
                return (self.current_regime, self.from_params);
            }
        }

        let frac = (self.phase_elapsed_s / self.cfg.transition_duration_s).clamp(0.0, 1.0);
        let blended = self.from_params.blend_c2(&self.to_params, frac);
        let dominant = if frac < 0.5 { self.current_regime } else { self.next_regime };

        if self.phase_elapsed_s >= self.cfg.transition_duration_s {
            self.phase_elapsed_s = 0.0;
            self.in_transition = false;
            self.current_regime = self.next_regime;
            self.from_params = self.to_params;
            self.dwell_duration_s = self.rng.range_f64(self.cfg.min_dwell_s, self.cfg.max_dwell_s);
            return (self.current_regime, self.from_params);
        }

        (dominant, blended)
    }

    pub fn current(&self) -> (WeatherRegime, WeatherParameters) {
        if !self.in_transition {
            (self.current_regime, self.from_params)
        } else {
            let frac = (self.phase_elapsed_s / self.cfg.transition_duration_s).clamp(0.0, 1.0);
            let dominant = if frac < 0.5 { self.current_regime } else { self.next_regime };
            (dominant, self.from_params.blend_c2(&self.to_params, frac))
        }
    }

    fn pick_next_regime(&mut self, current: WeatherRegime) -> WeatherRegime {
        if !self.cfg.regime_weights.is_empty() {
            let total: f64 = self.cfg.regime_weights.values().sum();
            let mut pick = self.rng.next_f64() * total;
            for (&regime, &w) in &self.cfg.regime_weights {
                pick -= w;
                if pick <= 0.0 {
                    return regime;
                }
            }
            return *self.cfg.regime_weights.keys().next().unwrap_or(&current);
        }

        // Physically plausible maritime transition preferences (no instant Clear -> Thunderstorm teleport)
        let candidates: &[(WeatherRegime, f64)] = match current {
            WeatherRegime::Clear => &[
                (WeatherRegime::TradeWinds, 0.50),
                (WeatherRegime::DenseSeaFog, 0.25),
                (WeatherRegime::OvercastDrizzle, 0.25),
            ],
            WeatherRegime::TradeWinds => &[
                (WeatherRegime::Clear, 0.35),
                (WeatherRegime::OvercastDrizzle, 0.35),
                (WeatherRegime::Squall, 0.30),
            ],
            WeatherRegime::OvercastDrizzle => &[
                (WeatherRegime::TradeWinds, 0.30),
                (WeatherRegime::DenseSeaFog, 0.20),
                (WeatherRegime::Squall, 0.30),
                (WeatherRegime::Gale, 0.20),
            ],
            WeatherRegime::DenseSeaFog => &[
                (WeatherRegime::Clear, 0.45),
                (WeatherRegime::OvercastDrizzle, 0.40),
                (WeatherRegime::TradeWinds, 0.15),
            ],
            WeatherRegime::Squall => &[
                (WeatherRegime::OvercastDrizzle, 0.35),
                (WeatherRegime::Gale, 0.30),
                (WeatherRegime::Thunderstorm, 0.20),
                (WeatherRegime::TradeWinds, 0.15),
            ],
            WeatherRegime::Gale => &[
                (WeatherRegime::Squall, 0.40),
                (WeatherRegime::Thunderstorm, 0.25),
                (WeatherRegime::OvercastDrizzle, 0.35),
            ],
            WeatherRegime::Thunderstorm => &[
                (WeatherRegime::Gale, 0.45),
                (WeatherRegime::Squall, 0.35),
                (WeatherRegime::OvercastDrizzle, 0.20),
            ],
        };

        let mut pick = self.rng.next_f64();
        for &(regime, w) in candidates {
            pick -= w;
            if pick <= 0.0 {
                return regime;
            }
        }
        candidates[0].0
    }
}
