//! RON-serializable, validated graphics quality ladders, render settings, and presets.
//!
//! Degradation priority matches `docs/specs/LOOK-PLAN.md`:
//! 1. Planar reflection (`mirror_scale`)
//! 2. Directional shadow range and cascades (`shadow_distance_m`, `shadow_cascades`)
//! 3. Whole-frame internal resolution (`render_scale`)
//! 4. Volumetric raymarch steps (`cloud_raymarch_steps`, `volumetric_fog_steps`)
//! 5. Post-process extras (`dof_enabled`, `ssao_enabled`)
//!
//! Simulated surface waves are **never** degraded (`waves_physics_locked == true`).

use crate::error::{GovernorError, require_ordered, require_positive, require_range, require_range_u32};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Minimum allowed internal whole-frame render resolution scale.
pub const RENDER_SCALE_MIN: f64 = 0.45;
/// Maximum allowed internal whole-frame render resolution scale.
pub const RENDER_SCALE_MAX: f64 = 1.0;

/// Minimum active planar reflection scale (below this, planar reflection must be disabled at `0.0`).
pub const MIRROR_SCALE_MIN_ACTIVE: f64 = 0.25;
/// Maximum planar reflection scale.
pub const MIRROR_SCALE_MAX: f64 = 1.0;

/// Minimum directional shadow draw distance, in metres.
pub const SHADOW_DISTANCE_MIN_M: f64 = 20.0;
/// Maximum directional shadow draw distance, in metres.
pub const SHADOW_DISTANCE_MAX_M: f64 = 2_000.0;

/// Minimum directional shadow cascade count.
pub const SHADOW_CASCADES_MIN: u32 = 1;
/// Maximum directional shadow cascade count.
pub const SHADOW_CASCADES_MAX: u32 = 4;

/// Maximum volumetric cloud or fog raymarch steps.
pub const VOLUMETRIC_STEPS_MAX: u32 = 128;

/// Minimum texture memory budget, in MiB.
pub const TEXTURE_BUDGET_MIN_MB: u32 = 64;
/// Maximum texture memory budget, in MiB.
pub const TEXTURE_BUDGET_MAX_MB: u32 = 16_384;

/// Default texture memory cap for an 8 GB unified-memory M1 laptop, in MiB.
pub const M1_TEXTURE_BUDGET_MB: u32 = 384;
/// Default texture memory cap for high-VRAM desktop GPUs (RTX 4070/4080/4090), in MiB.
pub const DESKTOP_ULTRA_TEXTURE_BUDGET_MB: u32 = 1_536;

/// Spatial/temporal upscaler backend used to reconstruct display resolution from internal render resolution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UpscalerMode {
    /// Native rendering or simple bilinear/TAA upscale with no vendor upscaler.
    #[default]
    None,
    /// Apple MetalFX spatial or temporal upscaling (macOS / Apple Silicon).
    MetalFx,
    /// NVIDIA DLSS upscaling (GeForce RTX).
    Dlss,
    /// AMD FidelityFX Super Resolution (cross-vendor fallback).
    Fsr,
}

/// Ordered degradation priority tier, from highest-quality baseline (`0`) to deepest cuts (`5`).
///
/// Matches `LOOK-PLAN.md`: mirror resolution gives way before shadow distance, before whole-frame
/// render scale, before volumetric steps, before post-process extras.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DegradationTier {
    /// Top-quality preset baseline (no degradation applied).
    Baseline = 0,
    /// Tier 1: Planar mirror reflection resolution reduction and disable.
    MirrorResolution = 1,
    /// Tier 2: Shadow draw distance and cascade count reduction.
    ShadowDistance = 2,
    /// Tier 3: Whole-frame internal render resolution reduction.
    RenderScale = 3,
    /// Tier 4: Volumetric cloud and fog raymarch step reduction (down to sky-picture fallback).
    VolumetricSteps = 4,
    /// Tier 5: Post-process extras (depth of field, screen-space ambient occlusion).
    PostProcess = 5,
}

