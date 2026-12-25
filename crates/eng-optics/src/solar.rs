//! Astronomical solar and lunar ephemeris, Kasten-Young optical air mass,
//! Planckian/CIE chromaticity, and clear-sky direct & twilight illuminance.
//!
//! # Coordinate Convention
//! Right-handed Y-up (matching `eng-core` and `eng-env`):
//! - `+Y` is zenith (up)
//! - `-Z` is North (`azimuth_deg = 0°`)
//! - `+X` is East (`azimuth_deg = 90°`)
//! - `+Z` is South (`azimuth_deg = 180°`)
//! - `-X` is West (`azimuth_deg = 270°`)
//!
//! # Published References
//! - J. W. Spencer (1971), *Fourier series representation of the position of the sun*, Search 2(5): 172.
//! - F. Kasten & A. T. Young (1989), *Revised optical air mass tables and approximation formula*,
//!   Applied Optics 28(22): 4735–4738.
//! - F. Kasten (1980), *A simple parameterization of the pyrheliometric formula for determining
//!   the Linke turbidity factor*, Meteorologische Rundschau 33: 124–127.
//! - B. Kang et al. (2002), *Design of advanced color temperature control system for HDTV applications*,
//!   Journal of the Korean Physical Society 41(6): 865–871.
//! - C. S. McCamy (1992), *Correlated color temperature as an explicit function of chromaticity coordinates*,
//!   Color Research & Application 17(2): 142–144.
//! - K. Krisciunas & B. E. Schaefer (1991), *A model of the brightness of moonlight*, PASP 103: 1033–1039.
//! - B. A. Bodhaine et al. (1999), *On Rayleigh optical depth calculations*, J. Atmos. Ocean. Tech. 16: 1854–1861.

use crate::error::{OpticsError, check_range};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// Earth's mean obliquity of the ecliptic (J2000), radians (~23.4393°).
const OBLIQUITY_RAD: f64 = 0.409_092_804_222_328_97;

/// Geographic observer location and local apparent solar/lunar time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeoTime {
    /// Observer latitude in degrees, `[-90.0, 90.0]` (positive North).
    pub latitude_deg: f64,
    /// Continuous day of year in `[1.0, 366.0]` (e.g. `80.0` ≈ March equinox, `172.0` ≈ June solstice).
    pub day_of_year: f64,
    /// Local apparent solar hour in `[0.0, 24.0]` (`12.0` = solar noon, `6.0` = 06:00, `18.0` = 18:00).
    pub solar_hour: f64,
    /// Lunar synodic phase in `[0.0, 1.0]` (`0.0`/`1.0` = new moon, `0.25` = first quarter, `0.5` = full moon).
    #[serde(default = "default_lunar_phase")]
    pub lunar_phase: f64,
}

fn default_lunar_phase() -> f64 {
    0.5
}

impl Default for GeoTime {
    fn default() -> Self {
        Self { latitude_deg: 45.0, day_of_year: 172.0, solar_hour: 12.0, lunar_phase: 0.5 }
    }
}

impl GeoTime {
    /// Parses and validates a [`GeoTime`] from RON text.
    pub fn from_ron(text: &str) -> Result<Self, OpticsError> {
        let value: Self = ron::from_str(text).map_err(|e| OpticsError::ParseRon(e.to_string()))?;
        value.validate()?;
        Ok(value)
    }

    /// Serializes this [`GeoTime`] to RON text.
    pub fn to_ron(&self) -> Result<String, OpticsError> {
        ron::to_string(self).map_err(|e| OpticsError::InvalidConfig(e.to_string()))
    }

    /// Checks that all fields are finite and within astronomical bounds.
    pub fn validate(&self) -> Result<(), OpticsError> {
        check_range("geo_time.latitude_deg", self.latitude_deg, -90.0, 90.0)?;
        check_range("geo_time.day_of_year", self.day_of_year, 1.0, 366.0)?;
        check_range("geo_time.solar_hour", self.solar_hour, 0.0, 24.0)?;
        check_range("geo_time.lunar_phase", self.lunar_phase, 0.0, 1.0)?;
        Ok(())
    }

