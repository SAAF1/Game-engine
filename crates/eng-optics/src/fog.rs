//! Koschmieder visibility extinction, altitude-stratified sea/valley fog,
//! Henyey-Greenstein volumetric scattering anisotropy, and optional battle-smog overlays.
//!
//! # Published References
//! - H. Koschmieder (1924), *Theorie der horizontalen Sichtweite*, Beiträge zur Physik der freien Atmosphäre 12: 33–53.
//! - World Meteorological Organization (WMO-No. 8), *Guide to Meteorological Instruments and Methods of Observation*
//!   (Meteorological Optical Range at 5% contrast threshold).
//! - L. G. Henyey & J. L. Greenstein (1941), *Diffuse radiation in the Galaxy*, Astrophysical Journal 93: 70–83.
//! - E. C. Monahan, D. E. Spiel & K. L. Davidson (1986), *A model of marine aerosol generation via whitecaps and wave
//!   disruption*, Oceanic Whitecaps, Reidel, pp. 167–174.

use crate::error::{OpticsError, check_finite, check_positive, check_range, check_rgb_unit};
use crate::solar::smoothstep;
use eng_env::{Surface, Weather};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Contrast threshold `ε` defining meteorological visibility `V` in Koschmieder's law
/// `exp(-sigma_ext * V) = ε`, i.e. `sigma_ext = ln(1 / ε) / V`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ContrastThreshold {
    /// Classical Koschmieder (1924) 2% contrast threshold (`ln(50) ≈ 3.912023`).
    /// Matches `eng-env::air::visibility` (`3.912 / extinction`).
    #[default]
    Koschmieder2Percent,
    /// WMO Meteorological Optical Range (MOR) 5% contrast threshold (`ln(20) ≈ 2.995732`).
    Wmo5Percent,
    /// Custom contrast threshold in `(0.0, 1.0)`.
    Custom(f64),
}

impl ContrastThreshold {
    /// Returns the numeric contrast threshold `ε ∈ (0, 1)`.
    pub fn epsilon(self) -> f64 {
        match self {
            Self::Koschmieder2Percent => 0.02,
            Self::Wmo5Percent => 0.05,
            Self::Custom(eps) => eps,
        }
    }

    /// Validates that `ε` is finite and strictly inside `(0.0, 1.0)`.
    pub fn validate(self) -> Result<(), OpticsError> {
        let eps = self.epsilon();
        check_finite("fog.contrast_threshold", eps)?;
        if eps > 0.0 && eps < 1.0 {
            Ok(())
        } else {
            Err(OpticsError::OutOfRange { field: "fog.contrast_threshold", value: eps, min: 1e-6, max: 0.999_999 })
        }
    }
}

/// Configuration for atmospheric fog, sea spray, and volumetric scattering.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FogConfig {
    /// Koschmieder contrast threshold (defaults to 2%, matching `eng-env`).
    #[serde(default)]
    pub contrast_threshold: ContrastThreshold,
    /// Exponential vertical scale height `H` (metres) for valley/advection fog above `base_y`.
    pub scale_height_m: f64,
    /// Vertical scale height (metres) for wind-whipped marine sea spray over [`Surface::Sea`].
    pub sea_spray_scale_height_m: f64,
    /// Scalar multiplier for marine sea-spray extinction over [`Surface::Sea`] (`1.0` = nominal).
    pub sea_spray_strength: f64,
    /// Single-scattering albedo of clean water/haze droplets `[0.5, 1.0]` (typical cloud/fog `~0.96–0.99`).
    pub single_scattering_albedo: f64,
}

impl Default for FogConfig {
    fn default() -> Self {
        Self {
            contrast_threshold: ContrastThreshold::Koschmieder2Percent,
            scale_height_m: 120.0,
            sea_spray_scale_height_m: 18.0,
            sea_spray_strength: 1.0,
            single_scattering_albedo: 0.96,
        }
    }
}

