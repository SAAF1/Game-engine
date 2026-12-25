//! Unified renderer-agnostic [`FrameOptics`] synthesizer, RON-serializable [`OpticsConfig`],
//! ISO 2720 auto-exposure (`EV100`), and stateful [`OpticsSession`].

use crate::error::{OpticsError, check_finite, check_range, check_vec3_finite, check_vec3_range, parse_ron};
use crate::fog::{FogConfig, FogOptics, SmogOverlay, VolumetricParams, compute_fog};
use crate::lightning::{LightningField, LightningState, StormSpec};
use crate::solar::{
    GeoTime, SolarConfig, TwilightPhase, clear_sky_ambient_color, clear_sky_ambient_lux, compute_moon, compute_sun,
    normalize_rgb, smoothstep,
};
use crate::wetness::{SurfaceWetnessSpec, SurfaceWetnessState, WetMaterialResponse, sea_spray_wetting_mm_h};
use eng_env::{Moment, Surface, Weather};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// ISO 2720 camera auto-exposure configuration.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExposureConfig {
    pub calibration_k: f64,
    pub reference_albedo: f64,
    pub min_ev100: f64,
    pub max_ev100: f64,
    pub compensation_ev: f64,
}

impl Default for ExposureConfig {
    fn default() -> Self {
        Self { calibration_k: 12.5, reference_albedo: 0.12, min_ev100: -2.0, max_ev100: 15.5, compensation_ev: 0.0 }
    }
}

impl ExposureConfig {
    pub fn validate(&self) -> Result<(), OpticsError> {
        check_range("exposure.calibration_k", self.calibration_k, 8.0, 20.0)?;
        check_range("exposure.reference_albedo", self.reference_albedo, 0.02, 0.50)?;
        check_range("exposure.min_ev100", self.min_ev100, -10.0, 10.0)?;
        check_range("exposure.max_ev100", self.max_ev100, 0.0, 22.0)?;
        if self.max_ev100 <= self.min_ev100 {
            return Err(OpticsError::InvalidConfig(format!(
                "exposure.max_ev100 ({}) must be > exposure.min_ev100 ({})",
                self.max_ev100, self.min_ev100
            )));
        }
        check_range("exposure.compensation_ev", self.compensation_ev, -6.0, 6.0)
    }
}

/// Top-level RON-serializable configuration unifying solar, fog, lightning, exposure, and wetness.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpticsConfig {
    #[serde(default)]
    pub solar: SolarConfig,
    #[serde(default)]
    pub fog: FogConfig,
    #[serde(default)]
    pub storm: StormSpec,
    #[serde(default)]
    pub exposure: ExposureConfig,
    #[serde(default)]
    pub reference_wetness: SurfaceWetnessSpec,
}

impl OpticsConfig {
    pub fn from_ron(text: &str) -> Result<Self, OpticsError> {
        let cfg: Self = parse_ron(text)?;
        cfg.validate()?;
        Ok(cfg)
    }
    pub fn to_ron(&self) -> Result<String, OpticsError> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| OpticsError::InvalidConfig(e.to_string()))
    }
    pub fn validate(&self) -> Result<(), OpticsError> {
        self.solar.validate()?;
        self.fog.validate()?;
        self.storm.validate()?;
        self.exposure.validate()?;
        self.reference_wetness.validate()
    }
}

/// Renderer-agnostic post-processing and color-grading hints derived continuously from scene optics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneHint {
    pub bloom_intensity: f64,
    pub saturation_scale: f64,
    pub white_balance_k: f64,
    pub contrast_hint: f64,
    pub prefer_agx: bool,
}

/// Complete per-frame atmospheric, celestial, volumetric, lightning, exposure, and wet-surface parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameOptics {
    pub sun_dir: DVec3,
    pub sun_to_sky_dir: DVec3,
    pub sun_elevation_deg: f64,
    pub sun_azimuth_deg: f64,
    pub sun_color_linear: DVec3,
    pub sun_color_temp_k: f64,
    pub sun_illuminance_lux: f64,
    pub sun_horizontal_lux: f64,
    pub twilight_phase: TwilightPhase,
    pub moon_dir: DVec3,
    pub moon_to_sky_dir: DVec3,
    pub moon_elevation_deg: f64,
    pub moon_color_linear: DVec3,
    pub moon_illuminance_lux: f64,
    pub ambient_sky_color: DVec3,
    pub ambient_lux: f64,
    pub cloud_cover: f64,
    pub rain_mm_h: f64,
    pub fog: FogOptics,
    pub volumetric: VolumetricParams,
    pub exposure_ev100: f64,
    pub lightning_lux: f64,
    pub lightning_color: DVec3,
    pub lightning_dir: Option<DVec3>,
    pub surface_wetness: Option<WetMaterialResponse>,
    pub tone_hint: ToneHint,
}

