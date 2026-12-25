//! Deterministic 4th-order Runge-Kutta (RK4) atmospheric trajectory integration,
//! `eng-env` 3D wind/weather bridging, swept collision segments, and fire-control solvers.

use std::f64::consts::{FRAC_PI_2, PI};

use eng_core::GRAVITY;
use eng_env::Moment;
use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::error::{BallisticsError, require_finite, require_finite_vec3, require_non_negative, require_positive};
use crate::math::{clamp, horiz_len, launch_direction, vec_len, vec_len_sq};
use crate::projectile::{ISA_SEA_LEVEL_KINEMATIC_VISCOSITY_M2_S, ProjectileSpec};

/// Standard sea-level ISA air density, kg/m^3.
pub const ISA_SEA_LEVEL_DENSITY_KG_M3: f64 = 1.225;
/// Standard sea-level ISA speed of sound, m/s (15 deg C).
pub const ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S: f64 = 340.294;
/// Standard sea-level ISA atmospheric pressure, Pa.
pub const ISA_SEA_LEVEL_PRESSURE_PA: f64 = 101_325.0;
const ISA_LAPSE_RATIO_M: f64 = 0.0065 / 288.15;
const R_DRY_AIR: f64 = 287.058;
const R_WATER_VAPOR: f64 = 461.495;
const GAMMA_AIR: f64 = 1.4;
const ISA_PRESSURE_EXP: f64 = 5.255_88;

/// Local atmospheric properties sampled at a 3D world position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirSample {
    pub wind_velocity_m_s: DVec3,
    pub air_density_kg_m3: f64,
    pub speed_of_sound_m_s: f64,
    pub kinematic_viscosity_m2_s: f64,
}

impl AirSample {
    /// Zero-density vacuum sample.
    pub const VACUUM: Self = Self {
        wind_velocity_m_s: DVec3::ZERO,
        air_density_kg_m3: 0.0,
        speed_of_sound_m_s: ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S,
        kinematic_viscosity_m2_s: ISA_SEA_LEVEL_KINEMATIC_VISCOSITY_M2_S,
    };
}

#[inline]
fn isa_temp_ratio(alt_m: f64) -> f64 {
    1.0 - ISA_LAPSE_RATIO_M * clamp(alt_m, 0.0, 11_000.0)
}

/// Uniform wind and sea-level (or ISA altitude-lapsed) atmosphere configuration.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniformWind {
    pub wind_velocity_m_s: DVec3,
    pub air_density_kg_m3: f64,
    pub speed_of_sound_m_s: f64,
    pub kinematic_viscosity_m2_s: f64,
    pub reference_y_m: f64,
    pub isa_altitude_lapse: bool,
}

impl UniformWind {
    /// ISA sea-level atmosphere with constant wind and altitude lapse disabled.
    pub fn isa_constant(wind_velocity_m_s: DVec3) -> Self {
        Self {
            wind_velocity_m_s,
            air_density_kg_m3: ISA_SEA_LEVEL_DENSITY_KG_M3,
            speed_of_sound_m_s: ISA_SEA_LEVEL_SPEED_OF_SOUND_M_S,
            kinematic_viscosity_m2_s: ISA_SEA_LEVEL_KINEMATIC_VISCOSITY_M2_S,
            reference_y_m: 0.0,
            isa_altitude_lapse: false,
        }
    }

    /// ISA sea-level atmosphere with constant wind and tropospheric altitude lapse enabled.
    pub fn isa_lapsed(wind_velocity_m_s: DVec3) -> Self {
        Self { isa_altitude_lapse: true, ..Self::isa_constant(wind_velocity_m_s) }
    }

    /// Validates all fields.
    pub fn validate(&self) -> Result<(), BallisticsError> {
        require_finite_vec3("wind_velocity_m_s", self.wind_velocity_m_s)?;
        require_non_negative("air_density_kg_m3", self.air_density_kg_m3)?;
        require_positive("speed_of_sound_m_s", self.speed_of_sound_m_s)?;
        require_positive("kinematic_viscosity_m2_s", self.kinematic_viscosity_m2_s)?;
        require_finite("reference_y_m", self.reference_y_m)?;
        Ok(())
    }