/// Target hardware/experience profile from `LOOK-PLAN.md` §"Starting budgets".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QualityPreset {
    /// Plain M1 MacBook Pro, 30 fps (33.33 ms) target, 2560x1600 output via MetalFX, 384 MB texture cap.
    Beautiful,
    /// Plain M1 MacBook Pro, 60 fps (16.67 ms) target, 2560x1600 output via MetalFX, 384 MB texture cap.
    Smooth,
    /// Desktop enthusiast (RTX 4070/4080/4090), 60 fps (16.67 ms) 4K output via DLSS, 1536 MB texture cap.
    DesktopUltra,
}

impl QualityPreset {
    /// Nominal target frame rate in frames per second (Hz).
    pub const fn target_fps(self) -> f64 {
        match self {
            Self::Beautiful => 30.0,
            Self::Smooth | Self::DesktopUltra => 60.0,
        }
    }

    /// Nominal target frame time in milliseconds (`1000.0 / target_fps`).
    pub const fn target_frame_ms(self) -> f64 {
        1_000.0 / self.target_fps()
    }

    /// Default texture budget in MiB for this preset.
    pub const fn default_texture_budget_mb(self) -> u32 {
        match self {
            Self::Beautiful | Self::Smooth => M1_TEXTURE_BUDGET_MB,
            Self::DesktopUltra => DESKTOP_ULTRA_TEXTURE_BUDGET_MB,
        }
    }

    /// Nominal output display dimensions `(width, height)` in pixels.
    pub const fn target_display_resolution(self) -> (u32, u32) {
        match self {
            Self::Beautiful | Self::Smooth => (2_560, 1_600),
            Self::DesktopUltra => (3_840, 2_160),
        }
    }

    /// Returns the built-in validated [`EffectLadder`] for this preset.
    pub fn default_ladder(self) -> EffectLadder {
        EffectLadder::for_preset(self)
    }
}

/// Complete continuous and discrete graphics controls managed by the governor.
///
/// Every field uses SI units where applicable (`shadow_distance_m` in metres) and dimensionless
/// ratios otherwise. `waves_physics_locked` MUST remain `true` at all times: simulated waves
/// drive physical buoyancy and are invariant across hardware tiers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderSettings {
    /// Internal resolution scale relative to display width and height, in `[0.45, 1.0]`.
    pub render_scale: f64,
    /// Planar reflection resolution scale: `0.0` (disabled) or in `[0.25, 1.0]`.
    pub mirror_scale: f64,
    /// Maximum directional shadow cascade distance, in metres (`[20.0, 2000.0]`).
    pub shadow_distance_m: f64,
    /// Number of directional shadow cascades (`[1, 4]`).
    pub shadow_cascades: u32,
    /// Volumetric cloud raymarch step count (`0` = static/procedural sky picture fallback, max `128`).
    pub cloud_raymarch_steps: u32,
    /// Volumetric fog/haze raymarch step count (`0` = analytic distance fog, max `128`).
    pub volumetric_fog_steps: u32,
    /// Whether screen-space ambient occlusion is active.
    pub ssao_enabled: bool,
    /// Whether cinematic depth of field is active.
    pub dof_enabled: bool,
    /// Active resolution upscaler backend.
    pub upscaler_mode: UpscalerMode,
    /// Hard VRAM ceiling for streaming/loaded textures, in MiB (`[64, 16384]`).
    pub max_texture_budget_mb: u32,
    /// Compile-time and runtime invariant: simulated wave geometry/physics is NEVER degraded.
    pub waves_physics_locked: bool,
}

impl RenderSettings {
    /// Compile-time invariant asserting that wave geometry/physics is always locked.
    pub const WAVES_PHYSICS_LOCKED: bool = true;

