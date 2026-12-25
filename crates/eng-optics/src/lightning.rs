//! Deterministic storm lightning scheduler, multi-stroke return-flash flicker envelopes,
//! and temperature-dependent acoustic thunder propagation.
//!
//! # Published References
//! - V. A. Rakov & M. A. Uman (2003), *Lightning: Physics and Effects*, Cambridge University Press
//!   (multi-stroke cloud-to-ground return flashes: 1–4+ strokes, 30–180 ms visible flicker, ~30 kA median peak current).
//! - Ideal-gas dry-air acoustic speed: `c(T_c) = 331.3 * sqrt(1 + T_c / 273.15)` m/s.

use crate::error::{OpticsError, check_finite, check_range, check_vec3_finite};
use crate::fog::{ContrastThreshold, koschmieder_extinction};
use crate::solar::{kelvin_to_linear_srgb, smoothstep};
use eng_env::Weather;
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Configuration for storm convective lightning activity and bolt geometry.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StormSpec {
    /// Deterministic PRNG seed for flash timing, bolt placement, and return-stroke structure.
    pub seed: u64,
    /// Convective atmospheric instability proxy in `[0.0, 1.0]`.
    /// `0.0` suppresses all lightning; `0.5–1.0` represents active thunderstorm convection.
    pub instability: f64,
    /// Minimum cloud cover `[0.5, 1.0]` required for lightning generation.
    pub min_cloud_cover: f64,
    /// Minimum surface rain rate (mm/h) required for convective lightning generation.
    pub min_rain_mm_h: f64,
    /// Peak mean flash rate (flashes/minute) at full storm intensity (`cloud_cover = 1`, heavy rain, `instability = 1`).
    pub max_flashes_per_min: f64,
    /// Minimum horizontal bolt distance from the observer, metres.
    pub min_distance_m: f64,
    /// Maximum horizontal bolt distance from the observer, metres.
    pub max_distance_m: f64,
    /// Cumulonimbus cloud base altitude above `surface_y`, metres.
    pub cloud_base_y_m: f64,
    /// Nominal blackbody color temperature of lightning channel / cloud bounce, Kelvin (`~8500 K`).
    pub base_color_temp_k: f64,
}

impl Default for StormSpec {
    fn default() -> Self {
        Self {
            seed: 0x5EED_CAFE_1709_0001,
            instability: 0.75,
            min_cloud_cover: 0.75,
            min_rain_mm_h: 2.0,
            max_flashes_per_min: 8.0,
            min_distance_m: 300.0,
            max_distance_m: 8_000.0,
            cloud_base_y_m: 1_200.0,
            base_color_temp_k: 8_500.0,
        }
    }
}

impl StormSpec {
    /// Parses and validates a [`StormSpec`] from RON text.
    pub fn from_ron(text: &str) -> Result<Self, OpticsError> {
        let spec: Self = ron::from_str(text).map_err(|e| OpticsError::ParseRon(e.to_string()))?;
        spec.validate()?;
        Ok(spec)
    }

    /// Validates all fields and cross-field invariants.
    pub fn validate(&self) -> Result<(), OpticsError> {
        check_range("storm.instability", self.instability, 0.0, 1.0)?;
        check_range("storm.min_cloud_cover", self.min_cloud_cover, 0.5, 1.0)?;
        check_range("storm.min_rain_mm_h", self.min_rain_mm_h, 0.0, 100.0)?;
        check_range("storm.max_flashes_per_min", self.max_flashes_per_min, 0.0, 60.0)?;
        check_range("storm.min_distance_m", self.min_distance_m, 20.0, 30_000.0)?;
        check_range("storm.max_distance_m", self.max_distance_m, 50.0, 50_000.0)?;
        if self.max_distance_m < self.min_distance_m {
            return Err(OpticsError::InvalidConfig(format!(
                "storm.max_distance_m ({}) must be >= storm.min_distance_m ({})",
                self.max_distance_m, self.min_distance_m
            )));
        }
        check_range("storm.cloud_base_y_m", self.cloud_base_y_m, 150.0, 12_000.0)?;
        check_range("storm.base_color_temp_k", self.base_color_temp_k, 6_000.0, 16_000.0)?;
        Ok(())
    }
}

/// One return-stroke pulse inside a multi-stroke lightning flash.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokePulse {
    /// Delay from flash onset to this stroke's start, seconds.
    pub offset_s: f64,
    /// Relative peak amplitude of this stroke in `(0.0, 1.0]`.
    pub amplitude: f64,
    /// Double-exponential rise time constant, seconds (`~0.002–0.004 s`).
    pub rise_s: f64,
    /// Double-exponential decay time constant, seconds (`~0.012–0.026 s`).
    pub decay_s: f64,
}