    /// Samples air properties at `position`.
    pub fn sample(&self, position: DVec3) -> AirSample {
        let (tr, dr) = if self.isa_altitude_lapse && self.air_density_kg_m3 > 0.0 {
            let t = isa_temp_ratio(position.y - self.reference_y_m);
            (libm::sqrt(t), libm::pow(t, ISA_PRESSURE_EXP - 1.0))
        } else {
            (1.0, 1.0)
        };
        AirSample {
            wind_velocity_m_s: self.wind_velocity_m_s,
            air_density_kg_m3: self.air_density_kg_m3 * dr,
            speed_of_sound_m_s: self.speed_of_sound_m_s * tr,
            kinematic_viscosity_m2_s: self.kinematic_viscosity_m2_s / dr,
        }
    }
}

/// Live atmospheric field backed by an [`eng_env::Moment`].
#[derive(Clone, Copy, Debug)]
pub struct EnvAtmosphere<'a> {
    pub moment: &'a Moment<'a>,
    pub surface_y_m: f64,
    pub include_gusts: bool,
    pub gust_averaging_size_m: f64,
    pub sea_level_pressure_pa: f64,
}

impl<'a> EnvAtmosphere<'a> {
    /// Creates an [`EnvAtmosphere`] with gusts enabled and standard sea-level pressure.
    pub fn new(moment: &'a Moment<'a>, surface_y_m: f64) -> Self {
        Self {
            moment,
            surface_y_m,
            include_gusts: true,
            gust_averaging_size_m: 0.25,
            sea_level_pressure_pa: ISA_SEA_LEVEL_PRESSURE_PA,
        }
    }

    /// Validates numeric parameters.
    pub fn validate(&self) -> Result<(), BallisticsError> {
        require_finite("surface_y_m", self.surface_y_m)?;
        require_non_negative("gust_averaging_size_m", self.gust_averaging_size_m)?;
        require_positive("sea_level_pressure_pa", self.sea_level_pressure_pa)?;
        Ok(())
    }

    /// Samples wind velocity, humid-air density, speed of sound, and kinematic viscosity at `position`.
    pub fn sample(&self, position: DVec3) -> AirSample {
        let alt = position.y - self.surface_y_m;
        let wind_velocity_m_s = if self.include_gusts {
            self.moment.wind(position, self.surface_y_m, self.gust_averaging_size_m)
        } else {
            self.moment.mean_wind(alt)
        };
        let weather = self.moment.weather(position, self.surface_y_m);
        let temp_c = clamp(weather.temperature_c, -90.0, 80.0);
        let temp_k = temp_c + 273.15;
        let pressure_pa = self.sea_level_pressure_pa * libm::pow(isa_temp_ratio(alt), ISA_PRESSURE_EXP);
        let p_sat = 610.94 * libm::exp((17.625 * temp_c) / (temp_c + 243.04));
        let p_vap = clamp(clamp(weather.humidity, 0.0, 1.0) * p_sat, 0.0, 0.5 * pressure_pa);
        let air_density_kg_m3 = (pressure_pa - p_vap) / (R_DRY_AIR * temp_k) + p_vap / (R_WATER_VAPOR * temp_k);
        let mu = 1.458e-6 * (temp_k * libm::sqrt(temp_k)) / (temp_k + 110.4);
        AirSample {
            wind_velocity_m_s,
            air_density_kg_m3,
            speed_of_sound_m_s: libm::sqrt(GAMMA_AIR * R_DRY_AIR * temp_k),
            kinematic_viscosity_m2_s: mu / air_density_kg_m3,
        }
    }
}

/// Atmospheric model selector for [`BallisticWorld`].
#[derive(Clone, Copy, Debug)]
pub enum WorldAtmosphere<'a> {
    Vacuum,
    Uniform(UniformWind),
    Env(EnvAtmosphere<'a>),
}

/// Environmental context for ballistic trajectory integration.
#[derive(Clone, Copy, Debug)]
pub struct BallisticWorld<'a> {
    pub gravity: DVec3,
    pub atmosphere: WorldAtmosphere<'a>,
}

impl<'a> BallisticWorld<'a> {
    /// Vacuum world with downward gravity (`-gravity_m_s2` along Y).
    pub fn vacuum(gravity_m_s2: f64) -> Self {
        Self { gravity: DVec3::new(0.0, -gravity_m_s2, 0.0), atmosphere: WorldAtmosphere::Vacuum }
    }

    /// Standard sea-level ISA atmosphere with uniform wind and engine gravity (`9.81 m/s^2`).
    pub fn isa_sea_level(wind_velocity_m_s: DVec3) -> Self {
        Self {
            gravity: DVec3::new(0.0, -GRAVITY, 0.0),
            atmosphere: WorldAtmosphere::Uniform(UniformWind::isa_constant(wind_velocity_m_s)),
        }
    }

