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
/// Standard sea-level ISA temperature, K (15 deg C).
const ISA_SEA_LEVEL_TEMP_K: f64 = 288.15;
/// Troposphere temperature lapse rate, K/m (ISO 2533).
const ISA_LAPSE_RATE_K_M: f64 = 0.0065;
/// Specific gas constant of dry air, J/(kg*K).
const R_DRY_AIR: f64 = 287.058;
/// Specific gas constant of water vapor, J/(kg*K).
const R_WATER_VAPOR: f64 = 461.495;
/// Ratio of specific heats for dry air, dimensionless.
const GAMMA_AIR: f64 = 1.4;
/// Barometric exponent `g / (R_d * L)` for standard troposphere.
const ISA_PRESSURE_EXPONENT: f64 = 5.255_88;

/// Local atmospheric properties sampled at a 3D world position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirSample {
    /// Local 3D air velocity vector, m/s.
    pub wind_velocity_m_s: DVec3,
    /// Local air mass density, kg/m^3.
    pub air_density_kg_m3: f64,
    /// Local speed of sound, m/s.
    pub speed_of_sound_m_s: f64,
    /// Local kinematic viscosity `nu = mu / rho`, m^2/s.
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

/// Uniform wind and sea-level (or ISA altitude-lapsed) atmosphere configuration.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniformWind {
    /// Constant 3D wind velocity vector, m/s.
    pub wind_velocity_m_s: DVec3,
    /// Reference air density at `reference_y_m`, kg/m^3.
    pub air_density_kg_m3: f64,
    /// Reference speed of sound at `reference_y_m`, m/s.
    pub speed_of_sound_m_s: f64,
    /// Reference kinematic viscosity, m^2/s.
    pub kinematic_viscosity_m2_s: f64,
    /// Reference altitude `y` where `air_density_kg_m3` is defined, m.
    pub reference_y_m: f64,
    /// Whether to apply ISA tropospheric density and speed-of-sound lapse with height.
    pub isa_altitude_lapse: bool,
}

impl UniformWind {
    /// Creates an ISA sea-level atmosphere with constant wind velocity and altitude lapse disabled
    /// (constant density, ideal for clean range tables and analytical drag comparisons).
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

    /// Creates an ISA sea-level atmosphere with constant wind and tropospheric altitude lapse enabled.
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
        if !self.isa_altitude_lapse || self.air_density_kg_m3 == 0.0 {
            return AirSample {
                wind_velocity_m_s: self.wind_velocity_m_s,
                air_density_kg_m3: self.air_density_kg_m3,
                speed_of_sound_m_s: self.speed_of_sound_m_s,
                kinematic_viscosity_m2_s: self.kinematic_viscosity_m2_s,
            };
        }
        let h = clamp(position.y - self.reference_y_m, 0.0, 11_000.0);
        let temp_ratio = 1.0 - (ISA_LAPSE_RATE_K_M * h) / ISA_SEA_LEVEL_TEMP_K;
        let density_ratio = libm::pow(temp_ratio, ISA_PRESSURE_EXPONENT - 1.0);
        let sound_ratio = libm::sqrt(temp_ratio);
        let rho = self.air_density_kg_m3 * density_ratio;
        let nu = self.kinematic_viscosity_m2_s / density_ratio;
        AirSample {
            wind_velocity_m_s: self.wind_velocity_m_s,
            air_density_kg_m3: rho,
            speed_of_sound_m_s: self.speed_of_sound_m_s * sound_ratio,
            kinematic_viscosity_m2_s: nu,
        }
    }
}