impl StrokePulse {
    /// Evaluates this single normalized double-exponential pulse at elapsed time `dt_s >= 0`.
    pub fn evaluate(&self, dt_s: f64) -> f64 {
        if dt_s <= 0.0 || dt_s > 8.0 * self.decay_s {
            return 0.0;
        }
        // Exact analytical peak of (1 - exp(-t/r)) * exp(-t/d) occurs at t_peak = r * ln(1 + d/r).
        let ratio = self.decay_s / self.rise_s;
        let peak_val = (ratio / (1.0 + ratio)) * libm::pow(1.0 / (1.0 + ratio), 1.0 / ratio);
        let raw = (1.0 - libm::exp(-dt_s / self.rise_s)) * libm::exp(-dt_s / self.decay_s);
        if peak_val > 1e-12 { self.amplitude * (raw / peak_val) } else { 0.0 }
    }
}

/// A single deterministic lightning flash event with multi-stroke optical envelope and acoustic thunder delay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightningEvent {
    /// Monotonic deterministic event identifier within the [`LightningField`].
    pub id: u64,
    /// Simulation time of initial stroke onset, seconds.
    pub onset_time_s: f64,
    /// World-space ground/sea strike point, metres.
    pub bolt_position: DVec3,
    /// World-space cloud channel origin above the strike point, metres.
    pub cloud_origin: DVec3,
    /// Slant distance from observer to the strike channel, metres.
    pub distance_m: f64,
    /// Peak return-stroke current, kiloamperes (`~15–110 kA`).
    pub peak_current_ka: f64,
    /// Peak transient sky/cloud bounce illuminance at the observer, lux.
    pub peak_illuminance_lux: f64,
    /// Correlated color temperature of the flash, Kelvin (`~8000–9500 K`).
    pub color_temp_k: f64,
    /// Normalized linear sRGB flash color (cool blue-white).
    pub color_linear: DVec3,
    /// Number of discrete return strokes in this flash (`1..=4`).
    pub stroke_count: u8,
    /// Visible flicker duration across all return strokes, seconds (`0.030..=0.180 s`).
    pub duration_s: f64,
    /// Return-stroke pulse definitions; the first `stroke_count` entries are active.
    pub strokes: [StrokePulse; 4],
    /// Local dry-air speed of sound used for acoustic propagation, m/s.
    pub sound_speed_m_s: f64,
    /// Exact acoustic thunder arrival delay from flash onset, seconds.
    pub thunder_delay_s: f64,
    /// Simulation time when the thunderclap wavefront reaches the observer, seconds.
    pub thunder_arrival_s: f64,
}

impl LightningEvent {
    /// Evaluates the normalized multi-stroke optical flicker envelope `[0.0, 1.0]` at simulation time `time_s`.
    pub fn intensity_at(&self, time_s: f64) -> f64 {
        let elapsed = time_s - self.onset_time_s;
        if elapsed < 0.0 || elapsed > self.duration_s + 0.12 {
            return 0.0;
        }
        let mut sum = 0.0;
        for stroke in self.strokes.iter().take(usize::from(self.stroke_count)) {
            let dt = elapsed - stroke.offset_s;
            if dt > 0.0 {
                sum += stroke.evaluate(dt);
            }
        }
        sum.clamp(0.0, 1.0)
    }

    /// Instantaneous transient sky/cloud bounce illuminance (lux) at simulation time `time_s`.
    pub fn illuminance_lux_at(&self, time_s: f64) -> f64 {
        self.peak_illuminance_lux * self.intensity_at(time_s)
    }
}

/// Instantaneous lighting and event output from [`LightningField::step`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightningState {
    /// Combined transient sky/cloud bounce illuminance at the observer, lux.
    pub illuminance_lux: f64,
    /// Illuminance-weighted linear sRGB tint of currently active flashes (`DVec3::ZERO` if dark).
    pub color_linear: DVec3,
    /// Unit direction vector from the observer toward the brightest active bolt (if any).
    pub dominant_bolt_dir: Option<DVec3>,
    /// Peak normalized flicker intensity `[0.0, 1.0]` among active flashes.
    pub active_flash_intensity: f64,
    /// Current mean convective flash rate given weather & instability, flashes/minute.
    pub flash_rate_per_min: f64,
    /// New lightning strikes spawned during this step.
    pub new_strikes: Vec<LightningEvent>,
    /// Previously spawned strikes whose acoustic thunder wavefront arrived during this step.
    pub arriving_thunder: Vec<LightningEvent>,
}