    /// Custom uniform atmosphere with explicit gravity, air density, speed of sound, and wind.
    pub fn uniform(
        gravity_m_s2: f64,
        air_density_kg_m3: f64,
        speed_of_sound_m_s: f64,
        wind_velocity_m_s: DVec3,
    ) -> Self {
        Self {
            gravity: DVec3::new(0.0, -gravity_m_s2, 0.0),
            atmosphere: WorldAtmosphere::Uniform(UniformWind {
                air_density_kg_m3,
                speed_of_sound_m_s,
                ..UniformWind::isa_constant(wind_velocity_m_s)
            }),
        }
    }

    /// Live atmospheric world driven by an [`eng_env::Moment`].
    pub fn from_env_moment(moment: &'a Moment<'a>, surface_y_m: f64) -> Self {
        Self {
            gravity: DVec3::new(0.0, -GRAVITY, 0.0),
            atmosphere: WorldAtmosphere::Env(EnvAtmosphere::new(moment, surface_y_m)),
        }
    }

    /// Sets vertical gravity magnitude `g` (pointing along `-Y`).
    pub fn with_gravity(mut self, gravity_m_s2: f64) -> Self {
        self.gravity = DVec3::new(0.0, -gravity_m_s2, 0.0);
        self
    }

    /// Enables or disables turbulent gusts when backed by [`WorldAtmosphere::Env`].
    pub fn with_gusts(mut self, include_gusts: bool) -> Self {
        if let WorldAtmosphere::Env(ref mut env) = self.atmosphere {
            env.include_gusts = include_gusts;
        }
        self
    }

    /// Enables or disables ISA tropospheric altitude lapse when backed by [`WorldAtmosphere::Uniform`].
    pub fn with_altitude_lapse(mut self, enabled: bool) -> Self {
        if let WorldAtmosphere::Uniform(ref mut u) = self.atmosphere {
            u.isa_altitude_lapse = enabled;
        }
        self
    }

    /// Validates world gravity and atmosphere parameters.
    pub fn validate(&self) -> Result<(), BallisticsError> {
        require_finite_vec3("gravity", self.gravity)?;
        match self.atmosphere {
            WorldAtmosphere::Vacuum => Ok(()),
            WorldAtmosphere::Uniform(u) => u.validate(),
            WorldAtmosphere::Env(env) => env.validate(),
        }
    }

    /// Samples local air state at `position`.
    #[inline]
    pub fn sample_air(&self, position: DVec3) -> AirSample {
        match self.atmosphere {
            WorldAtmosphere::Vacuum => AirSample::VACUUM,
            WorldAtmosphere::Uniform(u) => u.sample(position),
            WorldAtmosphere::Env(env) => env.sample(position),
        }
    }
}

/// Instantaneous kinematic state of a projectile in flight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectileState {
    pub position: DVec3,
    pub velocity: DVec3,
    pub angular_velocity: DVec3,
    pub time_s: f64,
}

impl ProjectileState {
    /// Creates a non-spinning projectile state at `t = 0`.
    pub fn new(position: DVec3, velocity: DVec3) -> Self {
        Self { position, velocity, angular_velocity: DVec3::ZERO, time_s: 0.0 }
    }

    /// Creates a spinning projectile state at `t = 0`.
    pub fn with_spin(position: DVec3, velocity: DVec3, angular_velocity: DVec3) -> Self {
        Self { position, velocity, angular_velocity, time_s: 0.0 }
    }

    /// Linear speed `|v|`, m/s.
    #[inline]
    pub fn speed_m_s(&self) -> f64 {
        vec_len(self.velocity)
    }

    /// Translational kinetic energy `0.5 * m * |v|^2`, J.
    #[inline]
    pub fn kinetic_energy_j(&self, mass_kg: f64) -> f64 {
        0.5 * mass_kg * vec_len_sq(self.velocity)
    }

    /// Validates all components are finite.
    pub fn validate(&self) -> Result<(), BallisticsError> {
        require_finite_vec3("position", self.position)?;
        require_finite_vec3("velocity", self.velocity)?;
        require_finite_vec3("angular_velocity", self.angular_velocity)?;
        require_finite("time_s", self.time_s)?;
        Ok(())
    }
}

/// Swept 3D line segment produced by a single integration step (`start -> end`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SweptSegment {
    pub start: DVec3,
    pub end: DVec3,
    pub t_start: f64,
    pub t_end: f64,
}

