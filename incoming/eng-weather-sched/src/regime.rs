//! Weather regimes, WMO Beaufort 0..12 sea-state tables, quintic $C^2$ blending, and sea-state physical lag.

use crate::WeatherError;
use serde::{Deserialize, Serialize};

/// Koschmieder (1924) visual-contrast constant: $-\ln(0.05) \approx 2.995732273553991$.
pub const KOSCHMIEDER_CONST: f64 = 2.995_732_273_553_991;

/// Standard gravity $g$ in $\text{m/s}^2$.
pub const GRAVITY_M_S2: f64 = 9.80665;

/// Named maritime weather regimes with realistic atmospheric & Beaufort sea-state presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WeatherRegime {
    /// High-pressure fair skies, light air (Beaufort 1–2).
    Clear,
    /// Steady warm trade breeze, scattered cumulus (Beaufort 4).
    TradeWinds,
    /// Low stratus, steady light drizzle, reduced visibility (Beaufort 3–4).
    OvercastDrizzle,
    /// Advection sea fog with very short visibility and calm-to-light winds (Beaufort 1–2).
    DenseSeaFog,
    /// Sharp convective squall line with gusty wind shift and heavy rain shower (Beaufort 6–7).
    Squall,
    /// Sustained North Atlantic gale with heavy seas and spindrift spray (Beaufort 8–9).
    Gale,
    /// Severe convective maritime storm with torrential rain, high gusts, and active lightning (Beaufort 9–10).
    Thunderstorm,
}

impl WeatherRegime {
    /// All 7 built-in regimes in canonical order.
    pub const ALL: [WeatherRegime; 7] = [
        Self::Clear,
        Self::TradeWinds,
        Self::OvercastDrizzle,
        Self::DenseSeaFog,
        Self::Squall,
        Self::Gale,
        Self::Thunderstorm,
    ];

    /// Nominal WMO Beaufort scale number (`0..=10`) for this regime.
    pub const fn default_beaufort(self) -> u8 {
        match self {
            Self::Clear => 2,
            Self::TradeWinds => 4,
            Self::OvercastDrizzle => 3,
            Self::DenseSeaFog => 1,
            Self::Squall => 7,
            Self::Gale => 8,
            Self::Thunderstorm => 10,
        }
    }

    /// Physical baseline atmospheric & sea-state parameters for this regime at `wind_heading_deg`.
    pub fn preset_parameters(self, wind_heading_deg: f64) -> WeatherParameters {
        let beaufort = self.default_beaufort();
        let (b_wind, b_hs, b_tp) = beaufort_to_sea_state(beaufort as f64);
        match self {
            Self::Clear => WeatherParameters {
                beaufort: beaufort as f64,
                wind_speed_10m: b_wind,
                wind_heading_deg: wrap_deg_360(wind_heading_deg),
                gustiness: 0.12,
                rain_mm_h: 0.0,
                visibility_m: 30_000.0,
                cloud_cover: 0.10,
                pressure_hpa: 1022.0,
                humidity: 0.62,
                temperature_c: 19.0,
                storm_intensity: 0.0,
                target_wave_height_m: b_hs,
                target_wave_period_s: b_tp,
            },
            Self::TradeWinds => WeatherParameters {
                beaufort: beaufort as f64,
                wind_speed_10m: b_wind,
                wind_heading_deg: wrap_deg_360(wind_heading_deg),
                gustiness: 0.22,
                rain_mm_h: 0.0,
                visibility_m: 22_000.0,
                cloud_cover: 0.35,
                pressure_hpa: 1016.0,
                humidity: 0.72,
                temperature_c: 23.0,
                storm_intensity: 0.0,
                target_wave_height_m: b_hs,
                target_wave_period_s: b_tp,
            },
            Self::OvercastDrizzle => WeatherParameters {
                beaufort: beaufort as f64,
                wind_speed_10m: b_wind,
                wind_heading_deg: wrap_deg_360(wind_heading_deg),
                gustiness: 0.25,
                rain_mm_h: 2.8,
                visibility_m: 4_500.0,
                cloud_cover: 0.92,
                pressure_hpa: 1007.0,
                humidity: 0.91,
                temperature_c: 13.5,
                storm_intensity: 0.0,
                target_wave_height_m: b_hs,
                target_wave_period_s: b_tp,
            },
            Self::DenseSeaFog => WeatherParameters {
                beaufort: beaufort as f64,
                wind_speed_10m: b_wind,
                wind_heading_deg: wrap_deg_360(wind_heading_deg),
                gustiness: 0.08,
                rain_mm_h: 0.2,
                visibility_m: 140.0,
                cloud_cover: 0.96,
                pressure_hpa: 1015.0,
                humidity: 0.99,
                temperature_c: 11.0,
                storm_intensity: 0.0,
                target_wave_height_m: b_hs,
                target_wave_period_s: b_tp,
            },
            Self::Squall => WeatherParameters {
                beaufort: beaufort as f64,
                wind_speed_10m: b_wind,
                wind_heading_deg: wrap_deg_360(wind_heading_deg),
                gustiness: 0.55,
                rain_mm_h: 18.0,
                visibility_m: 1_400.0,
                cloud_cover: 0.94,
                pressure_hpa: 998.0,
                humidity: 0.93,
                temperature_c: 14.0,
                storm_intensity: 0.35,
                target_wave_height_m: b_hs,
                target_wave_period_s: b_tp,
            },
            Self::Gale => WeatherParameters {
                beaufort: beaufort as f64,
                wind_speed_10m: b_wind,
                wind_heading_deg: wrap_deg_360(wind_heading_deg),
                gustiness: 0.62,
                rain_mm_h: 9.5,
                visibility_m: 2_200.0,
                cloud_cover: 0.96,
                pressure_hpa: 984.0,
                humidity: 0.90,
                temperature_c: 10.5,
                storm_intensity: 0.20,
                target_wave_height_m: b_hs,
                target_wave_period_s: b_tp,
            },
            Self::Thunderstorm => WeatherParameters {
                beaufort: beaufort as f64,
                wind_speed_10m: b_wind,
                wind_heading_deg: wrap_deg_360(wind_heading_deg),
                gustiness: 0.78,
                rain_mm_h: 36.0,
                visibility_m: 750.0,
                cloud_cover: 1.0,
                pressure_hpa: 974.0,
                humidity: 0.96,
                temperature_c: 15.0,
                storm_intensity: 1.0,
                target_wave_height_m: b_hs,
                target_wave_period_s: b_tp,
            },
        }
    }
}

