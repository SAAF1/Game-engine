//! Deterministic asymmetric-hysteresis frame-time governor.
//!
//! Reacts within <= 1 s to 1.5x–2x GPU surges via single-rung / bounded-DRS fast cascades,
//! rejects single-frame freeze hitches, adapts to variable cadence (`total_ms`), and uses
//! observed-cost bounce damping to prevent limit-cycle pumping.

use crate::budget::{FrameStats, FrameStatsSnapshot, STATS_WINDOW_MAX, STATS_WINDOW_MIN};
use crate::error::{
    GovernorError, require_non_negative, require_ordered, require_positive, require_range, require_range_u32,
    require_range_usize, require_strictly_ordered,
};
use crate::ladder::{DegradationTier, EffectLadder, QualityPreset, RENDER_SCALE_MAX, RENDER_SCALE_MIN, RenderSettings};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameSample {
    pub cpu_ms: f64,
    pub gpu_ms: f64,
    pub total_ms: f64,
}

impl FrameSample {
    pub fn new(cpu_ms: f64, gpu_ms: f64, total_ms: f64) -> Result<Self, GovernorError> {
        let s = Self { cpu_ms, gpu_ms, total_ms };
        s.validate()?;
        Ok(s)
    }

    pub fn from_wall_and_cpu(cpu_ms: f64, total_ms: f64) -> Result<Self, GovernorError> {
        require_non_negative("cpu_ms", cpu_ms)?;
        require_positive("total_ms", total_ms)?;
        Ok(Self { cpu_ms, gpu_ms: if total_ms > cpu_ms { total_ms } else { 0.0 }, total_ms })
    }

