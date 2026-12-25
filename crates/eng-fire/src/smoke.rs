//! Deterministic Lagrangian buoyant smoke and battle-smog plume solver.
//!
//! Models continuous thermal fire/chimney plumes and instantaneous black-powder cannon bursts
//! using Boussinesq thermal buoyancy, Morton-Taylor-Turner turbulent air entrainment,
//! `eng-env` wind advection and wet-deposition rain washout, and Beer-Lambert optical extinction.

use crate::error::{FireError, check_gt, check_range, check_vec3};
use crate::fuel::BLACK_POWDER_SMOKE_EXTINCTION_M2_KG;
use eng_core::{DVec3, GRAVITY};
use eng_env::Moment;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Zero Celsius in Kelvin.
pub const CELSIUS_TO_KELVIN: f64 = 273.15;

/// Default Morton-Taylor-Turner axisymmetric turbulent entrainment coefficient alpha_e
/// (Morton, Taylor & Turner 1956, Proc. R. Soc. A 234:1-23).
pub const DEFAULT_ENTRAINMENT_ALPHA: f64 = 0.12;

/// Koschmieder contrast threshold constant ln(1 / 0.02) for meteorological visibility.
const KOSCHMIEDER_CONST: f64 = 3.912_023_005_428_146;

/// (2 * pi)^(3/2), normalization constant for 3D isotropic Gaussian puffs.
const TWO_PI_POW_3_2: f64 = 15.749_609_945_722_419;

/// Maximum Koschmieder visibility reported in smoke-free air, m.
const CLEAR_VISIBILITY_CAP_M: f64 = 100_000.0;

/// Tunable parameters for [`SmokeSim`], serializable to/from RON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmokeConfig {
    /// Morton-Taylor-Turner turbulent entrainment coefficient alpha_e (typically 0.09..=0.15).
    pub entrainment_alpha: f64,
    /// Aerodynamic drag coefficient C_d for puff relative motion (sphere ~0.47).
    pub drag_coeff: f64,
    /// Baseline atmospheric eddy diffusivity D_0, m^2/s, for calm-air dispersion.
    pub turbulent_dispersion_m2_s: f64,
    /// Additional eddy diffusivity per m/s of local ambient wind speed, m.
    pub wind_dispersion_factor: f64,
    /// Radiative cooling decay rate of hot soot clouds toward ambient, 1/s.
    pub radiative_cooling_rate_s: f64,
    /// Gentle gravitational soot settling speed once cooled to ambient, m/s.
    pub soot_settling_m_s: f64,
    /// Wet-deposition smoke scavenging rate per (mm/h) of rain, 1 / (mm/h * s).
    pub rain_washout_per_mm_h_s: f64,
    /// Maximum active puffs kept simultaneously (oldest/dilute puffs recycled deterministically).
    pub max_puffs: usize,
    /// Default puff lifetime before removal, s.
    pub default_max_age_s: f64,
    /// Minimum suspended smoke mass below which a puff is pruned, kg.
    pub min_smoke_mass_kg: f64,
    /// Maximum internal integration substep, s.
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
    /// Parses a RON-formatted smoke solver configuration and validates all bounds.
    pub fn from_ron(text: &str) -> Result<Self, FireError> {
        let cfg: Self = ron::from_str(text).map_err(|e| FireError::ParseError(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serializes this configuration to pretty RON after validation.
    pub fn to_ron(&self) -> Result<String, FireError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| FireError::ParseError(e.to_string()))
    }

    /// Rejects NaNs, infinities, and unphysical tuning values.
    pub fn validate(&self) -> Result<(), FireError> {
        check_range("entrainment_alpha", self.entrainment_alpha, 0.0, 1.0)?;
        check_range("drag_coeff", self.drag_coeff, 0.0, 5.0)?;
        check_range("turbulent_dispersion_m2_s", self.turbulent_dispersion_m2_s, 0.0, 50.0)?;
        check_range("wind_dispersion_factor", self.wind_dispersion_factor, 0.0, 5.0)?;
        check_range("radiative_cooling_rate_s", self.radiative_cooling_rate_s, 0.0, 10.0)?;
        check_range("soot_settling_m_s", self.soot_settling_m_s, 0.0, 5.0)?;
        check_range("rain_washout_per_mm_h_s", self.rain_washout_per_mm_h_s, 0.0, 0.1)?;
        if self.max_puffs == 0 {
            return Err(FireError::InvalidConfig("max_puffs must be >= 1".into()));
        }
        check_gt("default_max_age_s", self.default_max_age_s, 0.0)?;
        check_range("min_smoke_mass_kg", self.min_smoke_mass_kg, 0.0, 1.0)?;
        check_range("max_substep_dt", self.max_substep_dt, 1e-4, 1.0)?;
        Ok(())
    }
}