    /// Parses and validates a [`RenderSettings`] from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, GovernorError> {
        let settings: Self = ron::from_str(ron_str)?;
        settings.validate()?;
        Ok(settings)
    }

    /// Serializes these settings to pretty RON text after validation.
    pub fn to_ron(&self) -> Result<String, GovernorError> {
        self.validate()?;
        let pretty = ron::ser::PrettyConfig::new().struct_names(true);
        Ok(ron::ser::to_string_pretty(self, pretty)?)
    }

    /// Validates all numeric bounds, finiteness, and the wave-lock invariant.
    pub fn validate(&self) -> Result<(), GovernorError> {
        require_range("render_scale", self.render_scale, RENDER_SCALE_MIN, RENDER_SCALE_MAX)?;

        if !self.mirror_scale.is_finite() {
            return Err(GovernorError::NonFinite { field: "mirror_scale", value: self.mirror_scale });
        }
        let mirror_valid = self.mirror_scale == 0.0
            || (self.mirror_scale >= MIRROR_SCALE_MIN_ACTIVE && self.mirror_scale <= MIRROR_SCALE_MAX);
        if !mirror_valid {
            return Err(GovernorError::InvalidMirrorScale { value: self.mirror_scale });
        }

        require_range("shadow_distance_m", self.shadow_distance_m, SHADOW_DISTANCE_MIN_M, SHADOW_DISTANCE_MAX_M)?;
        require_range_u32("shadow_cascades", self.shadow_cascades, SHADOW_CASCADES_MIN, SHADOW_CASCADES_MAX)?;
        require_range_u32("cloud_raymarch_steps", self.cloud_raymarch_steps, 0, VOLUMETRIC_STEPS_MAX)?;
        require_range_u32("volumetric_fog_steps", self.volumetric_fog_steps, 0, VOLUMETRIC_STEPS_MAX)?;
        require_range_u32(
            "max_texture_budget_mb",
            self.max_texture_budget_mb,
            TEXTURE_BUDGET_MIN_MB,
            TEXTURE_BUDGET_MAX_MB,
        )?;

        if !self.waves_physics_locked {
            return Err(GovernorError::WavePhysicsUnlocked);
        }

        Ok(())
    }

    /// Fraction of display pixels shaded (`render_scale^2`).
    pub fn shaded_pixel_ratio(&self) -> f64 {
        self.render_scale * self.render_scale
    }

    /// Computes even-aligned internal render target dimensions `(width, height)` for a display size.
    ///
    /// Uses `libm::round` for cross-platform bit-exact determinism and rounds to even dimensions
    /// (`>= 64`) as required by MetalFX, DLSS, and half-res depth pyramids.
    pub fn internal_resolution(&self, display_width: u32, display_height: u32) -> (u32, u32) {
        let round_even = |dim: u32| -> u32 {
            let scaled = libm::round(dim as f64 * self.render_scale) as u32;
            let even = (scaled + 1) & !1;
            even.max(64)
        };
        (round_even(display_width), round_even(display_height))
    }
}

/// Optional continuous dynamic resolution scaler (DRS) operating smoothly between discrete rungs.
///
/// Models GPU frame time as the sum of resolution-independent fixed work `(1 - f)` and
/// fragment-bound pixel-proportional work `f * (s' / s)^2`, where `f = pixel_bound_fraction`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DynamicResolutionConfig {
    /// Enables continuous `render_scale` adjustments.
    pub enabled: bool,
    /// Hard minimum `render_scale` floor (`>= 0.45`).
    pub min_scale: f64,
    /// Hard maximum `render_scale` ceiling (`<= 1.0`).
    pub max_scale: f64,
    /// Maximum decrease in `render_scale` per governor adjustment (prevents jarring visual pop).
    pub max_step_down: f64,
    /// Maximum increase in `render_scale` per governor adjustment (ensures smooth recovery).
    pub max_step_up: f64,
    /// Estimated fraction of GPU frame time scaling linearly with shaded pixel count (`(0.0, 1.0]`).
    pub pixel_bound_fraction: f64,
    /// Earliest [`DegradationTier`] at which DRS may lower whole-frame `render_scale`.
    ///
    /// Built-in presets set this to [`DegradationTier::RenderScale`] so mirror resolution and
    /// shadow distance always give way before whole-frame resolution (`LOOK-PLAN.md`).
    pub engage_at_tier: DegradationTier,
}

impl DynamicResolutionConfig {
    /// Validates DRS bounds and scaling parameters.
    pub fn validate(&self) -> Result<(), GovernorError> {
        require_range("dynamic_resolution.min_scale", self.min_scale, RENDER_SCALE_MIN, RENDER_SCALE_MAX)?;
        require_range("dynamic_resolution.max_scale", self.max_scale, RENDER_SCALE_MIN, RENDER_SCALE_MAX)?;
        require_ordered(
            "dynamic_resolution.min_scale",
            self.min_scale,
            "dynamic_resolution.max_scale",
            self.max_scale,
        )?;
        require_positive("dynamic_resolution.max_step_down", self.max_step_down)?;
        require_range("dynamic_resolution.max_step_down", self.max_step_down, 1e-4, 0.55)?;
        require_positive("dynamic_resolution.max_step_up", self.max_step_up)?;
        require_range("dynamic_resolution.max_step_up", self.max_step_up, 1e-4, 0.55)?;
        require_positive("dynamic_resolution.pixel_bound_fraction", self.pixel_bound_fraction)?;
        require_range("dynamic_resolution.pixel_bound_fraction", self.pixel_bound_fraction, 0.05, 1.0)?;
        Ok(())
    }

