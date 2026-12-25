//! Deterministic Lagrangian buoyant smoke and battle-smog plume solver.

use crate::error::{FireError, check_gt, check_ranges, check_vec3, dump_ron, parse_ron, validate_step};
use crate::fuel::BLACK_POWDER_SMOKE_EXTINCTION_M2_KG;
use eng_core::{DVec3, GRAVITY};
use eng_env::Moment;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Zero Celsius in Kelvin.
pub const CELSIUS_TO_KELVIN: f64 = 273.15;
/// Default Morton-Taylor-Turner axisymmetric turbulent entrainment coefficient alpha_e.
pub const DEFAULT_ENTRAINMENT_ALPHA: f64 = 0.12;

const KOSCHMIEDER_CONST: f64 = 3.912_023_005_428_146;
const TWO_PI_POW_3_2: f64 = 15.749_609_945_722_419;
const CLEAR_VISIBILITY_CAP_M: f64 = 100_000.0;

/// Tunable parameters for [`SmokeSim`], serializable to/from RON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmokeConfig {
    pub entrainment_alpha: f64,
    pub drag_coeff: f64,
    pub turbulent_dispersion_m2_s: f64,
    pub wind_dispersion_factor: f64,
    pub radiative_cooling_rate_s: f64,
    pub soot_settling_m_s: f64,
    pub rain_washout_per_mm_h_s: f64,
    pub max_puffs: usize,
    pub default_max_age_s: f64,
    pub min_smoke_mass_kg: f64,
    pub max_substep_dt: f64,
}

impl Default for SmokeConfig {
    fn default() -> Self {
        Self {
            entrainment_alpha: DEFAULT_ENTRAINMENT_ALPHA,
            drag_coeff: 0.47,
            turbulent_dispersion_m2_s: 0.08,
            wind_dispersion_factor: 0.012,
            radiative_cooling_rate_s: 0.015,
            soot_settling_m_s: 0.04,
            rain_washout_per_mm_h_s: 1.2e-4,
            max_puffs: 2_048,
            default_max_age_s: 120.0,
            min_smoke_mass_kg: 1e-5,
            max_substep_dt: 0.05,
        }
    }
}

impl SmokeConfig {
    pub fn from_ron(text: &str) -> Result<Self, FireError> {
        parse_ron(text, Self::validate)
    }

    pub fn to_ron(&self) -> Result<String, FireError> {
        dump_ron(self, Self::validate)
    }

    pub fn validate(&self) -> Result<(), FireError> {
        if self.max_puffs == 0 {
            return Err(FireError::InvalidConfig("max_puffs must be >= 1".into()));
        }
        check_gt("default_max_age_s", self.default_max_age_s, 0.0)?;
        check_ranges(&[
            ("entrainment_alpha", self.entrainment_alpha, 0.0, 1.0),
            ("drag_coeff", self.drag_coeff, 0.0, 5.0),
            ("turbulent_dispersion_m2_s", self.turbulent_dispersion_m2_s, 0.0, 50.0),
            ("wind_dispersion_factor", self.wind_dispersion_factor, 0.0, 5.0),
            ("radiative_cooling_rate_s", self.radiative_cooling_rate_s, 0.0, 10.0),
            ("soot_settling_m_s", self.soot_settling_m_s, 0.0, 5.0),
            ("rain_washout_per_mm_h_s", self.rain_washout_per_mm_h_s, 0.0, 0.1),
            ("min_smoke_mass_kg", self.min_smoke_mass_kg, 0.0, 1.0),
            ("max_substep_dt", self.max_substep_dt, 1e-4, 1.0),
        ])
    }
}

/// Classification of a smoke puff's origin for downstream shading and telemetry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmokeSourceKind {
    FirePlume,
    MuzzleBlast,
    Chimney,
    Custom,
}

/// Input specification for spawning a single thermal smoke puff.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokePuffSpec {
    pub position: DVec3,
    pub velocity: DVec3,
    pub radius_m: f64,
    pub temperature_k: f64,
    pub smoke_mass_kg: f64,
    pub mass_extinction_m2_kg: f64,
    pub soot_density_factor: f64,
    pub max_age_s: f64,
    pub source: SmokeSourceKind,
}