/// WMO Beaufort 0..12 reference table: `(wind_speed_10m m/s, significant_wave_height_m, peak_period_s)`.
///
/// Reference: World Meteorological Organization (WMO No. 306 / Code 1100) & Douglas Sea Scale.
pub const BEAUFORT_TABLE: [(f64, f64, f64); 13] = [
    (0.2, 0.02, 1.5),   // B0 Calm
    (1.0, 0.10, 2.2),   // B1 Light air
    (2.5, 0.25, 3.0),   // B2 Light breeze
    (4.4, 0.60, 4.0),   // B3 Gentle breeze
    (6.7, 1.15, 5.2),   // B4 Moderate breeze
    (9.4, 2.00, 6.4),   // B5 Fresh breeze
    (12.3, 3.00, 7.6),  // B6 Strong breeze
    (15.5, 4.00, 8.8),  // B7 Near gale
    (19.0, 5.50, 10.2), // B8 Gale
    (22.6, 7.00, 11.4), // B9 Strong gale
    (26.5, 9.00, 12.8), // B10 Storm
    (30.5, 11.5, 14.2), // B11 Violent storm
    (35.0, 14.0, 15.6), // B12 Hurricane force
];

/// Interpolates continuous WMO Beaufort `0.0..=12.0` to `(wind_speed_10m, wave_height_m, wave_period_s)`.
pub fn beaufort_to_sea_state(beaufort: f64) -> (f64, f64, f64) {
    let clamped = beaufort.clamp(0.0, 12.0);
    let idx = (libm::floor(clamped) as usize).min(11);
    let frac = clamped - (idx as f64);
    let (w0, h0, p0) = BEAUFORT_TABLE[idx];
    let (w1, h1, p1) = BEAUFORT_TABLE[idx + 1];
    (w0 + (w1 - w0) * frac, h0 + (h1 - h0) * frac, p0 + (p1 - p0) * frac)
}

/// Computes fog/haze extinction coefficient $\sigma_{\text{ext}} = -\ln(0.05) / V$ in $\text{m}^{-1}$
/// (Koschmieder 1924).
#[inline]
pub fn visibility_to_extinction(visibility_m: f64) -> f64 {
    KOSCHMIEDER_CONST / visibility_m.max(1.0)
}