/// Classification of a smoke puff's origin for downstream shading and telemetry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmokeSourceKind {
    /// Continuous buoyant plume from burning timber, sails, oil, or brush.
    FirePlume,
    /// Instantaneous high-impulse muzzle jet from black-powder artillery or firearms.
    CannonBlast,
    /// Steady chimney or furnace exhaust plume.
    Chimney,
    /// Manually spawned puff.
    Custom,
}

/// Input specification for spawning a single thermal smoke puff.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokePuffSpec {
    /// Initial world position, m.
    pub position: DVec3,
    /// Initial world velocity, m/s.
    pub velocity: DVec3,
    /// Initial Gaussian characteristic radius sigma_r, m (> 0).
    pub radius_m: f64,
    /// Initial gas temperature, K.
    pub temperature_k: f64,
    /// Suspended smoke particulate mass, kg (> 0).
    pub smoke_mass_kg: f64,
    /// Optical mass extinction coefficient K_m, m^2/kg.
    pub mass_extinction_m2_kg: f64,
    /// Soot darkness factor (0 = light gray/white smog, 1 = black oil soot).
    pub soot_density_factor: f64,
    /// Maximum lifetime before pruning, s.
    pub max_age_s: f64,
    /// Origin category.
    pub source: SmokeSourceKind,
}

impl SmokePuffSpec {
    /// Validates every field of the puff specification.
    pub fn validate(&self) -> Result<(), FireError> {
        check_vec3("position", self.position)?;
        check_vec3("velocity", self.velocity)?;
        check_range("radius_m", self.radius_m, 1e-3, 500.0)?;
        check_range("temperature_k", self.temperature_k, 150.0, 5_000.0)?;
        check_gt("smoke_mass_kg", self.smoke_mass_kg, 0.0)?;
        check_range("mass_extinction_m2_kg", self.mass_extinction_m2_kg, 100.0, 50_000.0)?;
        check_range("soot_density_factor", self.soot_density_factor, 0.0, 1.0)?;
        check_gt("max_age_s", self.max_age_s, 0.0)?;
        Ok(())
    }
}

/// A single Lagrangian Gaussian smoke puff tracked by [`SmokeSim`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokePuff {
    /// Monotonic deterministic identifier.
    pub id: u64,
    /// Current world center, m.
    pub position: DVec3,
    /// Current center-of-mass velocity, m/s.
    pub velocity: DVec3,
    /// Current Gaussian radius sigma_r, m.
    pub radius_m: f64,
    /// Current internal puff temperature, K.
    pub temperature_k: f64,
    /// Current suspended particulate mass, kg.
    pub smoke_mass_kg: f64,
    /// Optical mass extinction cross-section K_m, m^2/kg.
    pub mass_extinction_m2_kg: f64,
    /// Soot darkness factor (0..=1).
    pub soot_density_factor: f64,
    /// Elapsed lifetime, s.
    pub age_s: f64,
    /// Maximum lifetime, s.
    pub max_age_s: f64,
    /// Origin kind.
    pub source: SmokeSourceKind,
}

impl SmokePuff {
    /// Peak smoke particulate concentration at the puff center, kg/m^3.
    pub fn center_concentration_kg_m3(&self) -> f64 {
        let r3 = self.radius_m * self.radius_m * self.radius_m;
        self.smoke_mass_kg / (TWO_PI_POW_3_2 * r3)
    }

    /// Peak optical extinction coefficient at the puff center, 1/m.
    pub fn center_extinction_per_m(&self) -> f64 {
        self.mass_extinction_m2_kg * self.center_concentration_kg_m3()
    }
}

/// Handle identifying a continuous [`SmokeEmitter`] inside [`SmokeSim`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EmitterId(pub u64);