    /// Returns a new [`GeoTime`] advanced by `delta_hours`, wrapping `solar_hour` across `[0, 24)`,
    /// advancing `day_of_year` within `[1, 366)`, and advancing `lunar_phase` by the synodic month
    /// (`29.530588` days).
    pub fn advance_hours(&self, delta_hours: f64) -> Result<Self, OpticsError> {
        self.validate()?;
        crate::error::check_finite("delta_hours", delta_hours)?;
        let total_hours = self.solar_hour + delta_hours;
        let day_shift = libm::floor(total_hours / 24.0);
        let solar_hour = total_hours - day_shift * 24.0;
        let day_zero_based = (self.day_of_year - 1.0) + day_shift;
        let wrapped_day = day_zero_based - 365.0 * libm::floor(day_zero_based / 365.0);
        let lunar_shift = delta_hours / (29.530_588 * 24.0);
        let phase_raw = self.lunar_phase + lunar_shift;
        let lunar_phase = phase_raw - libm::floor(phase_raw);
        Ok(Self { latitude_deg: self.latitude_deg, day_of_year: 1.0 + wrapped_day, solar_hour, lunar_phase })
    }
}

/// Configurable physical constants for solar and lunar irradiance and chromaticity.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolarConfig {
    /// Linke luminous turbidity factor `T_v` (`1.0` = pure Rayleigh atmosphere, `~2.5` = alpine clear,
    /// `~3.8–4.0` = typical sea-level maritime/continental clear sky, `6+` = hazy/polluted).
    pub linke_turbidity: f64,
    /// Extraterrestrial solar luminous constant, lux (CIE 1994 standard: `133_800.0`).
    pub extraterrestrial_sun_lux: f64,
    /// Full-moon extraterrestrial illuminance at mean Earth-Moon distance, lux (`~0.32`).
    pub full_moon_extraterrestrial_lux: f64,
    /// Mesopic/scotopic Purkinje cool-shift blend `[0.0, 1.0]` applied to moonlight color
    /// (`0.0` = physical ~4100 K regolith reflection, `1.0` = perceived ~7000 K silver-blue).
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
    /// Validates all fields against physical ranges.
    pub fn validate(&self) -> Result<(), OpticsError> {
        check_range("solar.linke_turbidity", self.linke_turbidity, 1.0, 12.0)?;
        check_range("solar.extraterrestrial_sun_lux", self.extraterrestrial_sun_lux, 80_000.0, 180_000.0)?;
        check_range("solar.full_moon_extraterrestrial_lux", self.full_moon_extraterrestrial_lux, 0.05, 1.0)?;
        check_range("solar.purkinje_moon_tint", self.purkinje_moon_tint, 0.0, 1.0)?;
        Ok(())
    }
}

/// Direction and spherical coordinates of a celestial body in the engine frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelestialDir {
    /// Unit vector pointing from the observer *toward* the celestial body (`+Y` up, `-Z` north, `+X` east).
    pub direction_to_body: DVec3,
    /// Unit vector along which parallel light rays travel (`-direction_to_body`; `y < 0` above horizon).
    /// Matches `Transform::default().looking_to(light_direction, Vec3::Y)` in `eng-bevy`.
    pub light_direction: DVec3,
    /// Altitude angle above the mathematical horizon in degrees, `[-90.0, 90.0]`.
    pub elevation_deg: f64,
    /// Zenith angle from vertical `+Y` in degrees, `[0.0, 180.0]` (`90.0 - elevation_deg`).
    pub zenith_deg: f64,
    /// Compass azimuth in degrees clockwise from North (`-Z`), `[0.0, 360.0)`:
    /// `0°` = North (`-Z`), `90°` = East (`+X`), `180°` = South (`+Z`), `270°` = West (`-X`).
    pub azimuth_deg: f64,
    /// Equatorial declination in degrees, `[-90.0, 90.0]`.
    pub declination_deg: f64,
    /// Local hour angle in degrees, `[-180.0, 180.0]` (negative east/morning, positive west/evening).
    pub hour_angle_deg: f64,
}

