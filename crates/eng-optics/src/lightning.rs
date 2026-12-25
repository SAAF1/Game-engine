//! Deterministic storm lightning scheduler, multi-stroke return-flash flicker envelopes
//! (Rakov & Uman 2003), and temperature-dependent acoustic thunder propagation.

use crate::error::{OpticsError, check_finite, check_range, check_vec3_finite, parse_ron};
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
    pub seed: u64,
    pub instability: f64,
    pub min_cloud_cover: f64,
    pub min_rain_mm_h: f64,
    pub max_flashes_per_min: f64,
    pub min_distance_m: f64,
    pub max_distance_m: f64,
    pub cloud_base_y_m: f64,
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
    pub fn from_ron(text: &str) -> Result<Self, OpticsError> {
        let spec: Self = parse_ron(text)?;
        spec.validate()?;
        Ok(spec)
    }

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
        check_range("storm.base_color_temp_k", self.base_color_temp_k, 6_000.0, 16_000.0)
    }
}

/// One return-stroke pulse inside a multi-stroke lightning flash.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokePulse {
    pub offset_s: f64,
    pub amplitude: f64,
    pub rise_s: f64,
    pub decay_s: f64,
}

impl StrokePulse {
    pub fn evaluate(&self, dt_s: f64) -> f64 {
        let ok = [dt_s, self.rise_s, self.decay_s, self.amplitude].into_iter().all(f64::is_finite)
            && self.rise_s > 0.0
            && self.decay_s > 0.0
            && self.amplitude > 0.0
            && dt_s > 0.0
            && dt_s <= 8.0 * self.decay_s;
        if !ok {
            return 0.0;
        }
        let ratio = self.decay_s / self.rise_s;
        let peak = (ratio / (1.0 + ratio)) * libm::pow(1.0 / (1.0 + ratio), 1.0 / ratio);
        let raw = (1.0 - libm::exp(-dt_s / self.rise_s)) * libm::exp(-dt_s / self.decay_s);
        if peak > 1e-12 { (self.amplitude * (raw / peak)).clamp(0.0, 1.0) } else { 0.0 }
    }
}

/// A single deterministic lightning flash event with multi-stroke optical envelope and thunder delay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightningEvent {
    pub id: u64,
    pub onset_time_s: f64,
    pub bolt_position: DVec3,
    pub cloud_origin: DVec3,
    pub distance_m: f64,
    pub peak_current_ka: f64,
    pub peak_illuminance_lux: f64,
    pub color_temp_k: f64,
    pub color_linear: DVec3,
    pub stroke_count: u8,
    pub duration_s: f64,
    pub strokes: [StrokePulse; 4],
    pub sound_speed_m_s: f64,
    pub thunder_delay_s: f64,
    pub thunder_arrival_s: f64,
}

impl LightningEvent {
    pub fn intensity_at(&self, time_s: f64) -> f64 {
        let elapsed = time_s - self.onset_time_s;
        if !elapsed.is_finite() || elapsed < 0.0 || elapsed > self.duration_s + 0.12 {
            return 0.0;
        }
        self.strokes
            .iter()
            .take(usize::from(self.stroke_count))
            .map(|s| s.evaluate(elapsed - s.offset_s))
            .sum::<f64>()
            .clamp(0.0, 1.0)
    }

    pub fn illuminance_lux_at(&self, time_s: f64) -> f64 {
        self.peak_illuminance_lux * self.intensity_at(time_s)
    }
}

/// Instantaneous lighting and event output from [`LightningField::step`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightningState {
    pub illuminance_lux: f64,
    pub color_linear: DVec3,
    pub dominant_bolt_dir: Option<DVec3>,
    pub active_flash_intensity: f64,
    pub flash_rate_per_min: f64,
    pub new_strikes: Vec<LightningEvent>,
    pub arriving_thunder: Vec<LightningEvent>,
}

/// Ideal-gas speed of sound in dry air: `c(T_c) = 331.3 * sqrt(1 + T_c / 273.15)` m/s.
pub fn speed_of_sound_m_s(temperature_c: f64) -> Result<f64, OpticsError> {
    check_range("temperature_c", temperature_c, -90.0, 60.0)?;
    Ok(331.3 * libm::sqrt(1.0 + temperature_c / 273.15))
}

