//! Unified renderer-agnostic [`FrameOptics`] synthesizer, RON-serializable [`OpticsConfig`],
//! ISO 2720 auto-exposure (`EV100`), and stateful [`OpticsSession`].
//!
//! # Published References
//! - F. Kasten & G. Czeplak (1980), *Solar and terrestrial radiation dependent on the amount and type of cloud*,
//!   Solar Energy 24(2): 177–189.
//! - ISO 2720:1974 / S. Lagarde & C. de Rousiers (2014), *Moving Frostbite to Physically Based Rendering*,
//!   SIGGRAPH Course Notes (EV100 exposure calibration `EV100 = log2(L_avg * S / K)` with `S = 100`, `K = 12.5`).

use crate::error::{OpticsError, check_finite, check_range, check_vec3_finite};
use crate::fog::{FogConfig, FogOptics, SmogOverlay, VolumetricParams, compute_fog};
use crate::lightning::{LightningField, LightningState, StormSpec};
use crate::solar::{
    GeoTime, SolarConfig, TwilightPhase, clear_sky_ambient_color, clear_sky_ambient_lux, compute_moon, compute_sun,
    smoothstep,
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
    /// Reflected-light meter calibration constant `K` (ISO 2720 standard: `12.5`).
    pub calibration_k: f64,
    /// Representative average scene diffuse albedo (`~0.12–0.18`; `0.12` fits sea/timber/foliage).
    pub reference_albedo: f64,
    /// Minimum clamped `EV100` so moonlit night remains perceptually dark and atmospheric rather than grey daylight.
    pub min_ev100: f64,
    /// Maximum clamped `EV100` for bright clear-sky noon highlights.
    pub max_ev100: f64,
    /// Additive exposure compensation in stops (`0.0` = neutral).
    pub compensation_ev: f64,
}

impl Default for ExposureConfig {
    fn default() -> Self {
        Self { calibration_k: 12.5, reference_albedo: 0.12, min_ev100: -2.0, max_ev100: 15.5, compensation_ev: 0.0 }
    }
}

impl ExposureConfig {
    /// Validates all exposure parameters.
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
        check_range("exposure.compensation_ev", self.compensation_ev, -6.0, 6.0)?;
        Ok(())
    }
}

/// Top-level RON-serializable configuration unifying solar, fog, storm lightning, exposure, and reference wetness.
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
    /// Parses and validates an [`OpticsConfig`] from RON text.
    pub fn from_ron(text: &str) -> Result<Self, OpticsError> {
        let cfg: Self = ron::from_str(text).map_err(|e| OpticsError::ParseRon(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serializes this [`OpticsConfig`] to pretty RON text.
    pub fn to_ron(&self) -> Result<String, OpticsError> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| OpticsError::InvalidConfig(e.to_string()))
    }

    /// Validates every subsystem configuration.
    pub fn validate(&self) -> Result<(), OpticsError> {
        self.solar.validate()?;
        self.fog.validate()?;
        self.storm.validate()?;
        self.exposure.validate()?;
        self.reference_wetness.validate()?;
        Ok(())
    }
}

/// Renderer-agnostic post-processing and color-grading hints derived continuously from scene optics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneHint {
    /// Suggested HDR bloom intensity (`~0.08` crisp noon -> `0.22` golden hour -> `0.40` lightning spike).
    pub bloom_intensity: f64,
    /// Relative color saturation multiplier (`~1.0` daylight, `1.08` golden hour, `0.85` fog/overcast, `0.70` scotopic night).
    pub saturation_scale: f64,
    /// Suggested scene white-balance reference temperature, Kelvin.
    pub white_balance_k: f64,
    /// Suggested filmic contrast multiplier (`~0.92` foggy overcast -> `1.08` dramatic sunlit/stormy).
    pub contrast_hint: f64,
    /// Recommends AgX tonemapping for wide dynamic range highlight roll-off (solar glints, golden hour, lightning).
    pub prefer_agx: bool,
}

