//! Allocation-free rolling frame-time statistics and hard VRAM texture budget enforcement.

use crate::error::{
    GovernorError, require_finite, require_non_negative, require_range, require_range_u32, require_range_usize,
};
use crate::ladder::{
    DESKTOP_ULTRA_TEXTURE_BUDGET_MB, M1_TEXTURE_BUDGET_MB, TEXTURE_BUDGET_MAX_MB, TEXTURE_BUDGET_MIN_MB,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Bytes per mebibyte (`1024 * 1024`).
pub const BYTES_PER_MIB: u64 = 1_048_576;

/// Minimum rolling window capacity for [`FrameStats`].
pub const STATS_WINDOW_MIN: usize = 4;
/// Maximum rolling window capacity for [`FrameStats`].
pub const STATS_WINDOW_MAX: usize = 4_096;

/// Pressure threshold (fraction of budget) at which mipmap bias steps to `+1`.
pub const TEXTURE_PRESSURE_HIGH: f64 = 0.85;
/// Pressure threshold (fraction of budget) at which mipmap bias steps to `+2`.
pub const TEXTURE_PRESSURE_CRITICAL: f64 = 0.95;

/// Read-only statistical summary of a rolling [`FrameStats`] ring buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FrameStatsSnapshot {
    /// Number of samples currently held in the rolling window (`<= window_capacity`).
    pub sample_count: usize,
    /// Most recent sample pushed, in milliseconds (`0.0` if empty).
    pub last_ms: f64,
    /// Exponential moving average, in milliseconds (`0.0` if empty).
    pub ema_ms: f64,
    /// Minimum sample in the rolling window, in milliseconds (`0.0` if empty).
    pub min_ms: f64,
    /// Maximum sample in the rolling window, in milliseconds (`0.0` if empty).
    pub max_ms: f64,
    /// Exact 50th percentile (median) over the rolling window, in milliseconds.
    pub p50_ms: f64,
    /// Exact 95th percentile over the rolling window, in milliseconds.
    pub p95_ms: f64,
    /// Exact 99th percentile over the rolling window, in milliseconds.
    pub p99_ms: f64,
}

/// Fixed-capacity rolling ring buffer computing exact `p50`, `p95`, `p99`, and `ema_ms`
/// with **zero heap allocations per frame**.
///
/// Both the ring buffer and the percentile sort scratchpad are allocated once in
/// [`FrameStats::new`]. Percentiles use the NIST / R-7 linear interpolation definition:
/// for sorted samples `x[0..n]` and quantile `q in [0, 1]`,
/// `h = q * (n - 1)`, `P_q = x[floor(h)] + (h - floor(h)) * (x[ceil(h)] - x[floor(h)])`.
#[derive(Clone, Debug)]
pub struct FrameStats {
    ring: Vec<f64>,
    scratch: Vec<f64>,
    capacity: usize,
    head: usize,
    len: usize,
    ema_alpha: f64,
    ema_ms: f64,
    has_ema: bool,
    last_ms: f64,
}

impl FrameStats {
    /// Creates a new rolling statistics tracker with fixed `window_size` and EMA smoothing `ema_alpha`.
    pub fn new(window_size: usize, ema_alpha: f64) -> Result<Self, GovernorError> {
        require_range_usize("stats_window_frames", window_size, STATS_WINDOW_MIN, STATS_WINDOW_MAX)?;
        require_range("ema_alpha", ema_alpha, 1e-4, 1.0)?;

        Ok(Self {
            ring: vec![0.0; window_size],
            scratch: vec![0.0; window_size],
            capacity: window_size,
            head: 0,
            len: 0,
            ema_alpha,
            ema_ms: 0.0,
            has_ema: false,
            last_ms: 0.0,
        })
    }

    /// Fixed ring-buffer capacity (number of samples).
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Number of valid samples currently stored in the ring buffer (`<= capacity`).
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if no samples have been pushed since creation or the last reset.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Current exponential moving average in milliseconds (`0.0` before the first sample).
    pub fn ema_ms(&self) -> f64 {
        self.ema_ms
    }