impl FogConfig {
    /// Parses and validates a [`FogConfig`] from RON text.
    pub fn from_ron(text: &str) -> Result<Self, OpticsError> {
        let cfg: Self = ron::from_str(text).map_err(|e| OpticsError::ParseRon(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Validates all fields against physical bounds.
    pub fn validate(&self) -> Result<(), OpticsError> {
        self.contrast_threshold.validate()?;
        check_range("fog.scale_height_m", self.scale_height_m, 1.0, 20_000.0)?;
        check_range("fog.sea_spray_scale_height_m", self.sea_spray_scale_height_m, 1.0, 500.0)?;
        check_range("fog.sea_spray_strength", self.sea_spray_strength, 0.0, 5.0)?;
        check_range("fog.single_scattering_albedo", self.single_scattering_albedo, 0.1, 1.0)?;
        Ok(())
    }
}

/// Optional additive battle-smoke / black-powder / industrial smog extinction layer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmogOverlay {
    /// Additional base optical extinction `sigma_ext` at `base_y_m`, `1/m` (`0.0` = none).
    pub extinction_per_m: f64,
    /// Single-scattering albedo of smoke/soot particles `[0.05, 1.0]` (`~0.50` dark battle smoke, `~0.85` pale gunsmoke).
    pub single_scattering_albedo: f64,
    /// Henyey-Greenstein asymmetry parameter `g ∈ [-0.2, 0.9]` of the smoke aerosol.
    pub anisotropy_g: f64,
    /// Base altitude `y` where smog density peaks, metres.
    pub base_y_m: f64,
    /// Exponential vertical scale height of the smog layer, metres.
    pub scale_height_m: f64,
    /// Linear sRGB scattering tint of the smoke (`[0, 1]` per channel).
    pub tint_linear: DVec3,
}

impl SmogOverlay {
    /// Black-powder / cannonade battle smog preset with realistic soot absorption.
    pub fn battle_smoke(extinction_per_m: f64, base_y_m: f64) -> Self {
        Self {
            extinction_per_m,
            single_scattering_albedo: 0.58,
            anisotropy_g: 0.55,
            base_y_m,
            scale_height_m: 35.0,
            tint_linear: DVec3::new(0.62, 0.59, 0.54),
        }
    }

    /// Validates all smog parameters.
    pub fn validate(&self) -> Result<(), OpticsError> {
        check_range("smog.extinction_per_m", self.extinction_per_m, 0.0, 2.0)?;
        check_range("smog.single_scattering_albedo", self.single_scattering_albedo, 0.05, 1.0)?;
        check_range("smog.anisotropy_g", self.anisotropy_g, -0.2, 0.9)?;
        check_finite("smog.base_y_m", self.base_y_m)?;
        check_range("smog.scale_height_m", self.scale_height_m, 1.0, 10_000.0)?;
        check_rgb_unit("smog.tint_linear", self.tint_linear)?;
        Ok(())
    }
}

/// Physical atmospheric extinction and height-stratified fog profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogOptics {
    /// Total extinction coefficient `sigma_ext` at `base_y_m` (weather + sea spray + smog), `1/m`.
    pub extinction_per_m: f64,
    /// Pure weather (haze/fog/rain) extinction from Koschmieder's law at `base_y_m`, `1/m`.
    pub weather_extinction_per_m: f64,
    /// Wind-whipped marine sea-spray extinction at `base_y_m`, `1/m` (`0.0` over land).
    pub sea_spray_extinction_per_m: f64,
    /// Optional battle-smog extinction at `base_y_m`, `1/m`.
    pub smog_extinction_per_m: f64,
    /// Total scattering coefficient `sigma_s = sigma_ext * single_scattering_albedo`, `1/m`.
    pub scattering_per_m: f64,
    /// Total absorption coefficient `sigma_a = sigma_ext * (1 - single_scattering_albedo)`, `1/m`.
    pub absorption_per_m: f64,
    /// Effective single-scattering albedo `ω ∈ [0, 1]`.
    pub single_scattering_albedo: f64,
    /// Effective meteorological visibility at `base_y_m` (`ln(1 / ε) / extinction_per_m`), metres.
    pub effective_visibility_m: f64,
    /// Koschmieder contrast threshold `ε` used to compute extinction (`0.02` or `0.05`).
    pub contrast_threshold: f64,
    /// Base altitude `y` (sea level or local ground), metres.
    pub base_y_m: f64,
    /// Exponential vertical scale height of the weather fog layer, metres.
    pub scale_height_m: f64,
    /// Exponential vertical scale height of the marine sea-spray layer, metres.
    pub sea_spray_scale_height_m: f64,
    /// Base altitude of the optional smog layer, metres.
    pub smog_base_y_m: f64,
    /// Exponential vertical scale height of the optional smog layer, metres.
    pub smog_scale_height_m: f64,
    /// Linear sRGB in-scattering color tint (sun/sky/smog weighted).
    pub inscatter_color_linear: DVec3,
}

impl FogOptics {
    /// Evaluates the stratified total extinction coefficient `sigma_ext(y)` (`1/m`) at world altitude `y_m`.
    pub fn extinction_at_y(&self, y_m: f64) -> f64 {
        let w = self.weather_extinction_per_m * exp_height_factor(y_m, self.base_y_m, self.scale_height_m);
        let s = self.sea_spray_extinction_per_m * exp_height_factor(y_m, self.base_y_m, self.sea_spray_scale_height_m);
        let m = self.smog_extinction_per_m * exp_height_factor(y_m, self.smog_base_y_m, self.smog_scale_height_m);
        w + s + m
    }

