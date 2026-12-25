//! Astronomical solar/lunar ephemeris (Spencer 1971), Kasten-Young (1989) air mass,
//! Planckian/CIE chromaticity, and clear-sky direct & twilight illuminance.

use crate::error::{OpticsError, check_range, parse_ron};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

const OBLIQUITY_RAD: f64 = 0.409_092_804_222_328_97;
fn default_lunar_phase() -> f64 {
    0.5
}

/// Geographic observer location and local apparent solar/lunar time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeoTime {
    pub latitude_deg: f64,
    pub day_of_year: f64,
    pub solar_hour: f64,
    #[serde(default = "default_lunar_phase")]
    pub lunar_phase: f64,
}

impl Default for GeoTime {
    fn default() -> Self {
        Self { latitude_deg: 45.0, day_of_year: 172.0, solar_hour: 12.0, lunar_phase: 0.5 }
    }
}

impl GeoTime {
    pub fn from_ron(text: &str) -> Result<Self, OpticsError> {
        let v: Self = parse_ron(text)?;
        v.validate()?;
        Ok(v)
    }
    pub fn to_ron(&self) -> Result<String, OpticsError> {
        ron::to_string(self).map_err(|e| OpticsError::InvalidConfig(e.to_string()))
    }
    pub fn validate(&self) -> Result<(), OpticsError> {
        check_range("geo_time.latitude_deg", self.latitude_deg, -90.0, 90.0)?;
        check_range("geo_time.day_of_year", self.day_of_year, 1.0, 366.0)?;
        check_range("geo_time.solar_hour", self.solar_hour, 0.0, 24.0)?;
        check_range("geo_time.lunar_phase", self.lunar_phase, 0.0, 1.0)
    }

    /// Advances by `delta_hours` (within `±1e12` h), wrapping hour `[0, 24)`, day `[1, 366)`, and lunar phase `[0, 1)`.
    pub fn advance_hours(&self, delta_hours: f64) -> Result<Self, OpticsError> {
        self.validate()?;
        check_range("delta_hours", delta_hours, -1.0e12, 1.0e12)?;
        let total = self.solar_hour + delta_hours;
        let hour = total.rem_euclid(24.0);
        let day = ((self.day_of_year - 1.0) + libm::floor(total / 24.0)).rem_euclid(365.0);
        let phase = (self.lunar_phase + delta_hours / (29.530_588 * 24.0)).rem_euclid(1.0);
        Ok(Self {
            latitude_deg: self.latitude_deg,
            day_of_year: (1.0 + day).clamp(1.0, 366.0),
            solar_hour: if hour >= 24.0 { 0.0 } else { hour },
            lunar_phase: if phase >= 1.0 { 0.0 } else { phase },
        })
    }
}

/// Configurable physical constants for solar and lunar irradiance and chromaticity.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolarConfig {
    pub linke_turbidity: f64,
    pub extraterrestrial_sun_lux: f64,
    pub full_moon_extraterrestrial_lux: f64,
    pub purkinje_moon_tint: f64,
}

impl Default for SolarConfig {
    fn default() -> Self {
        Self {
            linke_turbidity: 3.9,
            extraterrestrial_sun_lux: 133_800.0,
            full_moon_extraterrestrial_lux: 0.32,
            purkinje_moon_tint: 0.65,
        }
    }
}

impl SolarConfig {
    pub fn validate(&self) -> Result<(), OpticsError> {
        check_range("solar.linke_turbidity", self.linke_turbidity, 1.0, 12.0)?;
        check_range("solar.extraterrestrial_sun_lux", self.extraterrestrial_sun_lux, 80_000.0, 180_000.0)?;
        check_range("solar.full_moon_extraterrestrial_lux", self.full_moon_extraterrestrial_lux, 0.05, 1.0)?;
        check_range("solar.purkinje_moon_tint", self.purkinje_moon_tint, 0.0, 1.0)
    }
}

/// Direction and spherical coordinates of a celestial body (`+Y` up, `-Z` north, `+X` east).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelestialDir {
    pub direction_to_body: DVec3,
    pub light_direction: DVec3,
    pub elevation_deg: f64,
    pub zenith_deg: f64,
    pub azimuth_deg: f64,
    pub declination_deg: f64,
    pub hour_angle_deg: f64,
}