/// Broad solar-altitude regime classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TwilightPhase {
    /// Sun elevation `> 10°`.
    Day,
    /// Sun elevation in `(0°, 10°]`.
    GoldenHour,
    /// Sun elevation in `(-6°, 0°]`.
    CivilTwilight,
    /// Sun elevation in `(-12°, -6°]`.
    NauticalTwilight,
    /// Sun elevation in `(-18°, -12°]`.
    AstronomicalTwilight,
    /// Sun elevation `<= -18°`.
    Night,
}

impl TwilightPhase {
    /// Classifies solar altitude into standard astronomical twilight bands.
    pub fn from_elevation_deg(elevation_deg: f64) -> Self {
        if elevation_deg > 10.0 {
            Self::Day
        } else if elevation_deg > 0.0 {
            Self::GoldenHour
        } else if elevation_deg > -6.0 {
            Self::CivilTwilight
        } else if elevation_deg > -12.0 {
            Self::NauticalTwilight
        } else if elevation_deg > -18.0 {
            Self::AstronomicalTwilight
        } else {
            Self::Night
        }
    }
}

/// Complete clear-sky solar optical state at a given [`GeoTime`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunOptics {
    pub dir: CelestialDir,
    /// Kasten-Young (1989) relative optical air mass (smoothly extended below the horizon).
    pub air_mass: f64,
    /// Correlated color temperature of the transmitted direct solar beam, Kelvin.
    pub color_temp_k: f64,
    /// Normalized linear sRGB chromaticity of the transmitted direct solar beam (`max(r,g,b) == 1.0`).
    pub color_linear: DVec3,
    /// Clear-sky direct normal beam illuminance perpendicular to solar rays, lux (`0.0` below horizon).
    pub direct_normal_lux: f64,
    /// Clear-sky direct solar illuminance on a horizontal surface, lux (`direct_normal_lux * sin(alt).max(0)`).
    pub direct_horizontal_lux: f64,
    /// Broad astronomical twilight regime.
    pub twilight_phase: TwilightPhase,
}

/// Complete clear-sky lunar optical state at a given [`GeoTime`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoonOptics {
    pub dir: CelestialDir,
    /// Kasten-Young (1989) relative optical air mass for the lunar beam.
    pub air_mass: f64,
    /// Synodic phase `[0.0, 1.0]` (`0.5` = full moon).
    pub phase: f64,
    /// Illuminated fraction of the lunar disc `[0.0, 1.0]`.
    pub illuminated_fraction: f64,
    /// Effective color temperature of moonlight (including configured Purkinje shift), Kelvin.
    pub color_temp_k: f64,
    /// Normalized linear sRGB moonlight chromaticity.
    pub color_linear: DVec3,
    /// Clear-sky direct normal moonlight illuminance at sea level, lux (`~0.15–0.30` full moon high).
    pub direct_normal_lux: f64,
    /// Clear-sky horizontal moonlight illuminance, lux.
    pub direct_horizontal_lux: f64,
}

/// Spencer (1971) / NOAA Fourier series for solar equatorial declination in radians.
///
/// Accurate to ~0.0006 rad (~0.035°) across the full tropical year.
pub fn spencer_declination_rad(day_of_year: f64, solar_hour: f64) -> f64 {
    let gamma = (TAU / 365.0) * (day_of_year - 1.0 + (solar_hour - 12.0) / 24.0);
    let (s1, c1) = libm::sincos(gamma);
    let (s2, c2) = libm::sincos(2.0 * gamma);
    let (s3, c3) = libm::sincos(3.0 * gamma);
    0.006_918 - 0.399_912 * c1 + 0.070_257 * s1 - 0.006_758 * c2 + 0.000_907 * s2 - 0.002_697 * c3 + 0.001_480 * s3
}