impl SmokePuffSpec {
    pub fn validate(&self) -> Result<(), FireError> {
        check_vec3("position", self.position)?;
        check_vec3("velocity", self.velocity)?;
        check_gt("smoke_mass_kg", self.smoke_mass_kg, 0.0)?;
        check_gt("max_age_s", self.max_age_s, 0.0)?;
        check_ranges(&[
            ("radius_m", self.radius_m, 1e-3, 500.0),
            ("temperature_k", self.temperature_k, 150.0, 5_000.0),
            ("mass_extinction_m2_kg", self.mass_extinction_m2_kg, 100.0, 50_000.0),
            ("soot_density_factor", self.soot_density_factor, 0.0, 1.0),
        ])
    }

    fn center_extinction_per_m(&self) -> f64 {
        let r3 = self.radius_m * self.radius_m * self.radius_m;
        self.mass_extinction_m2_kg * self.smoke_mass_kg / (TWO_PI_POW_3_2 * r3)
    }
}

/// A single Lagrangian Gaussian smoke puff tracked by [`SmokeSim`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokePuff {
    pub id: u64,
    pub position: DVec3,
    pub velocity: DVec3,
    pub radius_m: f64,
    pub temperature_k: f64,
    pub smoke_mass_kg: f64,
    pub mass_extinction_m2_kg: f64,
    pub soot_density_factor: f64,
    pub age_s: f64,
    pub max_age_s: f64,
    pub source: SmokeSourceKind,
}

impl SmokePuff {
    pub fn center_concentration_kg_m3(&self) -> f64 {
        let r3 = self.radius_m * self.radius_m * self.radius_m;
        self.smoke_mass_kg / (TWO_PI_POW_3_2 * r3)
    }

    pub fn center_extinction_per_m(&self) -> f64 {
        self.mass_extinction_m2_kg * self.center_concentration_kg_m3()
    }

    fn concentration_at(&self, pos: DVec3) -> f64 {
        let r = self.radius_m;
        let dist_sq = (pos - self.position).length_squared();
        let cutoff = 4.5 * r;
        if dist_sq <= cutoff * cutoff {
            self.center_concentration_kg_m3() * libm::exp(-0.5 * dist_sq / (r * r))
        } else {
            0.0
        }
    }
}

/// Handle identifying a continuous [`SmokeEmitter`] inside [`SmokeSim`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EmitterId(pub u64);

/// Continuous buoyant plume emitter (fire, chimney, brazier, torch).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokeEmitter {
    pub position: DVec3,
    pub heat_release_kw: f64,
    pub smoke_rate_kg_s: f64,
    pub exit_radius_m: f64,
    pub exit_velocity: DVec3,
    pub mass_extinction_m2_kg: f64,
    pub soot_density_factor: f64,
    pub spawn_interval_s: f64,
    pub accumulator_s: f64,
    pub enabled: bool,
    pub source: SmokeSourceKind,
}

impl SmokeEmitter {
    pub fn validate(&self) -> Result<(), FireError> {
        check_vec3("position", self.position)?;
        check_vec3("exit_velocity", self.exit_velocity)?;
        check_ranges(&[
            ("heat_release_kw", self.heat_release_kw, 0.0, 1e8),
            ("smoke_rate_kg_s", self.smoke_rate_kg_s, 0.0, 1_000.0),
            ("exit_radius_m", self.exit_radius_m, 0.05, 50.0),
            ("mass_extinction_m2_kg", self.mass_extinction_m2_kg, 100.0, 50_000.0),
            ("soot_density_factor", self.soot_density_factor, 0.0, 1.0),
            ("spawn_interval_s", self.spawn_interval_s, 0.01, 60.0),
            ("accumulator_s", self.accumulator_s, 0.0, self.spawn_interval_s * 100.0),
        ])
    }
}

/// Point sample of volumetric smoke optical and thermal properties at a world position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogSample {
    pub extinction_per_m: f64,
    pub smoke_concentration_kg_m3: f64,
    pub temperature_k: f64,
    pub soot_density: f64,
    pub visibility_m: f64,
}