/// Continuous buoyant plume emitter (fire, chimney, brazier, torch).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokeEmitter {
    /// World emission point, m.
    pub position: DVec3,
    /// Convective/total fire heat release rate Q, kW (drives plume buoyancy and initial rise).
    pub heat_release_kw: f64,
    /// Smoke particulate mass emission rate, kg/s.
    pub smoke_rate_kg_s: f64,
    /// Initial puff radius at the vent/flame base, m.
    pub exit_radius_m: f64,
    /// Additional initial exit velocity (e.g. chimney draft), m/s.
    pub exit_velocity: DVec3,
    /// Specific optical mass extinction coefficient K_m, m^2/kg.
    pub mass_extinction_m2_kg: f64,
    /// Soot darkness factor (0..=1).
    pub soot_density_factor: f64,
    /// Period between spawned puffs, s.
    pub spawn_interval_s: f64,
    /// Internal time accumulator, s.
    pub accumulator_s: f64,
    /// Whether this emitter is currently active.
    pub enabled: bool,
    /// Source classification.
    pub source: SmokeSourceKind,
}

impl SmokeEmitter {
    /// Validates emitter parameters.
    pub fn validate(&self) -> Result<(), FireError> {
        check_vec3("position", self.position)?;
        check_vec3("exit_velocity", self.exit_velocity)?;
        check_range("heat_release_kw", self.heat_release_kw, 0.0, 1e8)?;
        check_range("smoke_rate_kg_s", self.smoke_rate_kg_s, 0.0, 1_000.0)?;
        check_range("exit_radius_m", self.exit_radius_m, 0.05, 50.0)?;
        check_range("mass_extinction_m2_kg", self.mass_extinction_m2_kg, 100.0, 50_000.0)?;
        check_range("soot_density_factor", self.soot_density_factor, 0.0, 1.0)?;
        check_range("spawn_interval_s", self.spawn_interval_s, 0.01, 60.0)?;
        if !self.accumulator_s.is_finite() || self.accumulator_s < 0.0 {
            return Err(FireError::InvalidConfig(format!(
                "accumulator_s must be finite and >= 0, got {}",
                self.accumulator_s
            )));
        }
        Ok(())
    }
}

/// Point sample of volumetric smoke optical and thermal properties at a world position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogSample {
    /// Local Beer-Lambert optical extinction coefficient sigma_ext, 1/m.
    pub extinction_per_m: f64,
    /// Local suspended smoke particulate density, kg/m^3.
    pub smoke_concentration_kg_m3: f64,
    /// Mass-weighted gas temperature (or ambient if smoke-free), K.
    pub temperature_k: f64,
    /// Mass-weighted soot darkness factor (0..=1).
    pub soot_density: f64,
    /// Local Koschmieder meteorological optical range V = 3.912 / sigma_ext, m.
    pub visibility_m: f64,
}