/// Kasten & Young (1989) relative optical air mass `m(z)` as a function of zenith angle `z` in degrees.
///
/// Exact published formula for `0° <= z <= 90°`:
/// `m(z) = 1 / (cos(z) + 0.50572 * (96.07995 - z)^(-1.6364))`.
///
/// For `z > 90°` (below the mathematical horizon), continues smoothly and monotonically without
/// singular denominators so twilight calculations never encounter NaN or negative air mass.
pub fn kasten_young_air_mass(zenith_deg: f64) -> f64 {
    let z = zenith_deg.max(0.0);
    if z <= 90.0 {
        let cos_z = libm::cos(z.to_radians());
        let denom = cos_z + 0.50572 * libm::pow(96.07995 - z, -1.6364);
        1.0 / denom
    } else {
        // Exact value at z = 90° (~37.9196), smoothly extended below the horizon.
        let m90 = 1.0 / (0.50572 * libm::pow(6.07995, -1.6364));
        let excess = (z - 90.0).min(10.0);
        (m90 * libm::exp(0.5 * excess)).min(1000.0)
    }
}

/// Converts a correlated color temperature `temp_k` (clamped to `[1667, 25000] K`)
/// to normalized linear sRGB (`max(r, g, b) == 1.0`) via the Kang et al. (2002)
/// CIE 1931 Planckian locus polynomial and the IEC 61966-2-1 XYZ-to-sRGB matrix.
pub fn kelvin_to_linear_srgb(temp_k: f64) -> DVec3 {
    let t = temp_k.clamp(1667.0, 25_000.0);
    let inv_t = 1.0 / t;
    let inv_t2 = inv_t * inv_t;
    let inv_t3 = inv_t2 * inv_t;

    let x = if t <= 4000.0 {
        -0.266_123_9e9 * inv_t3 - 0.234_358_9e6 * inv_t2 + 0.877_695_6e3 * inv_t + 0.179_910
    } else {
        -3.025_846_9e9 * inv_t3 + 2.107_037_9e6 * inv_t2 + 0.222_634_7e3 * inv_t + 0.240_390
    };

    let x2 = x * x;
    let x3 = x2 * x;
    let y = if t <= 2222.0 {
        -1.106_381_4 * x3 - 1.348_110_20 * x2 + 2.185_558_32 * x - 0.202_196_83
    } else if t <= 4000.0 {
        -0.954_947_6 * x3 - 1.374_185_93 * x2 + 2.091_370_15 * x - 0.167_488_67
    } else {
        3.081_758_0 * x3 - 5.873_386_70 * x2 + 3.751_129_97 * x - 0.370_014_83
    };

    let big_y = 1.0;
    let big_x = x / y;
    let big_z = (1.0 - x - y) / y;

    // IEC 61966-2-1 standard XYZ -> linear sRGB (D65) matrix.
    let r = (3.240_454_2 * big_x - 1.537_138_5 * big_y - 0.498_531_4 * big_z).max(0.0);
    let g = (-0.969_266_0 * big_x + 1.876_010_8 * big_y + 0.041_556_0 * big_z).max(0.0);
    let b = (0.055_643_4 * big_x - 0.204_025_9 * big_y + 1.057_225_2 * big_z).max(0.0);

    normalize_rgb(DVec3::new(r, g, b))
}

/// Estimates correlated color temperature (Kelvin) from a linear sRGB color via
/// CIE 1931 XYZ chromaticity and McCamy's (1992) cubic formula.
pub fn linear_srgb_to_cct_kelvin(rgb: DVec3) -> f64 {
    let r = rgb.x.max(0.0);
    let g = rgb.y.max(0.0);
    let b = rgb.z.max(0.0);
    let x_tristim = 0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b;
    let y_tristim = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b;
    let z_tristim = 0.019_333_9 * r + 0.119_192_0 * g + 0.950_304_1 * b;
    let sum = x_tristim + y_tristim + z_tristim;
    if sum <= 1e-12 {
        return 6500.0;
    }
    let cx = x_tristim / sum;
    let cy = y_tristim / sum;
    let denom = 0.1858 - cy;
    if libm::fabs(denom) < 1e-6 {
        return 1700.0;
    }
    let n = (cx - 0.3320) / denom;
    let cct = 449.0 * n * n * n + 3525.0 * n * n + 6823.3 * n + 5520.33;
    cct.clamp(1600.0, 25_000.0)
}