/// Ideal-gas speed of sound in dry air as a function of air temperature `temperature_c` (°C):
/// `c(T_c) = 331.3 * sqrt(1 + T_c / 273.15)` m/s.
pub fn speed_of_sound_m_s(temperature_c: f64) -> Result<f64, OpticsError> {
    check_range("temperature_c", temperature_c, -90.0, 60.0)?;
    Ok(331.3 * libm::sqrt(1.0 + temperature_c / 273.15))
}

/// Exact temperature-dependent acoustic thunder arrival delay `t = distance_m / c(temperature_c)` in seconds.
pub fn thunder_delay_s(distance_m: f64, temperature_c: f64) -> Result<f64, OpticsError> {
    check_range("distance_m", distance_m, 0.0, 200_000.0)?;
    let c = speed_of_sound_m_s(temperature_c)?;
    Ok(distance_m / c)
}

/// Deterministic stateful storm lightning scheduler and acoustic thunder tracker.
#[derive(Clone, Debug)]
pub struct LightningField {
    spec: StormSpec,
    time_s: f64,
    rng_state: u64,
    next_event_id: u64,
    hazard_accum: f64,
    next_threshold: f64,
    active_events: Vec<LightningEvent>,
}

impl LightningField {
    /// Creates a new deterministic [`LightningField`] from a validated [`StormSpec`].
    pub fn new(spec: StormSpec) -> Result<Self, OpticsError> {
        spec.validate()?;
        let mut rng_state = spec.seed ^ 0x9E37_79B9_7F4A_7C15;
        let next_threshold = sample_exponential(&mut rng_state);
        Ok(Self {
            spec,
            time_s: 0.0,
            rng_state,
            next_event_id: 1,
            hazard_accum: 0.0,
            next_threshold,
            active_events: Vec::new(),
        })
    }

    /// Returns the immutable [`StormSpec`].
    pub fn spec(&self) -> StormSpec {
        self.spec
    }

    /// Current simulated clock of this field, seconds.
    pub fn time_s(&self) -> f64 {
        self.time_s
    }

    /// Currently tracked events (optically active or awaiting acoustic thunder arrival).
    pub fn active_events(&self) -> &[LightningEvent] {
        &self.active_events
    }

    /// Computes expected storm flash rate (flashes/minute) from `eng-env` [`Weather`] and [`StormSpec`].
    ///
    /// Strictly `0.0` in calm or clear skies below convective cloud/rain thresholds.
    pub fn flash_rate_per_min(&self, weather: &Weather) -> f64 {
        if self.spec.instability <= 0.0 || self.spec.max_flashes_per_min <= 0.0 {
            return 0.0;
        }
        if weather.cloud_cover < self.spec.min_cloud_cover || weather.rain_mm_h < self.spec.min_rain_mm_h {
            return 0.0;
        }
        let cloud_span = (1.0 - self.spec.min_cloud_cover).max(0.05);
        let cloud_drive = ((weather.cloud_cover - self.spec.min_cloud_cover) / cloud_span).clamp(0.0, 1.0);
        let rain_drive = smoothstep(self.spec.min_rain_mm_h, self.spec.min_rain_mm_h + 14.0, weather.rain_mm_h);
        // Ensure storms just above threshold still have non-zero activity while heavy squalls peak cleanly.
        let rain_weight = 0.25 + 0.75 * rain_drive;
        let cloud_weight = 0.30 + 0.70 * cloud_drive;
        self.spec.max_flashes_per_min * self.spec.instability * cloud_weight * rain_weight
    }

