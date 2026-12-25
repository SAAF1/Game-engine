//! Koschmieder visibility extinction, altitude-stratified fog, Henyey-Greenstein anisotropy,
//! marine sea spray, and optional particulate smoke overlays.

use crate::error::{OpticsError, check_finite, check_positive, check_range, check_vec3_range, parse_ron};
use crate::solar::smoothstep;
use eng_env::{Surface, Weather};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Contrast threshold `ε` defining visibility `V` in Koschmieder's law `sigma_ext = ln(1 / ε) / V`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ContrastThreshold {
    #[default]
    Koschmieder2Percent,
    Wmo5Percent,
    Custom(f64),
}

impl ContrastThreshold {
    pub fn epsilon(self) -> f64 {
        match self {
            Self::Koschmieder2Percent => 0.02,
            Self::Wmo5Percent => 0.05,
            Self::Custom(eps) => eps,
        }
    }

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

/// Configuration for atmospheric fog, marine sea spray, and volumetric scattering.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FogConfig {
    #[serde(default)]
    pub contrast_threshold: ContrastThreshold,
    pub scale_height_m: f64,
    pub sea_spray_scale_height_m: f64,
    pub sea_spray_strength: f64,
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
    pub fn from_ron(text: &str) -> Result<Self, OpticsError> {
        let cfg: Self = parse_ron(text)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), OpticsError> {
        self.contrast_threshold.validate()?;
        check_range("fog.scale_height_m", self.scale_height_m, 1.0, 20_000.0)?;
        check_range("fog.sea_spray_scale_height_m", self.sea_spray_scale_height_m, 1.0, 500.0)?;
        check_range("fog.sea_spray_strength", self.sea_spray_strength, 0.0, 5.0)?;
        check_range("fog.single_scattering_albedo", self.single_scattering_albedo, 0.1, 1.0)
    }
}

/// Optional additive smoke / particulate aerosol extinction layer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmogOverlay {
    pub extinction_per_m: f64,
    pub single_scattering_albedo: f64,
    pub anisotropy_g: f64,
    pub base_y_m: f64,
    pub scale_height_m: f64,
    pub tint_linear: DVec3,
}

impl SmogOverlay {
    /// Dense soot/particulate smoke preset with realistic absorption.
    pub fn dense_smoke(extinction_per_m: f64, base_y_m: f64) -> Self {
        Self {
            extinction_per_m,
            single_scattering_albedo: 0.58,
            anisotropy_g: 0.55,
            base_y_m,
            scale_height_m: 35.0,
            tint_linear: DVec3::new(0.62, 0.59, 0.54),
        }
    }

    pub fn validate(&self) -> Result<(), OpticsError> {
        check_range("smog.extinction_per_m", self.extinction_per_m, 0.0, 2.0)?;
        check_range("smog.single_scattering_albedo", self.single_scattering_albedo, 0.05, 1.0)?;
        check_range("smog.anisotropy_g", self.anisotropy_g, -0.2, 0.9)?;
        check_finite("smog.base_y_m", self.base_y_m)?;
        check_range("smog.scale_height_m", self.scale_height_m, 1.0, 10_000.0)?;
        check_vec3_range("smog.tint_linear", self.tint_linear, 0.0, 1.0)
    }
}

/// Physical atmospheric extinction and height-stratified fog profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogOptics {
    pub extinction_per_m: f64,
    pub weather_extinction_per_m: f64,
    pub sea_spray_extinction_per_m: f64,
    pub smog_extinction_per_m: f64,
    pub scattering_per_m: f64,
    pub absorption_per_m: f64,
    pub single_scattering_albedo: f64,
    pub effective_visibility_m: f64,
    pub contrast_threshold: f64,
    pub base_y_m: f64,
    pub scale_height_m: f64,
    pub sea_spray_scale_height_m: f64,
    pub smog_base_y_m: f64,
    pub smog_scale_height_m: f64,
    pub inscatter_color_linear: DVec3,
}

impl FogOptics {
    fn layers(&self) -> [(f64, f64, f64); 3] {
        [
            (self.weather_extinction_per_m, self.base_y_m, self.scale_height_m),
            (self.sea_spray_extinction_per_m, self.base_y_m, self.sea_spray_scale_height_m),
            (self.smog_extinction_per_m, self.smog_base_y_m, self.smog_scale_height_m),
        ]
    }