    /// Predicts GPU frame time (ms) when moving from `current_scale` to `candidate_scale`.
    ///
    /// Analytical model:
    /// `T(s') = T(s) * ((1 - f) + f * (s' / s)^2)`.
    pub fn predict_gpu_ms(&self, current_scale: f64, current_gpu_ms: f64, candidate_scale: f64) -> f64 {
        if current_scale <= 0.0 || current_gpu_ms <= 0.0 {
            return 0.0;
        }
        let ratio = candidate_scale / current_scale;
        let f = self.pixel_bound_fraction;
        current_gpu_ms * ((1.0 - f) + f * ratio * ratio)
    }

    /// Analytically solves for the ideal `render_scale` that hits `target_gpu_ms`, clamped to
    /// `[min_scale, upper_bound]` and rate-limited by `max_step_down` / `max_step_up`.
    ///
    /// Uses `libm::sqrt` for cross-platform bit-exact determinism.
    pub fn solve_step_down_scale(
        &self,
        current_scale: f64,
        current_gpu_ms: f64,
        target_gpu_ms: f64,
        lower_bound: f64,
    ) -> f64 {
        let floor = lower_bound.max(self.min_scale);
        if current_scale <= floor || current_gpu_ms <= target_gpu_ms || current_gpu_ms <= 0.0 {
            return current_scale.max(floor);
        }
        let f = self.pixel_bound_fraction;
        let desired_ratio = target_gpu_ms / current_gpu_ms;
        let pixel_ratio_sq = ((desired_ratio - (1.0 - f)) / f).max(0.0);
        let analytical = current_scale * libm::sqrt(pixel_ratio_sq);
        let rate_limited = (current_scale - self.max_step_down).max(analytical);
        // Ensure a meaningful reduction (at least 0.01 unless hitting floor) so we do not stall.
        let min_meaningful = (current_scale - 0.01).max(floor);
        rate_limited.min(min_meaningful).max(floor)
    }

    /// Computes a smooth single step-up `render_scale` toward `upper_bound` if predicted GPU time
    /// fits within `headroom_cap_ms`.
    pub fn solve_step_up_scale(
        &self,
        current_scale: f64,
        current_gpu_ms: f64,
        headroom_cap_ms: f64,
        upper_bound: f64,
    ) -> Option<f64> {
        let ceiling = upper_bound.min(self.max_scale);
        if current_scale >= ceiling - 1e-9 {
            return None;
        }
        let candidate = (current_scale + self.max_step_up).min(ceiling);
        let predicted = self.predict_gpu_ms(current_scale, current_gpu_ms, candidate);
        if predicted <= headroom_cap_ms { Some(candidate) } else { None }
    }
}

/// One discrete step on an [`EffectLadder`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LadderRung {
    /// Unique identifier for logging, telemetry, and RON diffs.
    pub id: String,
    /// Priority tier to which this degradation step belongs.
    pub tier: DegradationTier,
    /// Predicted incremental GPU time saved (ms) when stepping DOWN into this rung from the
    /// immediately higher rung (`0.0` for rung `0`, strictly `> 0.0` for all subsequent rungs).
    pub predicted_savings_ms: f64,
    /// Complete graphics settings active at this rung.
    pub settings: RenderSettings,
}

/// Ordered sequence of quality rungs plus optional continuous dynamic resolution scaling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectLadder {
    /// Hardware/experience profile this ladder targets.
    pub preset: QualityPreset,
    /// Ordered rungs from index `0` (highest quality baseline) to `len - 1` (lowest fallback).
    pub rungs: Vec<LadderRung>,
    /// Optional continuous dynamic resolution scaler settings.
    pub dynamic_resolution: DynamicResolutionConfig,
}

