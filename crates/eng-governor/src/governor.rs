//! Deterministic asymmetric-hysteresis frame-time governor.
//!
//! Reacts rapidly to sustained GPU frame-time overruns while recovering conservatively with
//! predicted-cost headroom checks and cooldown timers, preventing visible quality oscillation
//! ("pumping"). Always respects the `LOOK-PLAN.md` degradation order and never unlocks wave physics.

use crate::budget::{FrameStats, FrameStatsSnapshot, STATS_WINDOW_MAX, STATS_WINDOW_MIN};
use crate::error::{
    GovernorError, require_non_negative, require_ordered, require_positive, require_range, require_range_u32,
    require_range_usize, require_strictly_ordered,
};
use crate::ladder::{DegradationTier, EffectLadder, QualityPreset, RENDER_SCALE_MAX, RENDER_SCALE_MIN, RenderSettings};
use serde::{Deserialize, Serialize};

/// Per-frame timing sample fed into [`FrameGovernor::record_frame`], in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameSample {
    /// CPU frame duration (simulation + render extraction/submission), in milliseconds.
    pub cpu_ms: f64,
    /// GPU frame duration (hardware timestamp query or inferred GPU time), in milliseconds.
    pub gpu_ms: f64,
    /// Total wall-clock frame duration, in milliseconds.
    pub total_ms: f64,
}

impl FrameSample {
    /// Constructs and validates an explicit timing sample.
    pub fn new(cpu_ms: f64, gpu_ms: f64, total_ms: f64) -> Result<Self, GovernorError> {
        let sample = Self { cpu_ms, gpu_ms, total_ms };
        sample.validate()?;
        Ok(sample)
    }

    /// Constructs a sample when hardware GPU timestamps are unavailable (e.g., on platforms without
    /// GPU timestamp query support): infers `gpu_ms = total_ms` whenever wall time exceeds CPU time.
    pub fn from_wall_and_cpu(cpu_ms: f64, total_ms: f64) -> Result<Self, GovernorError> {
        require_non_negative("cpu_ms", cpu_ms)?;
        require_positive("total_ms", total_ms)?;
        let gpu_ms = if total_ms > cpu_ms { total_ms } else { 0.0 };
        Ok(Self { cpu_ms, gpu_ms, total_ms })
    }

    /// Validates that all timings are finite and non-negative, with `total_ms > 0.0`.
    pub fn validate(&self) -> Result<(), GovernorError> {
        require_non_negative("cpu_ms", self.cpu_ms)?;
        require_non_negative("gpu_ms", self.gpu_ms)?;
        require_positive("total_ms", self.total_ms)?;
        Ok(())
    }
}

/// Primary performance bottleneck identified by the governor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Bottleneck {
    /// Both CPU and GPU fit inside the target frame budget.
    Balanced,
    /// GPU frame time drives the budget overrun (degrading GPU effects will help).
    GpuBound,
    /// CPU frame time exceeds budget while GPU has headroom (degrading GPU effects will NOT help).
    CpuBound,
    /// Both CPU and GPU exceed target budget simultaneously.
    BothBound,
}

/// Action decided by [`FrameGovernor::record_frame`] on a given frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum GovernorAction {
    /// Maintain current quality settings (within deadband, warming up, cooling down, or holding streak).
    Hold,
    /// Frame time is over budget due to CPU work while GPU has headroom; GPU quality is held steady.
    CpuBoundWarning { cpu_ema_ms: f64, gpu_ema_ms: f64 },
    /// Smoothly adjusted continuous dynamic `render_scale` (`predicted_delta_ms < 0.0` saves GPU time).
    AdjustRenderScale { from_scale: f64, to_scale: f64, predicted_delta_ms: f64 },
    /// Stepped DOWN one rung on the effect ladder to recover frame rate.
    StepDown { from_rung: usize, to_rung: usize, tier: DegradationTier, predicted_savings_ms: f64 },
    /// Stepped UP one rung on the effect ladder after sustained headroom.
    StepUp { from_rung: usize, to_rung: usize, tier: DegradationTier, predicted_restored_cost_ms: f64 },
    /// GPU remains over budget even at the lowest rung and dynamic-resolution floor (waves stay locked).
    AtFloor { gpu_ema_ms: f64, target_ms: f64 },
}