    pub fn validate(&self) -> Result<(), GovernorError> {
        require_non_negative("cpu_ms", self.cpu_ms)?;
        require_non_negative("gpu_ms", self.gpu_ms)?;
        require_positive("total_ms", self.total_ms)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Bottleneck {
    #[default]
    Balanced,
    GpuBound,
    CpuBound,
    BothBound,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum GovernorAction {
    Hold,
    CpuBoundWarning { cpu_ema_ms: f64, gpu_ema_ms: f64 },
    AdjustRenderScale { from_scale: f64, to_scale: f64, predicted_delta_ms: f64 },
    StepDown { from_rung: usize, to_rung: usize, tier: DegradationTier, predicted_savings_ms: f64 },
    StepUp { from_rung: usize, to_rung: usize, tier: DegradationTier, predicted_restored_cost_ms: f64 },
    AtFloor { gpu_ema_ms: f64, target_ms: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GovernorConfig {
    pub target_frame_ms: f64,
    pub stats_window_frames: usize,
    pub ema_alpha: f64,
    pub down_ema_ratio: f64,
    pub down_p95_ratio: f64,
    pub up_ema_ratio: f64,
    pub up_p95_ratio: f64,
    pub up_headroom_margin_ratio: f64,
    pub down_hold_frames: u32,
    pub up_hold_frames: u32,
    pub cooldown_after_down_frames: u32,
    pub cooldown_after_up_frames: u32,
    pub cpu_bound_ratio: f64,
    pub warmup_frames: u32,
}

impl GovernorConfig {
    pub fn from_ron(ron_str: &str) -> Result<Self, GovernorError> {
        let cfg: Self = ron::from_str(ron_str)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn to_ron(&self) -> Result<String, GovernorError> {
        self.validate()?;
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new().struct_names(true))?)
    }

    pub fn for_preset(preset: QualityPreset) -> Self {
        let (win, alpha, d_hold, u_hold, d_cd, u_cd, warm) = match preset {
            QualityPreset::Beautiful => (60, 0.25, 3, 30, 2, 20, 3),
            QualityPreset::Smooth | QualityPreset::DesktopUltra => (90, 0.20, 5, 60, 4, 40, 4),
        };
        let cfg = Self {
            target_frame_ms: preset.target_frame_ms(),
            stats_window_frames: win,
            ema_alpha: alpha,
            down_ema_ratio: 1.05,
            down_p95_ratio: 1.12,
            up_ema_ratio: 0.85,
            up_p95_ratio: 0.92,
            up_headroom_margin_ratio: 0.93,
            down_hold_frames: d_hold,
            up_hold_frames: u_hold,
            cooldown_after_down_frames: d_cd,
            cooldown_after_up_frames: u_cd,
            cpu_bound_ratio: 1.02,
            warmup_frames: warm,
        };
        debug_assert!(cfg.validate().is_ok());
        cfg
    }

    pub fn validate(&self) -> Result<(), GovernorError> {
        require_range_usize("stats_window_frames", self.stats_window_frames, STATS_WINDOW_MIN, STATS_WINDOW_MAX)?;
        for (f, v, lo, hi) in [
            ("target_frame_ms", self.target_frame_ms, 1.0, 200.0),
            ("ema_alpha", self.ema_alpha, 0.01, 1.0),
            ("down_ema_ratio", self.down_ema_ratio, 1.0, 2.0),
            ("down_p95_ratio", self.down_p95_ratio, 1.0, 3.0),
            ("up_ema_ratio", self.up_ema_ratio, 0.10, 0.99),
            ("up_p95_ratio", self.up_p95_ratio, 0.10, 1.0),
            ("up_headroom_margin_ratio", self.up_headroom_margin_ratio, 0.10, 1.0),
            ("cpu_bound_ratio", self.cpu_bound_ratio, 0.80, 2.0),
        ] {
            require_range(f, v, lo, hi)?;
        }
        require_ordered("down_ema_ratio", self.down_ema_ratio, "down_p95_ratio", self.down_p95_ratio)?;
        require_ordered("up_ema_ratio", self.up_ema_ratio, "up_p95_ratio", self.up_p95_ratio)?;
        require_ordered("up_ema_ratio", self.up_ema_ratio, "up_headroom_margin_ratio", self.up_headroom_margin_ratio)?;
        require_strictly_ordered("up_ema_ratio", self.up_ema_ratio, "down_ema_ratio", self.down_ema_ratio)?;
        for (f, v, lo, hi) in [
            ("down_hold_frames", self.down_hold_frames, 1, 120),
            ("up_hold_frames", self.up_hold_frames, 1, 600),
            ("cooldown_after_down_frames", self.cooldown_after_down_frames, 0, 300),
            ("cooldown_after_up_frames", self.cooldown_after_up_frames, 0, 600),
            ("warmup_frames", self.warmup_frames, 1, 120),
        ] {
            require_range_u32(f, v, lo, hi)?;
        }
        Ok(())
    }
}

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

#[derive(Clone, Debug, Default)]
struct Runtime {
    rung_index: usize,
    dynamic_render_scale: f64,
    frame_index: u64,
    over_budget_streak: u32,
    over_budget_ms: f64,
    raw_over_streak: u32,
    sustained_over_streak: u32,
    under_budget_streak: u32,
    cooldown_remaining: u32,
    active_overload: bool,
    last_step_up: Option<(usize, f64, u64)>,
    up_backoff_mult: u32,
    stable_frames: u32,
    bottleneck: Bottleneck,
    step_downs: u64,
    step_ups: u64,
    drs_adjustments: u64,
}

impl Runtime {
    fn fresh(initial_scale: f64) -> Self {
        Self { dynamic_render_scale: initial_scale, up_backoff_mult: 1, ..Default::default() }
    }
    fn total_transitions(&self) -> u64 {
        self.step_downs.saturating_add(self.step_ups).saturating_add(self.drs_adjustments)
    }
    fn clear_streaks(&mut self) {
        self.over_budget_streak = 0;
        self.over_budget_ms = 0.0;
        self.sustained_over_streak = 0;
        self.under_budget_streak = 0;
    }
}

const TOT: usize = 0;
const CPU: usize = 1;
const GPU: usize = 2;
const DEC: usize = 3;

/// Deterministic, zero-allocation-per-frame adaptive quality governor.
#[derive(Clone, Debug)]
pub struct FrameGovernor {
    config: GovernorConfig,
    ladder: EffectLadder,
    rt: Runtime,
    observed_rung_cost_ms: Vec<f64>,
    stats: [FrameStats; 4],
}

impl FrameGovernor {
    pub fn new(config: GovernorConfig, ladder: EffectLadder) -> Result<Self, GovernorError> {
        config.validate()?;
        ladder.validate()?;
        let (win, alpha) = (config.stats_window_frames, config.ema_alpha);
        let init_scale = ladder.rungs[0].settings.render_scale;
        let n = ladder.len();
        Ok(Self {
            config,
            ladder,
            rt: Runtime::fresh(init_scale),
            observed_rung_cost_ms: vec![0.0; n],
            stats: [
                FrameStats::new(win, alpha)?,
                FrameStats::new(win, alpha)?,
                FrameStats::new(win, alpha)?,
                FrameStats::new(win, alpha)?,
            ],
        })
    }

    pub fn for_preset(preset: QualityPreset) -> Self {
        Self::new(GovernorConfig::for_preset(preset), EffectLadder::for_preset(preset))
            .expect("built-in preset ladder and config are valid")
    }

    pub fn config(&self) -> &GovernorConfig {
        &self.config
    }
    pub fn ladder(&self) -> &EffectLadder {
        &self.ladder
    }
    pub fn rung_index(&self) -> usize {
        self.rt.rung_index
    }
    pub fn bottleneck(&self) -> Bottleneck {
        self.rt.bottleneck
    }
    pub fn total_transitions(&self) -> u64 {
        self.rt.total_transitions()
    }

    pub fn effective_settings(&self) -> RenderSettings {
        let mut s = self.ladder.rungs[self.rt.rung_index].settings;
        let top = self.ladder.rungs[0].settings.render_scale.min(RENDER_SCALE_MAX);
        s.render_scale = self.rt.dynamic_render_scale.clamp(RENDER_SCALE_MIN, top);
        s.waves_physics_locked = RenderSettings::WAVES_PHYSICS_LOCKED;
        s
    }

    pub fn reset(&mut self) {
        self.rt = Runtime::fresh(self.ladder.rungs[0].settings.render_scale);
        self.observed_rung_cost_ms.fill(0.0);
        for s in &mut self.stats {
            let _ = s.clear_window_with_ema(None);
        }
    }

    pub fn state(&mut self) -> GovernorState {
        let rung = &self.ladder.rungs[self.rt.rung_index];
        GovernorState {
            frame_index: self.rt.frame_index,
            rung_index: self.rt.rung_index,
            rung_id: rung.id.clone(),
            active_tier: rung.tier,
            settings: self.effective_settings(),
            bottleneck: self.rt.bottleneck,
            total_stats: self.stats[TOT].snapshot(),
            cpu_stats: self.stats[CPU].snapshot(),
            gpu_stats: self.stats[GPU].snapshot(),
            over_budget_streak: self.rt.over_budget_streak,
            under_budget_streak: self.rt.under_budget_streak,
            cooldown_remaining: self.rt.cooldown_remaining,
            total_transitions: self.rt.total_transitions(),
            step_downs: self.rt.step_downs,
            step_ups: self.rt.step_ups,
            drs_adjustments: self.rt.drs_adjustments,
        }
    }

    /// Records one frame's timings with zero heap allocations and returns the control decision.
    pub fn record_frame(&mut self, sample: FrameSample) -> Result<GovernorAction, GovernorError> {
        sample.validate()?;
        let target = self.config.target_frame_ms;

        // Damp isolated 1-frame freeze spikes (> 1.5x target on streak == 1) in the control filter.
        let still_over_target = sample.gpu_ms > target;
        let raw_over = sample.gpu_ms > target * 1.005;
        self.rt.raw_over_streak = if raw_over { self.rt.raw_over_streak.saturating_add(1) } else { 0 };
        if !still_over_target {
            self.rt.active_overload = false;
        }
        let filtered_gpu = if self.rt.raw_over_streak == 1 && !self.rt.active_overload {
            sample.gpu_ms.min(target * 1.5)
        } else {
            sample.gpu_ms
        };

        self.stats[TOT].push(sample.total_ms)?;
        self.stats[CPU].push(sample.cpu_ms)?;
        self.stats[GPU].push(sample.gpu_ms)?;
        self.stats[DEC].push(filtered_gpu)?;
        self.rt.frame_index = self.rt.frame_index.saturating_add(1);

        let (gpu_ema, cpu_ema, total_ema) =
            (self.stats[DEC].ema_ms(), self.stats[CPU].ema_ms(), self.stats[TOT].ema_ms());
        let p95_ready = self.stats[DEC].len() >= self.config.down_hold_frames.max(4) as usize;
        let gpu_p95 = if p95_ready { self.stats[DEC].snapshot().p95_ms } else { 0.0 };

        let gpu_over = gpu_ema > target * self.config.down_ema_ratio
            || (p95_ready && gpu_p95 > target * self.config.down_p95_ratio);
        let cpu_over = cpu_ema > target * self.config.cpu_bound_ratio;
        let total_over = total_ema > target * self.config.down_ema_ratio;

        self.rt.bottleneck = if cpu_over && (gpu_over || self.rt.active_overload) {
            Bottleneck::BothBound
        } else if cpu_over || (total_over && !gpu_over && !self.rt.active_overload && cpu_ema > gpu_ema) {
            Bottleneck::CpuBound
        } else if gpu_over || self.rt.active_overload {
            Bottleneck::GpuBound
        } else {
            Bottleneck::Balanced
        };

        if self.rt.frame_index < u64::from(self.config.warmup_frames) {
            self.rt.clear_streaks();
            return Ok(GovernorAction::Hold);
        }
        if self.rt.bottleneck == Bottleneck::CpuBound {
            self.rt.clear_streaks();
            self.rt.active_overload = false;
            self.rt.cooldown_remaining = self.rt.cooldown_remaining.saturating_sub(1);
            return Ok(GovernorAction::CpuBoundWarning { cpu_ema_ms: cpu_ema, gpu_ema_ms: gpu_ema });
        }
        if self.rt.cooldown_remaining > 0 {
            self.rt.cooldown_remaining -= 1;
            self.rt.over_budget_streak = 0;
            self.rt.over_budget_ms = 0.0;
            self.rt.sustained_over_streak = 0;
            if gpu_ema >= target * self.config.up_ema_ratio {
                self.rt.under_budget_streak = 0;
            }
            return Ok(GovernorAction::Hold);
        }

        // Fast-path continued-overload cascade (1 settle frame + 1 confirm frame per rung/DRS step).
        if self.rt.active_overload && still_over_target {
            return Ok(self.execute_step_down(gpu_ema.max(sample.gpu_ms)));
        }

        // Initial overrun detection: Tier A (fast spike + cadence-aware wall-clock hold), Tier B (VSync miss).
        if gpu_over && raw_over {
            self.rt.over_budget_streak = self.rt.over_budget_streak.saturating_add(1);
            self.rt.over_budget_ms += sample.total_ms;
            self.rt.sustained_over_streak = self.rt.sustained_over_streak.saturating_add(1);
            self.rt.under_budget_streak = 0;
            self.rt.stable_frames = 0;
            let down_hold_ms = f64::from(self.config.down_hold_frames) * target;
            if self.rt.over_budget_streak >= self.config.down_hold_frames
                || (self.rt.over_budget_streak >= 2 && self.rt.over_budget_ms >= down_hold_ms)
            {
                return Ok(self.execute_step_down(gpu_ema.max(sample.gpu_ms)));
            }
            return Ok(GovernorAction::Hold);
        }

        self.rt.over_budget_streak = 0;
        self.rt.over_budget_ms = 0.0;
        if gpu_ema > target * 1.005 && raw_over {
            self.rt.sustained_over_streak = self.rt.sustained_over_streak.saturating_add(1);
            self.rt.under_budget_streak = 0;
            self.rt.stable_frames = 0;
            if self.rt.sustained_over_streak >= self.config.down_hold_frames.saturating_mul(4).max(10) {
                return Ok(self.execute_step_down(gpu_ema.max(sample.gpu_ms)));
            }
            return Ok(GovernorAction::Hold);
        }
        self.rt.sustained_over_streak = 0;

        self.rt.stable_frames = self.rt.stable_frames.saturating_add(1);
        if self.rt.up_backoff_mult > 1 && self.rt.stable_frames >= self.config.up_hold_frames.saturating_mul(4) {
            self.rt.up_backoff_mult = 1;
        }

        let top_scale = self.ladder.rungs[0].settings.render_scale;
        if self.rt.rung_index == 0 && self.rt.dynamic_render_scale >= top_scale - 1e-9 {
            self.rt.under_budget_streak = 0;
            return Ok(GovernorAction::Hold);
        }

        let gpu_under = gpu_ema < target * self.config.up_ema_ratio
            && (!p95_ready || gpu_p95 < target * self.config.up_p95_ratio)
            && total_ema < target * self.config.up_p95_ratio;
        let req_up = self.config.up_hold_frames.saturating_mul(self.rt.up_backoff_mult);
        if gpu_under {
            self.rt.under_budget_streak = self.rt.under_budget_streak.saturating_add(1).min(req_up);
            if self.rt.under_budget_streak >= req_up {
                return Ok(self.try_execute_step_up(gpu_ema));
            }
        } else {
            self.rt.under_budget_streak = 0;
        }
        Ok(GovernorAction::Hold)
    }

    fn execute_step_down(&mut self, gpu_ms: f64) -> GovernorAction {
        let drs = self.ladder.dynamic_resolution;
        let curr_tier = self.ladder.rungs[self.rt.rung_index].tier;
        let next_rung = self.ladder.rungs.get(self.rt.rung_index + 1);

        let drs_active = drs.enabled
            && self.rt.dynamic_render_scale > drs.min_scale + 1e-9
            && (curr_tier >= drs.engage_at_tier
                || next_rung.is_some_and(|n| {
                    n.tier >= drs.engage_at_tier && self.rt.dynamic_render_scale > n.settings.render_scale + 1e-9
                }));

        if drs_active {
            let entering_rs = next_rung.filter(|n| {
                n.tier == DegradationTier::RenderScale && self.rt.dynamic_render_scale > n.settings.render_scale + 1e-9
            });
            let floor = entering_rs.map_or(drs.min_scale, |n| n.settings.render_scale.max(drs.min_scale));
            let old_scale = self.rt.dynamic_render_scale;
            let new_scale = drs.solve_step_down_scale(old_scale, gpu_ms, self.config.target_frame_ms * 0.95, floor);

            if new_scale < old_scale - 1e-9 {
                let predicted = drs.predict_gpu_ms(old_scale, gpu_ms, new_scale);
                self.rt.dynamic_render_scale = new_scale;
                if let Some(next) = entering_rs
                    && new_scale <= next.settings.render_scale + 1e-9
                {
                    let (tier, savings, scale) = (next.tier, next.predicted_savings_ms, next.settings.render_scale);
                    return self.commit_rung_down(gpu_ms, tier, savings, scale);
                }
                self.after_down(predicted, true);
                return GovernorAction::AdjustRenderScale {
                    from_scale: old_scale,
                    to_scale: new_scale,
                    predicted_delta_ms: -(gpu_ms - predicted).max(0.0),
                };
            }
        }

        if let Some(next) = next_rung {
            let (tier, savings, scale) = (next.tier, next.predicted_savings_ms, next.settings.render_scale);
            self.commit_rung_down(gpu_ms, tier, savings, self.rt.dynamic_render_scale.min(scale))
        } else {
            self.rt.over_budget_streak = 0;
            self.rt.over_budget_ms = 0.0;
            self.rt.active_overload = false;
            GovernorAction::AtFloor { gpu_ema_ms: gpu_ms, target_ms: self.config.target_frame_ms }
        }
    }

    fn commit_rung_down(&mut self, gpu_ms: f64, tier: DegradationTier, savings: f64, scale: f64) -> GovernorAction {
        let (from_rung, to_rung) = (self.rt.rung_index, self.rt.rung_index + 1);
        let bounce_win = u64::from(self.config.up_hold_frames).saturating_mul(2);
        if let Some((bounced, gpu_before, up_frame)) = self.rt.last_step_up
            && bounced == to_rung
            && self.rt.frame_index.saturating_sub(up_frame) <= bounce_win
        {
            self.observed_rung_cost_ms[to_rung] =
                self.observed_rung_cost_ms[to_rung].max((gpu_ms - gpu_before).max(savings));
            self.rt.up_backoff_mult = self.rt.up_backoff_mult.saturating_mul(2).min(8);
            self.rt.last_step_up = None;
        }
        self.rt.rung_index = to_rung;
        self.rt.dynamic_render_scale = scale;
        self.after_down((gpu_ms - savings).max(0.0), false);
        GovernorAction::StepDown { from_rung, to_rung, tier, predicted_savings_ms: savings }
    }

    fn try_execute_step_up(&mut self, gpu_ema: f64) -> GovernorAction {
        let drs = self.ladder.dynamic_resolution;
        let headroom_cap = self.config.target_frame_ms * self.config.up_headroom_margin_ratio;
        let curr_scale = self.ladder.rungs[self.rt.rung_index].settings.render_scale;

        if drs.enabled && self.rt.dynamic_render_scale < curr_scale - 1e-9 {
            return self.try_drs_step_up(gpu_ema, headroom_cap, curr_scale);
        }
        if self.rt.rung_index == 0 {
            return GovernorAction::Hold;
        }

        let (from_rung, to_rung) = (self.rt.rung_index, self.rt.rung_index - 1);
        let (curr, upper) = (&self.ladder.rungs[from_rung], &self.ladder.rungs[to_rung]);
        let (curr_tier, curr_savings, upper_scale, upper_tier) =
            (curr.tier, curr.predicted_savings_ms, upper.settings.render_scale, upper.tier);

        if drs.enabled
            && curr_tier == DegradationTier::RenderScale
            && upper_scale > self.rt.dynamic_render_scale + drs.max_step_up + 1e-9
        {
            return self.try_drs_step_up(gpu_ema, headroom_cap, upper_scale);
        }

        let nominal = if drs.enabled
            && curr_tier == DegradationTier::RenderScale
            && upper_scale > self.rt.dynamic_render_scale + 1e-9
        {
            (drs.predict_gpu_ms(self.rt.dynamic_render_scale, gpu_ema, upper_scale) - gpu_ema)
                .max(0.0)
                .min(curr_savings)
        } else {
            curr_savings
        };
        let cost = nominal.max(self.observed_rung_cost_ms[from_rung]);

        if gpu_ema + cost <= headroom_cap {
            self.rt.last_step_up = Some((from_rung, gpu_ema, self.rt.frame_index));
            self.rt.rung_index = to_rung;
            self.rt.dynamic_render_scale = upper_scale;
            self.after_up(gpu_ema + cost, false);
            GovernorAction::StepUp { from_rung, to_rung, tier: upper_tier, predicted_restored_cost_ms: cost }
        } else {
            GovernorAction::Hold
        }
    }

    fn try_drs_step_up(&mut self, gpu_ema: f64, headroom_cap: f64, upper_bound: f64) -> GovernorAction {
        let drs = self.ladder.dynamic_resolution;
        let Some(new_scale) = drs.solve_step_up_scale(self.rt.dynamic_render_scale, gpu_ema, headroom_cap, upper_bound)
        else {
            return GovernorAction::Hold;
        };
        let old_scale = self.rt.dynamic_render_scale;
        let predicted = drs.predict_gpu_ms(old_scale, gpu_ema, new_scale);
        self.rt.dynamic_render_scale = new_scale;
        self.after_up(predicted, true);
        GovernorAction::AdjustRenderScale {
            from_scale: old_scale,
            to_scale: new_scale,
            predicted_delta_ms: (predicted - gpu_ema).max(0.0),
        }
    }

    fn after_down(&mut self, seeded_ema: f64, is_drs: bool) {
        self.rt.clear_streaks();
        self.rt.stable_frames = 0;
        self.rt.active_overload = true;
        self.rt.cooldown_remaining = self.config.cooldown_after_down_frames.min(1);
        if is_drs {
            self.rt.drs_adjustments = self.rt.drs_adjustments.saturating_add(1);
        } else {
            self.rt.step_downs = self.rt.step_downs.saturating_add(1);
        }
        let _ = self.stats[DEC].clear_window_with_ema(Some(seeded_ema.max(0.0)));
    }

    fn after_up(&mut self, seeded_ema: f64, is_drs: bool) {
        self.rt.over_budget_streak = 0;
        self.rt.over_budget_ms = 0.0;
        self.rt.sustained_over_streak = 0;
        self.rt.active_overload = false;
        if is_drs {
            self.rt.drs_adjustments = self.rt.drs_adjustments.saturating_add(1);
            self.rt.cooldown_remaining =
                (self.config.cooldown_after_up_frames / 3).max(4).min(self.config.cooldown_after_up_frames);
            self.rt.under_budget_streak = (self.config.up_hold_frames * 3) / 4;
        } else {
            self.rt.step_ups = self.rt.step_ups.saturating_add(1);
            self.rt.cooldown_remaining = self.config.cooldown_after_up_frames;
            self.rt.under_budget_streak = 0;
        }
        let _ = self.stats[DEC].clear_window_with_ema(Some(seeded_ema.max(0.0)));
    }
}