/// Live atmospheric field backed by an [`eng_env::Moment`].
///
/// Queries 3D height-dependent boundary-layer wind shear (and optional gusts) plus local
/// temperature and humidity from `eng-env`, deriving exact humid-air density, speed of sound,
/// and Sutherland viscosity.
#[derive(Clone, Copy, Debug)]
pub struct EnvAtmosphere<'a> {
    /// Borrowed weather/wind snapshot from `eng-env`.
    pub moment: &'a Moment<'a>,
    /// Ground or calm sea surface elevation `y`, m.
    pub surface_y_m: f64,
    /// Whether to include turbulent 3D gusts (`Moment::wind`) or use smooth mean shear (`Moment::mean_wind`).
    pub include_gusts: bool,
    /// Spatial averaging size passed to `Moment::wind`, m (typically projectile diameter or 0.5 m).
    pub gust_averaging_size_m: f64,
    /// Sea-level atmospheric pressure, Pa (default `101325.0`).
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
        let wind_velocity_m_s = if self.include_gusts {
            self.moment.wind(position, self.surface_y_m, self.gust_averaging_size_m)
        } else {
            self.moment.mean_wind(position.y - self.surface_y_m)
        };

        let weather = self.moment.weather(position, self.surface_y_m);
        let temp_c = clamp(weather.temperature_c, -90.0, 80.0);
        let temp_k = temp_c + 273.15;
        let humidity = clamp(weather.humidity, 0.0, 1.0);

        // Barometric pressure lapse above surface_y (ISO 2533 troposphere).
        let alt = clamp(position.y - self.surface_y_m, 0.0, 11_000.0);
        let pressure_pa = self.sea_level_pressure_pa
            * libm::pow(1.0 - (ISA_LAPSE_RATE_K_M * alt) / ISA_SEA_LEVEL_TEMP_K, ISA_PRESSURE_EXPONENT);

        // Saturation vapor pressure in Pa (Alduchov & Eskridge 1996, matching eng-env).
        let p_sat_pa = 610.94 * libm::exp((17.625 * temp_c) / (temp_c + 243.04));
        let p_vapor_pa = clamp(humidity * p_sat_pa, 0.0, 0.5 * pressure_pa);
        let p_dry_pa = pressure_pa - p_vapor_pa;

        // Humid air density (ideal gas mixture of dry air and water vapor).
        let air_density_kg_m3 = p_dry_pa / (R_DRY_AIR * temp_k) + p_vapor_pa / (R_WATER_VAPOR * temp_k);

        // Speed of sound in air: a = sqrt(gamma * R_d * T_K).
        let speed_of_sound_m_s = libm::sqrt(GAMMA_AIR * R_DRY_AIR * temp_k);

        // Dynamic viscosity via Sutherland's law (Pa*s).
        let mu = 1.458e-6 * (temp_k * libm::sqrt(temp_k)) / (temp_k + 110.4);
        let kinematic_viscosity_m2_s = mu / air_density_kg_m3;

        AirSample { wind_velocity_m_s, air_density_kg_m3, speed_of_sound_m_s, kinematic_viscosity_m2_s }
    }
}

/// Atmospheric model selector for [`BallisticWorld`].
#[derive(Clone, Copy, Debug)]
pub enum WorldAtmosphere<'a> {
    /// Vacuum: zero air density, zero drag, zero Magnus force.
    Vacuum,
    /// Constant wind vector with configurable ISA air properties.
    Uniform(UniformWind),
    /// Live 3D wind shear, gusts, temperature, and humidity from [`eng_env::Moment`].
    Env(EnvAtmosphere<'a>),
}

/// Environmental context for ballistic trajectory integration.
#[derive(Clone, Copy, Debug)]
pub struct BallisticWorld<'a> {
    /// Gravity acceleration vector, m/s^2 (default `(0, -9.81, 0)`).
    pub gravity: DVec3,
    /// Atmospheric wind, density, and acoustic model.
    pub atmosphere: WorldAtmosphere<'a>,
}

impl<'a> BallisticWorld<'a> {
    /// Vacuum world with standard downward gravity (`-gravity_m_s2` along Y).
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
                wind_velocity_m_s,
                air_density_kg_m3,
                speed_of_sound_m_s,
                kinematic_viscosity_m2_s: ISA_SEA_LEVEL_KINEMATIC_VISCOSITY_M2_S,
                reference_y_m: 0.0,
                isa_altitude_lapse: false,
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

    /// Sets vertical gravity magnitude `g > 0` (pointing along `-Y`).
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
    /// World-space position, m (`+Y` up, `-Z` north).
    pub position: DVec3,
    /// World-space linear velocity, m/s.
    pub velocity: DVec3,
    /// World-space angular velocity (spin vector), rad/s (right-handed).
    pub angular_velocity: DVec3,
    /// Elapsed flight time, s.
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

/// Swept 3D line segment produced by a single integration step (`prev_pos -> next_pos`).
///
/// Designed to feed directly into continuous collision detection (Jolt `LinearCast` or
/// `eng_physics::World::raycast`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SweptSegment {
    /// World position at the start of the step, m.
    pub start: DVec3,
    /// World position at the end of the step, m.
    pub end: DVec3,
    /// Time at start of step, s.
    pub t_start: f64,
    /// Time at end of step, s.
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
    /// Updated projectile state at `t + dt`.
    pub state: ProjectileState,
    /// Swept segment from previous position to new position for CCD / raycast queries.
    pub segment: SweptSegment,
    /// Instantaneous total acceleration at the end state, m/s^2.
    pub acceleration: DVec3,
    /// End-of-step ground-relative speed, m/s.
    pub speed_m_s: f64,
    /// End-of-step relative Mach number.
    pub mach: f64,
    /// End-of-step aerodynamic drag coefficient `C_d`.
    pub drag_coeff: f64,
    /// End-of-step translational kinetic energy, J.
    pub kinetic_energy_j: f64,
}