/// Exact temperature-dependent acoustic thunder arrival delay `distance_m / c(temperature_c)` (seconds).
pub fn thunder_delay_s(distance_m: f64, temperature_c: f64) -> Result<f64, OpticsError> {
    check_range("distance_m", distance_m, 0.0, 200_000.0)?;
    Ok(distance_m / speed_of_sound_m_s(temperature_c)?)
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
    pub fn new(spec: StormSpec) -> Result<Self, OpticsError> {
        spec.validate()?;
        let mut rng_state = spec.seed ^ 0x9E37_79B9_7F4A_7C15;
        let next_threshold = -libm::log(next_unit(&mut rng_state));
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

    pub fn spec(&self) -> StormSpec {
        self.spec
    }
    pub fn time_s(&self) -> f64 {
        self.time_s
    }
    pub fn active_events(&self) -> &[LightningEvent] {
        &self.active_events
    }

    pub fn flash_rate_per_min(&self, weather: &Weather) -> f64 {
        let active = self.spec.instability > 0.0
            && self.spec.max_flashes_per_min > 0.0
            && weather.cloud_cover.is_finite()
            && weather.rain_mm_h.is_finite()
            && weather.cloud_cover >= self.spec.min_cloud_cover
            && weather.rain_mm_h >= self.spec.min_rain_mm_h;
        if !active {
            return 0.0;
        }
        let cloud_drive = ((weather.cloud_cover - self.spec.min_cloud_cover)
            / (1.0 - self.spec.min_cloud_cover).max(0.05))
        .clamp(0.0, 1.0);
        let rain_drive = smoothstep(self.spec.min_rain_mm_h, self.spec.min_rain_mm_h + 14.0, weather.rain_mm_h);
        self.spec.max_flashes_per_min * self.spec.instability * (0.30 + 0.70 * cloud_drive) * (0.25 + 0.75 * rain_drive)
    }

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
            let (mut remaining, mut cursor, mut spawned) = (lambda_hz * dt_s, prev_time, 0u32);
            while self.hazard_accum + remaining >= self.next_threshold && spawned < 32 {
                let needed = (self.next_threshold - self.hazard_accum).max(0.0);
                cursor += (needed / lambda_hz).clamp(0.0, new_time - cursor);
                remaining = (remaining - needed).max(0.0);
                self.hazard_accum = 0.0;
                self.next_threshold = -libm::log(next_unit(&mut self.rng_state));
                let ev = self.spawn_event(cursor, weather, observer_pos, surface_y)?;
                new_strikes.push(ev);
                self.active_events.push(ev);
                spawned += 1;
            }
            self.hazard_accum = if spawned < 32 { self.hazard_accum + remaining } else { 0.0 };
        }

        let arriving_thunder = self
            .active_events
            .iter()
            .copied()
            .filter(|ev| ev.thunder_arrival_s > prev_time && ev.thunder_arrival_s <= new_time)
            .collect();
        let mut state = self.evaluate_at(new_time, observer_pos);
        state.flash_rate_per_min = rate_per_min;
        state.new_strikes = new_strikes;
        state.arriving_thunder = arriving_thunder;
        self.active_events
            .retain(|ev| !(new_time > ev.onset_time_s + ev.duration_s + 0.15 && new_time > ev.thunder_arrival_s + 0.1));
        Ok(state)
    }

    pub fn evaluate_at(&self, time_s: f64, observer_pos: DVec3) -> LightningState {
        let (mut total_lux, mut weighted_color, mut peak_i, mut brightest) = (0.0, DVec3::ZERO, 0.0_f64, 0.0_f64);
        let mut dominant_bolt_dir = None;
        for ev in &self.active_events {
            let i = ev.intensity_at(time_s);
            if i <= 1e-6 {
                continue;
            }
            let lux = ev.peak_illuminance_lux * i;
            total_lux += lux;
            weighted_color += ev.color_linear * lux;
            peak_i = peak_i.max(i);
            if lux > brightest {
                brightest = lux;
                let delta = ev.bolt_position.lerp(ev.cloud_origin, 0.35) - observer_pos;
                let len = libm::sqrt(delta.length_squared());
                if len > 1e-6 {
                    dominant_bolt_dir = Some(delta / len);
                }
            }
        }
        LightningState {
            illuminance_lux: total_lux,
            color_linear: if total_lux > 1e-9 { weighted_color / total_lux } else { DVec3::ZERO },
            dominant_bolt_dir,
            active_flash_intensity: peak_i,
            ..LightningState::default()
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
        let (r0, r1) = (self.spec.min_distance_m, self.spec.max_distance_m);
        let horiz = libm::sqrt(r0 * r0 + next_unit(&mut self.rng_state) * (r1 * r1 - r0 * r0));
        let (sa, ca) = libm::sincos(next_unit(&mut self.rng_state) * TAU);
        let bolt_position = DVec3::new(observer_pos.x + horiz * sa, surface_y, observer_pos.z - horiz * ca);
        let cloud_origin = DVec3::new(bolt_position.x, surface_y + self.spec.cloud_base_y_m, bolt_position.z);
        let distance_m = libm::sqrt((bolt_position - observer_pos).length_squared()).max(1.0);

        let u_curr = next_unit(&mut self.rng_state);
        let peak_current_ka = 15.0 + 100.0 * u_curr * u_curr;
        let sigma_ext = koschmieder_extinction(weather.visibility_m, ContrastThreshold::Koschmieder2Percent)?;
        let dist_km = (distance_m / 1000.0).max(0.08);
        let peak_illuminance_lux = (1_200.0 * (peak_current_ka / 30.0) / (0.25 + dist_km * dist_km)
            * libm::exp(-0.35 * sigma_ext * distance_m))
        .clamp(0.0, 40_000.0);
        let color_temp_k =
            (self.spec.base_color_temp_k + (next_unit(&mut self.rng_state) - 0.5) * 1_500.0).clamp(6_500.0, 15_000.0);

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
                cursor += 0.025 + 0.023 * next_unit(&mut self.rng_state);
            }
        }
        let last = strokes[usize::from(stroke_count) - 1];
        let duration_s = (last.offset_s + 2.2 * last.decay_s).clamp(0.030, 0.180);
        let sound_speed_m_s = speed_of_sound_m_s(weather.temperature_c)?;
        let thunder_delay_s = distance_m / sound_speed_m_s;

        Ok(LightningEvent {
            id,
            onset_time_s,
            bolt_position,
            cloud_origin,
            distance_m,
            peak_current_ka,
            peak_illuminance_lux,
            color_temp_k,
            color_linear: kelvin_to_linear_srgb(color_temp_k),
            stroke_count,
            duration_s,
            strokes,
            sound_speed_m_s,
            thunder_delay_s,
            thunder_arrival_s: onset_time_s + thunder_delay_s,
        })
    }
}

fn next_unit(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (((z ^ (z >> 31)) >> 11) as f64 + 0.5) * (1.0 / ((1u64 << 53) as f64))
}