impl SweptSegment {
    /// Vector from `start` to `end`, m.
    #[inline]
    pub fn displacement(&self) -> DVec3 {
        self.end - self.start
    }

    /// Segment length `|end - start|`, m.
    #[inline]
    pub fn length(&self) -> f64 {
        vec_len(self.end - self.start)
    }
}

/// Rich sample returned after each RK4 integration step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrajectorySample {
    pub state: ProjectileState,
    pub segment: SweptSegment,
    pub acceleration: DVec3,
    pub speed_m_s: f64,
    pub mach: f64,
    pub drag_coeff: f64,
    pub kinetic_energy_j: f64,
}

#[inline]
fn eval_accel(vel: DVec3, omega: DVec3, spec: &ProjectileSpec, g: DVec3, air: AirSample) -> (DVec3, f64, f64) {
    if air.air_density_kg_m3 <= 0.0 {
        return (g, 0.0, 0.0);
    }
    let v_rel = vel - air.wind_velocity_m_s;
    let sp = vec_len(v_rel);
    let cd = spec.drag_coeff_with_viscosity(sp, air.speed_of_sound_m_s, air.kinematic_viscosity_m2_s);
    if sp <= 1e-12 {
        return (g, 0.0, cd);
    }
    let q_area = 0.5 * air.air_density_kg_m3 * spec.reference_area_m2;
    let drag = v_rel * (-q_area * cd * sp);
    let magnus = if spec.magnus_coeff > 0.0 && vec_len_sq(omega) > 0.0 {
        omega.cross(v_rel) * (q_area * (0.5 * spec.diameter_m) * spec.magnus_coeff)
    } else {
        DVec3::ZERO
    };
    (g + (drag + magnus) / spec.mass_kg, sp / air.speed_of_sound_m_s, cd)
}

#[inline]
fn local_stiffness_rate(state: &ProjectileState, spec: &ProjectileSpec, air: AirSample) -> f64 {
    if air.air_density_kg_m3 <= 0.0 {
        return 0.0;
    }
    let sp = vec_len(state.velocity - air.wind_velocity_m_s);
    let cd = spec.drag_coeff_with_viscosity(sp, air.speed_of_sound_m_s, air.kinematic_viscosity_m2_s);
    let q_m = 0.5 * air.air_density_kg_m3 * spec.reference_area_m2 / spec.mass_kg;
    2.0 * q_m * cd * sp
        + q_m * (0.5 * spec.diameter_m) * spec.magnus_coeff * vec_len(state.angular_velocity)
        + spec.spin_decay_rate * (air.air_density_kg_m3 / ISA_SEA_LEVEL_DENSITY_KG_M3)
}

#[inline]
fn rk4_substep(s: &ProjectileState, spec: &ProjectileSpec, world: &BallisticWorld<'_>, dt: f64) -> ProjectileState {
    let deriv = |p: DVec3, v: DVec3, w: DVec3| -> (DVec3, DVec3, DVec3) {
        let air = world.sample_air(p);
        let (a, _, _) = eval_accel(v, w, spec, world.gravity, air);
        let rho_scale =
            if air.air_density_kg_m3 > 0.0 { air.air_density_kg_m3 / ISA_SEA_LEVEL_DENSITY_KG_M3 } else { 0.0 };
        (v, a, w * (-spec.spin_decay_rate * rho_scale))
    };
    let h = 0.5 * dt;
    let k1 = deriv(s.position, s.velocity, s.angular_velocity);
    let k2 = deriv(s.position + k1.0 * h, s.velocity + k1.1 * h, s.angular_velocity + k1.2 * h);
    let k3 = deriv(s.position + k2.0 * h, s.velocity + k2.1 * h, s.angular_velocity + k2.2 * h);
    let k4 = deriv(s.position + k3.0 * dt, s.velocity + k3.1 * dt, s.angular_velocity + k3.2 * dt);
    let c = dt / 6.0;
    ProjectileState {
        position: s.position + (k1.0 + (k2.0 + k3.0) * 2.0 + k4.0) * c,
        velocity: s.velocity + (k1.1 + (k2.1 + k3.1) * 2.0 + k4.1) * c,
        angular_velocity: s.angular_velocity + (k1.2 + (k2.2 + k3.2) * 2.0 + k4.2) * c,
        time_s: s.time_s + dt,
    }
}

