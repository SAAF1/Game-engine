//! RON-serializable, validated graphics quality ladders, render settings, and presets.
//!
//! Priority order (`docs/specs/LOOK-PLAN.md`): mirror -> shadows -> render_scale -> volumetrics -> post.
//! Simulated surface waves are NEVER degraded (`waves_physics_locked == true`).

use crate::error::{GovernorError, require_ordered, require_positive, require_range, require_range_u32};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const RENDER_SCALE_MIN: f64 = 0.45;
pub const RENDER_SCALE_MAX: f64 = 1.0;
pub const MIRROR_SCALE_MIN_ACTIVE: f64 = 0.25;
pub const MIRROR_SCALE_MAX: f64 = 1.0;
pub const SHADOW_DISTANCE_MIN_M: f64 = 20.0;
pub const SHADOW_DISTANCE_MAX_M: f64 = 2_000.0;
pub const SHADOW_CASCADES_MIN: u32 = 1;
pub const SHADOW_CASCADES_MAX: u32 = 4;
pub const VOLUMETRIC_STEPS_MAX: u32 = 128;
pub const TEXTURE_BUDGET_MIN_MB: u32 = 64;
pub const TEXTURE_BUDGET_MAX_MB: u32 = 16_384;
pub const M1_TEXTURE_BUDGET_MB: u32 = 384;
pub const DESKTOP_ULTRA_TEXTURE_BUDGET_MB: u32 = 1_536;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UpscalerMode {
    #[default]
    None,
    MetalFx,
    Dlss,
    Fsr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DegradationTier {
    Baseline = 0,
    MirrorResolution = 1,
    ShadowDistance = 2,
    RenderScale = 3,
    VolumetricSteps = 4,
    PostProcess = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QualityPreset {
    Beautiful,
    Smooth,
    DesktopUltra,
}

impl QualityPreset {
    pub const fn target_fps(self) -> f64 {
        match self {
            Self::Beautiful => 30.0,
            Self::Smooth | Self::DesktopUltra => 60.0,
        }
    }

    pub const fn target_frame_ms(self) -> f64 {
        1_000.0 / self.target_fps()
    }

    pub const fn default_texture_budget_mb(self) -> u32 {
        match self {
            Self::Beautiful | Self::Smooth => M1_TEXTURE_BUDGET_MB,
            Self::DesktopUltra => DESKTOP_ULTRA_TEXTURE_BUDGET_MB,
        }
    }

    pub const fn target_display_resolution(self) -> (u32, u32) {
        match self {
            Self::Beautiful | Self::Smooth => (2_560, 1_600),
            Self::DesktopUltra => (3_840, 2_160),
        }
    }

    pub fn default_ladder(self) -> EffectLadder {
        EffectLadder::for_preset(self)
    }
}

/// Complete graphics controls managed by the governor (`waves_physics_locked` MUST be `true`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderSettings {
    pub render_scale: f64,
    pub mirror_scale: f64,
    pub shadow_distance_m: f64,
    pub shadow_cascades: u32,
    pub cloud_raymarch_steps: u32,
    pub volumetric_fog_steps: u32,
    pub ssao_enabled: bool,
    pub dof_enabled: bool,
    pub upscaler_mode: UpscalerMode,
    pub max_texture_budget_mb: u32,
    pub waves_physics_locked: bool,
}

impl RenderSettings {
    pub const WAVES_PHYSICS_LOCKED: bool = true;

    pub fn from_ron(ron_str: &str) -> Result<Self, GovernorError> {
        let s: Self = ron::from_str(ron_str)?;
        s.validate()?;
        Ok(s)
    }

    pub fn to_ron(&self) -> Result<String, GovernorError> {
        self.validate()?;
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new().struct_names(true))?)
    }

    pub fn validate(&self) -> Result<(), GovernorError> {
        require_range("render_scale", self.render_scale, RENDER_SCALE_MIN, RENDER_SCALE_MAX)?;
        if !self.mirror_scale.is_finite() {
            return Err(GovernorError::NonFinite { field: "mirror_scale", value: self.mirror_scale });
        }
        if self.mirror_scale != 0.0 && !(MIRROR_SCALE_MIN_ACTIVE..=MIRROR_SCALE_MAX).contains(&self.mirror_scale) {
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

    pub fn shaded_pixel_ratio(&self) -> f64 {
        self.render_scale * self.render_scale
    }

    /// Even-aligned internal render target dimensions (`>= 64`) via `libm::round`.
    pub fn internal_resolution(&self, display_width: u32, display_height: u32) -> (u32, u32) {
        let even = |d: u32| (((libm::round(d as f64 * self.render_scale) as u32) + 1) & !1).max(64);
        (even(display_width), even(display_height))
    }
}

/// Optional continuous dynamic resolution scaler (DRS): `T(s') = T(s) * ((1 - f) + f * (s' / s)^2)`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DynamicResolutionConfig {
    pub enabled: bool,
    pub min_scale: f64,
    pub max_scale: f64,
    pub max_step_down: f64,
    pub max_step_up: f64,
    pub pixel_bound_fraction: f64,
    pub engage_at_tier: DegradationTier,
}