/// RON-serializable, validated control-law parameters for [`FrameGovernor`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GovernorConfig {
    /// Target frame time in milliseconds (e.g. `33.333...` for 30 fps, `16.666...` for 60 fps).
    pub target_frame_ms: f64,
    /// Rolling ring-buffer capacity for `p50` / `p95` / `p99` statistics.
    pub stats_window_frames: usize,
    /// Exponential moving average smoothing factor `alpha in (0, 1]`.
    pub ema_alpha: f64,
    /// GPU EMA overrun ratio (`gpu_ema > target * down_ema_ratio`, typically `1.05`).
    pub down_ema_ratio: f64,
    /// GPU p95 overrun ratio (`gpu_p95 > target * down_p95_ratio`, typically `1.12`).
    pub down_p95_ratio: f64,
    /// GPU EMA recovery ratio (`gpu_ema < target * up_ema_ratio`, typically `0.85`).
    pub up_ema_ratio: f64,
    /// GPU p95 recovery ratio (`gpu_p95 < target * up_p95_ratio`, typically `0.92`).
    pub up_p95_ratio: f64,
    /// Safety ceiling for predicted restored cost (`gpu_ema + restored <= target * up_headroom_margin_ratio`).
    pub up_headroom_margin_ratio: f64,
    /// Consecutive over-budget frames required before stepping DOWN (fast reaction).
    pub down_hold_frames: u32,
    /// Consecutive under-budget frames required before stepping UP (conservative recovery).
    pub up_hold_frames: u32,
    /// Cooldown frames after a step-down / downward DRS adjustment before the next transition.
    pub cooldown_after_down_frames: u32,
    /// Cooldown frames after a step-up / upward DRS adjustment before stepping up again.
    pub cooldown_after_up_frames: u32,
    /// CPU EMA ratio above which CPU is considered over budget (typically `1.02`).
    pub cpu_bound_ratio: f64,
    /// Initial warmup frames before the governor emits its first quality transition.
    pub warmup_frames: u32,
}

impl GovernorConfig {
    /// Parses and validates a [`GovernorConfig`] from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, GovernorError> {
        let cfg: Self = ron::from_str(ron_str)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serializes this configuration to pretty RON text after validation.
    pub fn to_ron(&self) -> Result<String, GovernorError> {
        self.validate()?;
        let pretty = ron::ser::PrettyConfig::new().struct_names(true);
        Ok(ron::ser::to_string_pretty(self, pretty)?)
    }

    /// Returns tuned, validated defaults for a [`QualityPreset`].
    ///
    /// - 30 fps (`Beautiful`): fast ~100 ms overrun detection (`3` frames), `2`-frame post-drop
    ///   settle, conservative `1.0 s` (`30` frames) recovery hold.
    /// - 60 fps (`Smooth` / `DesktopUltra`): fast ~83 ms overrun detection (`5` frames), `4`-frame
    ///   post-drop settle, conservative `1.0 s` (`60` frames) recovery hold.
    pub fn for_preset(preset: QualityPreset) -> Self {
        let cfg = match preset {
            QualityPreset::Beautiful => Self {
                target_frame_ms: preset.target_frame_ms(),
                stats_window_frames: 60,
                ema_alpha: 0.25,
                down_ema_ratio: 1.05,
                down_p95_ratio: 1.12,
                up_ema_ratio: 0.85,
                up_p95_ratio: 0.92,
                up_headroom_margin_ratio: 0.93,
                down_hold_frames: 3,
                up_hold_frames: 30,
                cooldown_after_down_frames: 2,
                cooldown_after_up_frames: 20,
                cpu_bound_ratio: 1.02,
                warmup_frames: 3,
            },
            QualityPreset::Smooth | QualityPreset::DesktopUltra => Self {
                target_frame_ms: preset.target_frame_ms(),
                stats_window_frames: 90,
                ema_alpha: 0.20,
                down_ema_ratio: 1.05,
                down_p95_ratio: 1.12,
                up_ema_ratio: 0.85,
                up_p95_ratio: 0.92,
                up_headroom_margin_ratio: 0.93,
                down_hold_frames: 5,
                up_hold_frames: 60,
                cooldown_after_down_frames: 4,
                cooldown_after_up_frames: 40,
                cpu_bound_ratio: 1.02,
                warmup_frames: 4,
            },
        };
        debug_assert!(cfg.validate().is_ok());
        cfg
    }

