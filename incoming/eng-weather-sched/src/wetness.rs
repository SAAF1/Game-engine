//! Per-surface-zone wetness (`0..1`) & puddle depth (`mm`) physics (`libm` only, zero allocations per tick).
//!
//! Tracks 5 maritime surface zones (`ExposedDeck`, `ShelteredOverhang`, `VerticalHull`,
//! `PorousSailCloth`, `StoneQuay`), integrating rain deposition + wind/sea wave-spray deposition
//! minus Dalton/Penman-style wind and solar evaporation plus gravity drainage runoff.

use crate::WeatherError;
use crate::regime::check_range;
use serde::{Deserialize, Serialize};

/// Number of tracked maritime surface zones.
pub const SURFACE_ZONE_COUNT: usize = 5;

/// Distinct maritime surface zones with different rain, spray, drainage, and drying exposure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SurfaceZone {
    /// Open horizontal wooden weather deck (full rain, high spray, pools up to 4 mm).
    ExposedDeck = 0,
    /// Covered gangway / quarterdeck overhang (minimal wind-driven rain, low sun, slight spray).
    ShelteredOverhang = 1,
    /// Vertical planked ship hull sides (full wave spray, wind-driven rain, rapid vertical runoff).
    VerticalHull = 2,
    /// Porous flax sailcloth (absorbs rain & spray, zero standing puddles, dries rapidly in wind).
    PorousSailCloth = 3,
    /// Stone harbor quay & cobbles (full rain, moderate spray, holds puddles up to 6 mm).
    StoneQuay = 4,
}

impl SurfaceZone {
    pub const ALL: [SurfaceZone; SURFACE_ZONE_COUNT] = [
        Self::ExposedDeck,
        Self::ShelteredOverhang,
        Self::VerticalHull,
        Self::PorousSailCloth,
        Self::StoneQuay,
    ];

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::ExposedDeck => "exposed_deck",
            Self::ShelteredOverhang => "sheltered_overhang",
            Self::VerticalHull => "vertical_hull",
            Self::PorousSailCloth => "porous_sail_cloth",
            Self::StoneQuay => "stone_quay",
        }
    }

    /// Physical exposure & retention parameters for each zone.
    pub const fn profile(self) -> ZoneProfile {
        match self {
            Self::ExposedDeck => ZoneProfile {
                rain_exposure: 1.00,
                spray_exposure: 0.75,
                wind_exposure: 1.00,
                solar_exposure: 1.00,
                saturation_mm: 0.80,
                max_puddle_mm: 4.00,
                drainage_rate_per_h: 1.40,
            },
            Self::ShelteredOverhang => ZoneProfile {
                rain_exposure: 0.05,
                spray_exposure: 0.20,
                wind_exposure: 0.45,
                solar_exposure: 0.10,
                saturation_mm: 0.70,
                max_puddle_mm: 0.50,
                drainage_rate_per_h: 0.80,
            },
            Self::VerticalHull => ZoneProfile {
                rain_exposure: 0.35,
                spray_exposure: 1.00,
                wind_exposure: 1.15,
                solar_exposure: 0.70,
                saturation_mm: 0.60,
                max_puddle_mm: 0.20,
                drainage_rate_per_h: 12.00,
            },
            Self::PorousSailCloth => ZoneProfile {
                rain_exposure: 0.80,
                spray_exposure: 0.55,
                wind_exposure: 1.45,
                solar_exposure: 0.90,
                saturation_mm: 1.60,
                max_puddle_mm: 0.00,
                drainage_rate_per_h: 4.00,
            },
            Self::StoneQuay => ZoneProfile {
                rain_exposure: 1.00,
                spray_exposure: 0.45,
                wind_exposure: 0.85,
                solar_exposure: 1.00,
                saturation_mm: 1.00,
                max_puddle_mm: 6.00,
                drainage_rate_per_h: 0.60,
            },
        }
    }
}

/// Static physical exposure & storage coefficients for one [`SurfaceZone`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneProfile {
    pub rain_exposure: f64,
    pub spray_exposure: f64,
    pub wind_exposure: f64,
    pub solar_exposure: f64,
    /// Water film thickness (mm) at which normalized `wetness` reaches `1.0`.
    pub saturation_mm: f64,
    /// Maximum standing puddle depth (mm) retained above `saturation_mm`.
    pub max_puddle_mm: f64,
    /// Exponential gravity drainage rate ($\text{h}^{-1}$) acting on standing puddle depth.
    pub drainage_rate_per_h: f64,
}

/// Tunable physical rates for evaporation and wave-spray deposition.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvaporationConfig {
    /// Baseline aerodynamic wind evaporation coefficient (`mm/h` at `RH=0`, `U=0`, before wind factor).
    pub wind_evap_mm_h: f64,
    /// Peak direct solar radiative evaporation contribution (`mm/h` at zenith clear sky, `RH=0`).
    pub solar_evap_mm_h: f64,
    /// Wave-spray deposition scaling coefficient (`mm/h` at reference gale spray index).
    pub spray_coeff_mm_h: f64,
    /// Wind threshold (`m/s`) above which whitecaps & breaking crests throw airborne sea spray (WMO B4 ≈ 6 m/s).
    #[serde(default = "default_spray_wind_threshold")]
    pub spray_wind_threshold_m_s: f64,
}

fn default_spray_wind_threshold() -> f64 {
    6.0
}

impl Default for EvaporationConfig {
    fn default() -> Self {
        Self {
            wind_evap_mm_h: 0.35,
            solar_evap_mm_h: 1.25,
            spray_coeff_mm_h: 0.45,
            spray_wind_threshold_m_s: 6.0,
        }
    }
}