/// Quintic $C^2$-continuous smoothstep $s(t) = 6 t^5 - 15 t^4 + 10 t^3$ (Perlin 2002).
///
/// Satisfies $s(0)=0$, $s(1)=1$, $s'(0)=s'(1)=0$, and $s''(0)=s''(1)=0$.
#[inline]
pub fn smoothstep_c2(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// Wraps an angle in degrees into `[0.0, 360.0)`.
#[inline]
pub fn wrap_deg_360(deg: f64) -> f64 {
    let m = libm::fmod(deg, 360.0);
    if m < 0.0 { m + 360.0 } else { m }
}

/// Shortest signed angular delta `to - from` in `(-180.0, 180.0]` degrees.
#[inline]
pub fn shortest_angle_delta_deg(from_deg: f64, to_deg: f64) -> f64 {
    let d = libm::fmod(to_deg - from_deg + 540.0, 360.0);
    let wrapped = if d < 0.0 { d + 360.0 } else { d };
    wrapped - 180.0
}

/// Shortest-arc angular interpolation in degrees.
#[inline]
pub fn lerp_angle_deg(from_deg: f64, to_deg: f64, t: f64) -> f64 {
    wrap_deg_360(from_deg + shortest_angle_delta_deg(from_deg, to_deg) * t)
}

/// Instantaneous target atmospheric & sea-state parameters before sea-state lag filtering.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherParameters {
    pub beaufort: f64,
    pub wind_speed_10m: f64,
    /// Degrees clockwise from north (`-Z`), matching `eng-env`.
    pub wind_heading_deg: f64,
    /// Relative gustiness fraction `0..=2`.
    pub gustiness: f64,
    /// Precipitation rate in `mm/h`.
    pub rain_mm_h: f64,
    /// Meteorological optical visibility in metres.
    pub visibility_m: f64,
    /// Sky cloud fraction `0..=1`.
    pub cloud_cover: f64,
    /// Sea-level barometric pressure in `hPa`.
    pub pressure_hpa: f64,
    /// Relative humidity `0..=1`.
    pub humidity: f64,
    /// Air temperature at 2 m in degrees Celsius.
    pub temperature_c: f64,
    /// Convective storm / lightning activity factor `0..=1`.
    pub storm_intensity: f64,
    /// Equilibrium significant wave height $H_s$ in metres.
    pub target_wave_height_m: f64,
    /// Equilibrium peak wave period $T_p$ in seconds.
    pub target_wave_period_s: f64,
}

impl WeatherParameters {
    /// Validates every physical parameter, rejecting NaN, Inf, and out-of-range values.
    pub fn validate(&self, context: &str) -> Result<(), WeatherError> {
        check_range(context, "beaufort", self.beaufort, 0.0, 12.0)?;
        check_range(context, "wind_speed_10m", self.wind_speed_10m, 0.0, 75.0)?;
        check_finite(context, "wind_heading_deg", self.wind_heading_deg)?;
        check_range(context, "gustiness", self.gustiness, 0.0, 2.5)?;
        check_range(context, "rain_mm_h", self.rain_mm_h, 0.0, 300.0)?;
        check_range(context, "visibility_m", self.visibility_m, 10.0, 100_000.0)?;
        check_range(context, "cloud_cover", self.cloud_cover, 0.0, 1.0)?;
        check_range(context, "pressure_hpa", self.pressure_hpa, 870.0, 1085.0)?;
        check_range(context, "humidity", self.humidity, 0.0, 1.0)?;
        check_range(context, "temperature_c", self.temperature_c, -60.0, 60.0)?;
        check_range(context, "storm_intensity", self.storm_intensity, 0.0, 1.0)?;
        check_range(context, "target_wave_height_m", self.target_wave_height_m, 0.0, 25.0)?;
        check_range(context, "target_wave_period_s", self.target_wave_period_s, 0.5, 30.0)?;
        Ok(())
    }

    /// Blends `self` -> `other` with $C^2$ quintic weight `w = smoothstep_c2(t)`.
    ///
    /// Visibility is interpolated in log-space (or extinction-space) so fog onset/clearing feels perceptually smooth.
    pub fn blend_c2(&self, other: &Self, t: f64) -> Self {
        let w = smoothstep_c2(t);
        let lerp = |a: f64, b: f64| a + (b - a) * w;
        // Interpolate visibility logarithmically so 30,000 m -> 140 m fog doesn't slam in the last 1% of the transition.
        let vis = libm::exp(lerp(libm::log(self.visibility_m.max(1.0)), libm::log(other.visibility_m.max(1.0))));
        Self {
            beaufort: lerp(self.beaufort, other.beaufort),
            wind_speed_10m: lerp(self.wind_speed_10m, other.wind_speed_10m),
            wind_heading_deg: lerp_angle_deg(self.wind_heading_deg, other.wind_heading_deg, w),
            gustiness: lerp(self.gustiness, other.gustiness),
            rain_mm_h: lerp(self.rain_mm_h, other.rain_mm_h),
            visibility_m: vis,
            cloud_cover: lerp(self.cloud_cover, other.cloud_cover),
            pressure_hpa: lerp(self.pressure_hpa, other.pressure_hpa),
            humidity: lerp(self.humidity, other.humidity),
            temperature_c: lerp(self.temperature_c, other.temperature_c),
            storm_intensity: lerp(self.storm_intensity, other.storm_intensity),
            target_wave_height_m: lerp(self.target_wave_height_m, other.target_wave_height_m),
            target_wave_period_s: lerp(self.target_wave_period_s, other.target_wave_period_s),
        }
    }
}