    /// Validates all thresholds, deadband ordering, window bounds, and hold counters.
    pub fn validate(&self) -> Result<(), GovernorError> {
        require_range("target_frame_ms", self.target_frame_ms, 1.0, 200.0)?;
        require_range_usize("stats_window_frames", self.stats_window_frames, STATS_WINDOW_MIN, STATS_WINDOW_MAX)?;
        require_range("ema_alpha", self.ema_alpha, 0.01, 1.0)?;

        require_range("down_ema_ratio", self.down_ema_ratio, 1.0, 2.0)?;
        require_range("down_p95_ratio", self.down_p95_ratio, 1.0, 3.0)?;
        require_ordered("down_ema_ratio", self.down_ema_ratio, "down_p95_ratio", self.down_p95_ratio)?;

        require_range("up_ema_ratio", self.up_ema_ratio, 0.10, 0.99)?;
        require_range("up_p95_ratio", self.up_p95_ratio, 0.10, 1.0)?;
        require_ordered("up_ema_ratio", self.up_ema_ratio, "up_p95_ratio", self.up_p95_ratio)?;

        require_range("up_headroom_margin_ratio", self.up_headroom_margin_ratio, 0.10, 1.0)?;
        require_ordered("up_ema_ratio", self.up_ema_ratio, "up_headroom_margin_ratio", self.up_headroom_margin_ratio)?;
        require_strictly_ordered("up_ema_ratio", self.up_ema_ratio, "down_ema_ratio", self.down_ema_ratio)?;

        require_range_u32("down_hold_frames", self.down_hold_frames, 1, 120)?;
        require_range_u32("up_hold_frames", self.up_hold_frames, 1, 600)?;
        require_range_u32("cooldown_after_down_frames", self.cooldown_after_down_frames, 0, 300)?;
        require_range_u32("cooldown_after_up_frames", self.cooldown_after_up_frames, 0, 600)?;
        require_range("cpu_bound_ratio", self.cpu_bound_ratio, 0.80, 2.0)?;
        require_range_u32("warmup_frames", self.warmup_frames, 1, 120)?;

        Ok(())
    }
}

/// Complete diagnostic snapshot of a [`FrameGovernor`]'s internal state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GovernorState {
    pub frame_index: u64,
    pub rung_index: usize,
    pub rung_id: String,
    pub active_tier: DegradationTier,
    pub settings: RenderSettings,
    pub bottleneck: Bottleneck,
    pub total_stats: FrameStatsSnapshot,
    pub cpu_stats: FrameStatsSnapshot,
    pub gpu_stats: FrameStatsSnapshot,
    pub over_budget_streak: u32,
    pub under_budget_streak: u32,
    pub cooldown_remaining: u32,
    pub total_transitions: u64,
    pub step_downs: u64,
    pub step_ups: u64,
    pub drs_adjustments: u64,
}