/// Broad solar-altitude regime classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TwilightPhase {
    Day,
    GoldenHour,
    CivilTwilight,
    NauticalTwilight,
    AstronomicalTwilight,
    Night,
}

impl TwilightPhase {
    pub fn from_elevation_deg(e: f64) -> Self {
        match e {
            x if x > 10.0 => Self::Day,
            x if x > 0.0 => Self::GoldenHour,
            x if x > -6.0 => Self::CivilTwilight,
            x if x > -12.0 => Self::NauticalTwilight,
            x if x > -18.0 => Self::AstronomicalTwilight,
            _ => Self::Night,
        }
    }
}

/// Complete clear-sky solar optical state at a given [`GeoTime`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunOptics {
    pub dir: CelestialDir,
    pub air_mass: f64,
    pub color_temp_k: f64,
    pub color_linear: DVec3,
    pub direct_normal_lux: f64,
    pub direct_horizontal_lux: f64,
    pub twilight_phase: TwilightPhase,
}

/// Complete clear-sky lunar optical state at a given [`GeoTime`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoonOptics {
    pub dir: CelestialDir,
    pub air_mass: f64,
    pub phase: f64,
    pub illuminated_fraction: f64,
    pub color_temp_k: f64,
    pub color_linear: DVec3,
    pub direct_normal_lux: f64,
    pub direct_horizontal_lux: f64,
}

/// Spencer (1971) / NOAA Fourier series for solar equatorial declination in radians.
pub fn spencer_declination_rad(day_of_year: f64, solar_hour: f64) -> f64 {
    let g = (TAU / 365.0) * (day_of_year - 1.0 + (solar_hour - 12.0) / 24.0);
    let ((s1, c1), (s2, c2), (s3, c3)) = (libm::sincos(g), libm::sincos(2.0 * g), libm::sincos(3.0 * g));
    0.006_918 - 0.399_912 * c1 + 0.070_257 * s1 - 0.006_758 * c2 + 0.000_907 * s2 - 0.002_697 * c3 + 0.001_480 * s3
}

/// Kasten & Young (1989) relative optical air mass `m(z)` (`z` in degrees), extended smoothly past `90°`.
pub fn kasten_young_air_mass(zenith_deg: f64) -> f64 {
    if !zenith_deg.is_finite() {
        return if zenith_deg.is_sign_positive() && zenith_deg.is_infinite() { 1000.0 } else { 1.0 };
    }
    let z = zenith_deg.max(0.0);
    if z <= 90.0 {
        1.0 / (libm::cos(z.to_radians()) + 0.50572 * libm::pow(96.07995 - z, -1.6364))
    } else {
        let m90 = 1.0 / (0.50572 * libm::pow(6.07995, -1.6364));
        (m90 * libm::exp(0.5 * (z - 90.0).min(10.0))).min(1000.0)
    }
}

fn poly3(c: [f64; 4], x: f64) -> f64 {
    ((c[0] * x + c[1]) * x + c[2]) * x + c[3]
}

/// Converts correlated color temperature `temp_k` (clamped `[1667, 25000] K`) to normalized linear sRGB.
pub fn kelvin_to_linear_srgb(temp_k: f64) -> DVec3 {
    let t = if temp_k.is_finite() { temp_k.clamp(1667.0, 25_000.0) } else { 6500.0 };
    let x = poly3(
        if t <= 4000.0 {
            [-0.266_123_9e9, -0.234_358_9e6, 0.877_695_6e3, 0.179_910]
        } else {
            [-3.025_846_9e9, 2.107_037_9e6, 0.222_634_7e3, 0.240_390]
        },
        1.0 / t,
    );
    let y = poly3(
        if t <= 2222.0 {
            [-1.106_381_4, -1.348_110_20, 2.185_558_32, -0.202_196_83]
        } else if t <= 4000.0 {
            [-0.954_947_6, -1.374_185_93, 2.091_370_15, -0.167_488_67]
        } else {
            [3.081_758_0, -5.873_386_70, 3.751_129_97, -0.370_014_83]
        },
        x,
    );
    let xyz = DVec3::new(x / y, 1.0, (1.0 - x - y) / y);
    normalize_rgb(DVec3::new(
        xyz.dot(DVec3::new(3.240_454_2, -1.537_138_5, -0.498_531_4)).max(0.0),
        xyz.dot(DVec3::new(-0.969_266_0, 1.876_010_8, 0.041_556_0)).max(0.0),
        xyz.dot(DVec3::new(0.055_643_4, -0.204_025_9, 1.057_225_2)).max(0.0),
    ))
}