    /// Computes exact analytical integrated optical depth `τ = ∫ sigma_ext(y(s)) ds` along the segment `p0 -> p1`.
    pub fn optical_depth_between(&self, p0: DVec3, p1: DVec3) -> f64 {
        let dist = libm::sqrt((p1 - p0).length_squared());
        if dist <= 0.0 {
            return 0.0;
        }
        let w =
            integrate_exp_layer(self.weather_extinction_per_m, self.base_y_m, self.scale_height_m, p0.y, p1.y, dist);
        let s = integrate_exp_layer(
            self.sea_spray_extinction_per_m,
            self.base_y_m,
            self.sea_spray_scale_height_m,
            p0.y,
            p1.y,
            dist,
        );
        let m = integrate_exp_layer(
            self.smog_extinction_per_m,
            self.smog_base_y_m,
            self.smog_scale_height_m,
            p0.y,
            p1.y,
            dist,
        );
        w + s + m
    }

    /// Computes exact Beer-Lambert atmospheric transmittance `T = exp(-τ)` between `p0` and `p1`.
    pub fn transmittance_between(&self, p0: DVec3, p1: DVec3) -> f64 {
        libm::exp(-self.optical_depth_between(p0, p1))
    }
}

/// Renderer-agnostic volumetric fog and god-ray parameters ready for `VolumetricFog` / `FogVolume`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VolumetricParams {
    /// Henyey-Greenstein forward-scattering asymmetry `g ∈ [0.40, 0.85]`.
    /// High `g` (`~0.75–0.85`) yields crisp golden-hour god rays and rain/spray halos;
    /// lower `g` (`~0.40–0.52`) yields soft isotropic overcast fog.
    pub anisotropy_g: f64,
    /// Volumetric density factor at the observer altitude (`sigma_ext(observer_y)`), `1/m`.
    pub density_factor: f64,
    /// Volumetric ambient fill intensity (linear scale).
    pub ambient_intensity: f64,
    /// Volumetric ambient color in linear sRGB.
    pub ambient_color_linear: DVec3,
    /// Recommended raymarch step count hint (`32` for light haze, `64` for dense fog / god rays).
    pub step_count_hint: u32,
    /// Temporal jitter weight `[0.0, 1.0]`.
    pub jitter: f64,
    /// Normalized diagnostic god-ray prominence `[0.0, 1.0]` (peaks during low-sun partial-cloud golden hour).
    pub god_ray_strength: f64,
}

/// Exact Koschmieder law: converts visibility `visibility_m` (metres) into optical extinction
/// coefficient `sigma_ext = ln(1 / ε) / visibility_m` (`1/m`).
pub fn koschmieder_extinction(visibility_m: f64, threshold: ContrastThreshold) -> Result<f64, OpticsError> {
    check_positive("visibility_m", visibility_m)?;
    threshold.validate()?;
    Ok(libm::log(1.0 / threshold.epsilon()) / visibility_m)
}

/// Henyey-Greenstein (1941) scattering phase function `P_HG(cos_theta, g)` (`sr^-1`).
///
/// Integrates to `1.0` over the unit sphere (`4π` steradians) for any `g ∈ (-1, 1)`.
pub fn henyey_greenstein_phase(cos_theta: f64, g: f64) -> Result<f64, OpticsError> {
    check_range("cos_theta", cos_theta, -1.0, 1.0)?;
    check_range("anisotropy_g", g, -0.999, 0.999)?;
    let g2 = g * g;
    let denom = (1.0 + g2 - 2.0 * g * cos_theta).max(1e-12);
    Ok((1.0 - g2) / (4.0 * PI * denom * libm::sqrt(denom)))
}