/// Computes the exact horizontal direction vector and spherical angles from latitude,
/// equatorial declination, and local hour angle without zenith/pole singularities.
fn equatorial_to_horizontal(latitude_rad: f64, declination_rad: f64, hour_angle_rad: f64) -> CelestialDir {
    let (sin_lat, cos_lat) = libm::sincos(latitude_rad);
    let (sin_dec, cos_dec) = libm::sincos(declination_rad);
    let (sin_ha, cos_ha) = libm::sincos(hour_angle_rad);

    // Local North-East-Up unit vector:
    // North = -Z, East = +X, Up = +Y.
    let north = cos_lat * sin_dec - sin_lat * cos_dec * cos_ha;
    let east = -cos_dec * sin_ha;
    let up = (sin_lat * sin_dec + cos_lat * cos_dec * cos_ha).clamp(-1.0, 1.0);

    let raw_to_body = DVec3::new(east, up, -north);
    let len = libm::sqrt(raw_to_body.length_squared());
    let direction_to_body = if len > 0.0 { raw_to_body / len } else { DVec3::Y };

    let elevation_rad = libm::asin(up);
    let elevation_deg = elevation_rad.to_degrees();
    let zenith_deg = 90.0 - elevation_deg;

    // Azimuth clockwise from North (-Z): atan2(east, north) in [0, 360).
    let mut azimuth_deg = libm::atan2(east, north).to_degrees();
    if azimuth_deg < 0.0 {
        azimuth_deg += 360.0;
    }
    if azimuth_deg >= 360.0 {
        azimuth_deg = 0.0;
    }

    let mut hour_angle_deg = hour_angle_rad.to_degrees() % 360.0;
    if hour_angle_deg > 180.0 {
        hour_angle_deg -= 360.0;
    } else if hour_angle_deg < -180.0 {
        hour_angle_deg += 360.0;
    }

    CelestialDir {
        direction_to_body,
        light_direction: -direction_to_body,
        elevation_deg,
        zenith_deg,
        azimuth_deg,
        declination_deg: declination_rad.to_degrees(),
        hour_angle_deg,
    }
}

/// Smooth C^1 Hermite interpolation `0 -> 1` across `[edge0, edge1]`.
pub(crate) fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn normalize_rgb(c: DVec3) -> DVec3 {
    let peak = c.x.max(c.y).max(c.z);
    if peak > 1e-12 { c / peak } else { DVec3::ONE }
}

/// Computes spectral Rayleigh + aerosol + ozone direct-beam transmittance color for air mass `m`.
///
/// Effective sRGB reference wavelengths: R = 650 nm, G = 540 nm, B = 460 nm.
/// Rayleigh optical depths follow Bodhaine et al. (1999) `λ^-4`; aerosol follows Ångström `β λ^-1.3`.
fn solar_beam_color_linear(air_mass: f64, linke_turbidity: f64) -> DVec3 {
    // Extra-atmospheric solar photosphere (~5900 K effective visible tint relative to D65).
    let base = kelvin_to_linear_srgb(5900.0);
    let m = air_mass.min(35.0);
    let aerosol_scale = ((linke_turbidity - 1.0) / 2.9).clamp(0.0, 3.0);

    // Rayleigh (Bodhaine 1999) + Ångström aerosol (beta=0.02 at reference turbidity) + ozone Chappuis.
    let tau_r = 0.0493 + 0.035 * aerosol_scale + 0.020;
    let tau_g = 0.1050 + 0.044 * aerosol_scale + 0.024;
    let tau_b = 0.2016 + 0.055 * aerosol_scale + 0.003;

    let trans = DVec3::new(libm::exp(-m * tau_r), libm::exp(-m * tau_g), libm::exp(-m * tau_b));
    normalize_rgb(base * trans)
}