    pub fn extinction_at_y(&self, y_m: f64) -> f64 {
        if !y_m.is_finite() {
            return 0.0;
        }
        self.layers().into_iter().map(|(s0, by, sh)| s0 * exp_height_factor(y_m, by, sh)).sum()
    }

    pub fn optical_depth_between(&self, p0: DVec3, p1: DVec3) -> f64 {
        if !p0.is_finite() || !p1.is_finite() {
            return 0.0;
        }
        let d = p1 - p0;
        let max_c = d.abs().max_element();
        if !max_c.is_finite() || max_c == 0.0 {
            return 0.0;
        }
        let dist = max_c * libm::sqrt((d / max_c).length_squared());
        self.layers().into_iter().map(|(s0, by, sh)| integrate_exp_layer(s0, by, sh, p0.y, p1.y, dist)).sum()
    }

    pub fn transmittance_between(&self, p0: DVec3, p1: DVec3) -> f64 {
        let tau = self.optical_depth_between(p0, p1);
        if tau.is_nan() { 1.0 } else { libm::exp(-tau.max(0.0)).clamp(0.0, 1.0) }
    }
}

/// Renderer-agnostic volumetric fog and scattering parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VolumetricParams {
    pub anisotropy_g: f64,
    pub density_factor: f64,
    pub ambient_intensity: f64,
    pub ambient_color_linear: DVec3,
    pub step_count_hint: u32,
    pub jitter: f64,
    pub god_ray_strength: f64,
}

/// Exact Koschmieder law: `sigma_ext = ln(1 / ε) / visibility_m` (`1/m`).
pub fn koschmieder_extinction(visibility_m: f64, threshold: ContrastThreshold) -> Result<f64, OpticsError> {
    check_positive("visibility_m", visibility_m)?;
    threshold.validate()?;
    Ok(libm::log(1.0 / threshold.epsilon()) / visibility_m)
}

/// Henyey-Greenstein (1941) scattering phase function `P_HG(cos_theta, g)` (`sr^-1`).
pub fn henyey_greenstein_phase(cos_theta: f64, g: f64) -> Result<f64, OpticsError> {
    check_range("cos_theta", cos_theta, -1.0, 1.0)?;
    check_range("anisotropy_g", g, -0.999, 0.999)?;
    let denom = (1.0 + g * g - 2.0 * g * cos_theta).max(1e-12);
    Ok((1.0 - g * g) / (4.0 * PI * denom * libm::sqrt(denom)))
}