/// Advances `state` by `dt` seconds using classical 4th-order Runge-Kutta (RK4)
/// without repeating full configuration validation. Automatically substeps when `dt * rate > 1.0`.
pub fn step_rk4_unchecked(
    state: &ProjectileState,
    spec: &ProjectileSpec,
    world: &BallisticWorld<'_>,
    dt: f64,
) -> TrajectorySample {
    let next = if dt * local_stiffness_rate(state, spec, world.sample_air(state.position)) <= 1.0 {
        rk4_substep(state, spec, world, dt)
    } else {
        let (mut cur, mut rem) = (*state, dt);
        for _ in 0..8192 {
            if rem <= 1e-15 {
                break;
            }
            let rate = local_stiffness_rate(&cur, spec, world.sample_air(cur.position));
            let sub = if rate > 0.0 && rem * rate > 1.0 { (0.8 / rate).min(rem) } else { rem };
            cur = rk4_substep(&cur, spec, world, sub);
            rem -= sub;
        }
        cur.time_s = state.time_s + dt;
        cur
    };
    let (acceleration, mach, drag_coeff) =
        eval_accel(next.velocity, next.angular_velocity, spec, world.gravity, world.sample_air(next.position));
    TrajectorySample {
        state: next,
        segment: SweptSegment { start: state.position, end: next.position, t_start: state.time_s, t_end: next.time_s },
        acceleration,
        speed_m_s: vec_len(next.velocity),
        mach,
        drag_coeff,
        kinetic_energy_j: 0.5 * spec.mass_kg * vec_len_sq(next.velocity),
    }
}

/// Validates inputs and advances `state` by `dt > 0` seconds using classical 4th-order Runge-Kutta (RK4).
pub fn step_rk4(
    state: &ProjectileState,
    spec: &ProjectileSpec,
    world: &BallisticWorld<'_>,
    dt: f64,
) -> Result<TrajectorySample, BallisticsError> {
    require_positive("dt", dt)?;
    state.validate()?;
    spec.validate()?;
    world.validate()?;
    Ok(step_rk4_unchecked(state, spec, world, dt))
}

/// Summary of a complete simulated trajectory up to a horizontal plane crossing.
#[derive(Clone, Debug)]
pub struct TrajectorySummary {
    pub samples: Vec<TrajectorySample>,
    pub impact_state: ProjectileState,
    pub hit_plane: bool,
    pub apex_height_m: f64,
    pub apex_time_s: f64,
    pub horizontal_range_m: f64,
    pub lateral_drift_m: f64,
    pub flight_time_s: f64,
}

#[allow(clippy::too_many_arguments)]
fn refine_substep(
    prev: &ProjectileState,
    dt: f64,
    spec: &ProjectileSpec,
    world: &BallisticWorld<'_>,
    init_alpha: f64,
    tol: f64,
    decreasing: bool,
    max_iters: usize,
    eval: impl Fn(&TrajectorySample) -> (f64, f64),
) -> TrajectorySample {
    let (mut lo, mut hi, mut alpha) = (0.0, 1.0, clamp(init_alpha, 0.0, 1.0));
    let mut best = step_rk4_unchecked(prev, spec, world, (alpha * dt).max(1e-15));
    for _ in 0..max_iters {
        let (err, d_dt) = eval(&best);
        if libm::fabs(err) < tol {
            break;
        }
        if (decreasing && err > 0.0) || (!decreasing && err < 0.0) {
            lo = alpha;
        } else {
            hi = alpha;
        }
        let cand = if libm::fabs(d_dt * dt) > 1e-12 { alpha - err / (d_dt * dt) } else { 0.5 * (lo + hi) };
        alpha = if cand > lo && cand < hi { cand } else { 0.5 * (lo + hi) };
        if alpha * dt <= 1e-15 {
            break;
        }
        best = step_rk4_unchecked(prev, spec, world, alpha * dt);
    }
    best
}