    /// Most recent pushed sample in milliseconds (`0.0` if empty).
    pub fn last_ms(&self) -> f64 {
        self.last_ms
    }

    /// Pushes one frame-time measurement (ms) without allocating on the heap.
    ///
    /// Rejects NaN, infinite, or negative timings.
    pub fn push(&mut self, value_ms: f64) -> Result<(), GovernorError> {
        require_non_negative("frame_ms", value_ms)?;

        self.ring[self.head] = value_ms;
        self.head += 1;
        if self.head == self.capacity {
            self.head = 0;
        }
        if self.len < self.capacity {
            self.len += 1;
        }

        self.last_ms = value_ms;
        if !self.has_ema {
            self.ema_ms = value_ms;
            self.has_ema = true;
        } else {
            self.ema_ms = self.ema_alpha * value_ms + (1.0 - self.ema_alpha) * self.ema_ms;
        }

        Ok(())
    }

    /// Clears the rolling window without deallocating memory, and optionally seeds `ema_ms`
    /// (used after a rung transition so stale pre-transition spikes do not pollute `p95`).
    pub fn clear_window_with_ema(&mut self, seeded_ema_ms: Option<f64>) -> Result<(), GovernorError> {
        self.head = 0;
        self.len = 0;
        match seeded_ema_ms {
            Some(v) => {
                require_non_negative("seeded_ema_ms", v)?;
                self.ema_ms = v;
                self.has_ema = true;
            }
            None => {
                self.ema_ms = 0.0;
                self.has_ema = false;
                self.last_ms = 0.0;
            }
        }
        Ok(())
    }

    /// Computes exact `p50`, `p95`, `p99`, `min`, `max`, and `ema_ms` without heap allocation.
    pub fn snapshot(&mut self) -> FrameStatsSnapshot {
        if self.len == 0 {
            return FrameStatsSnapshot { ema_ms: self.ema_ms, last_ms: self.last_ms, ..FrameStatsSnapshot::default() };
        }

        let n = self.len;
        let scratch = &mut self.scratch[..n];
        if n < self.capacity {
            scratch.copy_from_slice(&self.ring[..n]);
        } else {
            scratch.copy_from_slice(&self.ring[..self.capacity]);
        }
        scratch.sort_unstable_by(f64::total_cmp);

        FrameStatsSnapshot {
            sample_count: n,
            last_ms: self.last_ms,
            ema_ms: self.ema_ms,
            min_ms: scratch[0],
            max_ms: scratch[n - 1],
            p50_ms: sorted_percentile_r7(scratch, 0.50),
            p95_ms: sorted_percentile_r7(scratch, 0.95),
            p99_ms: sorted_percentile_r7(scratch, 0.99),
        }
    }

    /// Computes an arbitrary quantile `q in [0.0, 1.0]` over the current rolling window
    /// without allocating on the heap.
    pub fn percentile(&mut self, q: f64) -> Result<f64, GovernorError> {
        require_range("quantile", q, 0.0, 1.0)?;
        if self.len == 0 {
            return Ok(0.0);
        }
        let n = self.len;
        let scratch = &mut self.scratch[..n];
        scratch.copy_from_slice(&self.ring[..n]);
        scratch.sort_unstable_by(f64::total_cmp);
        Ok(sorted_percentile_r7(scratch, q))
    }
}

/// Exact R-7 (linear interpolation) percentile on a non-empty, ascending-sorted slice.
/// Uses `libm::floor` and `libm::ceil` for deterministic rounding.
fn sorted_percentile_r7(sorted: &[f64], q: f64) -> f64 {
    let n = sorted.len();
    debug_assert!(n > 0);
    if n == 1 {
        return sorted[0];
    }
    let pos = q * (n - 1) as f64;
    let lo = libm::floor(pos) as usize;
    let hi = (libm::ceil(pos) as usize).min(n - 1);
    let frac = pos - lo as f64;
    sorted[lo] + frac * (sorted[hi] - sorted[lo])
}