impl EffectLadder {
    /// Parses and validates an [`EffectLadder`] from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, GovernorError> {
        let ladder: Self = ron::from_str(ron_str)?;
        ladder.validate()?;
        Ok(ladder)
    }

    /// Serializes this ladder to pretty RON text after validation.
    pub fn to_ron(&self) -> Result<String, GovernorError> {
        self.validate()?;
        let pretty = ron::ser::PrettyConfig::new().struct_names(true);
        Ok(ron::ser::to_string_pretty(self, pretty)?)
    }

    /// Returns the built-in validated ladder for `preset`.
    pub fn for_preset(preset: QualityPreset) -> Self {
        match preset {
            QualityPreset::Beautiful => Self::m1_beautiful_30fps(),
            QualityPreset::Smooth => Self::m1_smooth_60fps(),
            QualityPreset::DesktopUltra => Self::rtx_4090_4k_60fps(),
        }
    }

    /// Plain M1 MacBook Pro, **Beautiful** mode: 30 fps (`33.33 ms`), 1280x800 -> 2560x1600 via
    /// MetalFX, 384 MB texture cap, planar mirror on at baseline (`LOOK-PLAN.md` §"Starting budgets").
    pub fn m1_beautiful_30fps() -> Self {
        let base = RenderSettings {
            render_scale: 0.50,
            mirror_scale: 0.50,
            shadow_distance_m: 250.0,
            shadow_cascades: 3,
            cloud_raymarch_steps: 32,
            volumetric_fog_steps: 24,
            ssao_enabled: true,
            dof_enabled: true,
            upscaler_mode: UpscalerMode::MetalFx,
            max_texture_budget_mb: M1_TEXTURE_BUDGET_MB,
            waves_physics_locked: RenderSettings::WAVES_PHYSICS_LOCKED,
        };

        let r1 = RenderSettings { mirror_scale: 0.25, ..base };
        let r2 = RenderSettings { mirror_scale: 0.0, ..r1 };
        let r3 = RenderSettings { shadow_distance_m: 160.0, shadow_cascades: 2, ..r2 };
        let r4 = RenderSettings { shadow_distance_m: 100.0, shadow_cascades: 2, ..r3 };
        let r5 = RenderSettings { render_scale: 0.45, ..r4 };
        let r6 = RenderSettings { cloud_raymarch_steps: 16, volumetric_fog_steps: 12, ..r5 };
        let r7 = RenderSettings { cloud_raymarch_steps: 0, volumetric_fog_steps: 0, ..r6 };
        let r8 = RenderSettings { dof_enabled: false, ssao_enabled: false, ..r7 };

        let ladder = Self {
            preset: QualityPreset::Beautiful,
            rungs: vec![
                LadderRung {
                    id: "r0_beautiful_base".into(),
                    tier: DegradationTier::Baseline,
                    predicted_savings_ms: 0.0,
                    settings: base,
                },
                LadderRung {
                    id: "r1_mirror_quarter".into(),
                    tier: DegradationTier::MirrorResolution,
                    predicted_savings_ms: 1.8,
                    settings: r1,
                },
                LadderRung {
                    id: "r2_mirror_off".into(),
                    tier: DegradationTier::MirrorResolution,
                    predicted_savings_ms: 1.2,
                    settings: r2,
                },
                LadderRung {
                    id: "r3_shadows_mid".into(),
                    tier: DegradationTier::ShadowDistance,
                    predicted_savings_ms: 1.5,
                    settings: r3,
                },
                LadderRung {
                    id: "r4_shadows_near".into(),
                    tier: DegradationTier::ShadowDistance,
                    predicted_savings_ms: 0.8,
                    settings: r4,
                },
                LadderRung {
                    id: "r5_render_scale_floor".into(),
                    tier: DegradationTier::RenderScale,
                    predicted_savings_ms: 2.4,
                    settings: r5,
                },
                LadderRung {
                    id: "r6_volumetrics_low".into(),
                    tier: DegradationTier::VolumetricSteps,
                    predicted_savings_ms: 1.4,
                    settings: r6,
                },
                LadderRung {
                    id: "r7_volumetrics_sky_picture".into(),
                    tier: DegradationTier::VolumetricSteps,
                    predicted_savings_ms: 1.2,
                    settings: r7,
                },
                LadderRung {
                    id: "r8_post_minimal".into(),
                    tier: DegradationTier::PostProcess,
                    predicted_savings_ms: 2.0,
                    settings: r8,
                },
            ],
            dynamic_resolution: DynamicResolutionConfig {
                enabled: true,
                min_scale: RENDER_SCALE_MIN,
                max_scale: 0.50,
                max_step_down: 0.05,
                max_step_up: 0.025,
                pixel_bound_fraction: 0.65,
                engage_at_tier: DegradationTier::RenderScale,
            },
        };
        debug_assert!(ladder.validate().is_ok());
        ladder
    }

    /// Plain M1 MacBook Pro, **Smooth** mode: 60 fps (`16.67 ms`), 2560x1600 output via MetalFX,
    /// 384 MB texture cap, planar mirror disabled at baseline (sky/captured reflection only).
    pub fn m1_smooth_60fps() -> Self {
        let base = RenderSettings {
            render_scale: 0.50,
            mirror_scale: 0.0,
            shadow_distance_m: 150.0,
            shadow_cascades: 2,
            cloud_raymarch_steps: 16,
            volumetric_fog_steps: 12,
            ssao_enabled: true,
            dof_enabled: false,
            upscaler_mode: UpscalerMode::MetalFx,
            max_texture_budget_mb: M1_TEXTURE_BUDGET_MB,
            waves_physics_locked: RenderSettings::WAVES_PHYSICS_LOCKED,
        };

        let r1 = RenderSettings { shadow_distance_m: 90.0, shadow_cascades: 1, ..base };
        let r2 = RenderSettings { render_scale: 0.45, ..r1 };
        let r3 = RenderSettings { cloud_raymarch_steps: 0, volumetric_fog_steps: 0, ..r2 };
        let r4 = RenderSettings { ssao_enabled: false, dof_enabled: false, ..r3 };

        let ladder = Self {
            preset: QualityPreset::Smooth,
            rungs: vec![
                LadderRung {
                    id: "r0_smooth_base".into(),
                    tier: DegradationTier::Baseline,
                    predicted_savings_ms: 0.0,
                    settings: base,
                },
                LadderRung {
                    id: "r1_smooth_shadows_near".into(),
                    tier: DegradationTier::ShadowDistance,
                    predicted_savings_ms: 1.0,
                    settings: r1,
                },
                LadderRung {
                    id: "r2_smooth_render_scale_floor".into(),
                    tier: DegradationTier::RenderScale,
                    predicted_savings_ms: 1.5,
                    settings: r2,
                },
                LadderRung {
                    id: "r3_smooth_volumetrics_off".into(),
                    tier: DegradationTier::VolumetricSteps,
                    predicted_savings_ms: 1.2,
                    settings: r3,
                },
                LadderRung {
                    id: "r4_smooth_post_off".into(),
                    tier: DegradationTier::PostProcess,
                    predicted_savings_ms: 1.3,
                    settings: r4,
                },
            ],
            dynamic_resolution: DynamicResolutionConfig {
                enabled: true,
                min_scale: RENDER_SCALE_MIN,
                max_scale: 0.50,
                max_step_down: 0.05,
                max_step_up: 0.025,
                pixel_bound_fraction: 0.65,
                engage_at_tier: DegradationTier::RenderScale,
            },
        };
        debug_assert!(ladder.validate().is_ok());
        ladder
    }

    /// Enthusiast desktop GPU (**RTX 4090 / 4080 / 4070**): 60 fps (`16.67 ms`), 1440p -> 4K via
    /// DLSS, 1536 MB texture cap, high-resolution planar reflection and 4 shadow cascades.
    pub fn rtx_4090_4k_60fps() -> Self {
        let base = RenderSettings {
            render_scale: 0.67,
            mirror_scale: 0.75,
            shadow_distance_m: 450.0,
            shadow_cascades: 4,
            cloud_raymarch_steps: 64,
            volumetric_fog_steps: 48,
            ssao_enabled: true,
            dof_enabled: true,
            upscaler_mode: UpscalerMode::Dlss,
            max_texture_budget_mb: DESKTOP_ULTRA_TEXTURE_BUDGET_MB,
            waves_physics_locked: RenderSettings::WAVES_PHYSICS_LOCKED,
        };

        let r1 = RenderSettings { mirror_scale: 0.50, ..base };
        let r2 = RenderSettings { mirror_scale: 0.25, ..r1 };
        let r3 = RenderSettings { shadow_distance_m: 300.0, shadow_cascades: 3, ..r2 };
        let r4 = RenderSettings { render_scale: 0.50, ..r3 };
        let r5 = RenderSettings { cloud_raymarch_steps: 32, volumetric_fog_steps: 24, ..r4 };
        let r6 = RenderSettings { dof_enabled: false, ..r5 };

        let ladder = Self {
            preset: QualityPreset::DesktopUltra,
            rungs: vec![
                LadderRung {
                    id: "r0_ultra_base".into(),
                    tier: DegradationTier::Baseline,
                    predicted_savings_ms: 0.0,
                    settings: base,
                },
                LadderRung {
                    id: "r1_ultra_mirror_half".into(),
                    tier: DegradationTier::MirrorResolution,
                    predicted_savings_ms: 0.6,
                    settings: r1,
                },
                LadderRung {
                    id: "r2_ultra_mirror_quarter".into(),
                    tier: DegradationTier::MirrorResolution,
                    predicted_savings_ms: 0.5,
                    settings: r2,
                },
                LadderRung {
                    id: "r3_ultra_shadows_mid".into(),
                    tier: DegradationTier::ShadowDistance,
                    predicted_savings_ms: 0.9,
                    settings: r3,
                },
                LadderRung {
                    id: "r4_ultra_render_scale_perf".into(),
                    tier: DegradationTier::RenderScale,
                    predicted_savings_ms: 2.8,
                    settings: r4,
                },
                LadderRung {
                    id: "r5_ultra_volumetrics_mid".into(),
                    tier: DegradationTier::VolumetricSteps,
                    predicted_savings_ms: 0.9,
                    settings: r5,
                },
                LadderRung {
                    id: "r6_ultra_post_trim".into(),
                    tier: DegradationTier::PostProcess,
                    predicted_savings_ms: 0.7,
                    settings: r6,
                },
            ],
            dynamic_resolution: DynamicResolutionConfig {
                enabled: true,
                min_scale: RENDER_SCALE_MIN,
                max_scale: 0.67,
                max_step_down: 0.05,
                max_step_up: 0.025,
                pixel_bound_fraction: 0.70,
                engage_at_tier: DegradationTier::RenderScale,
            },
        };
        debug_assert!(ladder.validate().is_ok());
        ladder
    }

    /// Validates all rungs, uniqueness, tier ordering, monotonic degradation, wave-lock invariant,
    /// and dynamic resolution parameters.
    pub fn validate(&self) -> Result<(), GovernorError> {
        if self.rungs.is_empty() {
            return Err(GovernorError::EmptyLadder);
        }

        self.dynamic_resolution.validate()?;

        let mut seen_ids = BTreeSet::new();

        for (i, rung) in self.rungs.iter().enumerate() {
            if rung.id.trim().is_empty() {
                return Err(GovernorError::InvalidLadderOrder {
                    rung_index: i,
                    reason: "rung id must not be empty".into(),
                });
            }
            if !seen_ids.insert(rung.id.clone()) {
                return Err(GovernorError::DuplicateRungId { id: rung.id.clone() });
            }

            rung.settings.validate()?;

            if !rung.predicted_savings_ms.is_finite() {
                return Err(GovernorError::NonFinite {
                    field: "predicted_savings_ms",
                    value: rung.predicted_savings_ms,
                });
            }

            if i == 0 {
                if rung.tier != DegradationTier::Baseline {
                    return Err(GovernorError::InvalidLadderOrder {
                        rung_index: 0,
                        reason: "rung 0 must have tier `Baseline`".into(),
                    });
                }
                if rung.predicted_savings_ms != 0.0 {
                    return Err(GovernorError::InvalidLadderOrder {
                        rung_index: 0,
                        reason: "rung 0 must have `predicted_savings_ms == 0.0`".into(),
                    });
                }
            } else {
                if rung.tier == DegradationTier::Baseline {
                    return Err(GovernorError::InvalidLadderOrder {
                        rung_index: i,
                        reason: "only rung 0 may use tier `Baseline`".into(),
                    });
                }
                if rung.predicted_savings_ms <= 0.0 {
                    return Err(GovernorError::InvalidLadderOrder {
                        rung_index: i,
                        reason: "degradation rungs must have `predicted_savings_ms > 0.0`".into(),
                    });
                }

                let prev = &self.rungs[i - 1];
                if rung.tier < prev.tier {
                    return Err(GovernorError::InvalidLadderOrder {
                        rung_index: i,
                        reason: format!(
                            "priority tier {:?} cannot follow lower-priority tier {:?}",
                            rung.tier, prev.tier
                        ),
                    });
                }

                validate_monotonic_step(i, rung.tier, &prev.settings, &rung.settings)?;
            }
        }

        let base_scale = self.rungs[0].settings.render_scale;
        if self.dynamic_resolution.min_scale > base_scale {
            return Err(GovernorError::InvalidThresholdOrder {
                lower_field: "dynamic_resolution.min_scale",
                lower: self.dynamic_resolution.min_scale,
                upper_field: "rungs[0].settings.render_scale",
                upper: base_scale,
            });
        }

        Ok(())
    }

    /// Cumulative predicted GPU savings (ms) from rung `0` down to `rung_index`.
    pub fn cumulative_savings_ms(&self, rung_index: usize) -> f64 {
        self.rungs.iter().take(rung_index.saturating_add(1)).map(|r| r.predicted_savings_ms).sum()
    }

    /// Number of rungs in the ladder.
    pub fn len(&self) -> usize {
        self.rungs.len()
    }

    /// Returns `true` if the ladder has no rungs (never true for a validated ladder).
    pub fn is_empty(&self) -> bool {
        self.rungs.is_empty()
    }
}