impl DynamicResolutionConfig {
    fn preset(max_scale: f64, pixel_bound_fraction: f64) -> Self {
        Self {
            enabled: true,
            min_scale: RENDER_SCALE_MIN,
            max_scale,
            max_step_down: 0.05,
            max_step_up: 0.025,
            pixel_bound_fraction,
            engage_at_tier: DegradationTier::RenderScale,
        }
    }

    pub fn validate(&self) -> Result<(), GovernorError> {
        require_range("dynamic_resolution.min_scale", self.min_scale, RENDER_SCALE_MIN, RENDER_SCALE_MAX)?;
        require_range("dynamic_resolution.max_scale", self.max_scale, RENDER_SCALE_MIN, RENDER_SCALE_MAX)?;
        require_ordered(
            "dynamic_resolution.min_scale",
            self.min_scale,
            "dynamic_resolution.max_scale",
            self.max_scale,
        )?;
        for (name, val, lo, hi) in [
            ("dynamic_resolution.max_step_down", self.max_step_down, 1e-4, 0.55),
            ("dynamic_resolution.max_step_up", self.max_step_up, 1e-4, 0.55),
            ("dynamic_resolution.pixel_bound_fraction", self.pixel_bound_fraction, 0.05, 1.0),
        ] {
            require_positive(name, val)?;
            require_range(name, val, lo, hi)?;
        }
        Ok(())
    }

    pub fn predict_gpu_ms(&self, current_scale: f64, current_gpu_ms: f64, candidate_scale: f64) -> f64 {
        if current_scale <= 0.0 || current_gpu_ms <= 0.0 {
            return 0.0;
        }
        let ratio = candidate_scale / current_scale;
        current_gpu_ms * ((1.0 - self.pixel_bound_fraction) + self.pixel_bound_fraction * ratio * ratio)
    }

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
        let analytical = current_scale * libm::sqrt(((target_gpu_ms / current_gpu_ms - (1.0 - f)) / f).max(0.0));
        (current_scale - self.max_step_down).max(analytical).min((current_scale - 0.01).max(floor)).max(floor)
    }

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
        (self.predict_gpu_ms(current_scale, current_gpu_ms, candidate) <= headroom_cap_ms).then_some(candidate)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LadderRung {
    pub id: String,
    pub tier: DegradationTier,
    pub predicted_savings_ms: f64,
    pub settings: RenderSettings,
}