/// Evaluates [`FogOptics`] and [`VolumetricParams`] from live `eng-env` weather and optional smoke.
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
    check_vec3_range("ambient_sky_color", ambient_sky_color, 0.0, f64::MAX)?;
    check_vec3_range("sun_color_linear", sun_color_linear, 0.0, f64::MAX)?;
    if let Some(s) = smog {
        s.validate()?;
    }

    let weather_ext = koschmieder_extinction(weather.visibility_m, config.contrast_threshold)?;
    let sea_spray_ext = match surface {
        Surface::Sea if wind_speed_10m > 7.0 && config.sea_spray_strength > 0.0 => {
            config.sea_spray_strength * 1.1e-6 * libm::pow(wind_speed_10m - 7.0, 2.7)
        }
        _ => 0.0,
    };

    let scale_height_m = (config.scale_height_m * (1.0 - 0.55 * smoothstep(5_000.0, 300.0, weather.visibility_m)))
        .max(config.scale_height_m.min(15.0));
    let rain_f = smoothstep(0.0, 12.0, weather.rain_mm_h);
    let thick_f = smoothstep(2_500.0, 150.0, weather.visibility_m);
    let overcast_iso = weather.cloud_cover * (0.45 + 0.55 * thick_f) * (1.0 - 0.45 * rain_f);
    let g_w = (0.74 + 0.06 * weather.humidity + 0.07 * rain_f + 0.06 * smoothstep(0.0, 0.002, sea_spray_ext)
        - 0.34 * overcast_iso)
        .clamp(0.40, 0.85);

    let (smog_ext, smog_alb, smog_g, smog_by, smog_sh, smog_tint) =
        smog.map_or((0.0, 1.0, g_w, base_y_m, config.scale_height_m, DVec3::ONE), |s| {
            (
                s.extinction_per_m,
                s.single_scattering_albedo,
                s.anisotropy_g,
                s.base_y_m,
                s.scale_height_m,
                s.tint_linear,
            )
        });
    let smog_base = smog_ext * exp_height_factor(base_y_m, smog_by, smog_sh);
    let clean_ext = weather_ext + sea_spray_ext;
    let total_ext = clean_ext + smog_base;
    let (clean_scat, smog_scat) = (clean_ext * config.single_scattering_albedo, smog_base * smog_alb);
    let total_scat = clean_scat + smog_scat;
    let (g_lo, g_hi) = if smog.is_some() { (-0.2, 0.9) } else { (0.40, 0.85) };
    let eff_g =
        if total_scat > 1e-15 { ((clean_scat * g_w + smog_scat * smog_g) / total_scat).clamp(g_lo, g_hi) } else { g_w };
    let eps = config.contrast_threshold.epsilon();
    let eff_vis = if total_ext > 1e-15 { libm::log(1.0 / eps) / total_ext } else { 1.0e9 };

    let warm = smoothstep(35.0, 4.0, sun_elevation_deg)
        * smoothstep(-2.0, 8.0, sun_elevation_deg)
        * (1.0 - 0.75 * weather.cloud_cover);
    let clean_col = ambient_sky_color.lerp(sun_color_linear, 0.25 + 0.45 * warm);
    let inscatter_color_linear =
        clean_col.lerp(smog_tint * clean_col, if total_scat > 1e-15 { smog_scat / total_scat } else { 0.0 });

    let fog = FogOptics {
        extinction_per_m: total_ext,
        weather_extinction_per_m: weather_ext,
        sea_spray_extinction_per_m: sea_spray_ext,
        smog_extinction_per_m: smog_ext,
        scattering_per_m: total_scat,
        absorption_per_m: (total_ext - total_scat).max(0.0),
        single_scattering_albedo: if total_ext > 1e-15 { (total_scat / total_ext).clamp(0.0, 1.0) } else { 1.0 },
        effective_visibility_m: eff_vis,
        contrast_threshold: eps,
        base_y_m,
        scale_height_m,
        sea_spray_scale_height_m: config.sea_spray_scale_height_m,
        smog_base_y_m: smog_by,
        smog_scale_height_m: smog_sh,
        inscatter_color_linear,
    };

    let god_ray_strength = (smoothstep(0.0, 5.0, sun_elevation_deg)
        * smoothstep(42.0, 12.0, sun_elevation_deg)
        * (1.0 - smoothstep(0.65, 0.98, weather.cloud_cover))
        * smoothstep(45_000.0, 3_000.0, eff_vis).max(0.25)
        * smoothstep(0.45, 0.78, eff_g))
    .clamp(0.0, 1.0);

    let volumetric = VolumetricParams {
        anisotropy_g: eff_g,
        density_factor: fog.extinction_at_y(observer_y_m),
        ambient_intensity: (0.08 + 0.22 * weather.cloud_cover + 0.15 * thick_f).clamp(0.05, 0.5),
        ambient_color_linear: inscatter_color_linear,
        step_count_hint: if eff_vis < 2_000.0 || god_ray_strength > 0.35 || smog_base > 1e-4 { 64 } else { 32 },
        jitter: 1.0,
        god_ray_strength,
    };
    Ok((fog, volumetric))
}

fn exp_height_factor(y_m: f64, base_y_m: f64, scale_height_m: f64) -> f64 {
    libm::exp(-(y_m - base_y_m).max(0.0) / scale_height_m)
}

fn integrate_exp_layer(sigma0: f64, base_y: f64, scale_h: f64, y0: f64, y1: f64, dist: f64) -> f64 {
    if sigma0 <= 0.0 || dist <= 0.0 || !dist.is_finite() {
        return 0.0;
    }
    let (ya, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
    if yb <= base_y {
        return sigma0 * dist;
    }
    let (ha, dh, d_below, d_above) = if ya >= base_y {
        (ya - base_y, yb - ya, 0.0, dist)
    } else {
        let fb = (base_y - ya) / (yb - ya);
        (0.0, yb - base_y, dist * fb, dist * (1.0 - fb))
    };
    let base_f = libm::exp(-ha / scale_h);
    let u = dh / scale_h;
    let avg = if base_f == 0.0 { 0.0 } else { base_f * if u > 1e-12 { -libm::expm1(-u) / u } else { 1.0 - 0.5 * u } };
    sigma0 * d_below + sigma0 * d_above * avg
}
