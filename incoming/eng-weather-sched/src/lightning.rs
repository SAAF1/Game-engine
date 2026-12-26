//! Deterministic seeded inhomogeneous Poisson storm & lightning scheduler (`libm` only).
//!
//! Produces flash intensity envelopes, 3D strike world coordinates, and acoustic thunder arrival
//! events delayed by exact travel time $\Delta t = d / 343.0\text{ s}$ for `eng-audio` integration.

use crate::WeatherError;
use crate::regime::check_range;
use crate::rng::DeterministicRng;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Standard dry-air acoustic speed of sound at $20^\circ\text{C}$ (`m/s`).
pub const SPEED_OF_SOUND_M_S: f64 = 343.0;

/// Fixed-capacity ring buffer size for in-flight thunder waves (zero heap allocations per tick!).
pub const MAX_PENDING_THUNDER: usize = 16;

/// Configuration for storm lightning strike generation and acoustic thunder delay.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightningConfig {
    /// Peak Poisson strike rate (strikes per second) when `storm_intensity == 1.0`.
    pub peak_rate_hz: f64,
    /// Minimum horizontal distance of generated strikes from the observer, metres.
    pub min_distance_m: f64,
    /// Maximum horizontal distance of generated strikes from the observer, metres.
    pub max_distance_m: f64,
    /// Minimum cloud-base strike altitude, metres.
    pub min_cloud_height_m: f64,
    /// Maximum cloud-base strike altitude, metres.
    pub max_cloud_height_m: f64,
    /// Speed of sound used for thunder arrival delay (`m/s`, default `343.0`).
    #[serde(default = "default_sound_speed")]
    pub sound_speed_m_s: f64,
}

fn default_sound_speed() -> f64 {
    SPEED_OF_SOUND_M_S
}

impl Default for LightningConfig {
    fn default() -> Self {
        Self {
            peak_rate_hz: 0.08, // ~1 strike every 12.5 seconds at peak thunderstorm
            min_distance_m: 180.0,
            max_distance_m: 4_500.0,
            min_cloud_height_m: 650.0,
            max_cloud_height_m: 1_450.0,
            sound_speed_m_s: SPEED_OF_SOUND_M_S,
        }
    }
}

impl LightningConfig {
    pub fn validate(&self) -> Result<(), WeatherError> {
        check_range("lightning.", "peak_rate_hz", self.peak_rate_hz, 0.0, 20.0)?;
        check_range("lightning.", "min_distance_m", self.min_distance_m, 10.0, 50_000.0)?;
        check_range("lightning.", "max_distance_m", self.max_distance_m, self.min_distance_m, 100_000.0)?;
        check_range("lightning.", "min_cloud_height_m", self.min_cloud_height_m, 50.0, 15_000.0)?;
        check_range(
            "lightning.",
            "max_cloud_height_m",
            self.max_cloud_height_m,
            self.min_cloud_height_m,
            20_000.0,
        )?;
        check_range("lightning.", "sound_speed_m_s", self.sound_speed_m_s, 200.0, 500.0)?;
        Ok(())
    }
}

/// Details of a newly triggered lightning strike.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightningStrike {
    /// Monotonic 1-based strike identifier.
    pub strike_id: u64,
    /// Simulation time (seconds) when the flash began.
    pub strike_time_s: f64,
    /// 3D world-space strike origin `[x, y, z]` relative to the observer (`+Y` up, `-Z` north).
    pub position_m: [f64; 3],
    /// Exact Euclidean 3D distance from observer to strike origin (`m`).
    pub distance_m: f64,
    /// Acoustic propagation delay `distance_m / sound_speed_m_s` (seconds).
    pub thunder_delay_s: f64,
    /// Peak normalized flash amplitude in `(0, 1]`.
    pub peak_intensity: f64,
    /// Whether this bolt includes a secondary dart-leader restrike pulse.
    pub has_restrike: bool,
}

/// Acoustic thunder event ready for `eng-audio` playback on the tick its sound wave reaches the observer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThunderEvent {
    pub strike_id: u64,
    pub position_m: [f64; 3],
    pub distance_m: f64,
    pub arrival_time_s: f64,
    /// Distance-attenuated rumble loudness hint in `[0, 1]`.
    pub loudness: f64,
}