/// Aggregate telemetry for [`SmokeSim`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SmokeMetrics {
    pub active_puffs: usize,
    pub total_smoke_mass_kg: f64,
    pub max_altitude_m: f64,
    pub mean_radius_m: f64,
    pub max_temperature_k: f64,
}

/// Deterministic Lagrangian buoyant smoke and battle-smog plume solver.
#[derive(Clone, Debug)]
pub struct SmokeSim {
    config: SmokeConfig,
    puffs: Vec<SmokePuff>,
    emitters: BTreeMap<EmitterId, SmokeEmitter>,
    next_puff_id: u64,
    next_emitter_id: u64,
    time_s: f64,
}

impl SmokeSim {
    pub fn new(config: SmokeConfig) -> Result<Self, FireError> {
        config.validate()?;
        Ok(Self {
            config,
            puffs: Vec::new(),
            emitters: BTreeMap::new(),
            next_puff_id: 1,
            next_emitter_id: 1,
            time_s: 0.0,
        })
    }

    pub fn config(&self) -> &SmokeConfig {
        &self.config
    }
    pub fn time_s(&self) -> f64 {
        self.time_s
    }
    pub fn puffs(&self) -> &[SmokePuff] {
        &self.puffs
    }

    /// Spawns a validated smoke puff, evicting the most dilute puff only if the newcomer is denser.
    pub fn spawn_puff(&mut self, spec: SmokePuffSpec) -> Result<u64, FireError> {
        spec.validate()?;
        let id = self.next_puff_id;
        self.next_puff_id = self.next_puff_id.wrapping_add(1);
        if self.puffs.len() >= self.config.max_puffs {
            let Some((worst_idx, worst_ext)) = self.most_dilute_puff() else { return Ok(id) };
            if spec.center_extinction_per_m() <= worst_ext {
                return Ok(id);
            }
            self.puffs.remove(worst_idx);
        }
        self.puffs.push(SmokePuff {
            id,
            position: spec.position,
            velocity: spec.velocity,
            radius_m: spec.radius_m,
            temperature_k: spec.temperature_k,
            smoke_mass_kg: spec.smoke_mass_kg,
            mass_extinction_m2_kg: spec.mass_extinction_m2_kg,
            soot_density_factor: spec.soot_density_factor,
            age_s: 0.0,
            max_age_s: spec.max_age_s,
            source: spec.source,
        });
        Ok(id)
    }

    /// Spawns a deterministic 5-puff black-powder muzzle discharge jet conserving 55% particulate yield.
    pub fn spawn_muzzle_blast(
        &mut self,
        muzzle_pos: DVec3,
        muzzle_dir: DVec3,
        charge_kg: f64,
        ambient_temp_k: f64,
    ) -> Result<Vec<u64>, FireError> {
        check_vec3("muzzle_pos", muzzle_pos)?;
        check_vec3("muzzle_dir", muzzle_dir)?;
        check_ranges(&[("charge_kg", charge_kg, 0.01, 500.0), ("ambient_temp_k", ambient_temp_k, 180.0, 400.0)])?;

        let dir_len = libm::sqrt(muzzle_dir.length_squared());
        if dir_len <= 1e-9 {
            return Err(FireError::InvalidStep("muzzle_dir must be non-zero".into()));
        }
        let dir = muzzle_dir / dir_len;
        let right = dir.cross(if libm::fabs(dir.y) < 0.9 { DVec3::Y } else { DVec3::X });
        let right = right / libm::sqrt(right.length_squared());
        let up = right.cross(dir);
        let (total_mass, base_r) = (0.55 * charge_kg, (0.35 * libm::cbrt(charge_kg)).clamp(0.22, 2.5));
        const LAYOUT: [(f64, f64, f64, f64, f64, f64, f64); 5] = [
            (1.6, 0.00, 0.05, 48.0, 1.05, 820.0, 0.28),
            (1.0, 0.18, 0.10, 34.0, 1.15, 720.0, 0.24),
            (0.8, -0.18, 0.08, 32.0, 1.15, 700.0, 0.22),
            (0.4, 0.05, -0.06, 20.0, 1.00, 560.0, 0.16),
            (0.1, -0.04, 0.04, 9.0, 0.85, 420.0, 0.10),
        ];

        LAYOUT
            .iter()
            .map(|&(axial, lat_r, lat_u, speed, r_mult, dt_k, frac)| {
                let lat = right * lat_r + up * lat_u;
                self.spawn_puff(SmokePuffSpec {
                    position: muzzle_pos + (dir * axial + lat) * base_r,
                    velocity: dir * speed + lat * (0.25 * speed),
                    radius_m: base_r * r_mult,
                    temperature_k: ambient_temp_k + dt_k,
                    smoke_mass_kg: total_mass * frac,
                    mass_extinction_m2_kg: BLACK_POWDER_SMOKE_EXTINCTION_M2_KG,
                    soot_density_factor: 0.15,
                    max_age_s: self.config.default_max_age_s,
                    source: SmokeSourceKind::MuzzleBlast,
                })
            })
            .collect()
    }