fn step(
    rungs: &mut Vec<LadderRung>,
    id: &str,
    tier: DegradationTier,
    savings: f64,
    f: impl FnOnce(&mut RenderSettings),
) {
    let mut s = rungs.last().expect("baseline rung exists").settings;
    f(&mut s);
    rungs.push(LadderRung { id: id.into(), tier, predicted_savings_ms: savings, settings: s });
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectLadder {
    pub preset: QualityPreset,
    pub rungs: Vec<LadderRung>,
    pub dynamic_resolution: DynamicResolutionConfig,
}

impl EffectLadder {
    pub fn from_ron(ron_str: &str) -> Result<Self, GovernorError> {
        let ladder: Self = ron::from_str(ron_str)?;
        ladder.validate()?;
        Ok(ladder)
    }

    pub fn to_ron(&self) -> Result<String, GovernorError> {
        self.validate()?;
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new().struct_names(true))?)
    }

    pub fn for_preset(preset: QualityPreset) -> Self {
        match preset {
            QualityPreset::Beautiful => Self::m1_beautiful_30fps(),
            QualityPreset::Smooth => Self::m1_smooth_60fps(),
            QualityPreset::DesktopUltra => Self::rtx_4090_4k_60fps(),
        }
    }

    fn build(preset: QualityPreset, rungs: Vec<LadderRung>, dynamic_resolution: DynamicResolutionConfig) -> Self {
        let ladder = Self { preset, rungs, dynamic_resolution };
        debug_assert!(ladder.validate().is_ok());
        ladder
    }

    /// Plain M1 Beautiful (30 fps / 33.33 ms, 2560x1600 MetalFX, 384 MiB). Planning savings: 23.0 ms (unmeasured until L1).
    pub fn m1_beautiful_30fps() -> Self {
        use DegradationTier::*;
        let mut r = vec![LadderRung {
            id: "r0_beautiful_base".into(),
            tier: Baseline,
            predicted_savings_ms: 0.0,
            settings: RenderSettings {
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
            },
        }];
        step(&mut r, "r1_mirror_quarter", MirrorResolution, 3.2, |s| s.mirror_scale = 0.25);
        step(&mut r, "r2_mirror_off", MirrorResolution, 2.8, |s| s.mirror_scale = 0.0);
        step(&mut r, "r3_shadows_mid", ShadowDistance, 2.5, |s| {
            s.shadow_distance_m = 150.0;
            s.shadow_cascades = 2;
        });
        step(&mut r, "r4_shadows_near", ShadowDistance, 2.0, |s| {
            s.shadow_distance_m = 60.0;
            s.shadow_cascades = 1;
        });
        step(&mut r, "r5_render_scale_floor", RenderScale, 4.2, |s| s.render_scale = RENDER_SCALE_MIN);
        step(&mut r, "r6_volumetrics_low", VolumetricSteps, 2.4, |s| {
            s.cloud_raymarch_steps = 16;
            s.volumetric_fog_steps = 12;
        });
        step(&mut r, "r7_volumetrics_sky_picture", VolumetricSteps, 2.4, |s| {
            s.cloud_raymarch_steps = 0;
            s.volumetric_fog_steps = 0;
        });
        step(&mut r, "r8_post_minimal", PostProcess, 3.5, |s| {
            s.dof_enabled = false;
            s.ssao_enabled = false;
        });
        Self::build(QualityPreset::Beautiful, r, DynamicResolutionConfig::preset(0.50, 0.65))
    }

    /// Plain M1 Smooth (60 fps / 16.67 ms, 2560x1600 MetalFX, 384 MiB). Planning savings: 11.3 ms (unmeasured until L1).
    pub fn m1_smooth_60fps() -> Self {
        use DegradationTier::*;
        let mut r = vec![LadderRung {
            id: "r0_smooth_base".into(),
            tier: Baseline,
            predicted_savings_ms: 0.0,
            settings: RenderSettings {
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
            },
        }];
        step(&mut r, "r1_smooth_shadows_mid", ShadowDistance, 1.6, |s| s.shadow_distance_m = 100.0);
        step(&mut r, "r2_smooth_shadows_near", ShadowDistance, 1.8, |s| {
            s.shadow_distance_m = 50.0;
            s.shadow_cascades = 1;
        });
        step(&mut r, "r3_smooth_render_scale_floor", RenderScale, 2.6, |s| s.render_scale = RENDER_SCALE_MIN);
        step(&mut r, "r4_smooth_volumetrics_low", VolumetricSteps, 1.5, |s| {
            s.cloud_raymarch_steps = 8;
            s.volumetric_fog_steps = 6;
        });
        step(&mut r, "r5_smooth_volumetrics_off", VolumetricSteps, 1.6, |s| {
            s.cloud_raymarch_steps = 0;
            s.volumetric_fog_steps = 0;
        });
        step(&mut r, "r6_smooth_post_off", PostProcess, 2.2, |s| s.ssao_enabled = false);
        Self::build(QualityPreset::Smooth, r, DynamicResolutionConfig::preset(0.50, 0.65))
    }

    /// RTX 4090 4K 60 fps / 16.67 ms via DLSS, 1536 MiB. Planning savings: 15.0 ms + DRS (unmeasured until L1).
    pub fn rtx_4090_4k_60fps() -> Self {
        use DegradationTier::*;
        let mut r = vec![LadderRung {
            id: "r0_ultra_base".into(),
            tier: Baseline,
            predicted_savings_ms: 0.0,
            settings: RenderSettings {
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
            },
        }];
        step(&mut r, "r1_ultra_mirror_half", MirrorResolution, 1.4, |s| s.mirror_scale = 0.50);
        step(&mut r, "r2_ultra_mirror_quarter", MirrorResolution, 1.3, |s| s.mirror_scale = 0.25);
        step(&mut r, "r3_ultra_mirror_off", MirrorResolution, 1.2, |s| s.mirror_scale = 0.0);
        step(&mut r, "r4_ultra_shadows_mid", ShadowDistance, 2.6, |s| {
            s.shadow_distance_m = 200.0;
            s.shadow_cascades = 2;
        });
        step(&mut r, "r5_ultra_render_scale_perf", RenderScale, 3.2, |s| s.render_scale = 0.50);
        step(&mut r, "r6_ultra_volumetrics_mid", VolumetricSteps, 1.5, |s| {
            s.cloud_raymarch_steps = 32;
            s.volumetric_fog_steps = 24;
        });
        step(&mut r, "r7_ultra_volumetrics_off", VolumetricSteps, 1.6, |s| {
            s.cloud_raymarch_steps = 0;
            s.volumetric_fog_steps = 0;
        });
        step(&mut r, "r8_ultra_post_minimal", PostProcess, 2.2, |s| {
            s.dof_enabled = false;
            s.ssao_enabled = false;
        });
        Self::build(QualityPreset::DesktopUltra, r, DynamicResolutionConfig::preset(0.67, 0.70))
    }

    pub fn validate(&self) -> Result<(), GovernorError> {
        if self.rungs.is_empty() {
            return Err(GovernorError::EmptyLadder);
        }
        self.dynamic_resolution.validate()?;
        let mut seen = BTreeSet::new();
        for (i, r) in self.rungs.iter().enumerate() {
            let err = |reason: &str| GovernorError::InvalidLadderOrder { rung_index: i, reason: reason.into() };
            if r.id.trim().is_empty() {
                return Err(err("rung id must not be empty"));
            }
            if !seen.insert(r.id.clone()) {
                return Err(GovernorError::DuplicateRungId { id: r.id.clone() });
            }
            r.settings.validate()?;
            if !r.predicted_savings_ms.is_finite() {
                return Err(GovernorError::NonFinite { field: "predicted_savings_ms", value: r.predicted_savings_ms });
            }
            if i == 0 {
                if r.tier != DegradationTier::Baseline || r.predicted_savings_ms != 0.0 {
                    return Err(err("rung 0 must be Baseline with predicted_savings_ms == 0.0"));
                }
            } else {
                let prev = &self.rungs[i - 1];
                if r.tier == DegradationTier::Baseline || r.predicted_savings_ms <= 0.0 || r.tier < prev.tier {
                    return Err(err("invalid degradation tier or non-positive predicted_savings_ms"));
                }
                validate_monotonic_step(i, r.tier, &prev.settings, &r.settings)?;
            }
        }
        require_ordered(
            "dynamic_resolution.min_scale",
            self.dynamic_resolution.min_scale,
            "rungs[0].settings.render_scale",
            self.rungs[0].settings.render_scale,
        )
    }

    pub fn cumulative_savings_ms(&self, rung_index: usize) -> f64 {
        self.rungs.iter().take(rung_index.saturating_add(1)).map(|r| r.predicted_savings_ms).sum()
    }
    pub fn len(&self) -> usize {
        self.rungs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rungs.is_empty()
    }
}