/// Derivative of `(position, velocity, angular_velocity)` for RK4 integration.
#[derive(Clone, Copy, Debug)]
struct StateDeriv {
    d_pos: DVec3,
    d_vel: DVec3,
    d_omega: DVec3,
}

/// Computes `(acceleration, mach, drag_coeff)` from a pre-sampled [`AirSample`].
#[inline]
fn eval_accel_with_air(
    velocity: DVec3,
    angular_velocity: DVec3,
    spec: &ProjectileSpec,
    gravity: DVec3,
    air: AirSample,
) -> (DVec3, f64, f64) {
    if air.air_density_kg_m3 <= 0.0 {
        return (gravity, 0.0, 0.0);
    }

    let v_rel = velocity - air.wind_velocity_m_s;
    let speed_rel = vec_len(v_rel);
    if speed_rel <= 1e-12 {
        return (gravity, 0.0, spec.base_cd);
    }

    let mach = speed_rel / air.speed_of_sound_m_s;
    let cd = spec.drag_coeff_with_viscosity(speed_rel, air.speed_of_sound_m_s, air.kinematic_viscosity_m2_s);

    let inv_mass = 1.0 / spec.mass_kg;
    let q_area = 0.5 * air.air_density_kg_m3 * spec.reference_area_m2;

    // Quadratic aerodynamic drag: F_d = -0.5 * rho * A * C_d * |v_rel| * v_rel
    let drag_force = v_rel * (-q_area * cd * speed_rel);

    // Magnus spin force: F_m = 0.5 * rho * A * r * C_m * (omega x v_rel)
    let magnus_force = if spec.magnus_coeff > 0.0 && vec_len_sq(angular_velocity) > 0.0 {
        let r = 0.5 * spec.diameter_m;
        angular_velocity.cross(v_rel) * (q_area * r * spec.magnus_coeff)
    } else {
        DVec3::ZERO
    };

    let accel = gravity + (drag_force + magnus_force) * inv_mass;
    (accel, mach, cd)
}

#[inline]
fn eval_deriv_with_air(
    velocity: DVec3,
    angular_velocity: DVec3,
    spec: &ProjectileSpec,
    gravity: DVec3,
    air: AirSample,
) -> StateDeriv {
    let (accel, _, _) = eval_accel_with_air(velocity, angular_velocity, spec, gravity, air);
    StateDeriv { d_pos: velocity, d_vel: accel, d_omega: angular_velocity * (-spec.spin_decay_rate) }
}

/// Samples wind at `pos` while reusing the step's slowly-varying thermo/density properties
/// for `WorldAtmosphere::Env` (where `eng-env` weather patches span kilometres).
#[inline]
fn sample_air_substep(world: &BallisticWorld<'_>, pos: DVec3, base_air: AirSample) -> AirSample {
    match world.atmosphere {
        WorldAtmosphere::Vacuum => AirSample::VACUUM,
        WorldAtmosphere::Uniform(u) => {
            if u.isa_altitude_lapse {
                u.sample(pos)
            } else {
                base_air
            }
        }
        WorldAtmosphere::Env(env) => {
            let wind_velocity_m_s = if env.include_gusts {
                env.moment.wind(pos, env.surface_y_m, env.gust_averaging_size_m)
            } else {
                env.moment.mean_wind(pos.y - env.surface_y_m)
            };
            AirSample { wind_velocity_m_s, ..base_air }
        }
    }
}