    pub fn add_emitter(&mut self, emitter: SmokeEmitter) -> Result<EmitterId, FireError> {
        emitter.validate()?;
        let id = EmitterId(self.next_emitter_id);
        self.next_emitter_id = self.next_emitter_id.wrapping_add(1);
        self.emitters.insert(id, emitter);
        Ok(id)
    }

    pub fn emitter(&self, id: EmitterId) -> Option<&SmokeEmitter> {
        self.emitters.get(&id)
    }
    pub fn emitter_mut(&mut self, id: EmitterId) -> Option<&mut SmokeEmitter> {
        self.emitters.get_mut(&id)
    }
    pub fn remove_emitter(&mut self, id: EmitterId) -> Option<SmokeEmitter> {
        self.emitters.remove(&id)
    }

    pub fn step(&mut self, dt: f64, env: &Moment<'_>, surface_y: f64) -> Result<(), FireError> {
        let (substeps, sub_dt) = validate_step(dt, surface_y, self.config.max_substep_dt)?;
        for _ in 0..substeps {
            self.step_emitters(sub_dt, env, surface_y)?;
            self.step_puffs(sub_dt, env, surface_y);
            self.time_s += sub_dt;
        }
        Ok(())
    }

    pub(crate) fn plume_initial_state(heat_release_kw: f64, exit_radius_m: f64, ambient_temp_k: f64) -> (f64, f64) {
        if heat_release_kw <= 0.0 {
            return (ambient_temp_k, 0.0);
        }
        let r_eff = exit_radius_m.max(0.15);
        let w_buoy = (1.1 * libm::cbrt(heat_release_kw / (r_eff + 0.3))).min(18.0);
        let air_mass_flux = (1.2 * std::f64::consts::PI * r_eff * r_eff * w_buoy.max(0.8)).max(0.15);
        let dt_excess = (700.0 * heat_release_kw / (air_mass_flux * 1_005.0)).min(750.0);
        (ambient_temp_k + dt_excess, w_buoy)
    }

    fn step_emitters(&mut self, dt: f64, env: &Moment<'_>, surface_y: f64) -> Result<(), FireError> {
        let (min_mass, max_age) = (self.config.min_smoke_mass_kg, self.config.default_max_age_s);
        let mut to_spawn = Vec::new();
        for e in self.emitters.values_mut() {
            if !e.enabled || e.smoke_rate_kg_s <= 0.0 || e.spawn_interval_s <= 0.0 {
                continue;
            }
            e.accumulator_s += dt;
            let interval = if e.smoke_rate_kg_s * e.spawn_interval_s > min_mass {
                e.spawn_interval_s
            } else {
                (min_mass * 1.01) / e.smoke_rate_kg_s
            };
            while e.accumulator_s >= interval {
                e.accumulator_s -= interval;
                let t_amb = env.weather(e.position, surface_y).temperature_c + CELSIUS_TO_KELVIN;
                let wind = env.wind(e.position, surface_y, 2.0 * e.exit_radius_m);
                let (t_init, w_buoy) = Self::plume_initial_state(e.heat_release_kw, e.exit_radius_m, t_amb);
                to_spawn.push(SmokePuffSpec {
                    position: e.position,
                    velocity: DVec3::new(wind.x, w_buoy, wind.z) + e.exit_velocity,
                    radius_m: e.exit_radius_m,
                    temperature_k: t_init,
                    smoke_mass_kg: e.smoke_rate_kg_s * interval,
                    mass_extinction_m2_kg: e.mass_extinction_m2_kg,
                    soot_density_factor: e.soot_density_factor,
                    max_age_s: max_age,
                    source: e.source,
                });
            }
        }
        for spec in to_spawn {
            self.spawn_puff(spec)?;
        }
        Ok(())
    }