/// Deterministic, allocation-free-per-frame adaptive quality governor.
///
/// Tracks rolling CPU/GPU/total frame timings, detects CPU vs GPU bottlenecks, enforces ordered
/// degradation along an [`EffectLadder`], smoothly drives continuous dynamic resolution when
/// enabled, and guarantees `waves_physics_locked == true` on every frame.
#[derive(Clone, Debug)]
pub struct FrameGovernor {
    config: GovernorConfig,
    ladder: EffectLadder,
    rung_index: usize,
    dynamic_render_scale: f64,
    frame_index: u64,
    over_budget_streak: u32,
    sustained_over_streak: u32,
    under_budget_streak: u32,
    cooldown_remaining: u32,
    bottleneck: Bottleneck,
    total_transitions: u64,
    step_downs: u64,
    step_ups: u64,
    drs_adjustments: u64,
    telemetry_total: FrameStats,
    telemetry_cpu: FrameStats,
    telemetry_gpu: FrameStats,
    decision_gpu: FrameStats,
}

impl FrameGovernor {
    /// Creates a new validated [`FrameGovernor`] starting at rung `0` (highest quality baseline).
    pub fn new(config: GovernorConfig, ladder: EffectLadder) -> Result<Self, GovernorError> {
        config.validate()?;
        ladder.validate()?;

        let initial_scale = ladder.rungs[0].settings.render_scale;
        let window = config.stats_window_frames;
        let alpha = config.ema_alpha;

        Ok(Self {
            config,
            ladder,
            rung_index: 0,
            dynamic_render_scale: initial_scale,
            frame_index: 0,
            over_budget_streak: 0,
            sustained_over_streak: 0,
            under_budget_streak: 0,
            cooldown_remaining: 0,
            bottleneck: Bottleneck::Balanced,
            total_transitions: 0,
            step_downs: 0,
            step_ups: 0,
            drs_adjustments: 0,
            telemetry_total: FrameStats::new(window, alpha)?,
            telemetry_cpu: FrameStats::new(window, alpha)?,
            telemetry_gpu: FrameStats::new(window, alpha)?,
            decision_gpu: FrameStats::new(window, alpha)?,
        })
    }

    /// Convenience constructor using the built-in validated [`EffectLadder`] and [`GovernorConfig`]
    /// for `preset`.
    pub fn for_preset(preset: QualityPreset) -> Self {
        Self::new(GovernorConfig::for_preset(preset), EffectLadder::for_preset(preset))
            .expect("built-in preset ladder and config are valid")
    }

    /// Active governor configuration.
    pub fn config(&self) -> &GovernorConfig {
        &self.config
    }

    /// Active effect ladder.
    pub fn ladder(&self) -> &EffectLadder {
        &self.ladder
    }

    /// Current discrete rung index (`0` = highest quality).
    pub fn rung_index(&self) -> usize {
        self.rung_index
    }

    /// Most recently classified bottleneck.
    pub fn bottleneck(&self) -> Bottleneck {
        self.bottleneck
    }

    /// Total quality transitions (`step_downs + step_ups + drs_adjustments`).
    pub fn total_transitions(&self) -> u64 {
        self.total_transitions
    }

    /// Current effective [`RenderSettings`], combining the active rung with continuous dynamic
    /// `render_scale` and guaranteeing `waves_physics_locked == true`.
    pub fn effective_settings(&self) -> RenderSettings {
        let mut settings = self.ladder.rungs[self.rung_index].settings;
        let top_scale = self.ladder.rungs[0].settings.render_scale.min(RENDER_SCALE_MAX);
        settings.render_scale = self.dynamic_render_scale.clamp(RENDER_SCALE_MIN, top_scale);
        settings.waves_physics_locked = RenderSettings::WAVES_PHYSICS_LOCKED;
        settings
    }

    /// Resets the governor back to rung `0` and clears all accumulated timing history.
    pub fn reset(&mut self) {
        self.rung_index = 0;
        self.dynamic_render_scale = self.ladder.rungs[0].settings.render_scale;
        self.frame_index = 0;
        self.over_budget_streak = 0;
        self.sustained_over_streak = 0;
        self.under_budget_streak = 0;
        self.cooldown_remaining = 0;
        self.bottleneck = Bottleneck::Balanced;
        self.total_transitions = 0;
        self.step_downs = 0;
        self.step_ups = 0;
        self.drs_adjustments = 0;
        let _ = self.telemetry_total.clear_window_with_ema(None);
        let _ = self.telemetry_cpu.clear_window_with_ema(None);
        let _ = self.telemetry_gpu.clear_window_with_ema(None);
        let _ = self.decision_gpu.clear_window_with_ema(None);
    }