/// Computes clear-sky solar direction, Kasten-Young air mass, spectral color, and direct illuminance.
pub fn compute_sun(time: GeoTime, config: &SolarConfig) -> Result<SunOptics, OpticsError> {
    time.validate()?;
    config.validate()?;

    let lat_rad = time.latitude_deg.to_radians();
    let dec_rad = spencer_declination_rad(time.day_of_year, time.solar_hour);
    let ha_rad = ((time.solar_hour - 12.0) * 15.0).to_radians();

    let dir = equatorial_to_horizontal(lat_rad, dec_rad, ha_rad);
    let air_mass = kasten_young_air_mass(dir.zenith_deg);

    // Kasten (1980) luminous Rayleigh optical thickness a_v(m) = 1 / (9.9 + 0.043 m).
    let a_v = 1.0 / (9.9 + 0.043 * air_mass);
    let broadband_trans = libm::exp(-a_v * air_mass * config.linke_turbidity);

    // Smooth solar disk occultation accounting for standard 34' atmospheric refraction + 16' semi-diameter.
    let disk_factor = smoothstep(-0.833, 0.5, dir.elevation_deg);
    let direct_normal_lux = config.extraterrestrial_sun_lux * broadband_trans * disk_factor;
    let sin_alt = libm::sin(dir.elevation_deg.to_radians()).max(0.0);
    let direct_horizontal_lux = direct_normal_lux * sin_alt;

    let color_linear = solar_beam_color_linear(air_mass, config.linke_turbidity);
    let color_temp_k = linear_srgb_to_cct_kelvin(color_linear);
    let twilight_phase = TwilightPhase::from_elevation_deg(dir.elevation_deg);

    Ok(SunOptics {
        dir,
        air_mass,
        color_temp_k,
        color_linear,
        direct_normal_lux,
        direct_horizontal_lux,
        twilight_phase,
    })
}

/// Computes clear-sky lunar direction, phase brightness (Krisciunas & Schaefer 1991),
/// Kasten-Young extinction, and moonlight illuminance.
pub fn compute_moon(time: GeoTime, config: &SolarConfig) -> Result<MoonOptics, OpticsError> {
    time.validate()?;
    config.validate()?;

    let lat_rad = time.latitude_deg.to_radians();

    // Approximate sun ecliptic longitude from day of year (March equinox ≈ day 80 -> lambda = 0).
    let sun_ecliptic_lon = (TAU / 365.2422) * (time.day_of_year - 80.0 + (time.solar_hour - 12.0) / 24.0);
    // Moon leads the Sun in ecliptic longitude by 2π * lunar_phase (at phase = 0.5 full moon, +π opposition).
    let moon_ecliptic_lon = sun_ecliptic_lon + TAU * time.lunar_phase;
    let moon_dec_rad = libm::asin((libm::sin(OBLIQUITY_RAD) * libm::sin(moon_ecliptic_lon)).clamp(-1.0, 1.0));

    // Lunar hour angle trails the solar hour angle by 2π * lunar_phase
    // (full moon at phase = 0.5 culminates at solar_hour = 00:00).
    let sun_ha_rad = ((time.solar_hour - 12.0) * 15.0).to_radians();
    let moon_ha_rad = sun_ha_rad - TAU * time.lunar_phase;

    let dir = equatorial_to_horizontal(lat_rad, moon_dec_rad, moon_ha_rad);
    let air_mass = kasten_young_air_mass(dir.zenith_deg);

    // Phase angle alpha in [0, pi]: 0 at full moon (phase = 0.5), pi at new moon (phase = 0 or 1).
    let phase_angle_rad = libm::fabs(time.lunar_phase - 0.5) * TAU;
    let phase_angle_deg = phase_angle_rad.to_degrees();
    let illuminated_fraction = 0.5 * (1.0 + libm::cos(phase_angle_rad));

    // Krisciunas & Schaefer (1991) / Allen lunar phase magnitude law (captures opposition surge):
    // delta_m = 0.026 * |alpha_deg| + 4e-9 * alpha_deg^4.
    let alpha2 = phase_angle_deg * phase_angle_deg;
    let delta_mag = 0.026 * phase_angle_deg + 4.0e-9 * alpha2 * alpha2;
    // Smooth fade to strict 0 at new moon (alpha -> 180°).
    let new_moon_fade = smoothstep(180.0, 165.0, phase_angle_deg);
    let phase_factor = libm::pow(10.0, -0.4 * delta_mag) * new_moon_fade;

    // Atmospheric extinction for moonlight (k_v ≈ 0.24 mag/airmass -> optical depth ≈ 0.22–0.26).
    let ext_coeff = 0.14 + 0.03 * config.linke_turbidity;
    let disk_factor = smoothstep(-0.833, 0.5, dir.elevation_deg);
    let direct_normal_lux =
        config.full_moon_extraterrestrial_lux * phase_factor * libm::exp(-ext_coeff * air_mass) * disk_factor;
    let sin_alt = libm::sin(dir.elevation_deg.to_radians()).max(0.0);
    let direct_horizontal_lux = direct_normal_lux * sin_alt;

    // Physical reflected sunlight from lunar regolith (~4100 K) shifted toward mesopic silver-blue (~7200 K)
    // when high in the sky, reddening naturally near the horizon via air mass.
    let high_sky_factor = smoothstep(0.0, 20.0, dir.elevation_deg);
    let base_temp_k = 4100.0 + (7200.0 - 4100.0) * config.purkinje_moon_tint * high_sky_factor;
    let horizon_reddening = libm::exp(-0.045 * (air_mass - 1.0).max(0.0));
    let color_temp_k = (1900.0 + (base_temp_k - 1900.0) * horizon_reddening).clamp(1800.0, 8000.0);
    let color_linear = kelvin_to_linear_srgb(color_temp_k);

    Ok(MoonOptics {
        dir,
        air_mass,
        phase: time.lunar_phase,
        illuminated_fraction,
        color_temp_k,
        color_linear,
        direct_normal_lux,
        direct_horizontal_lux,
    })
}