    fn step_puffs(&mut self, dt: f64, env: &Moment<'_>, surface_y: f64) {
        let cfg = &self.config;
        for puff in &mut self.puffs {
            let weather = env.weather(puff.position, surface_y);
            let t_amb = weather.temperature_c + CELSIUS_TO_KELVIN;
            let wind = env.wind(puff.position, surface_y, 2.0 * puff.radius_m);
            let dt_excess = puff.temperature_k - t_amb;
            puff.velocity.y += GRAVITY * (dt_excess / t_amb) * dt;

            let v_rel = puff.velocity - wind;
            let (v_rel_mag, wind_mag) = (libm::sqrt(v_rel.length_squared()), libm::sqrt(wind.length_squared()));
            let d_turb = cfg.turbulent_dispersion_m2_s + cfg.wind_dispersion_factor * wind_mag;
            let r_old = puff.radius_m;
            // Exact analytical eddy diffusion d(r^2)/dt = 2*D_turb plus Morton-Taylor-Turner entrainment.
            let r_new = libm::sqrt(r_old * r_old + 2.0 * d_turb * dt) + cfg.entrainment_alpha * v_rel_mag * dt;
            let r_ratio = r_old / r_new;
            let vol_ratio = r_ratio * r_ratio * r_ratio;

            let dt_excess_new = dt_excess * vol_ratio * libm::exp(-cfg.radiative_cooling_rate_s * dt);
            puff.temperature_k = t_amb + dt_excess_new;

            let v_rel_ent = v_rel * vol_ratio;
            let drag = 1.0 + (3.0 * cfg.drag_coeff / (8.0 * r_new)) * libm::sqrt(v_rel_ent.length_squared()) * dt;
            puff.velocity = wind + v_rel_ent / drag;

            let settle_y = -cfg.soot_settling_m_s / (1.0 + dt_excess_new.max(0.0) / 15.0);
            puff.position += (puff.velocity + DVec3::new(0.0, settle_y, 0.0)) * dt;
            let floor_y = surface_y + 0.25 * r_new;
            if puff.position.y < floor_y {
                puff.position.y = floor_y;
                puff.velocity.y = puff.velocity.y.max(0.0);
            }
            if weather.rain_mm_h > 0.0 && cfg.rain_washout_per_mm_h_s > 0.0 {
                puff.smoke_mass_kg *= libm::exp(-cfg.rain_washout_per_mm_h_s * weather.rain_mm_h * dt);
            }
            puff.radius_m = r_new;
            puff.age_s += dt;
        }
        let min_mass = cfg.min_smoke_mass_kg;
        self.puffs.retain(|p| p.age_s < p.max_age_s && p.smoke_mass_kg >= min_mass);
    }