    /// Produces a complete diagnostic [`GovernorState`] snapshot (computes exact `p50`/`p95`/`p99`
    /// over continuous telemetry windows).
    pub fn state(&mut self) -> GovernorState {
        let rung = &self.ladder.rungs[self.rung_index];
        GovernorState {
            frame_index: self.frame_index,
            rung_index: self.rung_index,
            rung_id: rung.id.clone(),
            active_tier: rung.tier,
            settings: self.effective_settings(),
            bottleneck: self.bottleneck,
            total_stats: self.telemetry_total.snapshot(),
            cpu_stats: self.telemetry_cpu.snapshot(),
            gpu_stats: self.telemetry_gpu.snapshot(),
            over_budget_streak: self.over_budget_streak,
            under_budget_streak: self.under_budget_streak,
            cooldown_remaining: self.cooldown_remaining,
            total_transitions: self.total_transitions,
            step_downs: self.step_downs,
            step_ups: self.step_ups,
            drs_adjustments: self.drs_adjustments,
        }
    }

    /// Records one completed frame's timings and returns the resulting [`GovernorAction`].
    ///
    /// Performs **zero heap allocations**. Rejects NaN, infinite, negative, or zero-total samples.
    pub fn record_frame(&mut self, sample: FrameSample) -> Result<GovernorAction, GovernorError> {
        sample.validate()?;

        self.telemetry_total.push(sample.total_ms)?;
        self.telemetry_cpu.push(sample.cpu_ms)?;
        self.telemetry_gpu.push(sample.gpu_ms)?;
        self.decision_gpu.push(sample.gpu_ms)?;
        self.frame_index = self.frame_index.saturating_add(1);

        let target = self.config.target_frame_ms;
        let gpu_ema = self.decision_gpu.ema_ms();
        let cpu_ema = self.telemetry_cpu.ema_ms();
        let total_ema = self.telemetry_total.ema_ms();

        let min_p95_samples = self.config.down_hold_frames.max(4) as usize;
        let gpu_p95_ready = self.decision_gpu.len() >= min_p95_samples;
        let gpu_p95 = if gpu_p95_ready { self.decision_gpu.snapshot().p95_ms } else { 0.0 };

        let gpu_over = gpu_ema > target * self.config.down_ema_ratio
            || (gpu_p95_ready && gpu_p95 > target * self.config.down_p95_ratio);
        let cpu_over = cpu_ema > target * self.config.cpu_bound_ratio;
        let total_over = total_ema > target * self.config.down_ema_ratio;

        self.bottleneck = if cpu_over && gpu_over {
            Bottleneck::BothBound
        } else if cpu_over || (total_over && !gpu_over && cpu_ema > gpu_ema) {
            Bottleneck::CpuBound
        } else if gpu_over {
            Bottleneck::GpuBound
        } else {
            Bottleneck::Balanced
        };

        // 1. Warmup window: gather initial samples before making decisions.
        if self.frame_index < u64::from(self.config.warmup_frames) {
            self.over_budget_streak = 0;
            self.sustained_over_streak = 0;
            self.under_budget_streak = 0;
            return Ok(GovernorAction::Hold);
        }

        // 2. CPU-bound protection: never degrade GPU mirror/shadows when CPU is the sole stall.
        if self.bottleneck == Bottleneck::CpuBound {
            self.over_budget_streak = 0;
            self.sustained_over_streak = 0;
            self.under_budget_streak = 0;
            if self.cooldown_remaining > 0 {
                self.cooldown_remaining -= 1;
            }
            return Ok(GovernorAction::CpuBoundWarning { cpu_ema_ms: cpu_ema, gpu_ema_ms: gpu_ema });
        }

        // 3. Cooldown timer: wait for newly applied GPU settings to propagate through the pipeline.
        if self.cooldown_remaining > 0 {
            self.cooldown_remaining -= 1;
            self.over_budget_streak = 0;
            self.sustained_over_streak = 0;
            if gpu_ema >= target * self.config.up_ema_ratio {
                self.under_budget_streak = 0;
            }
            return Ok(GovernorAction::Hold);
        }

        // 4. Two-tier downward reaction on GPU overrun:
        //    (a) Fast spike trigger (`EMA > target * down_ema_ratio` or `p95 > target * down_p95_ratio`)
        //    (b) Sustained VSync-miss guard (`EMA > target * 1.005` held for `4 * down_hold_frames`)
        //        so persistent 1-5% overruns do not miss VSync indefinitely while brief noise is ignored.
        if gpu_over {
            self.over_budget_streak = self.over_budget_streak.saturating_add(1);
            self.sustained_over_streak = self.sustained_over_streak.saturating_add(1);
            self.under_budget_streak = 0;
            if self.over_budget_streak >= self.config.down_hold_frames {
                return Ok(self.execute_step_down(gpu_ema));
            }
            return Ok(GovernorAction::Hold);
        }

        self.over_budget_streak = 0;
        if gpu_ema > target * 1.005 {
            self.sustained_over_streak = self.sustained_over_streak.saturating_add(1);
            self.under_budget_streak = 0;
            let sustained_limit = self.config.down_hold_frames.saturating_mul(4).max(10);
            if self.sustained_over_streak >= sustained_limit {
                return Ok(self.execute_step_down(gpu_ema));
            }
            return Ok(GovernorAction::Hold);
        }
        self.sustained_over_streak = 0;

        // 5. Conservative upward recovery on sustained GPU + total-frame headroom.
        let top_scale = self.ladder.rungs[0].settings.render_scale;
        let already_at_top = self.rung_index == 0 && self.dynamic_render_scale >= top_scale - 1e-9;
        if already_at_top {
            self.under_budget_streak = 0;
            return Ok(GovernorAction::Hold);
        }

        let gpu_under = gpu_ema < target * self.config.up_ema_ratio
            && (!gpu_p95_ready || gpu_p95 < target * self.config.up_p95_ratio)
            && total_ema < target * self.config.up_p95_ratio;

        if gpu_under {
            self.under_budget_streak = self.under_budget_streak.saturating_add(1).min(self.config.up_hold_frames);
            if self.under_budget_streak >= self.config.up_hold_frames {
                return Ok(self.try_execute_step_up(gpu_ema));
            }
        } else {
            // Inside the hysteresis deadband: hold steady and reset recovery streak.
            self.under_budget_streak = 0;
        }

        Ok(GovernorAction::Hold)
    }