/// Per-tick lightning output (zero allocations, `Copy`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LightningSnapshot {
    /// Current instantaneous sky-flash brightness envelope in `[0.0, 1.0]`.
    pub flash_intensity: f64,
    /// Newly initiated lightning bolt on this tick, if any.
    pub new_strike: Option<LightningStrike>,
    /// Acoustic thunder wave arriving at the observer on this tick, if any.
    pub arriving_thunder: Option<ThunderEvent>,
    /// Number of in-flight thunder waves still traveling toward the observer.
    pub pending_thunder_count: usize,
    /// Total cumulative strikes fired since initialization.
    pub total_strikes: u64,
}

/// Active flash envelope state for double-exponential + optional restrike bolt illumination.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ActiveFlash {
    age_s: f64,
    peak_intensity: f64,
    has_restrike: bool,
}

impl ActiveFlash {
    /// Evaluates double-exponential Bruce–Golde-style flash brightness at `age_s`.
    #[inline]
    fn intensity(&self) -> f64 {
        let t = self.age_s;
        if t < 0.0 || t > 1.2 {
            return 0.0;
        }
        // Main return stroke: fast 8 ms rise, 110 ms decay
        let main_stroke = (1.0 - libm::exp(-t / 0.008)) * libm::exp(-t / 0.110);
        // Optional secondary restrike at t = 0.16 s (65% peak, 95 ms decay)
        let restrike = if self.has_restrike && t > 0.16 {
            let tr = t - 0.16;
            0.65 * (1.0 - libm::exp(-tr / 0.006)) * libm::exp(-tr / 0.095)
        } else {
            0.0
        };
        (self.peak_intensity * (main_stroke + restrike)).clamp(0.0, 1.0)
    }
}

/// Serializable, zero-allocation-per-tick deterministic lightning & thunder state machine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightningScheduler {
    rng: DeterministicRng,
    /// Dimensionless exponential waiting-time budget (decremented by `rate * dt_s`).
    next_strike_budget: f64,
    total_strikes: u64,
    active_flash: Option<ActiveFlash>,
    pending_thunder: [Option<ThunderEvent>; MAX_PENDING_THUNDER],
}

impl LightningScheduler {
    pub fn new(seed: u64) -> Self {
        let mut rng = DeterministicRng::from_seed(seed, 0x4C49_4748_544E_494E);
        let next_strike_budget = rng.next_exp1();
        Self {
            rng,
            next_strike_budget,
            total_strikes: 0,
            active_flash: None,
            pending_thunder: [None; MAX_PENDING_THUNDER],
        }
    }

    pub fn validate(&self) -> Result<(), WeatherError> {
        if !self.rng.is_valid() {
            return Err(WeatherError::InvalidState("lightning RNG increment must be odd".to_owned()));
        }
        if !self.next_strike_budget.is_finite() || self.next_strike_budget < 0.0 {
            return Err(WeatherError::InvalidState(format!(
                "lightning next_strike_budget invalid: {}",
                self.next_strike_budget
            )));
        }
        if let Some(f) = &self.active_flash
            && (!f.age_s.is_finite() || f.age_s < 0.0 || !f.peak_intensity.is_finite() || f.peak_intensity < 0.0)
        {
            return Err(WeatherError::InvalidState("lightning active_flash contains non-finite or negative value".to_owned()));
        }
        Ok(())
    }

    /// Current snapshot without advancing time.
    pub fn current_snapshot(&self) -> LightningSnapshot {
        let pending_thunder_count = self.pending_thunder.iter().filter(|e| e.is_some()).count();
        LightningSnapshot {
            flash_intensity: self.active_flash.map_or(0.0, |f| f.intensity()),
            new_strike: None,
            arriving_thunder: None,
            pending_thunder_count,
            total_strikes: self.total_strikes,
        }
    }