/// Evaluates [`FrameOptics`] directly from a live `eng-env` [`Moment`] and [`GeoTime`].
#[allow(clippy::too_many_arguments)]
pub fn evaluate_frame(
    config: &OpticsConfig,
    geo_time: GeoTime,
    moment: &Moment<'_>,
    surface: Surface,
    observer_pos: DVec3,
    surface_y: f64,
    lightning: Option<&LightningState>,
    surface_wetness: Option<WetMaterialResponse>,
    smog: Option<&SmogOverlay>,
) -> Result<FrameOptics, OpticsError> {
    check_vec3_finite("observer_pos", observer_pos)?;
    check_finite("surface_y", surface_y)?;
    let weather = moment.weather(observer_pos, surface_y);
    evaluate_frame_from_weather(
        config,
        geo_time,
        &weather,
        surface,
        moment.wind_speed_10m(),
        observer_pos.y,
        surface_y,
        lightning,
        surface_wetness,
        smog,
    )
}

/// Evaluates [`FrameOptics`] from an explicit [`Weather`] sample.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_frame_from_weather(
    config: &OpticsConfig,
    geo_time: GeoTime,
    weather: &Weather,
    surface: Surface,
    wind_speed_10m: f64,
    observer_y_m: f64,
    surface_y_m: f64,
    lightning: Option<&LightningState>,
    surface_wetness: Option<WetMaterialResponse>,
    smog: Option<&SmogOverlay>,
) -> Result<FrameOptics, OpticsError> {
    config.validate()?;
    check_range("weather.cloud_cover", weather.cloud_cover, 0.0, 1.0)?;
    check_range("weather.rain_mm_h", weather.rain_mm_h, 0.0, 500.0)?;
    check_range("weather.visibility_m", weather.visibility_m, 1.0, 1_000_000.0)?;
    check_range("wind_speed_10m", wind_speed_10m, 0.0, 200.0)?;
    check_finite("observer_y_m", observer_y_m)?;
    check_finite("surface_y_m", surface_y_m)?;
    if let Some(l) = lightning {
        check_range("lightning.illuminance_lux", l.illuminance_lux, 0.0, 1.0e8)?;
        check_range("lightning.active_flash_intensity", l.active_flash_intensity, 0.0, 1.0)?;
        check_vec3_range("lightning.color_linear", l.color_linear, 0.0, f64::MAX)?;
        if let Some(dir) = l.dominant_bolt_dir {
            check_vec3_finite("lightning.dominant_bolt_dir", dir)?;
        }
    }
    if let Some(w) = surface_wetness {
        check_range("surface_wetness.wetness", w.wetness, 0.0, 1.0)?;
        check_vec3_range("surface_wetness.albedo_linear", w.albedo_linear, 0.0, 1.0)?;
        check_range("surface_wetness.roughness", w.roughness, 0.0, 1.0)?;
        check_range("surface_wetness.clearcoat", w.clearcoat, 0.0, 1.0)?;
        check_range("surface_wetness.clearcoat_roughness", w.clearcoat_roughness, 0.0, 1.0)?;
        check_range("surface_wetness.water_f0", w.water_f0, 0.0, 1.0)?;
        check_range("surface_wetness.luma_ratio", w.luma_ratio, 0.0, 10.0)?;
    }

    let (sun, moon) = (compute_sun(geo_time, &config.solar)?, compute_moon(geo_time, &config.solar)?);
    let cloud = weather.cloud_cover;
    let rain_dark = 1.0 - 0.55 * smoothstep(0.0, 18.0, weather.rain_mm_h);
    let sun_t = (1.0 - 0.975 * libm::pow(cloud, 2.2)) * rain_dark;
    let (sun_illuminance_lux, sun_horizontal_lux) = (sun.direct_normal_lux * sun_t, sun.direct_horizontal_lux * sun_t);
    let moon_t = (1.0 - 0.92 * libm::pow(cloud, 2.0)) * rain_dark;
    let (moon_illuminance_lux, moon_horizontal_lux) =
        (moon.direct_normal_lux * moon_t, moon.direct_horizontal_lux * moon_t);

    let clear_amb = clear_sky_ambient_lux(sun.dir.elevation_deg);
    let overcast_g = (sun.direct_horizontal_lux + clear_amb) * (1.0 - 0.75 * libm::pow(cloud, 3.4)) * rain_dark;
    let ambient_lux =
        (clear_amb * (1.0 - cloud) + (overcast_g - sun_horizontal_lux).max(0.0) * cloud + 0.18 * moon_horizontal_lux)
            .max(0.0005);

    let overcast_rgb =
        DVec3::new(0.84, 0.90, 0.96).lerp(DVec3::new(0.56, 0.63, 0.72), smoothstep(0.5, 14.0, weather.rain_mm_h));
    let eff_overcast = DVec3::new(0.16, 0.21, 0.30).lerp(overcast_rgb, smoothstep(-6.0, 12.0, sun.dir.elevation_deg));
    let ambient_sky_color =
        normalize_rgb(clear_sky_ambient_color(sun.dir.elevation_deg).lerp(eff_overcast, cloud * 0.88));

    let (fog, volumetric) = compute_fog(
        weather,
        surface,
        wind_speed_10m,
        observer_y_m,
        surface_y_m,
        sun.dir.elevation_deg,
        ambient_sky_color,
        sun.color_linear,
        &config.fog,
        smog,
    )?;

    let scene_lux = (0.55 * sun_horizontal_lux
        + 0.25 * sun_illuminance_lux
        + ambient_lux
        + 0.55 * moon_horizontal_lux
        + 0.25 * moon_illuminance_lux)
        .max(1e-5);
    let exposure_ev100 =
        (libm::log2(((config.exposure.reference_albedo / PI) * scene_lux * 100.0) / config.exposure.calibration_k)
            + config.exposure.compensation_ev)
            .clamp(config.exposure.min_ev100, config.exposure.max_ev100);

    let (lightning_lux, lightning_color, lightning_dir, fi) = lightning.map_or((0.0, DVec3::ZERO, None, 0.0), |l| {
        (l.illuminance_lux, l.color_linear, l.dominant_bolt_dir, l.active_flash_intensity)
    });
    let golden = smoothstep(-1.0, 4.0, sun.dir.elevation_deg)
        * smoothstep(16.0, 5.0, sun.dir.elevation_deg)
        * (1.0 - 0.75 * cloud);
    let night = smoothstep(-2.0, -12.0, sun.dir.elevation_deg);
    let fog_f = smoothstep(2_500.0, 200.0, fog.effective_visibility_m);
    let tone_hint = ToneHint {
        bloom_intensity: (0.09 + 0.14 * golden + 0.24 * fi).clamp(0.05, 0.50),
        saturation_scale: (1.0 + 0.08 * golden - 0.14 * fog_f - 0.08 * cloud - 0.26 * night).clamp(0.62, 1.15),
        white_balance_k: (6500.0 - 700.0 * golden + 600.0 * night + 300.0 * cloud).clamp(5200.0, 7600.0),
        contrast_hint: (1.0 + 0.06 * golden - 0.10 * fog_f - 0.05 * cloud + 0.08 * fi).clamp(0.84, 1.16),
        prefer_agx: true,
    };

    Ok(FrameOptics {
        sun_dir: sun.dir.light_direction,
        sun_to_sky_dir: sun.dir.direction_to_body,
        sun_elevation_deg: sun.dir.elevation_deg,
        sun_azimuth_deg: sun.dir.azimuth_deg,
        sun_color_linear: sun.color_linear,
        sun_color_temp_k: sun.color_temp_k,
        sun_illuminance_lux,
        sun_horizontal_lux,
        twilight_phase: sun.twilight_phase,
        moon_dir: moon.dir.light_direction,
        moon_to_sky_dir: moon.dir.direction_to_body,
        moon_elevation_deg: moon.dir.elevation_deg,
        moon_color_linear: moon.color_linear,
        moon_illuminance_lux,
        ambient_sky_color,
        ambient_lux,
        cloud_cover: weather.cloud_cover,
        rain_mm_h: weather.rain_mm_h,
        fog,
        volumetric,
        exposure_ev100,
        lightning_lux,
        lightning_color,
        lightning_dir,
        surface_wetness,
        tone_hint,
    })
}