    /// Executes one downward quality adjustment, honoring `LOOK-PLAN.md` priority order and
    /// continuous DRS when enabled at or beyond `engage_at_tier`.
    fn execute_step_down(&mut self, gpu_ema: f64) -> GovernorAction {
        let drs = self.ladder.dynamic_resolution;
        let curr_tier = self.ladder.rungs[self.rung_index].tier;
        let has_next = self.rung_index + 1 < self.ladder.rungs.len();
        let next_rung = if has_next { Some(&self.ladder.rungs[self.rung_index + 1]) } else { None };

        // Check whether continuous DRS should lower render_scale now.
        let drs_active_now = drs.enabled
            && self.dynamic_render_scale > drs.min_scale + 1e-9
            && (curr_tier >= drs.engage_at_tier
                || next_rung.is_some_and(|next| {
                    next.tier >= drs.engage_at_tier && self.dynamic_render_scale > next.settings.render_scale + 1e-9
                }));

        if drs_active_now {
            let entering_render_scale_rung = next_rung.filter(|next| {
                next.tier == DegradationTier::RenderScale
                    && self.dynamic_render_scale > next.settings.render_scale + 1e-9
            });
            let floor = match entering_render_scale_rung {
                Some(next) => next.settings.render_scale.max(drs.min_scale),
                None => drs.min_scale,
            };

            let old_scale = self.dynamic_render_scale;
            let desired_target_gpu = self.config.target_frame_ms * 0.95;
            let new_scale = drs.solve_step_down_scale(old_scale, gpu_ema, desired_target_gpu, floor);

            if new_scale < old_scale - 1e-9 {
                let predicted_new_gpu = drs.predict_gpu_ms(old_scale, gpu_ema, new_scale);
                let saved_ms = (gpu_ema - predicted_new_gpu).max(0.0);
                self.dynamic_render_scale = new_scale;

                // If DRS reached the next RenderScale rung's exact render_scale, advance rung_index too.
                if let Some(next) = entering_render_scale_rung
                    && new_scale <= next.settings.render_scale + 1e-9
                {
                    let from_rung = self.rung_index;
                    let to_rung = self.rung_index + 1;
                    let tier = next.tier;
                    let rung_savings = next.predicted_savings_ms;
                    self.rung_index = to_rung;
                    self.dynamic_render_scale = next.settings.render_scale;
                    self.after_down_transition((gpu_ema - rung_savings).max(0.0), false);
                    return GovernorAction::StepDown { from_rung, to_rung, tier, predicted_savings_ms: rung_savings };
                }

                self.after_down_transition(predicted_new_gpu, true);
                return GovernorAction::AdjustRenderScale {
                    from_scale: old_scale,
                    to_scale: new_scale,
                    predicted_delta_ms: -saved_ms,
                };
            }
        }

        // Otherwise step down one discrete ladder rung if available.
        if has_next {
            let from_rung = self.rung_index;
            let to_rung = self.rung_index + 1;
            let next = &self.ladder.rungs[to_rung];
            let tier = next.tier;
            let savings = next.predicted_savings_ms;
            let next_scale = next.settings.render_scale;

            self.rung_index = to_rung;
            self.dynamic_render_scale = self.dynamic_render_scale.min(next_scale);
            self.after_down_transition((gpu_ema - savings).max(0.0), false);

            GovernorAction::StepDown { from_rung, to_rung, tier, predicted_savings_ms: savings }
        } else {
            self.over_budget_streak = 0;
            GovernorAction::AtFloor { gpu_ema_ms: gpu_ema, target_ms: self.config.target_frame_ms }
        }
    }