/// Simulates a full trajectory until the projectile descends through horizontal plane `y = plane_y`
/// or `max_time_s` is reached.
pub fn simulate_to_plane(
    initial: ProjectileState,
    spec: &ProjectileSpec,
    world: &BallisticWorld<'_>,
    plane_y: f64,
    dt: f64,
    max_time_s: f64,
) -> Result<TrajectorySummary, BallisticsError> {
    initial.validate()?;
    spec.validate()?;
    world.validate()?;
    require_finite("plane_y", plane_y)?;
    require_positive("dt", dt)?;
    require_positive("max_time_s", max_time_s)?;

    let origin = initial.position;
    let h0 = horiz_len(initial.velocity.x, initial.velocity.z);
    let (fwd_x, fwd_z) = if h0 > 1e-12 { (initial.velocity.x / h0, initial.velocity.z / h0) } else { (0.0, -1.0) };
    let max_steps = (libm::ceil(max_time_s / dt).min(10_000_000.0) as usize).max(1);
    let mut samples = Vec::with_capacity(max_steps.min(4096));
    let (mut state, mut apex_y, mut apex_t, mut hit_plane) = (initial, initial.position.y, initial.time_s, false);

    for _ in 0..max_steps {
        let step_dt = (initial.time_s + max_time_s - state.time_s).min(dt);
        if step_dt <= 1e-15 {
            break;
        }
        let sample = step_rk4_unchecked(&state, spec, world, step_dt);
        let apex_sample = if state.velocity.y > 0.0 && sample.state.velocity.y <= 0.0 {
            let dvy = state.velocity.y - sample.state.velocity.y;
            let ap = refine_substep(
                &state,
                step_dt,
                spec,
                world,
                if dvy > 1e-15 { state.velocity.y / dvy } else { 0.5 },
                1e-11,
                true,
                8,
                |s| (s.state.velocity.y, s.acceleration.y),
            );
            if ap.state.position.y > apex_y {
                (apex_y, apex_t) = (ap.state.position.y, ap.state.time_s);
            }
            Some(ap)
        } else {
            if sample.state.position.y > apex_y {
                (apex_y, apex_t) = (sample.state.position.y, sample.state.time_s);
            }
            None
        };

        let (b_start, b_dt) = match apex_sample {
            Some(ap) if ap.state.position.y >= plane_y && sample.state.position.y <= plane_y => {
                (ap.state, sample.state.time_s - ap.state.time_s)
            }
            _ => (state, step_dt),
        };
        let crossed_down = b_start.position.y >= plane_y
            && sample.state.position.y <= plane_y
            && (sample.state.velocity.y < 0.0 || b_start.velocity.y < 0.0)
            && sample.state.time_s > initial.time_s + 1e-12;

        if crossed_down && b_dt > 1e-15 {
            let dy = sample.state.position.y - b_start.position.y;
            let init_a = if libm::fabs(dy) > 1e-15 { (plane_y - b_start.position.y) / dy } else { 0.5 };
            let mut impact = refine_substep(&b_start, b_dt, spec, world, init_a, 1e-12, true, 8, |s| {
                (s.state.position.y - plane_y, s.state.velocity.y)
            });
            (impact.segment.start, impact.segment.t_start) = (state.position, state.time_s);
            samples.push(impact);
            state = impact.state;
            hit_plane = true;
            break;
        }
        samples.push(sample);
        state = sample.state;
    }

    let (dx, dz) = (state.position.x - origin.x, state.position.z - origin.z);
    Ok(TrajectorySummary {
        samples,
        impact_state: state,
        hit_plane,
        apex_height_m: apex_y,
        apex_time_s: apex_t,
        horizontal_range_m: horiz_len(dx, dz),
        lateral_drift_m: -dx * fwd_z + dz * fwd_x,
        flight_time_s: state.time_s - initial.time_s,
    })
}

/// Trajectory branch selection for fire-control elevation solvers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrajectoryBranch {
    LowAngle,
    HighAngle,
}

/// Converged fire-control solution returned by [`solve_elevation_for_range`] and [`solve_firing_solution`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElevationSolution {
    pub elevation_rad: f64,
    pub azimuth_rad: f64,
    pub launch_direction: DVec3,
    pub flight_time_s: f64,
    pub impact_state: ProjectileState,
    pub range_error_m: f64,
    pub lateral_drift_m: f64,
    pub miss_distance_3d_m: f64,
    pub iterations: u32,
}