/// Evaluates [`FogOptics`] and [`VolumetricParams`] from live `eng-env` weather, surface type,
/// wind speed, observer altitude, solar state, and optional battle-smog overlay.
#[allow(clippy::too_many_arguments)]
pub fn compute_fog(
    weather: &Weather,
    surface: Surface,
    wind_speed_10m: f64,
    observer_y_m: f64,
    base_y_m: f64,
    sun_elevation_deg: f64,
    ambient_sky_color: DVec3,
    sun_color_linear: DVec3,
    config: &FogConfig,
    smog: Option<&SmogOverlay>,
) -> Result<(FogOptics, VolumetricParams), OpticsError> {
    config.validate()?;
    check_positive("weather.visibility_m", weather.visibility_m)?;
    check_range("weather.cloud_cover", weather.cloud_cover, 0.0, 1.0)?;
    check_range("weather.rain_mm_h", weather.rain_mm_h, 0.0, 500.0)?;
    check_range("weather.humidity", weather.humidity, 0.0, 1.0)?;
    check_range("wind_speed_10m", wind_speed_10m, 0.0, 200.0)?;
    check_finite("observer_y_m", observer_y_m)?;
    check_finite("base_y_m", base_y_m)?;
    check_range("sun_elevation_deg", sun_elevation_deg, -90.0, 90.0)?;
    if let Some(s) = smog {
        s.validate()?;
    }

    let weather_ext = koschmieder_extinction(weather.visibility_m, config.contrast_threshold)?;

    // Wind-driven marine sea spray above Beaufort 4 (~7 m/s) over Surface::Sea (Monahan 1986 scaling).
    let sea_spray_ext = match surface {
        Surface::Sea => {
            let excess = (wind_speed_10m - 7.0).max(0.0);
            if excess > 0.0 && config.sea_spray_strength > 0.0 {
                // At 20 m/s gale -> ~0.0011 /m (~3.5 km spray visibility near water); at 30 m/s storm -> ~0.0045 /m (~870 m).
                config.sea_spray_strength * 1.1e-6 * libm::pow(excess, 2.7)
            } else {
                0.0
            }
        }
        Surface::Land { .. } => 0.0,
    };

    // Dynamic fog scale height: dense radiation/advection fog hugs the valley/sea closer than clear air haze.
    let fog_hug = smoothstep(5_000.0, 300.0, weather.visibility_m);
    let scale_height_m = (config.scale_height_m * (1.0 - 0.55 * fog_hug)).max(15.0);

    // Compute weather/spray Henyey-Greenstein anisotropy g in [0.40, 0.85]:
    // - Clear/hazy directional sunlight & Mie maritime droplets give strong forward scattering (~0.74-0.84)
    // - Rain & heavy sea spray sustain strong forward Mie peak (~0.75-0.85)
    // - Multiple scattering in thick overcast fog isotropizes effective phase function down toward ~0.42
    let rain_factor = smoothstep(0.0, 12.0, weather.rain_mm_h);
    let spray_factor = smoothstep(0.0, 0.002, sea_spray_ext);
    let thick_fog_factor = smoothstep(2_500.0, 150.0, weather.visibility_m);
    let overcast_iso = weather.cloud_cover * (0.45 + 0.55 * thick_fog_factor) * (1.0 - 0.45 * rain_factor);

    let g_base = 0.74 + 0.06 * weather.humidity + 0.07 * rain_factor + 0.06 * spray_factor - 0.34 * overcast_iso;
    let g_weather = g_base.clamp(0.40, 0.85);

    let (smog_ext, smog_albedo, smog_g, smog_base_y, smog_scale_h, smog_tint) = match smog {
        Some(s) => (
            s.extinction_per_m,
            s.single_scattering_albedo,
            s.anisotropy_g,
            s.base_y_m,
            s.scale_height_m,
            s.tint_linear,
        ),
        None => (0.0, 1.0, g_weather, base_y_m, config.scale_height_m, DVec3::ONE),
    };

    let clean_ext = weather_ext + sea_spray_ext;
    let total_ext = clean_ext + smog_ext;

    let clean_scat = clean_ext * config.single_scattering_albedo;
    let smog_scat = smog_ext * smog_albedo;
    let total_scat = clean_scat + smog_scat;
    let eff_albedo = if total_ext > 1e-15 { (total_scat / total_ext).clamp(0.0, 1.0) } else { 1.0 };
    let total_abs = total_ext - total_scat;

    let eff_g = if total_scat > 1e-15 {
        ((clean_scat * g_weather + smog_scat * smog_g) / total_scat).clamp(0.40, 0.85)
    } else {
        g_weather
    };

    let eps = config.contrast_threshold.epsilon();
    let effective_visibility_m = if total_ext > 1e-15 { libm::log(1.0 / eps) / total_ext } else { 1.0e9 };

    // Blend in-scatter color between ambient sky, warm directional sunlight (stronger at low sun), and smog tint.
    let sun_above = smoothstep(-2.0, 8.0, sun_elevation_deg);
    let low_sun_warmth = smoothstep(35.0, 4.0, sun_elevation_deg) * sun_above * (1.0 - 0.75 * weather.cloud_cover);
    let clean_inscatter = ambient_sky_color.lerp(sun_color_linear, 0.25 + 0.45 * low_sun_warmth);
    let smog_weight = if total_scat > 1e-15 { smog_scat / total_scat } else { 0.0 };
    let inscatter_color_linear = clean_inscatter.lerp(smog_tint * clean_inscatter, smog_weight);

    let fog = FogOptics {
        extinction_per_m: total_ext,
        weather_extinction_per_m: weather_ext,
        sea_spray_extinction_per_m: sea_spray_ext,
        smog_extinction_per_m: smog_ext,
        scattering_per_m: total_scat,
        absorption_per_m: total_abs,
        single_scattering_albedo: eff_albedo,
        effective_visibility_m,
        contrast_threshold: eps,
        base_y_m,
        scale_height_m,
        sea_spray_scale_height_m: config.sea_spray_scale_height_m,
        smog_base_y_m: smog_base_y,
        smog_scale_height_m: smog_scale_h,
        inscatter_color_linear,
    };

    let density_at_observer = fog.extinction_at_y(observer_y_m);

    // God-ray strength peaks when sun is low-to-mid (2°–28°), air has noticeable aerosols/mist,
    // cloud cover is not solid stratus, and forward anisotropy g is high.
    let elev_band = smoothstep(0.0, 5.0, sun_elevation_deg) * smoothstep(42.0, 12.0, sun_elevation_deg);
    let cloud_breaks = 1.0 - smoothstep(0.65, 0.98, weather.cloud_cover);
    let haze_presence = smoothstep(45_000.0, 3_000.0, effective_visibility_m).max(0.25);
    let forward_bias = smoothstep(0.45, 0.78, eff_g);
    let god_ray_strength = (elev_band * cloud_breaks * haze_presence * forward_bias).clamp(0.0, 1.0);

    let step_count_hint =
        if effective_visibility_m < 2_000.0 || god_ray_strength > 0.35 || smog_ext > 1e-4 { 64 } else { 32 };

    let volumetric = VolumetricParams {
        anisotropy_g: eff_g,
        density_factor: density_at_observer,
        ambient_intensity: (0.08 + 0.22 * weather.cloud_cover + 0.15 * thick_fog_factor).clamp(0.05, 0.5),
        ambient_color_linear: inscatter_color_linear,
        step_count_hint,
        jitter: 1.0,
        god_ray_strength,
    };

    Ok((fog, volumetric))
}