/// Advances `state` by `dt` seconds using classical 4th-order Runge-Kutta (RK4)
/// without repeating full configuration validation.
///
/// Use this in tight inner loops after validating `spec` and `world` once at spawn time.
pub fn step_rk4_unchecked(
    state: &ProjectileState,
    spec: &ProjectileSpec,
    world: &BallisticWorld<'_>,
    dt: f64,
) -> TrajectorySample {
    let half_dt = 0.5 * dt;
    let gravity = world.gravity;

    // Sample full atmosphere (wind + temperature/humidity/density) once at step start.
    let air1 = world.sample_air(state.position);
    let k1 = eval_deriv_with_air(state.velocity, state.angular_velocity, spec, gravity, air1);

    let p2 = state.position + k1.d_pos * half_dt;
    let v2 = state.velocity + k1.d_vel * half_dt;
    let w2 = state.angular_velocity + k1.d_omega * half_dt;
    // p2 and p3 differ by O(dt^2); sharing the midpoint wind sample preserves O(dt^4) state accuracy
    // while cutting 3D turbulence queries in half.
    let air_mid = sample_air_substep(world, p2, air1);
    let k2 = eval_deriv_with_air(v2, w2, spec, gravity, air_mid);

    let v3 = state.velocity + k2.d_vel * half_dt;
    let w3 = state.angular_velocity + k2.d_omega * half_dt;
    let k3 = eval_deriv_with_air(v3, w3, spec, gravity, air_mid);

    let p4 = state.position + k3.d_pos * dt;
    let v4 = state.velocity + k3.d_vel * dt;
    let w4 = state.angular_velocity + k3.d_omega * dt;
    let air4 = sample_air_substep(world, p4, air1);
    let k4 = eval_deriv_with_air(v4, w4, spec, gravity, air4);

    let dt6 = dt / 6.0;
    let next_pos = state.position + (k1.d_pos + (k2.d_pos + k3.d_pos) * 2.0 + k4.d_pos) * dt6;
    let next_vel = state.velocity + (k1.d_vel + (k2.d_vel + k3.d_vel) * 2.0 + k4.d_vel) * dt6;
    let next_omega = state.angular_velocity + (k1.d_omega + (k2.d_omega + k3.d_omega) * 2.0 + k4.d_omega) * dt6;
    let next_time = state.time_s + dt;

    let (acceleration, mach, drag_coeff) = eval_accel_with_air(next_vel, next_omega, spec, gravity, air4);
    let speed_m_s = vec_len(next_vel);
    let kinetic_energy_j = 0.5 * spec.mass_kg * vec_len_sq(next_vel);

    let next_state =
        ProjectileState { position: next_pos, velocity: next_vel, angular_velocity: next_omega, time_s: next_time };

    TrajectorySample {
        state: next_state,
        segment: SweptSegment { start: state.position, end: next_pos, t_start: state.time_s, t_end: next_time },
        acceleration,
        speed_m_s,
        mach,
        drag_coeff,
        kinetic_energy_j,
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
    /// Discrete RK4 step samples along the flight (the final sample lands exactly on `plane_y`
    /// if the plane was reached before `max_time_s`).
    pub samples: Vec<TrajectorySample>,
    /// Exact interpolated/sub-stepped state at plane impact (or final state if `max_time_s` expired).
    pub impact_state: ProjectileState,
    /// True whether the projectile crossed `plane_y` while descending.
    pub hit_plane: bool,
    /// Maximum vertical coordinate `y` reached along the flight, m.
    pub apex_height_m: f64,
    /// Flight time at apex, s.
    pub apex_time_s: f64,
    /// Horizontal distance from origin to impact point, m.
    pub horizontal_range_m: f64,
    /// Signed lateral cross-track drift relative to initial horizontal launch heading, m
    /// (`> 0` is right of aim line, `< 0` is left).
    pub lateral_drift_m: f64,
    /// Total elapsed flight time, s.
    pub flight_time_s: f64,
}

/// Refines exact plane crossing `y = plane_y` between `prev` and `next` using safeguarded
/// Hermite/Newton root-finding and an exact RK4 substep.
fn refine_plane_crossing(
    prev: &ProjectileState,
    next: &ProjectileState,
    spec: &ProjectileSpec,
    world: &BallisticWorld<'_>,
    plane_y: f64,
) -> TrajectorySample {
    let dt = next.time_s - prev.time_s;
    let mut lo = 0.0;
    let mut hi = 1.0;

    // Initial linear estimate clamped into (0, 1).
    let dy = next.position.y - prev.position.y;
    let mut alpha = if libm::fabs(dy) > 1e-15 { clamp((plane_y - prev.position.y) / dy, 0.0, 1.0) } else { 0.5 };

    let mut best = step_rk4_unchecked(prev, spec, world, (alpha * dt).max(1e-15));
    for _ in 0..8 {
        let err = best.state.position.y - plane_y;
        if libm::fabs(err) < 1e-12 {
            break;
        }
        if err > 0.0 {
            lo = alpha;
        } else {
            hi = alpha;
        }
        // Safeguarded Newton step using vertical velocity at current substep.
        let vy = best.state.velocity.y;
        let next_alpha = if libm::fabs(vy * dt) > 1e-12 {
            let candidate = alpha - err / (vy * dt);
            if candidate > lo && candidate < hi { candidate } else { 0.5 * (lo + hi) }
        } else {
            0.5 * (lo + hi)
        };
        alpha = next_alpha;
        let sub_dt = alpha * dt;
        if sub_dt <= 1e-15 {
            break;
        }
        best = step_rk4_unchecked(prev, spec, world, sub_dt);
    }
    best
}

/// Refines exact apex height (`vy = 0`) between `prev` (`vy >= 0`) and `next` (`vy < 0`).
fn refine_apex(
    prev: &ProjectileState,
    next: &ProjectileState,
    spec: &ProjectileSpec,
    world: &BallisticWorld<'_>,
) -> (f64, f64) {
    let dt = next.time_s - prev.time_s;
    let mut lo = 0.0;
    let mut hi = 1.0;
    let dvy = prev.velocity.y - next.velocity.y;
    let mut alpha = if dvy > 1e-15 { clamp(prev.velocity.y / dvy, 0.0, 1.0) } else { 0.5 };

    let mut best_y = prev.position.y;
    let mut best_t = prev.time_s;
    for _ in 0..8 {
        let sub_dt = alpha * dt;
        if sub_dt <= 1e-15 {
            break;
        }
        let sample = step_rk4_unchecked(prev, spec, world, sub_dt);
        if sample.state.position.y > best_y {
            best_y = sample.state.position.y;
            best_t = sample.state.time_s;
        }
        let vy = sample.state.velocity.y;
        if libm::fabs(vy) < 1e-11 {
            break;
        }
        if vy > 0.0 {
            lo = alpha;
        } else {
            hi = alpha;
        }
        let ay = sample.acceleration.y;
        let candidate = if libm::fabs(ay * dt) > 1e-12 { alpha - vy / (ay * dt) } else { 0.5 * (lo + hi) };
        alpha = if candidate > lo && candidate < hi { candidate } else { 0.5 * (lo + hi) };
    }
    (best_y, best_t)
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
    let init_horiz_speed = horiz_len(initial.velocity.x, initial.velocity.z);
    let (fwd_x, fwd_z) = if init_horiz_speed > 1e-12 {
        (initial.velocity.x / init_horiz_speed, initial.velocity.z / init_horiz_speed)
    } else {
        (0.0, -1.0)
    };
    // Right-hand horizontal perpendicular to forward (fwd_x, 0, fwd_z) in Y-up:
    // fwd x up = (fwd_x, 0, fwd_z) x (0, 1, 0) = (-fwd_z, 0, fwd_x).
    let (right_x, right_z) = (-fwd_z, fwd_x);

    let max_steps = (libm::ceil(max_time_s / dt) as usize).max(1);
    let mut samples = Vec::with_capacity(max_steps.min(4096));
    let mut state = initial;
    let mut apex_height_m = state.position.y;
    let mut apex_time_s = state.time_s;
    let mut hit_plane = false;

    for _ in 0..max_steps {
        let step_dt = if state.time_s + dt > initial.time_s + max_time_s {
            (initial.time_s + max_time_s) - state.time_s
        } else {
            dt
        };
        if step_dt <= 1e-15 {
            break;
        }
        let sample = step_rk4_unchecked(&state, spec, world, step_dt);

        // Track exact apex when vertical velocity crosses from positive to non-positive.
        if state.velocity.y > 0.0 && sample.state.velocity.y <= 0.0 {
            let (ay, at) = refine_apex(&state, &sample.state, spec, world);
            if ay > apex_height_m {
                apex_height_m = ay;
                apex_time_s = at;
            }
        } else if sample.state.position.y > apex_height_m {
            apex_height_m = sample.state.position.y;
            apex_time_s = sample.state.time_s;
        }

        // Detect descending crossing of plane_y (including launch from y == plane_y going up then down).
        let crossed_down = (state.position.y >= plane_y && sample.state.position.y <= plane_y)
            && (sample.state.velocity.y < 0.0 || state.velocity.y < 0.0)
            && (sample.state.time_s > initial.time_s + 1e-12);

        if crossed_down {
            let impact_sample = refine_plane_crossing(&state, &sample.state, spec, world, plane_y);
            samples.push(impact_sample);
            state = impact_sample.state;
            hit_plane = true;
            break;
        }

        samples.push(sample);
        state = sample.state;
    }

    let dx = state.position.x - origin.x;
    let dz = state.position.z - origin.z;
    let horizontal_range_m = horiz_len(dx, dz);
    let lateral_drift_m = dx * right_x + dz * right_z;

    Ok(TrajectorySummary {
        samples,
        impact_state: state,
        hit_plane,
        apex_height_m,
        apex_time_s,
        horizontal_range_m,
        lateral_drift_m,
        flight_time_s: state.time_s - initial.time_s,
    })
}

/// Trajectory branch selection for fire-control elevation solvers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrajectoryBranch {
    /// Direct / flat fire (lower elevation angle, shorter flight time).
    LowAngle,
    /// Mortar / plunging fire (higher elevation angle, steeper descent).
    HighAngle,
}