fn validate_monotonic_step(
    rung_index: usize,
    tier: DegradationTier,
    prev: &RenderSettings,
    curr: &RenderSettings,
) -> Result<(), GovernorError> {
    let err = |reason: &str| GovernorError::InvalidLadderOrder { rung_index, reason: reason.into() };
    let increased = curr.mirror_scale > prev.mirror_scale
        || curr.shadow_distance_m > prev.shadow_distance_m
        || curr.shadow_cascades > prev.shadow_cascades
        || curr.render_scale > prev.render_scale
        || curr.cloud_raymarch_steps > prev.cloud_raymarch_steps
        || curr.volumetric_fog_steps > prev.volumetric_fog_steps
        || (curr.ssao_enabled && !prev.ssao_enabled)
        || (curr.dof_enabled && !prev.dof_enabled);
    if increased {
        return Err(err("lower rung cannot increase quality parameters"));
    }
    let early = (tier < DegradationTier::ShadowDistance
        && (curr.shadow_distance_m < prev.shadow_distance_m || curr.shadow_cascades < prev.shadow_cascades))
        || (tier < DegradationTier::RenderScale && curr.render_scale < prev.render_scale)
        || (tier < DegradationTier::VolumetricSteps
            && (curr.cloud_raymarch_steps < prev.cloud_raymarch_steps
                || curr.volumetric_fog_steps < prev.volumetric_fog_steps))
        || (tier < DegradationTier::PostProcess
            && ((!curr.ssao_enabled && prev.ssao_enabled) || (!curr.dof_enabled && prev.dof_enabled)));
    if early {
        return Err(err("rung degraded a parameter belonging to a later priority tier"));
    }
    Ok(())
}
