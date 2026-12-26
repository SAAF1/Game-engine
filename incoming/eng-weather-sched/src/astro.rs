//! Deterministic diurnal & astronomical solar/lunar ephemeris (`libm` only).
//!
//! Coordinate convention (matching `eng-core` / Bevy): right-handed Y-up (`+Y` up, `-Z` north, `+X` east).
//! References:
//! - J. W. Spencer (1971), *Fourier series representation of the position of the Sun*, Search 2(5), 172.
//! - J. Meeus (1998), *Astronomical Algorithms* (2nd ed.), synodic lunar month $29.530588853$ days.
//! - F. Kasten & G. Czeplak (1980), *Solar and terrestrial radiation dependent on the amount and type of cloud*,
//!   Solar Energy 24(2), 177–189: $I / I_0 = 1 - 0.75 C^{3.4}$.

use crate::WeatherError;
use crate::regime::{check_range, smoothstep_c2, wrap_deg_360};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Synodic lunar month in mean solar days (Meeus 1998).
pub const SYNODIC_MONTH_DAYS: f64 = 29.530_588_853;

/// Mean obliquity of the ecliptic (J2000, radians $\approx 23.4393^\circ$).
const OBLIQUITY_RAD: f64 = 23.439_291 * PI / 180.0;

const DEG_TO_RAD: f64 = PI / 180.0;
const RAD_TO_DEG: f64 = 180.0 / PI;

/// Geographic & calendar starting coordinates for the astronomical cycle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeoLocation {
    /// Geographic latitude in degrees (`-90.0` South Pole to `+90.0` North Pole).
    pub latitude_deg: f64,
    /// Starting day of year (`1.0..=366.0`; e.g., `80.0` ≈ March equinox, `172.0` ≈ June solstice).
    pub day_of_year: f64,
    /// Starting local solar hour (`0.0..24.0`; `12.0` = solar noon).
    pub start_solar_hour: f64,
    /// Initial lunar phase fraction (`0.0` = new moon, `0.5` = full moon, in `[0.0, 1.0)`).
    #[serde(default = "default_lunar_phase")]
    pub initial_lunar_phase: f64,
}

fn default_lunar_phase() -> f64 {
    0.5
}

impl Default for GeoLocation {
    fn default() -> Self {
        Self { latitude_deg: 50.8, day_of_year: 172.0, start_solar_hour: 9.0, initial_lunar_phase: 0.5 }
    }
}

impl GeoLocation {
    pub fn validate(&self) -> Result<(), WeatherError> {
        check_range("location.", "latitude_deg", self.latitude_deg, -90.0, 90.0)?;
        check_range("location.", "day_of_year", self.day_of_year, 1.0, 366.0)?;
        check_range("location.", "start_solar_hour", self.start_solar_hour, 0.0, 24.0)?;
        check_range("location.", "initial_lunar_phase", self.initial_lunar_phase, 0.0, 1.0)?;
        Ok(())
    }
}

/// Instantaneous astronomical state computed purely via `libm`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AstroState {
    /// Current local solar hour in `[0.0, 24.0)`.
    pub solar_hour: f64,
    /// Current continuous day of year (wrapping every 365 days).
    pub day_of_year: f64,
    /// Solar elevation above horizon in degrees (`-90..=+90`).
    pub sun_elevation_deg: f64,
    /// Solar azimuth in degrees clockwise from north (`-Z`) in `[0, 360)`.
    pub sun_azimuth_deg: f64,
    /// Unit vector pointing toward the sun in right-handed Y-up (`+X` east, `+Y` up, `-Z` north).
    pub sun_direction: [f64; 3],
    /// Lunar elevation above horizon in degrees (`-90..=+90`).
    pub moon_elevation_deg: f64,
    /// Lunar azimuth in degrees clockwise from north (`-Z`) in `[0, 360)`.
    pub moon_azimuth_deg: f64,
    /// Unit vector pointing toward the moon in right-handed Y-up (`+X` east, `+Y` up, `-Z` north).
    pub moon_direction: [f64; 3],
    /// Lunar phase fraction in `[0, 1)` (`0` = new, `0.5` = full).
    pub moon_phase: f64,
    /// Illuminated lunar disc fraction $(1 - \cos(2\pi \cdot \text{phase})) / 2 \in [0, 1]$.
    pub moon_illumination: f64,
    /// Twilight blend weight in `[0, 1]` (peaks during civil/nautical twilight $-12^\circ \le \alpha \le +6^\circ$).
    pub twilight_factor: f64,
    /// Golden-hour warm-light weight in `[0, 1]` (peaks around $0^\circ \le \alpha \le 12^\circ$).
    pub golden_hour_factor: f64,
    /// Kasten–Czeplak (1980) cloud transmittance $1 - 0.75 C^{3.4} \in [0.25, 1.0]$.
    pub overcast_multiplier: f64,
    /// Effective direct+diffuse solar irradiance multiplier in `[0, 1]` (includes elevation, air-mass, and clouds).
    pub solar_irradiance: f64,
    /// Total ambient sky light multiplier (solar + twilight + lunar) in `[0, 1]`.
    pub sky_light_multiplier: f64,
}