/// Aggregate telemetry for [`SmokeSim`].
#[derive(Clone, Copy, Debug, PartialEq)]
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
    /// Creates an empty smoke solver with validated configuration.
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

    /// Returns the active configuration.
    pub fn config(&self) -> &SmokeConfig {
        &self.config
    }

    /// Returns total simulated time elapsed, s.
    pub fn time_s(&self) -> f64 {
        self.time_s
    }

    /// Returns a read-only slice of all active smoke puffs.
    pub fn puffs(&self) -> &[SmokePuff] {
        &self.puffs
    }

    /// Spawns a single validated smoke puff and returns its deterministic ID.
    pub fn spawn_puff(&mut self, spec: SmokePuffSpec) -> Result<u64, FireError> {
        spec.validate()?;
        if self.puffs.len() >= self.config.max_puffs {
            self.evict_most_dilute_puff();
        }
        let id = self.next_puff_id;
        self.next_puff_id = self.next_puff_id.wrapping_add(1);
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

    /// Spawns a deterministic multi-puff black-powder cannon discharge jet at `muzzle_pos`.
    ///
    /// Roughly 55% of black-powder charge mass converts to dense particulate smoke
    /// (K2CO3, K2SO4, K2S, carbon). The initial high-speed muzzle jet rapidly entrains
    /// surrounding air via Morton-Taylor-Turner mixing, decelerating over 3-8 m into a
    /// billowing, buoyant battle-smog bank that drifts in `eng-env` wind.
    ///
    /// Returns the deterministic IDs of the spawned puffs.
    pub fn spawn_cannon_blast(
        &mut self,
        muzzle_pos: DVec3,
        muzzle_dir: DVec3,
        charge_kg: f64,
        ambient_temp_k: f64,
    ) -> Result<Vec<u64>, FireError> {
        check_vec3("muzzle_pos", muzzle_pos)?;
        check_vec3("muzzle_dir", muzzle_dir)?;
        check_range("charge_kg", charge_kg, 0.01, 500.0)?;
        check_range("ambient_temp_k", ambient_temp_k, 180.0, 400.0)?;

        let dir_len = libm::sqrt(muzzle_dir.length_squared());
        if dir_len <= 1e-9 {
            return Err(FireError::InvalidStep("muzzle_dir must be non-zero".into()));
        }
        let dir = muzzle_dir / dir_len;

        // Deterministic orthogonal basis for slight lateral spread in the muzzle cone.
        let up_ref = if libm::fabs(dir.y) < 0.9 { DVec3::Y } else { DVec3::X };
        let right = dir.cross(up_ref);
        let right_len = libm::sqrt(right.length_squared());
        let right = right / right_len;
        let up = right.cross(dir);

        // Black powder converts ~55% of propellant mass into solid smoke particulates.
        let total_smoke_mass = 0.55 * charge_kg;
        let base_radius = (0.35 * libm::cbrt(charge_kg)).clamp(0.22, 2.5);

        // 5 deterministic puffs spanning the muzzle jet: leading fast core, mid cloud, and breech ring.
        // Mass fractions sum identically to 1.0 so smoke mass is conserved exactly.
        const LAYOUT: [(f64, f64, f64, f64, f64, f64, f64); 5] = [
            // (axial_offset_m, lateral_r, lateral_u, speed_m_s, radius_mult, temp_excess_k, mass_frac)
            (1.6, 0.00, 0.05, 48.0, 1.05, 820.0, 0.28),
            (1.0, 0.18, 0.10, 34.0, 1.15, 720.0, 0.24),
            (0.8, -0.18, 0.08, 32.0, 1.15, 700.0, 0.22),
            (0.4, 0.05, -0.06, 20.0, 1.00, 560.0, 0.16),
            (0.1, -0.04, 0.04, 9.0, 0.85, 420.0, 0.10),
        ];

        let mut ids = Vec::with_capacity(LAYOUT.len());
        for (axial, lat_r, lat_u, speed, r_mult, dt_k, frac) in LAYOUT {
            let offset = dir * (axial * base_radius) + right * (lat_r * base_radius) + up * (lat_u * base_radius);
            let lateral_v = (right * lat_r + up * lat_u) * (0.25 * speed);
            let spec = SmokePuffSpec {
                position: muzzle_pos + offset,
                velocity: dir * speed + lateral_v,
                radius_m: base_radius * r_mult,
                temperature_k: ambient_temp_k + dt_k,
                smoke_mass_kg: total_smoke_mass * frac,
                mass_extinction_m2_kg: BLACK_POWDER_SMOKE_EXTINCTION_M2_KG,
                soot_density_factor: 0.15,
                max_age_s: self.config.default_max_age_s,
                source: SmokeSourceKind::CannonBlast,
            };
            ids.push(self.spawn_puff(spec)?);
        }
        Ok(ids)
    }

    /// Registers a continuous smoke plume emitter.
    pub fn add_emitter(&mut self, emitter: SmokeEmitter) -> Result<EmitterId, FireError> {
        emitter.validate()?;
        let id = EmitterId(self.next_emitter_id);
        self.next_emitter_id = self.next_emitter_id.wrapping_add(1);
        self.emitters.insert(id, emitter);
        Ok(id)
    }

    /// Returns a reference to an emitter by ID.
    pub fn emitter(&self, id: EmitterId) -> Option<&SmokeEmitter> {
        self.emitters.get(&id)
    }

    /// Returns a mutable reference to an emitter by ID.
    pub fn emitter_mut(&mut self, id: EmitterId) -> Option<&mut SmokeEmitter> {
        self.emitters.get_mut(&id)
    }

    /// Removes an emitter by ID.
    pub fn remove_emitter(&mut self, id: EmitterId) -> Option<SmokeEmitter> {
        self.emitters.remove(&id)
    }

    /// Advances all emitters and puffs by `dt` seconds using `eng-env` wind and weather.
    pub fn step(&mut self, dt: f64, env: &Moment<'_>, surface_y: f64) -> Result<(), FireError> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err(FireError::InvalidStep(format!("dt must be finite and > 0, got {dt}")));
        }
        if !surface_y.is_finite() {
            return Err(FireError::InvalidStep(format!("surface_y must be finite, got {surface_y}")));
        }

        let substeps = (libm::ceil(dt / self.config.max_substep_dt) as usize).max(1);
        let sub_dt = dt / (substeps as f64);

        for _ in 0..substeps {
            self.step_emitters(sub_dt, env, surface_y)?;
            self.step_puffs(sub_dt, env, surface_y);
            self.time_s += sub_dt;
        }
        Ok(())
    }

    /// Computes initial thermal plume temperature excess and upward velocity for a fire heat release rate.
    pub(crate) fn plume_initial_state(heat_release_kw: f64, exit_radius_m: f64, ambient_temp_k: f64) -> (f64, f64) {
        if heat_release_kw <= 0.0 {
            return (ambient_temp_k, 0.0);
        }
        // Plume centerline scaling from Morton-Taylor-Turner / Heskestad buoyant plume theory:
        // w_0 ~ 1.0 * (Q_kW / (r_0 + 0.3))^(1/3), capped reasonably for strong fires.
        let r_eff = exit_radius_m.max(0.15);
        let w_buoy = (1.1 * libm::cbrt(heat_release_kw / (r_eff + 0.3))).min(18.0);
        // Convective fraction ~0.70 of total heat release heats entrained base plume air.
        let q_conv_w = 0.70 * heat_release_kw * 1_000.0;
        let area = std::f64::consts::PI * r_eff * r_eff;
        let air_mass_flux = (1.2 * area * w_buoy.max(0.8)).max(0.15);
        let dt_excess = (q_conv_w / (air_mass_flux * 1_005.0)).min(750.0);
        (ambient_temp_k + dt_excess, w_buoy)
    }

    fn step_emitters(&mut self, dt: f64, env: &Moment<'_>, surface_y: f64) -> Result<(), FireError> {
        let mut to_spawn = Vec::new();
        for emitter in self.emitters.values_mut() {
            if !emitter.enabled || emitter.smoke_rate_kg_s <= 0.0 {
                continue;
            }
            emitter.accumulator_s += dt;
            while emitter.accumulator_s >= emitter.spawn_interval_s {
                emitter.accumulator_s -= emitter.spawn_interval_s;
                let weather = env.weather(emitter.position, surface_y);
                let t_amb = weather.temperature_c + CELSIUS_TO_KELVIN;
                let local_wind = env.wind(emitter.position, surface_y, 2.0 * emitter.exit_radius_m);
                let (t_init, w_buoy) = Self::plume_initial_state(emitter.heat_release_kw, emitter.exit_radius_m, t_amb);
                let smoke_mass = emitter.smoke_rate_kg_s * emitter.spawn_interval_s;
                if smoke_mass > self.config.min_smoke_mass_kg {
                    to_spawn.push(SmokePuffSpec {
                        position: emitter.position,
                        velocity: DVec3::new(local_wind.x, 0.0, local_wind.z)
                            + emitter.exit_velocity
                            + DVec3::new(0.0, w_buoy, 0.0),
                        radius_m: emitter.exit_radius_m,
                        temperature_k: t_init,
                        smoke_mass_kg: smoke_mass,
                        mass_extinction_m2_kg: emitter.mass_extinction_m2_kg,
                        soot_density_factor: emitter.soot_density_factor,
                        max_age_s: self.config.default_max_age_s,
                        source: emitter.source,
                    });
                }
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

            // 1. Boussinesq thermal buoyancy acceleration along +Y: a_b = g * (T - T_amb) / T_amb.
            let dt_excess = puff.temperature_k - t_amb;
            let a_buoy = GRAVITY * (dt_excess / t_amb);
            puff.velocity.y += a_buoy * dt;

            // 2. Relative velocity through local ambient wind.
            let v_rel = puff.velocity - wind;
            let v_rel_mag = libm::sqrt(v_rel.length_squared());
            let wind_mag = libm::sqrt(wind.length_squared());

            // 3. Morton-Taylor-Turner turbulent air entrainment + atmospheric eddy dispersion.
            let d_turb = cfg.turbulent_dispersion_m2_s + cfg.wind_dispersion_factor * wind_mag;
            let dr_dt = cfg.entrainment_alpha * v_rel_mag + d_turb / puff.radius_m;
            let r_old = puff.radius_m;
            let r_new = r_old + dr_dt * dt;
            let r_ratio = r_old / r_new;
            let vol_ratio = r_ratio * r_ratio * r_ratio;

            // 4. Enthalpy-conserving entrainment cooling + radiative soot cooling toward T_amb.
            let rad_decay = libm::exp(-cfg.radiative_cooling_rate_s * dt);
            let dt_excess_new = dt_excess * vol_ratio * rad_decay;
            puff.temperature_k = t_amb + dt_excess_new;

            // 5. Momentum-conserving entrainment mixing + quadratic aerodynamic drag.
            let v_rel_ent = v_rel * vol_ratio;
            let v_rel_ent_mag = libm::sqrt(v_rel_ent.length_squared());
            let drag_denom = 1.0 + (3.0 * cfg.drag_coeff / (8.0 * r_new)) * v_rel_ent_mag * dt;
            let v_rel_new = v_rel_ent / drag_denom;
            puff.velocity = wind + v_rel_new;

            // 6. Gentle Stokes soot settling once cooled near ambient.
            let cool_weight = 1.0 / (1.0 + (dt_excess_new.max(0.0) / 15.0));
            let settle_v = DVec3::new(0.0, -cfg.soot_settling_m_s * cool_weight, 0.0);
            puff.position += (puff.velocity + settle_v) * dt;

            // 7. Keep puff above the ground/sea surface (no subterranean drift).
            let floor_y = surface_y + 0.25 * r_new;
            if puff.position.y < floor_y {
                puff.position.y = floor_y;
                if puff.velocity.y < 0.0 {
                    puff.velocity.y = 0.0;
                }
            }

            // 8. Rain wet deposition (washout of airborne particulates).
            if weather.rain_mm_h > 0.0 && cfg.rain_washout_per_mm_h_s > 0.0 {
                puff.smoke_mass_kg *= libm::exp(-cfg.rain_washout_per_mm_h_s * weather.rain_mm_h * dt);
            }

            puff.radius_m = r_new;
            puff.age_s += dt;
        }

        let min_mass = cfg.min_smoke_mass_kg;
        self.puffs.retain(|p| p.age_s < p.max_age_s && p.smoke_mass_kg >= min_mass);
    }

    /// Deterministically evicts the single most optically dilute puff (tie-broken by oldest ID)
    /// when `max_puffs` is reached.
    fn evict_most_dilute_puff(&mut self) {
        if self.puffs.is_empty() {
            return;
        }
        let mut worst_idx = 0;
        let mut worst_ext = self.puffs[0].center_extinction_per_m();
        let mut worst_id = self.puffs[0].id;
        for (i, puff) in self.puffs.iter().enumerate().skip(1) {
            let ext = puff.center_extinction_per_m();
            if ext < worst_ext || (ext == worst_ext && puff.id < worst_id) {
                worst_idx = i;
                worst_ext = ext;
                worst_id = puff.id;
            }
        }
        self.puffs.remove(worst_idx);
    }

    /// Evaluates the local optical extinction coefficient sigma_ext(pos), 1/m, summed over all puffs.
    pub fn sample_extinction(&self, pos: DVec3) -> f64 {
        let mut sigma = 0.0;
        for puff in &self.puffs {
            let r = puff.radius_m;
            let cutoff = 4.5 * r;
            let dist_sq = (pos - puff.position).length_squared();
            if dist_sq > cutoff * cutoff {
                continue;
            }
            let norm = puff.smoke_mass_kg / (TWO_PI_POW_3_2 * r * r * r);
            let gaussian = libm::exp(-0.5 * dist_sq / (r * r));
            sigma += puff.mass_extinction_m2_kg * norm * gaussian;
        }
        sigma
    }

    /// Evaluates full volumetric smoke properties at `pos`.
    pub fn sample_fog(&self, pos: DVec3, ambient_temp_k: f64) -> FogSample {
        let mut sigma = 0.0;
        let mut conc_sum = 0.0;
        let mut temp_weighted = 0.0;
        let mut soot_weighted = 0.0;

        for puff in &self.puffs {
            let r = puff.radius_m;
            let cutoff = 4.5 * r;
            let dist_sq = (pos - puff.position).length_squared();
            if dist_sq > cutoff * cutoff {
                continue;
            }
            let c = (puff.smoke_mass_kg / (TWO_PI_POW_3_2 * r * r * r)) * libm::exp(-0.5 * dist_sq / (r * r));
            sigma += puff.mass_extinction_m2_kg * c;
            conc_sum += c;
            temp_weighted += c * puff.temperature_k;
            soot_weighted += c * puff.soot_density_factor;
        }

        let (temperature_k, soot_density) = if conc_sum > 1e-12 {
            (temp_weighted / conc_sum, (soot_weighted / conc_sum).clamp(0.0, 1.0))
        } else {
            (ambient_temp_k, 0.0)
        };
        let visibility_m = if sigma > 1e-12 {
            (KOSCHMIEDER_CONST / sigma).min(CLEAR_VISIBILITY_CAP_M)
        } else {
            CLEAR_VISIBILITY_CAP_M
        };

        FogSample {
            extinction_per_m: sigma,
            smoke_concentration_kg_m3: conc_sum,
            temperature_k,
            soot_density,
            visibility_m,
        }
    }

    /// Beer-Lambert ray transmittance `T = exp(-integral sigma_ext ds)` in `(0, 1]` from `start` to `end`,
    /// evaluated using `steps` midpoint quadrature samples.
    pub fn ray_transmittance(&self, start: DVec3, end: DVec3, steps: usize) -> f64 {
        if steps == 0 {
            return 1.0;
        }
        let delta = end - start;
        let length = libm::sqrt(delta.length_squared());
        if !length.is_finite() || length <= 1e-12 {
            return 1.0;
        }
        let ds = length / (steps as f64);
        let mut optical_depth = 0.0;
        for i in 0..steps {
            let frac = (i as f64 + 0.5) / (steps as f64);
            let p = start + delta * frac;
            optical_depth += self.sample_extinction(p) * ds;
        }
        libm::exp(-optical_depth)
    }

    /// Exact analytical Beer-Lambert ray transmittance `T = exp(-tau)` in `(0, 1]` along the
    /// finite segment `start -> end`, integrating each 3D Gaussian puff in closed form via `libm::erf`.
    pub fn ray_transmittance_exact(&self, start: DVec3, end: DVec3) -> f64 {
        let delta = end - start;
        let length = libm::sqrt(delta.length_squared());
        if !length.is_finite() || length <= 1e-12 {
            return 1.0;
        }
        let dir = delta / length;
        let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;
        let mut optical_depth = 0.0;

        for puff in &self.puffs {
            let r = puff.radius_m;
            let w = puff.position - start;
            let s0 = w.dot(dir);
            let d_perp_sq = (w.length_squared() - s0 * s0).max(0.0);
            let cutoff = 5.0 * r;
            if d_perp_sq > cutoff * cutoff {
                continue;
            }
            let erf_hi = libm::erf((length - s0) * inv_sqrt2 / r);
            let erf_lo = libm::erf((-s0) * inv_sqrt2 / r);
            let seg_frac = 0.5 * (erf_hi - erf_lo);
            if seg_frac <= 0.0 {
                continue;
            }
            let col_tau = (puff.mass_extinction_m2_kg * puff.smoke_mass_kg) / (std::f64::consts::TAU * r * r);
            optical_depth += col_tau * libm::exp(-0.5 * d_perp_sq / (r * r)) * seg_frac;
        }
        libm::exp(-optical_depth)
    }

    /// Returns aggregate metrics across all active puffs.
    pub fn metrics(&self) -> SmokeMetrics {
        if self.puffs.is_empty() {
            return SmokeMetrics {
                active_puffs: 0,
                total_smoke_mass_kg: 0.0,
                max_altitude_m: 0.0,
                mean_radius_m: 0.0,
                max_temperature_k: 0.0,
            };
        }
        let mut total_mass = 0.0;
        let mut max_alt = f64::NEG_INFINITY;
        let mut sum_r = 0.0;
        let mut max_t = 0.0_f64;
        for p in &self.puffs {
            total_mass += p.smoke_mass_kg;
            if p.position.y > max_alt {
                max_alt = p.position.y;
            }
            sum_r += p.radius_m;
            if p.temperature_k > max_t {
                max_t = p.temperature_k;
            }
        }
        SmokeMetrics {
            active_puffs: self.puffs.len(),
            total_smoke_mass_kg: total_mass,
            max_altitude_m: max_alt,
            mean_radius_m: sum_r / (self.puffs.len() as f64),
            max_temperature_k: max_t,
        }
    }
}