    /// Attempts one conservative upward quality recovery step, verifying that predicted restored
    /// GPU cost fits inside `target_frame_ms * up_headroom_margin_ratio`.
    fn try_execute_step_up(&mut self, gpu_ema: f64) -> GovernorAction {
        let drs = self.ladder.dynamic_resolution;
        let headroom_cap = self.config.target_frame_ms * self.config.up_headroom_margin_ratio;
        let curr_nominal_scale = self.ladder.rungs[self.rung_index].settings.render_scale;

        // 1. First recover any continuous DRS reduction below the active rung's nominal scale.
        if drs.enabled && self.dynamic_render_scale < curr_nominal_scale - 1e-9 {
            if let Some(new_scale) =
                drs.solve_step_up_scale(self.dynamic_render_scale, gpu_ema, headroom_cap, curr_nominal_scale)
            {
                let old_scale = self.dynamic_render_scale;
                let predicted_new_gpu = drs.predict_gpu_ms(old_scale, gpu_ema, new_scale);
                let delta_ms = (predicted_new_gpu - gpu_ema).max(0.0);
                self.dynamic_render_scale = new_scale;
                self.after_up_transition(predicted_new_gpu, true);
                return GovernorAction::AdjustRenderScale {
                    from_scale: old_scale,
                    to_scale: new_scale,
                    predicted_delta_ms: delta_ms,
                };
            }
            return GovernorAction::Hold;
        }

        // 2. Recover up one discrete rung if we are below rung 0.
        if self.rung_index == 0 {
            return GovernorAction::Hold;
        }

        let from_rung = self.rung_index;
        let to_rung = self.rung_index - 1;
        let curr_tier = self.ladder.rungs[from_rung].tier;
        let curr_rung_savings = self.ladder.rungs[from_rung].predicted_savings_ms;
        let upper_scale = self.ladder.rungs[to_rung].settings.render_scale;
        let upper_tier = self.ladder.rungs[to_rung].tier;

        // If stepping up out of a RenderScale rung across a wide scale gap, smoothly step render_scale
        // via DRS before completing the rung transition.
        if drs.enabled
            && curr_tier == DegradationTier::RenderScale
            && upper_scale > self.dynamic_render_scale + drs.max_step_up + 1e-9
        {
            if let Some(new_scale) =
                drs.solve_step_up_scale(self.dynamic_render_scale, gpu_ema, headroom_cap, upper_scale)
            {
                let old_scale = self.dynamic_render_scale;
                let predicted_new_gpu = drs.predict_gpu_ms(old_scale, gpu_ema, new_scale);
                let delta_ms = (predicted_new_gpu - gpu_ema).max(0.0);
                self.dynamic_render_scale = new_scale;
                self.after_up_transition(predicted_new_gpu, true);
                return GovernorAction::AdjustRenderScale {
                    from_scale: old_scale,
                    to_scale: new_scale,
                    predicted_delta_ms: delta_ms,
                };
            }
            return GovernorAction::Hold;
        }

        // Compute predicted restored GPU cost for stepping up into `to_rung`.
        let restored_cost_ms = if drs.enabled
            && curr_tier == DegradationTier::RenderScale
            && upper_scale > self.dynamic_render_scale + 1e-9
        {
            let pixel_delta = (drs.predict_gpu_ms(self.dynamic_render_scale, gpu_ema, upper_scale) - gpu_ema).max(0.0);
            pixel_delta.min(curr_rung_savings)
        } else {
            curr_rung_savings
        };

        if gpu_ema + restored_cost_ms <= headroom_cap {
            self.rung_index = to_rung;
            self.dynamic_render_scale = upper_scale;
            self.after_up_transition(gpu_ema + restored_cost_ms, false);
            GovernorAction::StepUp {
                from_rung,
                to_rung,
                tier: upper_tier,
                predicted_restored_cost_ms: restored_cost_ms,
            }
        } else {
            GovernorAction::Hold
        }
    }