/// Estimates correlated color temperature (K) from linear sRGB via CIE 1931 XYZ + McCamy (1992),
/// with monotonic deep-red extension below McCamy's stationary point (`n_min ≈ -1.2817`).
pub fn linear_srgb_to_cct_kelvin(rgb: DVec3) -> f64 {
    if !rgb.is_finite() {
        return 6500.0;
    }
    let c = rgb.max(DVec3::ZERO);
    let xt = c.dot(DVec3::new(0.412_456_4, 0.357_576_1, 0.180_437_5));
    let yt = c.dot(DVec3::new(0.212_672_9, 0.715_152_2, 0.072_175_0));
    let sum = xt + yt + c.dot(DVec3::new(0.019_333_9, 0.119_192_0, 0.950_304_1));
    if sum <= 1e-12 {
        return 6500.0;
    }
    let denom = 0.1858 - yt / sum;
    if libm::fabs(denom) < 1e-6 {
        return 1400.0;
    }
    let n = (xt / sum - 0.3320) / denom;
    const N_MIN: f64 = -1.281_737_2;
    let cct = if n >= N_MIN {
        poly3([449.0, 3525.0, 6823.3, 5520.33], n)
    } else {
        1400.0 + (1620.386 - 1400.0) * libm::exp(2.0 * (n - N_MIN))
    };
    cct.clamp(1400.0, 25_000.0)
}

fn equatorial_to_horizontal(lat_rad: f64, dec_rad: f64, ha_rad: f64) -> CelestialDir {
    let ((sl, cl), (sd, cd), (sh, ch)) = (libm::sincos(lat_rad), libm::sincos(dec_rad), libm::sincos(ha_rad));
    let (north, east, up) = (cl * sd - sl * cd * ch, -cd * sh, (sl * sd + cl * cd * ch).clamp(-1.0, 1.0));
    let raw = DVec3::new(east, up, -north);
    let len = libm::sqrt(raw.length_squared());
    let direction_to_body = if len > 0.0 { raw / len } else { DVec3::Y };
    let elevation_deg = libm::asin(up).to_degrees();
    let az = libm::atan2(east, north).to_degrees().rem_euclid(360.0);
    CelestialDir {
        direction_to_body,
        light_direction: -direction_to_body,
        elevation_deg,
        zenith_deg: 90.0 - elevation_deg,
        azimuth_deg: if az >= 360.0 { 0.0 } else { az },
        declination_deg: dec_rad.to_degrees(),
        hour_angle_deg: (ha_rad.to_degrees() + 180.0).rem_euclid(360.0) - 180.0,
    }
}

pub(crate) fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn normalize_rgb(c: DVec3) -> DVec3 {
    let peak = c.max_element();
    if peak > 1e-12 { c / peak } else { DVec3::ONE }
}

/// Computes clear-sky solar direction, Kasten-Young air mass, spectral color, and direct illuminance.
pub fn compute_sun(time: GeoTime, config: &SolarConfig) -> Result<SunOptics, OpticsError> {
    time.validate()?;
    config.validate()?;
    let dec = spencer_declination_rad(time.day_of_year, time.solar_hour);
    let dir =
        equatorial_to_horizontal(time.latitude_deg.to_radians(), dec, ((time.solar_hour - 12.0) * 15.0).to_radians());
    let air_mass = kasten_young_air_mass(dir.zenith_deg);
    let trans = libm::exp(-(air_mass * config.linke_turbidity) / (9.9 + 0.043 * air_mass));
    let direct_normal_lux = config.extraterrestrial_sun_lux * trans * smoothstep(-0.833, 0.5, dir.elevation_deg);
    let m = air_mass.min(35.0);
    let a = ((config.linke_turbidity - 1.0) / 2.9).clamp(0.0, 3.0);
    let color_linear = normalize_rgb(
        kelvin_to_linear_srgb(5900.0)
            * DVec3::new(
                libm::exp(-m * (0.0693 + 0.035 * a)),
                libm::exp(-m * (0.1290 + 0.044 * a)),
                libm::exp(-m * (0.2046 + 0.055 * a)),
            ),
    );
    Ok(SunOptics {
        dir,
        air_mass,
        color_temp_k: linear_srgb_to_cct_kelvin(color_linear),
        color_linear,
        direct_normal_lux,
        direct_horizontal_lux: direct_normal_lux * libm::sin(dir.elevation_deg.to_radians()).max(0.0),
        twilight_phase: TwilightPhase::from_elevation_deg(dir.elevation_deg),
    })
}