/// Computes Spencer (1971) solar declination in radians for day-of-year `d` (`1..=366`).
#[inline]
pub fn solar_declination_rad(day_of_year: f64) -> f64 {
    let gamma = (2.0 * PI / 365.0) * (day_of_year - 1.0);
    let c1 = libm::cos(gamma);
    let s1 = libm::sin(gamma);
    let c2 = libm::cos(2.0 * gamma);
    let s2 = libm::sin(2.0 * gamma);
    let c3 = libm::cos(3.0 * gamma);
    let s3 = libm::sin(3.0 * gamma);
    0.006_918 - 0.399_912 * c1 + 0.070_257 * s1 - 0.006_758 * c2 + 0.000_907 * s2 - 0.002_697 * c3 + 0.001_48 * s3
}

/// Kasten–Czeplak (1980) cloud attenuation factor $1 - 0.75 C^{3.4}$.
#[inline]
pub fn kasten_czeplak_transmittance(cloud_cover: f64) -> f64 {
    let c = cloud_cover.clamp(0.0, 1.0);
    1.0 - 0.75 * libm::pow(c, 3.4)
}

/// Converts spherical altitude & azimuth (clockwise from `-Z` north) into a right-handed Y-up unit vector.
#[inline]
fn alt_az_to_world_dir(elev_rad: f64, az_rad: f64) -> [f64; 3] {
    let cos_e = libm::cos(elev_rad);
    let sin_e = libm::sin(elev_rad);
    let sin_a = libm::sin(az_rad);
    let cos_a = libm::cos(az_rad);
    // +X east (az = 90 deg), +Y up (elev = 90 deg), -Z north (az = 0 deg)
    [cos_e * sin_a, sin_e, -cos_e * cos_a]
}

/// Spherical astronomy solver: `(latitude_rad, declination_rad, hour_angle_rad)` -> `(elev_rad, az_rad)`.
#[inline]
fn horizontal_coords(sin_lat: f64, cos_lat: f64, decl_rad: f64, hour_angle_rad: f64) -> (f64, f64) {
    let sin_d = libm::sin(decl_rad);
    let cos_d = libm::cos(decl_rad);
    let cos_h = libm::cos(hour_angle_rad);
    let sin_h = libm::sin(hour_angle_rad);

    let sin_e = (sin_lat * sin_d + cos_lat * cos_d * cos_h).clamp(-1.0, 1.0);
    let elev_rad = libm::asin(sin_e);

    // Azimuth clockwise from north:
    // East component ~ -cos(d)*sin(H); North component ~ cos(lat)*sin(d) - sin(lat)*cos(d)*cos(H)
    let east = -cos_d * sin_h;
    let north = cos_lat * sin_d - sin_lat * cos_d * cos_h;
    let mut az_rad = libm::atan2(east, north);
    if az_rad < 0.0 {
        az_rad += 2.0 * PI;
    }
    (elev_rad, az_rad)
}