impl EvaporationConfig {
    pub fn validate(&self) -> Result<(), WeatherError> {
        check_range("evaporation.", "wind_evap_mm_h", self.wind_evap_mm_h, 1e-4, 50.0)?;
        check_range("evaporation.", "solar_evap_mm_h", self.solar_evap_mm_h, 1e-4, 50.0)?;
        check_range("evaporation.", "spray_coeff_mm_h", self.spray_coeff_mm_h, 0.0, 50.0)?;
        check_range("evaporation.", "spray_wind_threshold_m_s", self.spray_wind_threshold_m_s, 0.0, 35.0)?;
        Ok(())
    }
}

/// Instantaneous wetness & standing puddle state for one surface zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneWetness {
    /// Total stored water film + puddle depth in millimetres (`>= 0`).
    pub water_mm: f64,
    /// Normalized material wetness (`0.0` bone dry .. `1.0` saturated; feeds `surface.wesl` `soak`).
    pub wetness: f64,
    /// Standing puddle depth above surface saturation in millimetres (`0.0..=max_puddle_mm`).
    pub puddle_depth_mm: f64,
}

impl ZoneWetness {
    pub fn from_water_mm(water_mm: f64, profile: ZoneProfile) -> Self {
        let cap = profile.saturation_mm + profile.max_puddle_mm;
        let clamped = water_mm.clamp(0.0, cap);
        let wetness = (clamped / profile.saturation_mm).clamp(0.0, 1.0);
        let puddle_depth_mm = (clamped - profile.saturation_mm).clamp(0.0, profile.max_puddle_mm);
        Self { water_mm: clamped, wetness, puddle_depth_mm }
    }

    pub fn validate(&self, zone: SurfaceZone) -> Result<(), WeatherError> {
        let p = zone.profile();
        let cap = p.saturation_mm + p.max_puddle_mm + 1e-6;
        let ctx = zone.name();
        check_range(ctx, ".water_mm", self.water_mm, 0.0, cap)?;
        check_range(ctx, ".wetness", self.wetness, 0.0, 1.0)?;
        check_range(ctx, ".puddle_depth_mm", self.puddle_depth_mm, 0.0, p.max_puddle_mm + 1e-6)?;
        Ok(())
    }
}

/// Fixed-size array of all 5 maritime surface zones (stack-allocated, zero heap allocations per tick).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceWetnessState {
    pub zones: [ZoneWetness; SURFACE_ZONE_COUNT],
}

impl SurfaceWetnessState {
    /// Creates a bone-dry initial wetness state.
    pub fn dry() -> Self {
        Self::default()
    }

    /// Creates a uniformly initialized wetness state (`initial_wetness` in `[0.0, 1.0]`).
    pub fn from_initial_wetness(initial_wetness: f64) -> Self {
        let mut zones = [ZoneWetness::default(); SURFACE_ZONE_COUNT];
        let w = initial_wetness.clamp(0.0, 1.0);
        for zone in SurfaceZone::ALL {
            let p = zone.profile();
            zones[zone.index()] = ZoneWetness::from_water_mm(w * p.saturation_mm, p);
        }
        Self { zones }
    }

    #[inline]
    pub fn get(&self, zone: SurfaceZone) -> ZoneWetness {
        self.zones[zone.index()]
    }

    pub fn validate(&self) -> Result<(), WeatherError> {
        for zone in SurfaceZone::ALL {
            self.zones[zone.index()].validate(zone)?;
        }
        Ok(())
    }

    /// Integrates rain deposition + sea-spray deposition minus wind+solar evaporation and drainage over `dt_s`.
    #[inline]
    pub fn step(
        &mut self,
        rain_mm_h: f64,
        wind_speed_10m: f64,
        wave_height_m: f64,
        humidity: f64,
        solar_irradiance: f64,
        cfg: &EvaporationConfig,
        dt_s: f64,
    ) {
        let dt_h = dt_s / 3600.0;
        let vpd = (1.0 - humidity.clamp(0.0, 1.0)).max(0.02);

        // Airborne sea-spray flux (Monahan/WMO whitecap onset above `spray_wind_threshold_m_s`)
        let excess_wind = (wind_speed_10m - cfg.spray_wind_threshold_m_s).max(0.0);
        let spray_base_mm_h = if excess_wind > 0.0 && wave_height_m > 0.1 {
            let wind_factor = libm::pow(excess_wind, 1.5);
            let wave_factor = (wave_height_m / 3.0).min(2.0);
            cfg.spray_coeff_mm_h * wind_factor * wave_factor * 0.25
        } else {
            0.0
        };

        let wind_evap_mult = 1.0 + 0.35 * wind_speed_10m.max(0.0);

        for zone in SurfaceZone::ALL {
            let p = zone.profile();
            let slot = &mut self.zones[zone.index()];

            let dep_mm_h = rain_mm_h * p.rain_exposure + spray_base_mm_h * p.spray_exposure;
            let evap_mm_h = vpd
                * (cfg.wind_evap_mm_h * wind_evap_mult * p.wind_exposure
                    + cfg.solar_evap_mm_h * solar_irradiance.clamp(0.0, 1.0) * p.solar_exposure);

            let mut water = slot.water_mm + (dep_mm_h - evap_mm_h) * dt_h;

            // Gravity drainage acts only on standing water above surface saturation
            if water > p.saturation_mm && p.drainage_rate_per_h > 0.0 {
                let excess = water - p.saturation_mm;
                let remaining = excess * libm::exp(-p.drainage_rate_per_h * dt_h);
                water = p.saturation_mm + remaining;
            }

            *slot = ZoneWetness::from_water_mm(water, p);
        }
    }
}