/// Complete per-frame atmospheric, celestial, volumetric, lightning, exposure, and wet-surface parameters.
///
/// Designed for zero-friction consumption by `eng-bevy` (`look.rs`) without coupling physics to Bevy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameOptics {
    /// Unit vector along which direct sunlight travels (`y < 0` above horizon; pass to `Transform::looking_to`).
    pub sun_dir: DVec3,
    /// Unit vector pointing from the observer *toward* the sun (`-sun_dir`).
    pub sun_to_sky_dir: DVec3,
    /// Solar altitude above the horizon, degrees.
    pub sun_elevation_deg: f64,
    /// Solar compass azimuth clockwise from North (`-Z`), degrees `[0, 360)`.
    pub sun_azimuth_deg: f64,
    /// Transmitted direct sunlight chromaticity in normalized linear sRGB.
    pub sun_color_linear: DVec3,
    /// Correlated color temperature of direct sunlight, Kelvin.
    pub sun_color_temp_k: f64,
    /// Cloud- and air-mass-attenuated direct normal solar illuminance, lux.
    pub sun_illuminance_lux: f64,
    /// Cloud- and air-mass-attenuated horizontal direct solar illuminance, lux.
    pub sun_horizontal_lux: f64,
    /// Broad astronomical twilight phase.
    pub twilight_phase: TwilightPhase,

    /// Unit vector along which direct moonlight travels (`y < 0` above horizon).
    pub moon_dir: DVec3,
    /// Unit vector pointing from the observer *toward* the moon (`-moon_dir`).
    pub moon_to_sky_dir: DVec3,
    /// Lunar altitude above the horizon, degrees.
    pub moon_elevation_deg: f64,
    /// Effective moonlight chromaticity in normalized linear sRGB.
    pub moon_color_linear: DVec3,
    /// Cloud- and air-mass-attenuated direct normal moonlight illuminance, lux.
    pub moon_illuminance_lux: f64,

    /// Ambient sky/hemisphere color in normalized linear sRGB.
    pub ambient_sky_color: DVec3,
    /// Cloud-modulated diffuse ambient sky illuminance on a horizontal plane, lux.
    pub ambient_lux: f64,

    /// Local cloud cover `[0.0, 1.0]` copied from `eng-env` weather.
    pub cloud_cover: f64,
    /// Local precipitation rate (mm/h) copied from `eng-env` weather.
    pub rain_mm_h: f64,

    /// Stratified Koschmieder fog, sea spray, and optional smog optics.
    pub fog: FogOptics,
    /// Henyey-Greenstein volumetric fog and god-ray parameters.
    pub volumetric: VolumetricParams,

    /// Physically derived camera exposure (`EV100`, ISO 2720). Transient lightning spikes are excluded
    /// so flashes genuinely punch through HDR without causing an unrealistic instant iris clamp.
    pub exposure_ev100: f64,

    /// Instantaneous transient lightning sky/cloud bounce illuminance, lux (`0.0` outside flashes).
    pub lightning_lux: f64,
    /// Linear sRGB tint of active lightning (`DVec3::ZERO` outside flashes).
    pub lightning_color: DVec3,
    /// Direction from observer toward the brightest active lightning channel, if any.
    pub lightning_dir: Option<DVec3>,

    /// Optional evaluated wet-surface PBR response for a reference material (e.g. deck oak or stone).
    pub surface_wetness: Option<WetMaterialResponse>,

    /// Continuous post-processing and color-grading hints.
    pub tone_hint: ToneHint,
}

/// Evaluates [`FrameOptics`] directly from a live `eng-env` [`Moment`], [`GeoTime`], and optional
/// lightning/wetness/smog states.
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
    let wind_speed_10m = moment.wind_speed_10m();
    evaluate_frame_from_weather(
        config,
        geo_time,
        &weather,
        surface,
        wind_speed_10m,
        observer_pos.y,
        surface_y,
        lightning,
        surface_wetness,
        smog,
    )
}