/// Evaluates the full deterministic astronomical state at elapsed simulation time `elapsed_s` and `cloud_cover`.
pub fn evaluate_astro(location: &GeoLocation, elapsed_s: f64, cloud_cover: f64) -> AstroState {
    let total_hours = location.start_solar_hour + elapsed_s / 3600.0;
    let elapsed_days = elapsed_s / 86_400.0;

    let mut solar_hour = libm::fmod(total_hours, 24.0);
    if solar_hour < 0.0 {
        solar_hour += 24.0;
    }
    let mut day_of_year = 1.0 + libm::fmod(location.day_of_year - 1.0 + elapsed_days, 365.0);
    if day_of_year < 1.0 {
        day_of_year += 365.0;
    }

    let lat_rad = location.latitude_deg * DEG_TO_RAD;
    let sin_lat = libm::sin(lat_rad);
    let cos_lat = libm::cos(lat_rad);

    // Solar position
    let sun_decl = solar_declination_rad(day_of_year);
    let sun_hour_angle = (solar_hour - 12.0) * (PI / 12.0);
    let (sun_elev_rad, sun_az_rad) = horizontal_coords(sin_lat, cos_lat, sun_decl, sun_hour_angle);
    let sun_elev_deg = sun_elev_rad * RAD_TO_DEG;
    let sun_az_deg = wrap_deg_360(sun_az_rad * RAD_TO_DEG);
    let sun_direction = alt_az_to_world_dir(sun_elev_rad, sun_az_rad);

    // Lunar synodic position (Meeus synodic period)
    let mut moon_phase = libm::fmod(location.initial_lunar_phase + elapsed_days / SYNODIC_MONTH_DAYS, 1.0);
    if moon_phase < 0.0 {
        moon_phase += 1.0;
    }
    let phase_rad = 2.0 * PI * moon_phase;
    let moon_illumination = 0.5 * (1.0 - libm::cos(phase_rad));

    // Lunar ecliptic longitude ≈ solar longitude + synodic elongation
    let sun_lon_rad = (2.0 * PI / 365.0) * (day_of_year - 80.0);
    let moon_decl = libm::asin((libm::sin(OBLIQUITY_RAD) * libm::sin(sun_lon_rad + phase_rad)).clamp(-1.0, 1.0));
    let moon_hour_angle = sun_hour_angle - phase_rad;
    let (moon_elev_rad, moon_az_rad) = horizontal_coords(sin_lat, cos_lat, moon_decl, moon_hour_angle);
    let moon_elev_deg = moon_elev_rad * RAD_TO_DEG;
    let moon_az_deg = wrap_deg_360(moon_az_rad * RAD_TO_DEG);
    let moon_direction = alt_az_to_world_dir(moon_elev_rad, moon_az_rad);

    // Twilight: rises from -12 deg (nautical) to peak at -2 deg, fades out by +6 deg
    let twilight_factor = if sun_elev_deg <= -12.0 || sun_elev_deg >= 6.0 {
        0.0
    } else if sun_elev_deg < -2.0 {
        smoothstep_c2((sun_elev_deg + 12.0) / 10.0)
    } else {
        1.0 - smoothstep_c2((sun_elev_deg + 2.0) / 8.0)
    };

    // Golden hour: warm low-angle sun peaking around +4 deg, active across [-2, +14] deg
    let golden_hour_factor = if sun_elev_deg <= -2.0 || sun_elev_deg >= 14.0 {
        0.0
    } else if sun_elev_deg < 4.0 {
        smoothstep_c2((sun_elev_deg + 2.0) / 6.0)
    } else {
        1.0 - smoothstep_c2((sun_elev_deg - 4.0) / 10.0)
    };

    // Overcast cloud transmittance (Kasten & Czeplak 1980)
    let overcast_multiplier = kasten_czeplak_transmittance(cloud_cover);

    // Clear-sky air-mass solar irradiance (Kasten-Young style optical depth ~0.14)
    let sin_sun = libm::sin(sun_elev_rad);
    let clear_solar = if sin_sun > 0.0 {
        // Normalize so zenith (sin=1) equals 1.0: exp(0.14) * sin * exp(-0.14 / sin)
        let air_mass_atten = libm::exp(0.14 - 0.14 / sin_sun.max(0.04));
        (sin_sun * air_mass_atten).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let solar_irradiance = (clear_solar * overcast_multiplier).clamp(0.0, 1.0);

    // Moonlight + twilight sky contribution for nighttime lighting
    let sin_moon = libm::sin(moon_elev_rad).max(0.0);
    let lunar_contrib = 0.04 * moon_illumination * sin_moon * overcast_multiplier;
    let twilight_contrib = 0.08 * twilight_factor * (0.4 + 0.6 * overcast_multiplier);
    let sky_light_multiplier = (solar_irradiance + twilight_contrib + lunar_contrib).clamp(0.005, 1.0);

    AstroState {
        solar_hour,
        day_of_year,
        sun_elevation_deg: sun_elev_deg,
        sun_azimuth_deg: sun_az_deg,
        sun_direction,
        moon_elevation_deg: moon_elev_deg,
        moon_azimuth_deg: moon_az_deg,
        moon_direction,
        moon_phase,
        moon_illumination,
        twilight_factor,
        golden_hour_factor,
        overcast_multiplier,
        solar_irradiance,
        sky_light_multiplier,
    }
}