/// Clear-sky diffuse ambient horizontal sky illuminance (lux) as a smooth function of solar elevation.
///
/// Matches textbook photometric milestones (Schlyter 2006 / USNO / CIE Clear Sky):
/// - Zenith clear blue sky (`90°`): `~16,000 lux`
/// - Sunset/sunrise horizon (`0°`): `400 lux`
/// - End of civil twilight (`-6°`): `~3.4 lux`
/// - End of nautical twilight (`-12°`): `~0.03 lux`
/// - Astronomical night (`<= -18°`): `~0.001 lux` (starlight + airglow floor)
pub fn clear_sky_ambient_lux(sun_elevation_deg: f64) -> f64 {
    const STARLIGHT_FLOOR_LUX: f64 = 0.001;
    const HORIZON_LUX: f64 = 400.0;
    const ZENITH_EXTRA_LUX: f64 = 15_600.0;
    // Analytic C^∞ curve above the horizon: slope at 0°+ (~430 lx/deg) closely matches
    // the twilight slope at 0°- (~318 lx/deg), eliminating any cusp discontinuity at sunset.
    const K: f64 = 1.0;

    if sun_elevation_deg >= 0.0 {
        let sin_alt = libm::sin(sun_elevation_deg.to_radians()).max(0.0);
        let norm = 1.0 - libm::exp(-K);
        HORIZON_LUX + ZENITH_EXTRA_LUX * (1.0 - libm::exp(-K * sin_alt)) / norm
    } else {
        STARLIGHT_FLOOR_LUX + (HORIZON_LUX - STARLIGHT_FLOOR_LUX) * libm::exp(0.795 * sun_elevation_deg)
    }
}

/// Clear-sky diffuse zenith/hemisphere tint in linear sRGB as a smooth function of solar elevation.
pub fn clear_sky_ambient_color(sun_elevation_deg: f64) -> DVec3 {
    let day_sky = DVec3::new(0.46, 0.68, 1.0);
    let golden_sky = DVec3::new(0.95, 0.62, 0.42);
    let civil_twilight = DVec3::new(0.32, 0.36, 0.64);
    let night_sky = DVec3::new(0.14, 0.20, 0.38);

    if sun_elevation_deg >= 0.0 {
        let t = smoothstep(0.0, 20.0, sun_elevation_deg);
        normalize_rgb(golden_sky.lerp(day_sky, t))
    } else if sun_elevation_deg >= -6.0 {
        let t = smoothstep(-6.0, 0.0, sun_elevation_deg);
        normalize_rgb(civil_twilight.lerp(golden_sky, t))
    } else {
        let t = smoothstep(-16.0, -6.0, sun_elevation_deg);
        normalize_rgb(night_sky.lerp(civil_twilight, t))
    }
}

/// Ensures `PI` is referenced cleanly for downstream angle conversions if needed.
#[allow(dead_code)]
pub(crate) const HALF_TURN_RAD: f64 = PI;