/// Qualitative texture memory pressure level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TexturePressureLevel {
    /// Usage `<= 85%` of hard budget (`mip_bias = 0`).
    Normal,
    /// Usage `> 85%` and `<= 95%` of hard budget (`mip_bias = +1`).
    High,
    /// Usage `> 95%` and `<= 100%` of hard budget (`mip_bias = +2`).
    Critical,
    /// Usage `> 100%` of hard budget (`mip_bias = +2`, immediate eviction/downscale required).
    Exceeded,
}

/// Report emitted by [`TextureBudget::report`] describing current VRAM consumption and mipmap advice.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureBudgetReport {
    /// Hard VRAM budget ceiling, in bytes.
    pub limit_bytes: u64,
    /// Total currently resident texture memory, in bytes (named + external).
    pub used_bytes: u64,
    /// Remaining bytes under the hard cap (`0` if exceeded).
    pub headroom_bytes: u64,
    /// Bytes above the hard cap (`0` if within budget).
    pub over_budget_bytes: u64,
    /// Fraction of budget consumed (`used_bytes / limit_bytes`).
    pub pressure_ratio: f64,
    /// Classified pressure band.
    pub pressure_level: TexturePressureLevel,
    /// Recommended positive LOD mipmap bias (`0`, `+1` above 85%, `+2` above 95%).
    pub recommended_mip_bias: u32,
}

/// Hard VRAM tracker enforcing per-machine texture ceilings (`384 MB` on 8 GB M1, `1536 MB` desktop).
///
/// Uses a `BTreeMap` for deterministic iteration order across platforms. Supports both named
/// individual allocations (`allocate` / `release`) and bulk engine-reported totals
/// (`set_external_bytes`, e.g. from `eng_bevy::stats::Stats::texture_bytes`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureBudget {
    limit_mb: u32,
    limit_bytes: u64,
    allocations: BTreeMap<String, u64>,
    named_bytes: u64,
    external_bytes: u64,
}

impl TextureBudget {
    /// Creates a new texture budget with a hard limit in MiB (`[64, 16384]`).
    pub fn new(limit_mb: u32) -> Result<Self, GovernorError> {
        require_range_u32("max_texture_budget_mb", limit_mb, TEXTURE_BUDGET_MIN_MB, TEXTURE_BUDGET_MAX_MB)?;
        Ok(Self {
            limit_mb,
            limit_bytes: u64::from(limit_mb) * BYTES_PER_MIB,
            allocations: BTreeMap::new(),
            named_bytes: 0,
            external_bytes: 0,
        })
    }

    /// Hard `384 MiB` texture budget for an 8 GB unified-memory M1 laptop (`LOOK-PLAN.md`).
    pub fn m1_8gb() -> Self {
        Self::new(M1_TEXTURE_BUDGET_MB).expect("built-in M1 budget constant is valid")
    }

    /// Hard `1536 MiB` texture budget for enthusiast desktop GPUs (RTX 4070/4080/4090).
    pub fn desktop_ultra() -> Self {
        Self::new(DESKTOP_ULTRA_TEXTURE_BUDGET_MB).expect("built-in desktop budget constant is valid")
    }

    /// Budget ceiling in MiB.
    pub fn limit_mb(&self) -> u32 {
        self.limit_mb
    }

    /// Budget ceiling in bytes.
    pub fn limit_bytes(&self) -> u64 {
        self.limit_bytes
    }

    /// Total bytes currently accounted for (named allocations + external bulk bytes).
    pub fn used_bytes(&self) -> u64 {
        self.named_bytes.saturating_add(self.external_bytes)
    }