    fn most_dilute_puff(&self) -> Option<(usize, f64)> {
        self.puffs
            .iter()
            .enumerate()
            .map(|(i, p)| (i, p.center_extinction_per_m(), p.id))
            .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.2.cmp(&b.2)))
            .map(|(i, ext, _)| (i, ext))
    }

    pub fn sample_extinction(&self, pos: DVec3) -> f64 {
        if !pos.is_finite() {
            return 0.0;
        }
        self.puffs.iter().map(|p| p.mass_extinction_m2_kg * p.concentration_at(pos)).sum()
    }

    pub fn sample_fog(&self, pos: DVec3, ambient_temp_k: f64) -> FogSample {
        let amb = if ambient_temp_k.is_finite() { ambient_temp_k } else { 293.15 };
        if !pos.is_finite() {
            return FogSample {
                extinction_per_m: 0.0,
                smoke_concentration_kg_m3: 0.0,
                temperature_k: amb,
                soot_density: 0.0,
                visibility_m: CLEAR_VISIBILITY_CAP_M,
            };
        }
        let (mut sigma, mut conc, mut temp_w, mut soot_w) = (0.0, 0.0, 0.0, 0.0);
        for p in &self.puffs {
            let c = p.concentration_at(pos);
            if c > 0.0 {
                sigma += p.mass_extinction_m2_kg * c;
                conc += c;
                temp_w += c * p.temperature_k;
                soot_w += c * p.soot_density_factor;
            }
        }
        let (temperature_k, soot_density) =
            if conc > 1e-12 { (temp_w / conc, (soot_w / conc).clamp(0.0, 1.0)) } else { (amb, 0.0) };
        let visibility_m = if sigma > 1e-12 {
            (KOSCHMIEDER_CONST / sigma).min(CLEAR_VISIBILITY_CAP_M)
        } else {
            CLEAR_VISIBILITY_CAP_M
        };
        FogSample {
            extinction_per_m: sigma,
            smoke_concentration_kg_m3: conc,
            temperature_k,
            soot_density,
            visibility_m,
        }
    }

    pub fn ray_transmittance(&self, start: DVec3, end: DVec3, steps: usize) -> f64 {
        if steps == 0 || !start.is_finite() || !end.is_finite() {
            return 1.0;
        }
        let delta = end - start;
        let len = libm::sqrt(delta.length_squared());
        if !len.is_finite() || len <= 1e-12 {
            return 1.0;
        }
        let ds = len / steps as f64;
        let tau: f64 =
            (0..steps).map(|i| self.sample_extinction(start + delta * ((i as f64 + 0.5) / steps as f64)) * ds).sum();
        libm::exp(-tau)
    }

    pub fn ray_transmittance_exact(&self, start: DVec3, end: DVec3) -> f64 {
        if !start.is_finite() || !end.is_finite() {
            return 1.0;
        }
        let delta = end - start;
        let len = libm::sqrt(delta.length_squared());
        if !len.is_finite() || len <= 1e-12 {
            return 1.0;
        }
        let (dir, inv_sqrt2, mut tau) = (delta / len, std::f64::consts::FRAC_1_SQRT_2, 0.0);
        for puff in &self.puffs {
            let r = puff.radius_m;
            let w = puff.position - start;
            let s0 = w.dot(dir);
            let d_perp_sq = (w - dir * s0).length_squared();
            let cutoff = 5.0 * r;
            if d_perp_sq <= cutoff * cutoff {
                let seg = 0.5 * (libm::erf((len - s0) * inv_sqrt2 / r) - libm::erf((-s0) * inv_sqrt2 / r));
                if seg > 0.0 {
                    let col = (puff.mass_extinction_m2_kg * puff.smoke_mass_kg) / (std::f64::consts::TAU * r * r);
                    tau += col * libm::exp(-0.5 * d_perp_sq / (r * r)) * seg;
                }
            }
        }
        libm::exp(-tau)
    }

    pub fn metrics(&self) -> SmokeMetrics {
        if self.puffs.is_empty() {
            return SmokeMetrics::default();
        }
        let (mut mass, mut max_alt, mut sum_r, mut max_t) = (0.0, f64::NEG_INFINITY, 0.0, 0.0_f64);
        for p in &self.puffs {
            mass += p.smoke_mass_kg;
            max_alt = max_alt.max(p.position.y);
            sum_r += p.radius_m;
            max_t = max_t.max(p.temperature_k);
        }
        SmokeMetrics {
            active_puffs: self.puffs.len(),
            total_smoke_mass_kg: mass,
            max_altitude_m: max_alt,
            mean_radius_m: sum_r / self.puffs.len() as f64,
            max_temperature_k: max_t,
        }
    }
}