#[allow(clippy::too_many_arguments)]
fn eval_trial(
    spec: &ProjectileSpec,
    world: &BallisticWorld<'_>,
    origin: DVec3,
    heading: f64,
    muzzle: f64,
    range_m: f64,
    target_y: f64,
    dt: f64,
    el: f64,
) -> (f64, bool, ProjectileState) {
    let mut state = ProjectileState::new(origin, launch_direction(heading, el) * muzzle);
    let floor_y = origin.y.min(target_y) - range_m - 50.0;
    let max_t = ((2.0 * muzzle / world.gravity.y.abs().max(0.1)) * 2.5).clamp(15.0, 1200.0);
    let (mut prev_r, mut max_r) = (0.0, 0.0_f64);

    for _ in 0..(libm::ceil(max_t / dt) as usize).max(1) {
        let sample = step_rk4_unchecked(&state, spec, world, dt);
        let r = horiz_len(sample.state.position.x - origin.x, sample.state.position.z - origin.z);
        max_r = max_r.max(r);
        if r >= range_m {
            let dr = r - prev_r;
            let ref_s = refine_substep(
                &state,
                dt,
                spec,
                world,
                if dr > 1e-15 { (range_m - prev_r) / dr } else { 0.5 },
                1e-7,
                false,
                6,
                |s| {
                    let (rdx, rdz) = (s.state.position.x - origin.x, s.state.position.z - origin.z);
                    let rr = horiz_len(rdx, rdz);
                    let vr = if rr > 1e-12 {
                        (rdx * s.state.velocity.x + rdz * s.state.velocity.z) / rr
                    } else {
                        horiz_len(s.state.velocity.x, s.state.velocity.z)
                    };
                    (rr - range_m, vr)
                },
            );
            return (ref_s.state.position.y - target_y, true, ref_s.state);
        }
        if (sample.state.position.y < floor_y && sample.state.velocity.y < 0.0)
            || (r + 1e-6 < prev_r && state.time_s > 0.5)
        {
            return ((floor_y - target_y) + (max_r - range_m), false, sample.state);
        }
        prev_r = r;
        state = sample.state;
    }
    ((floor_y - target_y) + (max_r - range_m), false, state)
}