    /// Advances the deterministic lightning field by `dt_s` seconds and evaluates instantaneous lighting & thunder.
    pub fn step(
        &mut self,
        dt_s: f64,
        weather: &Weather,
        observer_pos: DVec3,
        surface_y: f64,
    ) -> Result<LightningState, OpticsError> {
        check_range("dt_s", dt_s, 0.0, 3600.0)?;
        check_vec3_finite("observer_pos", observer_pos)?;
        check_finite("surface_y", surface_y)?;
        check_range("weather.cloud_cover", weather.cloud_cover, 0.0, 1.0)?;
        check_range("weather.rain_mm_h", weather.rain_mm_h, 0.0, 500.0)?;
        check_range("weather.temperature_c", weather.temperature_c, -90.0, 60.0)?;
        check_range("weather.visibility_m", weather.visibility_m, 1.0, 1_000_000.0)?;

        let prev_time = self.time_s;
        let new_time = prev_time + dt_s;
        self.time_s = new_time;

        let rate_per_min = self.flash_rate_per_min(weather);
        let lambda_hz = rate_per_min / 60.0;
        let mut new_strikes = Vec::new();

        if lambda_hz > 0.0 && dt_s > 0.0 {
            let step_hazard = lambda_hz * dt_s;
            let mut remaining = step_hazard;
            let mut cursor_time = prev_time;
            // Cap maximum spawns per giant step to avoid pathological loops on huge dt.
            let mut spawned_this_step = 0u32;
            while self.hazard_accum + remaining >= self.next_threshold && spawned_this_step < 32 {
                let needed = self.next_threshold - self.hazard_accum;
                let dt_to_onset = (needed / lambda_hz).clamp(0.0, new_time - cursor_time);
                cursor_time += dt_to_onset;
                remaining -= needed;
                self.hazard_accum = 0.0;
                self.next_threshold = sample_exponential(&mut self.rng_state);

                let event = self.spawn_event(cursor_time, weather, observer_pos, surface_y)?;
                new_strikes.push(event);
                self.active_events.push(event);
                spawned_this_step += 1;
            }
            self.hazard_accum += remaining;
        }

        // Collect events whose acoustic thunder wavefront arrived in (prev_time, new_time].
        let mut arriving_thunder = Vec::new();
        for ev in &self.active_events {
            if ev.thunder_arrival_s > prev_time && ev.thunder_arrival_s <= new_time {
                arriving_thunder.push(*ev);
            }
        }

        // Evaluate optical flash state at `new_time`.
        let mut state = self.evaluate_at(new_time, observer_pos);
        state.flash_rate_per_min = rate_per_min;
        state.new_strikes = new_strikes;
        state.arriving_thunder = arriving_thunder;

        // Prune events whose optical flash AND thunder arrival have fully completed.
        self.active_events.retain(|ev| {
            let optical_done = new_time > ev.onset_time_s + ev.duration_s + 0.15;
            let thunder_done = new_time > ev.thunder_arrival_s + 0.1;
            !(optical_done && thunder_done)
        });

        Ok(state)
    }

    /// Evaluates active optical flash illumination at `time_s` without mutating scheduler state.
    pub fn evaluate_at(&self, time_s: f64, observer_pos: DVec3) -> LightningState {
        let mut total_lux = 0.0;
        let mut weighted_color = DVec3::ZERO;
        let mut peak_intensity = 0.0_f64;
        let mut brightest_lux = 0.0_f64;
        let mut dominant_bolt_dir = None;

        for ev in &self.active_events {
            let intensity = ev.intensity_at(time_s);
            if intensity <= 1e-6 {
                continue;
            }
            let lux = ev.peak_illuminance_lux * intensity;
            total_lux += lux;
            weighted_color += ev.color_linear * lux;
            peak_intensity = peak_intensity.max(intensity);
            if lux > brightest_lux {
                brightest_lux = lux;
                // Point toward the mid-channel bright region above the strike point.
                let target = ev.bolt_position.lerp(ev.cloud_origin, 0.35);
                let delta = target - observer_pos;
                let len = libm::sqrt(delta.length_squared());
                if len > 1e-6 {
                    dominant_bolt_dir = Some(delta / len);
                }
            }
        }

        let color_linear = if total_lux > 1e-9 { weighted_color / total_lux } else { DVec3::ZERO };

        LightningState {
            illuminance_lux: total_lux,
            color_linear,
            dominant_bolt_dir,
            active_flash_intensity: peak_intensity,
            flash_rate_per_min: 0.0,
            new_strikes: Vec::new(),
            arriving_thunder: Vec::new(),
        }
    }