/// Stateful simulation session owning [`OpticsConfig`], [`LightningField`], and [`SurfaceWetnessState`].
#[derive(Clone, Debug)]
pub struct OpticsSession {
    config: OpticsConfig,
    lightning: LightningField,
    wetness: SurfaceWetnessState,
}

impl OpticsSession {
    pub fn new(config: OpticsConfig) -> Result<Self, OpticsError> {
        config.validate()?;
        Ok(Self {
            lightning: LightningField::new(config.storm)?,
            wetness: SurfaceWetnessState::new(config.reference_wetness)?,
            config,
        })
    }

    pub fn config(&self) -> &OpticsConfig {
        &self.config
    }
    pub fn lightning(&self) -> &LightningField {
        &self.lightning
    }
    pub fn wetness(&self) -> &SurfaceWetnessState {
        &self.wetness
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        dt_s: f64,
        geo_time: GeoTime,
        moment: &Moment<'_>,
        surface: Surface,
        observer_pos: DVec3,
        surface_y: f64,
        reference_dry_albedo: DVec3,
        reference_dry_roughness: f64,
        smog: Option<&SmogOverlay>,
    ) -> Result<(FrameOptics, LightningState), OpticsError> {
        check_vec3_finite("observer_pos", observer_pos)?;
        check_finite("surface_y", surface_y)?;
        let weather = moment.weather(observer_pos, surface_y);
        let wind = moment.wind_speed_10m();
        let lightning_state = self.lightning.step(dt_s, &weather, observer_pos, surface_y)?;
        let mut frame = evaluate_frame_from_weather(
            &self.config,
            geo_time,
            &weather,
            surface,
            wind,
            observer_pos.y,
            surface_y,
            Some(&lightning_state),
            None,
            smog,
        )?;
        let spray = sea_spray_wetting_mm_h(surface, wind, (observer_pos.y - surface_y).max(0.0));
        self.wetness.step(dt_s, &weather, frame.sun_horizontal_lux + frame.ambient_lux, spray, 1.0)?;
        frame.surface_wetness = Some(self.wetness.evaluate(reference_dry_albedo, reference_dry_roughness, 0.0)?);
        Ok((frame, lightning_state))
    }
}