/// Converged fire-control solution returned by [`solve_elevation_for_range`] and [`solve_firing_solution`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElevationSolution {
    /// Required elevation angle above horizontal, rad.
    pub elevation_rad: f64,
    /// Firing azimuth clockwise from north (`-Z`), rad.
    pub azimuth_rad: f64,
    /// Unit 3D launch direction vector.
    pub launch_direction: DVec3,
    /// Predicted flight time to target, s.
    pub flight_time_s: f64,
    /// Predicted projectile state at target impact.
    pub impact_state: ProjectileState,
    /// Signed along-range error at target crossing, m.
    pub range_error_m: f64,
    /// Signed lateral cross-track drift at target crossing, m (`> 0` = right of aim line).
    pub lateral_drift_m: f64,
    /// Full 3D Euclidean miss distance from target point, m.
    pub miss_distance_3d_m: f64,
    /// Total solver iterations executed.
    pub iterations: u32,
}

/// Result of shooting a single trial trajectory to horizontal radial distance `target_range_m`.
struct TrialResult {
    /// Continuous merit value: `y(r = R) - target_y` when range `R` is reached, or a continuous
    /// negative fallback when the shot stalls or drops below the safety floor short of `R`.
    merit: f64,
    reached_range: bool,
    state_at_range: ProjectileState,
}