/// Evaluates [`FrameOptics`] from an explicit [`Weather`] sample (useful for deterministic sweeps,
/// unit tests, or custom weather sources).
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

    let sun = compute_sun(geo_time, &config.solar)?;
    let moon = compute_moon(geo_time, &config.solar)?;

    let cloud = weather.cloud_cover;
    let rain_darkening = 1.0 - 0.55 * smoothstep(0.0, 18.0, weather.rain_mm_h);

    // Kasten & Czeplak (1980) cloud cover transmittance:
    // - Direct beam falls smoothly toward ~2.5% residual directional cue under solid stratus.
    // - Total global daylight scales as (1 - 0.75 * C^3.4), transferring blocked sun into diffuse overcast sky.
    let c_pow34 = libm::pow(cloud, 3.4);
    let direct_cloud_trans = (1.0 - 0.975 * libm::pow(cloud, 2.2)) * rain_darkening;
    let sun_illuminance_lux = sun.direct_normal_lux * direct_cloud_trans;
    let sun_horizontal_lux = sun.direct_horizontal_lux * direct_cloud_trans;

    // Moonlight also attenuates under cloud decks.
    let moon_cloud_trans = (1.0 - 0.92 * libm::pow(cloud, 2.0)) * rain_darkening;
    let moon_illuminance_lux = moon.direct_normal_lux * moon_cloud_trans;
    let moon_horizontal_lux = moon.direct_horizontal_lux * moon_cloud_trans;

    // Diffuse ambient sky illuminance:
    // Combine clear-sky diffuse with overcast cloud-scattered forward sun so overcast midday stays
    // physically ~6,000–15,000 lux while heavy storm rain darkens it to ~1,500–4,000 lux.
    let clear_ambient = clear_sky_ambient_lux(sun.dir.elevation_deg);
    let global_clear = sun.direct_horizontal_lux + clear_ambient;
    let overcast_global = global_clear * (1.0 - 0.75 * c_pow34) * rain_darkening;
    let diffuse_from_clouds = (overcast_global - sun_horizontal_lux).max(0.0);
    let base_ambient = clear_ambient * (1.0 - cloud) + diffuse_from_clouds * cloud;
    // Add subtle diffuse moonlit sky glow on clear/partly cloudy nights.
    let ambient_lux = (base_ambient + 0.18 * moon_horizontal_lux).max(0.0005);

    // Ambient sky chromaticity transitions smoothly from clear sky -> slate overcast -> dark storm cloud.
    let clear_sky_rgb = clear_sky_ambient_color(sun.dir.elevation_deg);
    let overcast_day_rgb = DVec3::new(0.84, 0.90, 0.96);
    let storm_cloud_rgb = DVec3::new(0.56, 0.63, 0.72);
    let overcast_rgb = overcast_day_rgb.lerp(storm_cloud_rgb, smoothstep(0.5, 14.0, weather.rain_mm_h));
    // Tint overcast clouds slightly warm during golden hour / civil twilight, dark cool at night.
    let day_weight = smoothstep(-6.0, 12.0, sun.dir.elevation_deg);
    let night_overcast_rgb = DVec3::new(0.16, 0.21, 0.30);
    let effective_overcast_rgb = night_overcast_rgb.lerp(overcast_rgb, day_weight);
    let ambient_sky_color = normalize_rgb(clear_sky_rgb.lerp(effective_overcast_rgb, cloud * 0.88));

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

    // ISO 2720 auto-exposure from steady-state scene illuminance (deliberately excluding transient lightning).
    let scene_effective_lux = (0.55 * sun_horizontal_lux
        + 0.25 * sun_illuminance_lux
        + ambient_lux
        + 0.55 * moon_horizontal_lux
        + 0.25 * moon_illuminance_lux)
        .max(1e-5);
    let avg_luminance_cd_m2 = (config.exposure.reference_albedo / PI) * scene_effective_lux;
    let raw_ev100 =
        libm::log2((avg_luminance_cd_m2 * 100.0) / config.exposure.calibration_k) + config.exposure.compensation_ev;
    let exposure_ev100 = raw_ev100.clamp(config.exposure.min_ev100, config.exposure.max_ev100);

    let (lightning_lux, lightning_color, lightning_dir, flash_intensity) = match lightning {
        Some(l) => (l.illuminance_lux, l.color_linear, l.dominant_bolt_dir, l.active_flash_intensity),
        None => (0.0, DVec3::ZERO, None, 0.0),
    };

    // Continuous tone & post-process hints.
    let golden_factor = smoothstep(-1.0, 4.0, sun.dir.elevation_deg)
        * smoothstep(16.0, 5.0, sun.dir.elevation_deg)
        * (1.0 - 0.75 * cloud);
    let night_factor = smoothstep(-2.0, -12.0, sun.dir.elevation_deg);
    let fog_factor = smoothstep(2_500.0, 200.0, fog.effective_visibility_m);

    let bloom_intensity = (0.09 + 0.14 * golden_factor + 0.24 * flash_intensity).clamp(0.05, 0.50);
    let saturation_scale =
        (1.0 + 0.08 * golden_factor - 0.14 * fog_factor - 0.08 * cloud - 0.26 * night_factor).clamp(0.62, 1.15);
    let white_balance_k = (6500.0 - 700.0 * golden_factor + 600.0 * night_factor + 300.0 * cloud).clamp(5200.0, 7600.0);
    let contrast_hint =
        (1.0 + 0.06 * golden_factor - 0.10 * fog_factor - 0.05 * cloud + 0.08 * flash_intensity).clamp(0.84, 1.16);

    let tone_hint = ToneHint { bloom_intensity, saturation_scale, white_balance_k, contrast_hint, prefer_agx: true };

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