/// Solves for the gun/bow elevation angle required to reach `target_range_m` and `height_delta_m`
/// along a fixed azimuth `heading_rad`, accounting for live aerodynamic drag and 3D wind.
#[allow(clippy::too_many_arguments)]
pub fn solve_elevation_for_range(
    spec: &ProjectileSpec,
    world: &BallisticWorld<'_>,
    origin: DVec3,
    target_range_m: f64,
    height_delta_m: f64,
    heading_rad: f64,
    muzzle_speed_m_s: f64,
    branch: TrajectoryBranch,
    dt: f64,
) -> Result<ElevationSolution, BallisticsError> {
    spec.validate()?;
    world.validate()?;
    require_finite_vec3("origin", origin)?;
    require_positive("target_range_m", target_range_m)?;
    require_finite("height_delta_m", height_delta_m)?;
    require_finite("heading_rad", heading_rad)?;
    require_positive("muzzle_speed_m_s", muzzle_speed_m_s)?;
    require_positive("dt", dt)?;

    let target_y = origin.y + height_delta_m;
    let max_el = FRAC_PI_2 - 1e-4;
    let mut min_el = libm::atan2(height_delta_m, target_range_m).max(-max_el);
    if min_el >= max_el {
        return Err(BallisticsError::SolverFailed("target elevation angle is outside fireable bounds".to_owned()));
    }
    let trial = |el| eval_trial(spec, world, origin, heading_rad, muzzle_speed_m_s, target_range_m, target_y, dt, el);
    let mut iterations: u32 = 1;
    if trial(min_el).0 > 0.0 {
        min_el = -max_el;
    }

    let inv_phi = 0.5 * (libm::sqrt(5.0) - 1.0);
    let (mut a, mut b) = (min_el, max_el);
    let (mut c, mut d) = (b - inv_phi * (b - a), a + inv_phi * (b - a));
    let (mut fc, mut fd) = (trial(c), trial(d));
    iterations += 2;
    for _ in 0..28 {
        if fc.0 > fd.0 {
            (b, d, fd) = (d, c, fc);
            c = b - inv_phi * (b - a);
            fc = trial(c);
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + inv_phi * (b - a);
            fd = trial(d);
        }
        iterations += 1;
    }

    let (peak_el, peak) = if fc.0 >= fd.0 { (c, fc) } else { (d, fd) };
    if !peak.1 || peak.0 < -1e-4 {
        return Err(BallisticsError::SolverFailed(format!(
            "target at {target_range_m:.1} m (dh={height_delta_m:.1} m) out of range (shortfall {:.2} m)",
            peak.0
        )));
    }

    let (mut lo, mut hi, asc) = match branch {
        TrajectoryBranch::LowAngle => (min_el, peak_el, true),
        TrajectoryBranch::HighAngle => (peak_el, max_el, false),
    };
    let (mut best_el, mut best) = (peak_el, peak);
    for _ in 0..56 {
        let mid = 0.5 * (lo + hi);
        (best_el, best) = (mid, trial(mid));
        iterations += 1;
        if libm::fabs(best.0) < 1e-5 || (hi - lo) < 1e-12 {
            break;
        }
        if (asc && best.0 < 0.0) || (!asc && best.0 > 0.0) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    if !best.1 || libm::fabs(best.0) > 0.5 {
        return Err(BallisticsError::SolverFailed(format!(
            "elevation solver did not converge on {branch:?} branch (vertical error {:.2} m)",
            best.0
        )));
    }

    let (sin_h, cos_h) = libm::sincos(heading_rad);
    let target_pos = DVec3::new(origin.x + target_range_m * sin_h, target_y, origin.z - target_range_m * cos_h);
    let disp = best.2.position - origin;
    Ok(ElevationSolution {
        elevation_rad: best_el,
        azimuth_rad: heading_rad,
        launch_direction: launch_direction(heading_rad, best_el),
        flight_time_s: best.2.time_s,
        impact_state: best.2,
        range_error_m: (disp.x * sin_h - disp.z * cos_h) - target_range_m,
        lateral_drift_m: disp.x * cos_h + disp.z * sin_h,
        miss_distance_3d_m: vec_len(best.2.position - target_pos),
        iterations,
    })
}

/// Solves a full 3D fire-control solution (coupled elevation angle + upwind azimuth lead)
/// to strike `target` from `origin` under live aerodynamic drag, 3D crosswind, and wind shear.
pub fn solve_firing_solution(
    spec: &ProjectileSpec,
    world: &BallisticWorld<'_>,
    origin: DVec3,
    target: DVec3,
    muzzle_speed_m_s: f64,
    branch: TrajectoryBranch,
    dt: f64,
) -> Result<ElevationSolution, BallisticsError> {
    require_finite_vec3("origin", origin)?;
    require_finite_vec3("target", target)?;
    let (dx, dy, dz) = (target.x - origin.x, target.y - origin.y, target.z - origin.z);
    let target_range_m = horiz_len(dx, dz);
    if target_range_m <= 1e-6 {
        return Err(BallisticsError::SolverFailed("target horizontal distance from origin must be > 0".to_owned()));
    }

    let target_bearing = libm::atan2(dx, -dz);
    let (sin_t, cos_t) = libm::sincos(target_bearing);
    let (mut heading, mut total_iters, mut best_sol, mut prev_err, mut relax) =
        (target_bearing, 0_u32, None::<ElevationSolution>, f64::INFINITY, 1.0);

    for _ in 0..16 {
        let sol =
            solve_elevation_for_range(spec, world, origin, target_range_m, dy, heading, muzzle_speed_m_s, branch, dt)?;
        total_iters += sol.iterations;
        let imp = sol.impact_state.position;
        let miss_3d = vec_len(imp - target);
        let mut bearing_err = libm::atan2(imp.x - origin.x, -(imp.z - origin.z)) - target_bearing;
        while bearing_err > PI {
            bearing_err -= 2.0 * PI;
        }
        while bearing_err < -PI {
            bearing_err += 2.0 * PI;
        }

        let disp = imp - origin;
        let updated = ElevationSolution {
            azimuth_rad: heading,
            launch_direction: launch_direction(heading, sol.elevation_rad),
            range_error_m: (disp.x * sin_t - disp.z * cos_t) - target_range_m,
            lateral_drift_m: disp.x * cos_t + disp.z * sin_t,
            miss_distance_3d_m: miss_3d,
            iterations: total_iters,
            ..sol
        };
        if best_sol.is_none_or(|b| updated.miss_distance_3d_m < b.miss_distance_3d_m) {
            best_sol = Some(updated);
        }
        if miss_3d < 1e-3 || libm::fabs(bearing_err) < 1e-8 {
            break;
        }
        let abs_err = libm::fabs(bearing_err);
        if abs_err >= prev_err {
            relax *= 0.6;
        }
        prev_err = abs_err;
        heading -= relax * bearing_err;
    }

    match best_sol {
        Some(sol) if sol.miss_distance_3d_m < 1.0 => Ok(sol),
        Some(sol) => Err(BallisticsError::SolverFailed(format!(
            "3D firing solution failed to converge (best miss {:.2} m after {} iters)",
            sol.miss_distance_3d_m, sol.iterations
        ))),
        None => Err(BallisticsError::SolverFailed("firing solution failed to produce an iterate".to_owned())),
    }
}