/// Shared read-only parameters for repeated trial shots inside the elevation solver.
struct TrialContext<'a> {
    origin: DVec3,
    heading_rad: f64,
    muzzle_speed_m_s: f64,
    target_range_m: f64,
    target_y: f64,
    spec: &'a ProjectileSpec,
    world: &'a BallisticWorld<'a>,
    dt: f64,
}

/// Evaluates a trial shot fired at `elevation_rad` to radial distance `ctx.target_range_m`.
fn evaluate_trial(ctx: &TrialContext<'_>, elevation_rad: f64) -> TrialResult {
    let dir = launch_direction(ctx.heading_rad, elevation_rad);
    let mut state = ProjectileState::new(ctx.origin, dir * ctx.muzzle_speed_m_s);

    // Deep floor guarantees near-solution trajectories cleanly cross r = target_range_m,
    // while keeping merit completely continuous if a shot falls far short.
    let min_y_floor = ctx.origin.y.min(ctx.target_y) - ctx.target_range_m - 50.0;
    let max_time_s = ((2.0 * ctx.muzzle_speed_m_s / ctx.world.gravity.y.abs().max(0.1)) * 2.5).clamp(15.0, 240.0);
    let max_steps = (libm::ceil(max_time_s / ctx.dt) as usize).max(1);

    let mut prev_r = 0.0;
    let mut max_r = 0.0;

    for _ in 0..max_steps {
        let sample = step_rk4_unchecked(&state, ctx.spec, ctx.world, ctx.dt);
        let dx = sample.state.position.x - ctx.origin.x;
        let dz = sample.state.position.z - ctx.origin.z;
        let r = horiz_len(dx, dz);
        if r > max_r {
            max_r = r;
        }

        if r >= ctx.target_range_m {
            // Refine exact radial crossing r == target_range_m via safeguarded Newton + RK4 substep.
            let mut lo = 0.0;
            let mut hi = 1.0;
            let dr = r - prev_r;
            let mut alpha = if dr > 1e-15 { clamp((ctx.target_range_m - prev_r) / dr, 0.0, 1.0) } else { 0.5 };
            let mut refined = step_rk4_unchecked(&state, ctx.spec, ctx.world, (alpha * ctx.dt).max(1e-15)).state;
            for _ in 0..6 {
                let rdx = refined.position.x - ctx.origin.x;
                let rdz = refined.position.z - ctx.origin.z;
                let rr = horiz_len(rdx, rdz);
                let err = rr - ctx.target_range_m;
                if libm::fabs(err) < 1e-7 {
                    break;
                }
                if err < 0.0 {
                    lo = alpha;
                } else {
                    hi = alpha;
                }
                let radial_speed = if rr > 1e-12 {
                    (rdx * refined.velocity.x + rdz * refined.velocity.z) / rr
                } else {
                    horiz_len(refined.velocity.x, refined.velocity.z)
                };
                let candidate = if libm::fabs(radial_speed * ctx.dt) > 1e-12 {
                    alpha - err / (radial_speed * ctx.dt)
                } else {
                    0.5 * (lo + hi)
                };
                alpha = if candidate > lo && candidate < hi { candidate } else { 0.5 * (lo + hi) };
                refined = step_rk4_unchecked(&state, ctx.spec, ctx.world, (alpha * ctx.dt).max(1e-15)).state;
            }
            return TrialResult {
                merit: refined.position.y - ctx.target_y,
                reached_range: true,
                state_at_range: refined,
            };
        }

        // Abort early if the shot fell below the floor while descending or reversed horizontally.
        if (sample.state.position.y < min_y_floor && sample.state.velocity.y < 0.0)
            || (r + 1e-6 < prev_r && state.time_s > 0.5)
        {
            return TrialResult {
                merit: (min_y_floor - ctx.target_y) + (max_r - ctx.target_range_m),
                reached_range: false,
                state_at_range: sample.state,
            };
        }

        prev_r = r;
        state = sample.state;
    }

    TrialResult {
        merit: (min_y_floor - ctx.target_y) + (max_r - ctx.target_range_m),
        reached_range: false,
        state_at_range: state,
    }
}