    /// Records or updates a named texture allocation in bytes.
    ///
    /// Rejects empty identifiers, zero-byte allocations, or `u64` overflow.
    pub fn allocate(&mut self, name: impl Into<String>, bytes: u64) -> Result<TextureBudgetReport, GovernorError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(GovernorError::InvalidTextureAllocation {
                name,
                reason: "allocation identifier must not be empty",
            });
        }
        if bytes == 0 {
            return Err(GovernorError::InvalidTextureAllocation {
                name,
                reason: "allocation size must be strictly greater than zero bytes",
            });
        }

        let prev = self.allocations.get(&name).copied().unwrap_or(0);
        let without_prev = self.named_bytes.saturating_sub(prev);
        let next_named = without_prev.checked_add(bytes).ok_or_else(|| GovernorError::InvalidTextureAllocation {
            name: name.clone(),
            reason: "total named texture bytes overflowed u64",
        })?;
        if next_named.checked_add(self.external_bytes).is_none() {
            return Err(GovernorError::InvalidTextureAllocation {
                name,
                reason: "combined texture bytes overflowed u64",
            });
        }

        self.named_bytes = next_named;
        self.allocations.insert(name, bytes);
        Ok(self.report())
    }

    /// Records or updates a named texture allocation specified in MiB.
    ///
    /// Rejects NaN, infinite, negative, or zero megabytes, empty identifiers, or overflow.
    pub fn allocate_mb(
        &mut self,
        name: impl Into<String>,
        megabytes: f64,
    ) -> Result<TextureBudgetReport, GovernorError> {
        let name = name.into();
        require_finite("allocation_mb", megabytes)?;
        if megabytes <= 0.0 {
            return Err(GovernorError::InvalidTextureAllocation {
                name,
                reason: "allocation megabytes must be strictly positive",
            });
        }
        let raw_bytes = megabytes * BYTES_PER_MIB as f64;
        if !raw_bytes.is_finite() || raw_bytes > u64::MAX as f64 {
            return Err(GovernorError::InvalidTextureAllocation {
                name,
                reason: "allocation size exceeds addressable u64 byte range",
            });
        }
        let bytes = libm::round(raw_bytes) as u64;
        if bytes == 0 {
            return Err(GovernorError::InvalidTextureAllocation { name, reason: "allocation rounds to zero bytes" });
        }
        self.allocate(name, bytes)
    }

    /// Releases a previously registered named texture allocation, returning its freed bytes.
    pub fn release(&mut self, name: &str) -> Option<u64> {
        let removed = self.allocations.remove(name)?;
        self.named_bytes = self.named_bytes.saturating_sub(removed);
        Some(removed)
    }

    /// Updates bulk externally measured texture bytes (for example, directly from
    /// `eng_bevy::stats::Stats::texture_bytes`).
    pub fn set_external_bytes(&mut self, bytes: u64) -> Result<TextureBudgetReport, GovernorError> {
        if self.named_bytes.checked_add(bytes).is_none() {
            return Err(GovernorError::InvalidTextureAllocation {
                name: "<external>".into(),
                reason: "combined texture bytes overflowed u64",
            });
        }
        self.external_bytes = bytes;
        Ok(self.report())
    }

    /// Deterministic ordered view of all named allocations (`BTreeMap`).
    pub fn allocations(&self) -> &BTreeMap<String, u64> {
        &self.allocations
    }

    /// Computes the current pressure ratio, pressure band, and recommended mipmap LOD bias.
    ///
    /// - `pressure <= 0.85`: `Normal`, `recommended_mip_bias = 0`
    /// - `0.85 < pressure <= 0.95`: `High`, `recommended_mip_bias = 1`
    /// - `0.95 < pressure <= 1.00`: `Critical`, `recommended_mip_bias = 2`
    /// - `pressure > 1.00`: `Exceeded`, `recommended_mip_bias = 2`
    pub fn report(&self) -> TextureBudgetReport {
        let used_bytes = self.used_bytes();
        let pressure_ratio = used_bytes as f64 / self.limit_bytes as f64;
        let (pressure_level, recommended_mip_bias) = if pressure_ratio > 1.0 {
            (TexturePressureLevel::Exceeded, 2)
        } else if pressure_ratio > TEXTURE_PRESSURE_CRITICAL {
            (TexturePressureLevel::Critical, 2)
        } else if pressure_ratio > TEXTURE_PRESSURE_HIGH {
            (TexturePressureLevel::High, 1)
        } else {
            (TexturePressureLevel::Normal, 0)
        };

        TextureBudgetReport {
            limit_bytes: self.limit_bytes,
            used_bytes,
            headroom_bytes: self.limit_bytes.saturating_sub(used_bytes),
            over_budget_bytes: used_bytes.saturating_sub(self.limit_bytes),
            pressure_ratio,
            pressure_level,
            recommended_mip_bias,
        }
    }
}