fn exp_height_factor(y_m: f64, base_y_m: f64, scale_height_m: f64) -> f64 {
    let h = (y_m - base_y_m).max(0.0);
    libm::exp(-h / scale_height_m)
}

/// Exact integral of `sigma0 * exp(-max(0, y(s) - base_y) / scale_h)` over `s ∈ [0, dist]`.
fn integrate_exp_layer(sigma0: f64, base_y: f64, scale_h: f64, y0: f64, y1: f64, dist: f64) -> f64 {
    if sigma0 <= 0.0 || dist <= 0.0 {
        return 0.0;
    }
    let dy = y1 - y0;
    if libm::fabs(dy) < 1e-7 {
        let h_mid = (0.5 * (y0 + y1) - base_y).max(0.0);
        return sigma0 * dist * libm::exp(-h_mid / scale_h);
    }

    // Order endpoints so low <= high along y (integral is symmetric along the segment).
    let (ya, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
    let span = yb - ya;

    if yb <= base_y {
        // Entire ray lies at or below base_y: constant density sigma0.
        sigma0 * dist
    } else if ya >= base_y {
        // Entire ray lies above base_y: exact exponential integral.
        let ha = ya - base_y;
        let hb = yb - base_y;
        sigma0 * dist * (scale_h / span) * (libm::exp(-ha / scale_h) - libm::exp(-hb / scale_h))
    } else {
        // Ray crosses base_y: split into constant sub-segment [ya, base_y] and exponential [base_y, yb].
        let frac_below = (base_y - ya) / span;
        let dist_below = dist * frac_below;
        let dist_above = dist - dist_below;
        let hb = yb - base_y;
        let tau_below = sigma0 * dist_below;
        let tau_above = sigma0 * dist_above * (scale_h / hb) * (1.0 - libm::exp(-hb / scale_h));
        tau_below + tau_above
    }
}