    fn spawn_event(
        &mut self,
        onset_time_s: f64,
        weather: &Weather,
        observer_pos: DVec3,
        surface_y: f64,
    ) -> Result<LightningEvent, OpticsError> {
        let id = self.next_event_id;
        self.next_event_id = self.next_event_id.wrapping_add(1);

        // Area-weighted horizontal distance within [min_distance_m, max_distance_m].
        let u_dist = next_unit(&mut self.rng_state);
        let r_min2 = self.spec.min_distance_m * self.spec.min_distance_m;
        let r_max2 = self.spec.max_distance_m * self.spec.max_distance_m;
        let horiz_dist = libm::sqrt(r_min2 + u_dist * (r_max2 - r_min2));

        let azimuth = next_unit(&mut self.rng_state) * TAU;
        let (sin_az, cos_az) = libm::sincos(azimuth);
        let bolt_position =
            DVec3::new(observer_pos.x + horiz_dist * sin_az, surface_y, observer_pos.z - horiz_dist * cos_az);
        let cloud_origin = DVec3::new(bolt_position.x, surface_y + self.spec.cloud_base_y_m, bolt_position.z);

        // Acoustic wavefront propagates from the closest lower section of the lightning channel.
        let delta = bolt_position - observer_pos;
        let distance_m = libm::sqrt(delta.length_squared()).max(1.0);

        // Peak return-stroke current (kA): skewed distribution ~15..115 kA, median ~32 kA.
        let u_curr = next_unit(&mut self.rng_state);
        let peak_current_ka = 15.0 + 100.0 * (u_curr * u_curr);

        // Optical sky/cloud bounce illuminance at observer:
        // Reference 30 kA bolt at 1 km yields ~1,200 lux cloud-bounced sky flash, attenuated by distance + fog.
        let sigma_ext = koschmieder_extinction(weather.visibility_m, ContrastThreshold::Koschmieder2Percent)?;
        let atm_atten = libm::exp(-0.35 * sigma_ext * distance_m);
        let dist_km = (distance_m / 1000.0).max(0.08);
        let peak_illuminance_lux =
            (1_200.0 * (peak_current_ka / 30.0) / (0.25 + dist_km * dist_km) * atm_atten).clamp(5.0, 40_000.0);

        // Cool blue-white channel temperature (~8500 K ± 750 K).
        let temp_jitter = (next_unit(&mut self.rng_state) - 0.5) * 1_500.0;
        let color_temp_k = (self.spec.base_color_temp_k + temp_jitter).clamp(6_500.0, 15_000.0);
        let color_linear = kelvin_to_linear_srgb(color_temp_k);

        // Multi-stroke structure: 1 to 4 discrete return strokes over 30–180 ms.
        let u_cnt = next_unit(&mut self.rng_state);
        let stroke_count: u8 = if u_cnt < 0.20 {
            1
        } else if u_cnt < 0.50 {
            2
        } else if u_cnt < 0.80 {
            3
        } else {
            4
        };

        let mut strokes = [StrokePulse { offset_s: 0.0, amplitude: 0.0, rise_s: 0.003, decay_s: 0.018 }; 4];
        let mut cursor = 0.0;
        for (i, slot) in strokes.iter_mut().enumerate().take(usize::from(stroke_count)) {
            let rise_s = 0.002 + 0.002 * next_unit(&mut self.rng_state);
            let decay_s = 0.014 + 0.012 * next_unit(&mut self.rng_state);
            let amplitude = if i == 0 { 1.0 } else { (0.40 + 0.50 * next_unit(&mut self.rng_state)).clamp(0.35, 0.92) };
            *slot = StrokePulse { offset_s: cursor, amplitude, rise_s, decay_s };
            if i + 1 < usize::from(stroke_count) {
                // Realistic Rakov & Uman inter-stroke interval: 25–48 ms so 4 strokes fit inside ~180 ms.
                let gap = 0.025 + 0.023 * next_unit(&mut self.rng_state);
                cursor += gap;
            }
        }
        let last = strokes[usize::from(stroke_count) - 1];
        let duration_s = (last.offset_s + 2.2 * last.decay_s).clamp(0.030, 0.180);

        let sound_speed = speed_of_sound_m_s(weather.temperature_c)?;
        let delay = distance_m / sound_speed;

        Ok(LightningEvent {
            id,
            onset_time_s,
            bolt_position,
            cloud_origin,
            distance_m,
            peak_current_ka,
            peak_illuminance_lux,
            color_temp_k,
            color_linear,
            stroke_count,
            duration_s,
            strokes,
            sound_speed_m_s: sound_speed,
            thunder_delay_s: delay,
            thunder_arrival_s: onset_time_s + delay,
        })
    }
}

/// Bit-exact deterministic SplitMix64 step.
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Uniform open-interval float in `(0.0, 1.0)` using the top 53 bits of SplitMix64.
fn next_unit(state: &mut u64) -> f64 {
    let bits = splitmix64(state) >> 11;
    // Shift by +0.5 ULPs so value is strictly in (0, 1), never 0.0 or 1.0.
    ((bits as f64) + 0.5) * (1.0 / ((1u64 << 53) as f64))
}

/// Standard exponential random variate `Exp(1)` via inverse transform `-ln(U)`.
fn sample_exponential(state: &mut u64) -> f64 {
    -libm::log(next_unit(state))
}