/// Solves for the gun/bow elevation angle required to reach `target_range_m` and `height_delta_m`
/// along a fixed azimuth `heading_rad`, accounting for live aerodynamic drag and 3D wind.
///
/// Uses golden-section search to bracket the peak-height elevation angle, followed by monotonic
/// bisection to converge elevation to `< 1e-10 rad`.
///
/// For full 3D target interception (solving BOTH elevation and crosswind azimuth lead), see
/// [`solve_firing_solution`].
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
    let los_angle = libm::atan2(height_delta_m, target_range_m);
    let min_el = los_angle.max(-FRAC_PI_2 + 0.02);
    let max_el = FRAC_PI_2 - 0.02;

    if min_el >= max_el {
        return Err(BallisticsError::SolverFailed(
            "target elevation angle is outside physically fireable bounds".to_owned(),
        ));
    }

    let ctx = TrialContext { origin, heading_rad, muzzle_speed_m_s, target_range_m, target_y, spec, world, dt };

    // 1. Locate peak-merit elevation angle via golden-section search on [min_el, max_el].
    let inv_phi = 0.5 * (libm::sqrt(5.0) - 1.0); // ~0.6180339887
    let mut a = min_el;
    let mut b = max_el;
    let mut c = b - inv_phi * (b - a);
    let mut d = a + inv_phi * (b - a);

    let mut fc = evaluate_trial(&ctx, c);
    let mut fd = evaluate_trial(&ctx, d);
    let mut iterations: u32 = 2;

    for _ in 0..28 {
        if fc.merit > fd.merit {
            b = d;
            d = c;
            fd = fc;
            c = b - inv_phi * (b - a);
            fc = evaluate_trial(&ctx, c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + inv_phi * (b - a);
            fd = evaluate_trial(&ctx, d);
        }
        iterations += 1;
    }

    let (peak_el, peak_res) = if fc.merit >= fd.merit { (c, fc) } else { (d, fd) };
    if !peak_res.reached_range || peak_res.merit < -1e-4 {
        return Err(BallisticsError::SolverFailed(format!(
            "target at range {target_range_m:.1} m (dh = {height_delta_m:.1} m) is out of ballistic range \
             for muzzle speed {muzzle_speed_m_s:.1} m/s (best vertical shortfall {:.2} m at {:.2} deg)",
            peak_res.merit,
            peak_el.to_degrees()
        )));
    }

    // 2. Monotonic bisection on the chosen trajectory branch.
    let (mut lo, mut hi, ascending_merit) = match branch {
        TrajectoryBranch::LowAngle => (min_el, peak_el, true),
        TrajectoryBranch::HighAngle => (peak_el, max_el, false),
    };

    let mut best_el = peak_el;
    let mut best_trial = peak_res;

    for _ in 0..48 {
        let mid = 0.5 * (lo + hi);
        let trial = evaluate_trial(&ctx, mid);
        iterations += 1;
        best_el = mid;
        best_trial = trial;

        if libm::fabs(best_trial.merit) < 1e-5 || (hi - lo) < 1e-11 {
            break;
        }
        let go_higher = if ascending_merit { best_trial.merit < 0.0 } else { best_trial.merit > 0.0 };
        if go_higher {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    let (sin_h, cos_h) = libm::sincos(heading_rad);
    let target_pos = DVec3::new(origin.x + target_range_m * sin_h, target_y, origin.z - target_range_m * cos_h);
    let disp = best_trial.state_at_range.position - origin;
    // Along-aim-line distance and right-of-aim-line cross-track drift:
    // aim = (sin_h, 0, -cos_h), right = (cos_h, 0, sin_h)
    let along_m = disp.x * sin_h - disp.z * cos_h;
    let lateral_drift_m = disp.x * cos_h + disp.z * sin_h;
    let miss_distance_3d_m = vec_len(best_trial.state_at_range.position - target_pos);

    Ok(ElevationSolution {
        elevation_rad: best_el,
        azimuth_rad: heading_rad,
        launch_direction: launch_direction(heading_rad, best_el),
        flight_time_s: best_trial.state_at_range.time_s - origin.y * 0.0,
        impact_state: best_trial.state_at_range,
        range_error_m: along_m - target_range_m,
        lateral_drift_m,
        miss_distance_3d_m,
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

    let dx = target.x - origin.x;
    let dy = target.y - origin.y;
    let dz = target.z - origin.z;
    let target_range_m = horiz_len(dx, dz);
    if target_range_m <= 1e-6 {
        return Err(BallisticsError::SolverFailed("target horizontal distance from origin must be > 0".to_owned()));
    }

    // Target bearing clockwise from north (-Z): sin(psi) = dx/r, -cos(psi) = dz/r -> atan2(dx, -dz).
    let target_bearing = libm::atan2(dx, -dz);
    let mut heading = target_bearing;
    let mut total_iterations: u32 = 0;
    let mut last_sol = None;

    for _ in 0..8 {
        let sol =
            solve_elevation_for_range(spec, world, origin, target_range_m, dy, heading, muzzle_speed_m_s, branch, dt)?;
        total_iterations += sol.iterations;

        let imp = sol.impact_state.position;
        let miss_3d = vec_len(imp - target);
        let imp_bearing = libm::atan2(imp.x - origin.x, -(imp.z - origin.z));
        let mut bearing_err = imp_bearing - target_bearing;
        // Wrap bearing error into [-PI, PI].
        while bearing_err > PI {
            bearing_err -= 2.0 * PI;
        }
        while bearing_err < -PI {
            bearing_err += 2.0 * PI;
        }

        let (sin_t, cos_t) = libm::sincos(target_bearing);
        let disp = imp - origin;
        let along_target = disp.x * sin_t - disp.z * cos_t;
        let lateral_target = disp.x * cos_t + disp.z * sin_t;

        let updated = ElevationSolution {
            elevation_rad: sol.elevation_rad,
            azimuth_rad: heading,
            launch_direction: launch_direction(heading, sol.elevation_rad),
            flight_time_s: sol.flight_time_s,
            impact_state: sol.impact_state,
            range_error_m: along_target - target_range_m,
            lateral_drift_m: lateral_target,
            miss_distance_3d_m: miss_3d,
            iterations: total_iterations,
        };
        last_sol = Some(updated);

        if miss_3d < 1e-3 || libm::fabs(bearing_err) < 1e-8 {
            break;
        }
        // Steer aim heading upwind to cancel crosswind drift.
        heading -= bearing_err;
    }

    last_sol.ok_or_else(|| BallisticsError::SolverFailed("firing solution failed to produce an iterate".to_owned()))
}