    fn after_down_transition(&mut self, seeded_gpu_ema_ms: f64, is_drs: bool) {
        self.over_budget_streak = 0;
        self.sustained_over_streak = 0;
        self.under_budget_streak = 0;
        self.cooldown_remaining = self.config.cooldown_after_down_frames;
        self.total_transitions = self.total_transitions.saturating_add(1);
        if is_drs {
            self.drs_adjustments = self.drs_adjustments.saturating_add(1);
        } else {
            self.step_downs = self.step_downs.saturating_add(1);
        }
        let _ = self.decision_gpu.clear_window_with_ema(Some(seeded_gpu_ema_ms.max(0.0)));
    }

    fn after_up_transition(&mut self, seeded_gpu_ema_ms: f64, is_drs: bool) {
        self.over_budget_streak = 0;
        self.sustained_over_streak = 0;
        self.total_transitions = self.total_transitions.saturating_add(1);
        if is_drs {
            self.drs_adjustments = self.drs_adjustments.saturating_add(1);
            // First DRS recovery step waited the full `up_hold_frames`; pace subsequent small
            // continuous scale nudges smoothly while resetting immediately on deadband entry.
            self.cooldown_remaining =
                (self.config.cooldown_after_up_frames / 3).max(4).min(self.config.cooldown_after_up_frames);
            self.under_budget_streak = (self.config.up_hold_frames * 3) / 4;
        } else {
            self.step_ups = self.step_ups.saturating_add(1);
            self.cooldown_remaining = self.config.cooldown_after_up_frames;
            self.under_budget_streak = 0;
        }
        let _ = self.decision_gpu.clear_window_with_ema(Some(seeded_gpu_ema_ms.max(0.0)));
    }
}
