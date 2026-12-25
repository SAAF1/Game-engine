//! Allocation-free rolling frame-time statistics and hard VRAM texture budget enforcement.

use crate::error::{
    GovernorError, require_finite, require_non_negative, require_range, require_range_u32, require_range_usize,
};
use crate::ladder::{
    DESKTOP_ULTRA_TEXTURE_BUDGET_MB, M1_TEXTURE_BUDGET_MB, TEXTURE_BUDGET_MAX_MB, TEXTURE_BUDGET_MIN_MB,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const BYTES_PER_MIB: u64 = 1_048_576;
pub const STATS_WINDOW_MIN: usize = 4;
pub const STATS_WINDOW_MAX: usize = 4_096;
pub const TEXTURE_PRESSURE_HIGH: f64 = 0.85;
pub const TEXTURE_PRESSURE_CRITICAL: f64 = 0.95;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FrameStatsSnapshot {
    pub sample_count: usize,
    pub last_ms: f64,
    pub ema_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
}

/// Fixed-capacity rolling ring buffer computing exact R-7 `p50`/`p95`/`p99` and `ema_ms` with zero per-frame allocs.
#[derive(Clone, Debug)]
pub struct FrameStats {
    ring: Vec<f64>,
    scratch: Vec<f64>,
    head: usize,
    len: usize,
    ema_alpha: f64,
    ema_ms: f64,
    has_ema: bool,
    last_ms: f64,
}

impl FrameStats {
    pub fn new(window_size: usize, ema_alpha: f64) -> Result<Self, GovernorError> {
        require_range_usize("stats_window_frames", window_size, STATS_WINDOW_MIN, STATS_WINDOW_MAX)?;
        require_range("ema_alpha", ema_alpha, 1e-4, 1.0)?;
        Ok(Self {
            ring: vec![0.0; window_size],
            scratch: vec![0.0; window_size],
            head: 0,
            len: 0,
            ema_alpha,
            ema_ms: 0.0,
            has_ema: false,
            last_ms: 0.0,
        })
    }

    pub fn capacity(&self) -> usize {
        self.ring.len()
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn ema_ms(&self) -> f64 {
        self.ema_ms
    }
    pub fn last_ms(&self) -> f64 {
        self.last_ms
    }

    pub fn push(&mut self, value_ms: f64) -> Result<(), GovernorError> {
        require_non_negative("frame_ms", value_ms)?;
        self.ring[self.head] = value_ms;
        self.head = (self.head + 1) % self.ring.len();
        self.len = (self.len + 1).min(self.ring.len());
        self.last_ms = value_ms;
        self.ema_ms = if self.has_ema {
            self.ema_alpha * value_ms + (1.0 - self.ema_alpha) * self.ema_ms
        } else {
            self.has_ema = true;
            value_ms
        };
        Ok(())
    }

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

    fn sorted_scratch(&mut self) -> &[f64] {
        let scratch = &mut self.scratch[..self.len];
        scratch.copy_from_slice(&self.ring[..self.len]);
        scratch.sort_unstable_by(f64::total_cmp);
        scratch
    }

    pub fn snapshot(&mut self) -> FrameStatsSnapshot {
        if self.len == 0 {
            return FrameStatsSnapshot { ema_ms: self.ema_ms, last_ms: self.last_ms, ..Default::default() };
        }
        let (last_ms, ema_ms) = (self.last_ms, self.ema_ms);
        let s = self.sorted_scratch();
        FrameStatsSnapshot {
            sample_count: s.len(),
            last_ms,
            ema_ms,
            min_ms: s[0],
            max_ms: s[s.len() - 1],
            p50_ms: sorted_percentile_r7(s, 0.50),
            p95_ms: sorted_percentile_r7(s, 0.95),
            p99_ms: sorted_percentile_r7(s, 0.99),
        }
    }

    pub fn percentile(&mut self, q: f64) -> Result<f64, GovernorError> {
        require_range("quantile", q, 0.0, 1.0)?;
        Ok(if self.len == 0 { 0.0 } else { sorted_percentile_r7(self.sorted_scratch(), q) })
    }
}

fn sorted_percentile_r7(sorted: &[f64], q: f64) -> f64 {
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = q * (sorted.len() - 1) as f64;
    let lo = libm::floor(pos) as usize;
    let hi = (libm::ceil(pos) as usize).min(sorted.len() - 1);
    sorted[lo] + (pos - lo as f64) * (sorted[hi] - sorted[lo])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TexturePressureLevel {
    Normal,
    High,
    Critical,
    Exceeded,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureBudgetReport {
    pub limit_bytes: u64,
    pub used_bytes: u64,
    pub headroom_bytes: u64,
    pub over_budget_bytes: u64,
    pub pressure_ratio: f64,
    pub pressure_level: TexturePressureLevel,
    pub recommended_mip_bias: u32,
}

/// Hard VRAM tracker enforcing per-machine texture ceilings (`384 MiB` M1, `1536 MiB` desktop).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureBudget {
    limit_mb: u32,
    allocations: BTreeMap<String, u64>,
    named_bytes: u64,
    external_bytes: u64,
}

impl TextureBudget {
    pub fn new(limit_mb: u32) -> Result<Self, GovernorError> {
        require_range_u32("max_texture_budget_mb", limit_mb, TEXTURE_BUDGET_MIN_MB, TEXTURE_BUDGET_MAX_MB)?;
        Ok(Self { limit_mb, allocations: BTreeMap::new(), named_bytes: 0, external_bytes: 0 })
    }

    pub fn m1_8gb() -> Self {
        Self::new(M1_TEXTURE_BUDGET_MB).expect("valid M1 budget")
    }
    pub fn desktop_ultra() -> Self {
        Self::new(DESKTOP_ULTRA_TEXTURE_BUDGET_MB).expect("valid desktop budget")
    }
    pub fn limit_mb(&self) -> u32 {
        self.limit_mb
    }
    pub fn limit_bytes(&self) -> u64 {
        u64::from(self.limit_mb) * BYTES_PER_MIB
    }
    pub fn used_bytes(&self) -> u64 {
        self.named_bytes.saturating_add(self.external_bytes)
    }
    pub fn allocations(&self) -> &BTreeMap<String, u64> {
        &self.allocations
    }

    pub fn allocate(&mut self, name: impl Into<String>, bytes: u64) -> Result<TextureBudgetReport, GovernorError> {
        let name = name.into();
        let bad = |reason| GovernorError::InvalidTextureAllocation { name: name.clone(), reason };
        if name.trim().is_empty() {
            return Err(bad("allocation identifier must not be empty"));
        }
        if bytes == 0 {
            return Err(bad("allocation size must be strictly greater than zero bytes"));
        }
        let prev = self.allocations.get(&name).copied().unwrap_or(0);
        let next_named =
            self.named_bytes.saturating_sub(prev).checked_add(bytes).ok_or_else(|| bad("named bytes overflowed"))?;
        next_named.checked_add(self.external_bytes).ok_or_else(|| bad("combined texture bytes overflowed u64"))?;
        self.named_bytes = next_named;
        self.allocations.insert(name, bytes);
        Ok(self.report())
    }

    pub fn allocate_mb(
        &mut self,
        name: impl Into<String>,
        megabytes: f64,
    ) -> Result<TextureBudgetReport, GovernorError> {
        let name = name.into();
        require_finite("allocation_mb", megabytes)?;
        let bad = |reason| GovernorError::InvalidTextureAllocation { name: name.clone(), reason };
        if megabytes <= 0.0 {
            return Err(bad("allocation megabytes must be strictly positive"));
        }
        let raw_bytes = megabytes * BYTES_PER_MIB as f64;
        // `u64::MAX as f64` rounds up to 2^64 in IEEE-754; reject `>= 2^64` before casting.
        if !raw_bytes.is_finite() || raw_bytes >= (u64::MAX as f64) {
            return Err(bad("allocation size exceeds addressable u64 byte range"));
        }
        let bytes = libm::round(raw_bytes) as u64;
        if bytes == 0 {
            return Err(bad("allocation rounds to zero bytes"));
        }
        self.allocate(name, bytes)
    }

    pub fn release(&mut self, name: &str) -> Option<u64> {
        let removed = self.allocations.remove(name)?;
        self.named_bytes = self.named_bytes.saturating_sub(removed);
        Some(removed)
    }

    pub fn set_external_bytes(&mut self, bytes: u64) -> Result<TextureBudgetReport, GovernorError> {
        self.named_bytes.checked_add(bytes).ok_or_else(|| GovernorError::InvalidTextureAllocation {
            name: "<external>".into(),
            reason: "combined texture bytes overflowed u64",
        })?;
        self.external_bytes = bytes;
        Ok(self.report())
    }

    pub fn report(&self) -> TextureBudgetReport {
        let (limit_bytes, used_bytes) = (self.limit_bytes(), self.used_bytes());
        let pressure_ratio = used_bytes as f64 / limit_bytes as f64;
        let (pressure_level, recommended_mip_bias) = if used_bytes > limit_bytes {
            (TexturePressureLevel::Exceeded, 2)
        } else if pressure_ratio > TEXTURE_PRESSURE_CRITICAL {
            (TexturePressureLevel::Critical, 2)
        } else if pressure_ratio > TEXTURE_PRESSURE_HIGH {
            (TexturePressureLevel::High, 1)
        } else {
            (TexturePressureLevel::Normal, 0)
        };
        TextureBudgetReport {
            limit_bytes,
            used_bytes,
            headroom_bytes: limit_bytes.saturating_sub(used_bytes),
            over_budget_bytes: used_bytes.saturating_sub(limit_bytes),
            pressure_ratio,
            pressure_level,
            recommended_mip_bias,
        }
    }
}