/// Convenience stateful simulation session owning [`OpticsConfig`], [`LightningField`],
/// and a reference [`SurfaceWetnessState`] (e.g., open oak deck or stone courtyard).
#[derive(Clone, Debug)]
pub struct OpticsSession {
    config: OpticsConfig,
    lightning: LightningField,
    wetness: SurfaceWetnessState,
}

impl OpticsSession {
    /// Creates a new stateful [`OpticsSession`] from a validated [`OpticsConfig`].
    pub fn new(config: OpticsConfig) -> Result<Self, OpticsError> {
        config.validate()?;
        let lightning = LightningField::new(config.storm)?;
        let wetness = SurfaceWetnessState::new(config.reference_wetness)?;
        Ok(Self { config, lightning, wetness })
    }

    /// Returns the immutable [`OpticsConfig`].
    pub fn config(&self) -> &OpticsConfig {
        &self.config
    }

    /// Returns the internal [`LightningField`].
    pub fn lightning(&self) -> &LightningField {
        &self.lightning
    }

    /// Returns the internal reference [`SurfaceWetnessState`].
    pub fn wetness(&self) -> &SurfaceWetnessState {
        &self.wetness
    }

    /// Advances lightning and reference surface wetness by `dt_s` seconds and evaluates [`FrameOptics`].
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
        let wind_speed_10m = moment.wind_speed_10m();
        let lightning_state = self.lightning.step(dt_s, &weather, observer_pos, surface_y)?;

        // Compute pre-wetness frame to get exact horizontal solar + sky irradiance for radiative drying.
        let mut frame = evaluate_frame_from_weather(
            &self.config,
            geo_time,
            &weather,
            surface,
            wind_speed_10m,
            observer_pos.y,
            surface_y,
            Some(&lightning_state),
            None,
            smog,
        )?;

        let spray = sea_spray_wetting_mm_h(surface, wind_speed_10m, (observer_pos.y - surface_y).max(0.0));
        let drying_lux = frame.sun_horizontal_lux + frame.ambient_lux;
        self.wetness.step(dt_s, &weather, drying_lux, spray, 1.0)?;

        let wet_resp = self.wetness.evaluate(reference_dry_albedo, reference_dry_roughness, 0.0)?;
        frame.surface_wetness = Some(wet_resp);

        Ok((frame, lightning_state))
    }
}

fn normalize_rgb(c: DVec3) -> DVec3 {
    let peak = c.x.max(c.y).max(c.z);
    if peak > 1e-12 { c / peak } else { DVec3::ONE }
}