    /// Advances the storm lightning process by `dt_s` at current `time_s` and `storm_intensity` (`0..=1`).
    #[inline]
    pub fn step(
        &mut self,
        time_s: f64,
        dt_s: f64,
        storm_intensity: f64,
        cfg: &LightningConfig,
    ) -> LightningSnapshot {
        // 1. Advance active flash envelope
        if let Some(flash) = self.active_flash.as_mut() {
            flash.age_s += dt_s;
            if flash.age_s > 1.2 {
                self.active_flash = None;
            }
        }

        // 2. Advance inhomogeneous Poisson waiting-time budget (exact via time-rescaling theorem)
        let mut new_strike = None;
        let rate = cfg.peak_rate_hz * storm_intensity.clamp(0.0, 1.0);
        if rate > 0.0 {
            self.next_strike_budget -= rate * dt_s;
            if self.next_strike_budget <= 0.0 {
                // Draw fresh Exp(1) waiting time for the next strike
                self.next_strike_budget = self.rng.next_exp1();
                self.total_strikes += 1;

                // Sample 3D strike position around observer (area-uniform horizontal annulus via sqrt)
                let u_rad = self.rng.next_f64();
                let r2_min = cfg.min_distance_m * cfg.min_distance_m;
                let r2_max = cfg.max_distance_m * cfg.max_distance_m;
                let horiz_r = libm::sqrt(r2_min + (r2_max - r2_min) * u_rad);
                let az = self.rng.range_f64(0.0, 2.0 * PI);
                let y = self.rng.range_f64(cfg.min_cloud_height_m, cfg.max_cloud_height_m);
                let x = horiz_r * libm::sin(az);
                let z = -horiz_r * libm::cos(az);
                let distance_m = libm::sqrt(x * x + y * y + z * z);
                let thunder_delay_s = distance_m / cfg.sound_speed_m_s;
                let peak_intensity = self.rng.range_f64(0.60, 1.0) * (0.5 + 0.5 * storm_intensity.clamp(0.0, 1.0));
                let has_restrike = self.rng.next_f64() < 0.45;

                let strike = LightningStrike {
                    strike_id: self.total_strikes,
                    strike_time_s: time_s,
                    position_m: [x, y, z],
                    distance_m,
                    thunder_delay_s,
                    peak_intensity: peak_intensity.clamp(0.0, 1.0),
                    has_restrike,
                };

                self.active_flash = Some(ActiveFlash { age_s: 0.0, peak_intensity: strike.peak_intensity, has_restrike });

                // Enqueue thunder wave in fixed-size ring (overwrite oldest only if all 16 slots are full)
                let loudness = (cfg.min_distance_m / distance_m.max(cfg.min_distance_m)).clamp(0.05, 1.0);
                let thunder = ThunderEvent {
                    strike_id: strike.strike_id,
                    position_m: strike.position_m,
                    distance_m,
                    arrival_time_s: time_s + thunder_delay_s,
                    loudness,
                };
                self.enqueue_thunder(thunder);
                new_strike = Some(strike);
            }
        }

        // 3. Emit earliest arrived thunder event (if any) and count remaining in-flight waves
        let mut arriving_thunder: Option<ThunderEvent> = None;
        let mut best_slot: Option<usize> = None;
        let mut pending_count = 0usize;
        for (i, slot) in self.pending_thunder.iter().enumerate() {
            if let Some(ev) = slot {
                if ev.arrival_time_s <= time_s {
                    if best_slot.is_none_or(|b| ev.arrival_time_s < self.pending_thunder[b].unwrap().arrival_time_s) {
                        best_slot = Some(i);
                    }
                } else {
                    pending_count += 1;
                }
            }
        }
        if let Some(idx) = best_slot {
            arriving_thunder = self.pending_thunder[idx].take();
        }
        // Any additional already-expired slots stay queued for immediate emission on the next tick.
        for slot in &self.pending_thunder {
            if let Some(ev) = slot
                && ev.arrival_time_s <= time_s
            {
                pending_count += 1;
            }
        }

        LightningSnapshot {
            flash_intensity: self.active_flash.map_or(0.0, |f| f.intensity()),
            new_strike,
            arriving_thunder,
            pending_thunder_count: pending_count,
            total_strikes: self.total_strikes,
        }
    }

    fn enqueue_thunder(&mut self, ev: ThunderEvent) {
        for slot in &mut self.pending_thunder {
            if slot.is_none() {
                *slot = Some(ev);
                return;
            }
        }
        // Buffer full: replace the farthest-away (weakest) event deterministically
        let mut worst_idx = 0usize;
        let mut worst_dist = -1.0;
        for (i, slot) in self.pending_thunder.iter().enumerate() {
            if let Some(existing) = slot
                && existing.distance_m > worst_dist
            {
                worst_dist = existing.distance_m;
                worst_idx = i;
            }
        }
        self.pending_thunder[worst_idx] = Some(ev);
    }
}