/// Computes clear-sky lunar direction, phase brightness (Krisciunas & Schaefer 1991), and illuminance.
pub fn compute_moon(time: GeoTime, config: &SolarConfig) -> Result<MoonOptics, OpticsError> {
    time.validate()?;
    config.validate()?;
    let sun_lon = (TAU / 365.2422) * (time.day_of_year - 80.0 + (time.solar_hour - 12.0) / 24.0);
    let moon_dec =
        libm::asin((libm::sin(OBLIQUITY_RAD) * libm::sin(sun_lon + TAU * time.lunar_phase)).clamp(-1.0, 1.0));
    let moon_ha = ((time.solar_hour - 12.0) * 15.0).to_radians() - TAU * time.lunar_phase;
    let dir = equatorial_to_horizontal(time.latitude_deg.to_radians(), moon_dec, moon_ha);
    let air_mass = kasten_young_air_mass(dir.zenith_deg);

    let alpha_rad = libm::fabs(time.lunar_phase - 0.5) * TAU;
    let alpha_deg = alpha_rad.to_degrees();
    let a2 = alpha_deg * alpha_deg;
    let phase_factor =
        libm::pow(10.0, -0.4 * (0.026 * alpha_deg + 4.0e-9 * a2 * a2)) * smoothstep(180.0, 165.0, alpha_deg);
    let direct_normal_lux = config.full_moon_extraterrestrial_lux
        * phase_factor
        * libm::exp(-(0.14 + 0.03 * config.linke_turbidity) * air_mass)
        * smoothstep(-0.833, 0.5, dir.elevation_deg);
    let base_k = 4100.0 + 3100.0 * config.purkinje_moon_tint * smoothstep(0.0, 20.0, dir.elevation_deg);
    let color_temp_k =
        (1900.0 + (base_k - 1900.0) * libm::exp(-0.045 * (air_mass - 1.0).max(0.0))).clamp(1800.0, 8000.0);

    Ok(MoonOptics {
        dir,
        air_mass,
        phase: time.lunar_phase,
        illuminated_fraction: 0.5 * (1.0 + libm::cos(alpha_rad)),
        color_temp_k,
        color_linear: kelvin_to_linear_srgb(color_temp_k),
        direct_normal_lux,
        direct_horizontal_lux: direct_normal_lux * libm::sin(dir.elevation_deg.to_radians()).max(0.0),
    })
}

/// Clear-sky diffuse ambient horizontal sky illuminance (lux) as a smooth function of solar elevation.
pub fn clear_sky_ambient_lux(sun_elevation_deg: f64) -> f64 {
    if !sun_elevation_deg.is_finite() {
        return 0.001;
    }
    let e = sun_elevation_deg.clamp(-90.0, 90.0);
    if e >= 0.0 {
        400.0 + 15_600.0 * (1.0 - libm::exp(-libm::sin(e.to_radians()).max(0.0))) / (1.0 - libm::exp(-1.0))
    } else {
        0.001 + 399.999 * libm::exp(0.795 * e)
    }
}

/// Clear-sky diffuse zenith/hemisphere tint in linear sRGB as a smooth function of solar elevation.
pub fn clear_sky_ambient_color(sun_elevation_deg: f64) -> DVec3 {
    let (day, golden, civil, night) = (
        DVec3::new(0.46, 0.68, 1.0),
        DVec3::new(0.95, 0.62, 0.42),
        DVec3::new(0.32, 0.36, 0.64),
        DVec3::new(0.14, 0.20, 0.38),
    );
    if !sun_elevation_deg.is_finite() {
        return normalize_rgb(night);
    }
    let e = sun_elevation_deg.clamp(-90.0, 90.0);
    normalize_rgb(if e >= 0.0 {
        golden.lerp(day, smoothstep(0.0, 20.0, e))
    } else if e >= -6.0 {
        civil.lerp(golden, smoothstep(-6.0, 0.0, e))
    } else {
        night.lerp(civil, smoothstep(-16.0, -6.0, e))
    })
}