/// Ensures rung `i` never increases any cost parameter above rung `i - 1`, and never prematurely
/// degrades parameters that belong to a strictly lower-priority tier than `tier`.
fn validate_monotonic_step(
    rung_index: usize,
    tier: DegradationTier,
    prev: &RenderSettings,
    curr: &RenderSettings,
) -> Result<(), GovernorError> {
    let err = |reason: &str| GovernorError::InvalidLadderOrder { rung_index, reason: reason.into() };

    // 1. Monotonic non-increasing cost check across all controllable fields.
    if curr.mirror_scale > prev.mirror_scale {
        return Err(err("`mirror_scale` cannot increase on a lower rung"));
    }
    if curr.shadow_distance_m > prev.shadow_distance_m {
        return Err(err("`shadow_distance_m` cannot increase on a lower rung"));
    }
    if curr.shadow_cascades > prev.shadow_cascades {
        return Err(err("`shadow_cascades` cannot increase on a lower rung"));
    }
    if curr.render_scale > prev.render_scale {
        return Err(err("`render_scale` cannot increase on a lower rung"));
    }
    if curr.cloud_raymarch_steps > prev.cloud_raymarch_steps {
        return Err(err("`cloud_raymarch_steps` cannot increase on a lower rung"));
    }
    if curr.volumetric_fog_steps > prev.volumetric_fog_steps {
        return Err(err("`volumetric_fog_steps` cannot increase on a lower rung"));
    }
    if curr.ssao_enabled && !prev.ssao_enabled {
        return Err(err("`ssao_enabled` cannot re-enable on a lower rung"));
    }
    if curr.dof_enabled && !prev.dof_enabled {
        return Err(err("`dof_enabled` cannot re-enable on a lower rung"));
    }

    // 2. Priority-order discipline: never cut later tiers early.
    if tier < DegradationTier::ShadowDistance
        && (curr.shadow_distance_m < prev.shadow_distance_m || curr.shadow_cascades < prev.shadow_cascades)
    {
        return Err(err("shadow distance/cascades cannot degrade before `ShadowDistance` tier"));
    }
    if tier < DegradationTier::RenderScale && curr.render_scale < prev.render_scale {
        return Err(err("`render_scale` cannot degrade before `RenderScale` tier"));
    }
    if tier < DegradationTier::VolumetricSteps
        && (curr.cloud_raymarch_steps < prev.cloud_raymarch_steps
            || curr.volumetric_fog_steps < prev.volumetric_fog_steps)
    {
        return Err(err("volumetric steps cannot degrade before `VolumetricSteps` tier"));
    }
    if tier < DegradationTier::PostProcess
        && ((!curr.ssao_enabled && prev.ssao_enabled) || (!curr.dof_enabled && prev.dof_enabled))
    {
        return Err(err("post-process effects cannot degrade before `PostProcess` tier"));
    }

    Ok(())
}