/// Time constants controlling how physically-lagged sea state follows wind changes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeaLagConfig {
    /// Exponential time constant (seconds) for wave height & period growth when wind builds.
    pub rise_tau_s: f64,
    /// Exponential time constant (seconds) for wave decay into swell when wind subsides (typically > `rise_tau_s`).
    pub decay_tau_s: f64,
    /// Exponential time constant (seconds) for dominant wave direction turning toward new wind heading.
    pub heading_tau_s: f64,
}

impl Default for SeaLagConfig {
    fn default() -> Self {
        Self { rise_tau_s: 600.0, decay_tau_s: 1800.0, heading_tau_s: 900.0 }
    }
}

impl SeaLagConfig {
    pub fn validate(&self) -> Result<(), WeatherError> {
        check_range("sea_lag.", "rise_tau_s", self.rise_tau_s, 1e-3, 86_400.0)?;
        check_range("sea_lag.", "decay_tau_s", self.decay_tau_s, 1e-3, 172_800.0)?;
        check_range("sea_lag.", "heading_tau_s", self.heading_tau_s, 1e-3, 86_400.0)?;
        Ok(())
    }
}

/// Lagged ocean sea-state variables integrated with exact exponential relaxation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeaState {
    /// Current significant wave height $H_s$ in metres.
    pub wave_height_m: f64,
    /// Current peak wave period $T_p$ in seconds.
    pub wave_period_s: f64,
    /// Dominant wave propagation heading in degrees clockwise from north (`-Z`).
    pub wave_heading_deg: f64,
    /// Effective sea-state Beaufort equivalent derived from wave height.
    pub effective_beaufort: f64,
}

impl SeaState {
    pub fn from_parameters(p: &WeatherParameters) -> Self {
        Self {
            wave_height_m: p.target_wave_height_m,
            wave_period_s: p.target_wave_period_s,
            wave_heading_deg: wrap_deg_360(p.wind_heading_deg),
            effective_beaufort: p.beaufort,
        }
    }

    pub fn validate(&self) -> Result<(), WeatherError> {
        check_range("sea_state.", "wave_height_m", self.wave_height_m, 0.0, 25.0)?;
        check_range("sea_state.", "wave_period_s", self.wave_period_s, 0.5, 30.0)?;
        check_finite("sea_state.", "wave_heading_deg", self.wave_heading_deg)?;
        check_range("sea_state.", "effective_beaufort", self.effective_beaufort, 0.0, 12.0)?;
        Ok(())
    }

    /// Advances lagged sea state toward `target` over `dt_s` using exact analytical 1st-order relaxation.
    #[inline]
    pub fn step(&mut self, target: &WeatherParameters, lag: &SeaLagConfig, dt_s: f64) {
        let tau_h = if target.target_wave_height_m >= self.wave_height_m { lag.rise_tau_s } else { lag.decay_tau_s };
        let alpha_h = 1.0 - libm::exp(-dt_s / tau_h);
        self.wave_height_m += (target.target_wave_height_m - self.wave_height_m) * alpha_h;

        let tau_p = if target.target_wave_period_s >= self.wave_period_s { lag.rise_tau_s } else { lag.decay_tau_s };
        let alpha_p = 1.0 - libm::exp(-dt_s / tau_p);
        self.wave_period_s += (target.target_wave_period_s - self.wave_period_s) * alpha_p;

        let alpha_dir = 1.0 - libm::exp(-dt_s / lag.heading_tau_s);
        self.wave_heading_deg = lerp_angle_deg(self.wave_heading_deg, target.wind_heading_deg, alpha_dir);

        let tau_b = if target.beaufort >= self.effective_beaufort { lag.rise_tau_s } else { lag.decay_tau_s };
        let alpha_b = 1.0 - libm::exp(-dt_s / tau_b);
        self.effective_beaufort += (target.beaufort - self.effective_beaufort) * alpha_b;
    }
}

pub(crate) fn check_finite(ctx: &str, name: &str, v: f64) -> Result<(), WeatherError> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(WeatherError::InvalidConfig(format!("{ctx}{name} must be finite, got {v}")))
    }
}

pub(crate) fn check_range(ctx: &str, name: &str, v: f64, low: f64, high: f64) -> Result<(), WeatherError> {
    if v.is_finite() && v >= low && v <= high {
        Ok(())
    } else {
        Err(WeatherError::InvalidConfig(format!("{ctx}{name} must be in [{low}, {high}], got {v}")))
    }
}
