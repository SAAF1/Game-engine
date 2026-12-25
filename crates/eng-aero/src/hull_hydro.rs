//! Hydrodynamic hull resistance (ITTC-1957 + Froude wave drag), keel lateral balance, and VPP solver.

use std::f64::consts::{PI, TAU};

use eng_core::{DQuat, DVec3, GRAVITY, Motion, Pose, WATER_DENSITY};
use serde::{Deserialize, Serialize};

use crate::error::{AeroError, check_positive, check_range};
use crate::polar::FoilPolar;
use crate::sail::{AIR_DENSITY_ISA, SailControl, SailRig, UniformWind};

pub const SEAWATER_KINEMATIC_VISCOSITY: f64 = 1.188_31e-6;
const MAX_VPP_HEEL_RAD: f64 = 45.0 * PI / 180.0;
const MAX_VPP_LEEWAY_RAD: f64 = 25.0 * PI / 180.0;

/// ITTC-1957 skin-friction coefficient `C_f = 0.075 / (log10(Re) - 2)^2`, clamped below `1e3`.
#[inline]
pub fn ittc_1957_cf(reynolds: f64) -> f64 {
    let re = if reynolds.is_finite() { reynolds.max(1.0e3) } else { 1.0e3 };
    let denom = libm::log10(re) - 2.0;
    0.075 / (denom * denom)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HullHydroSpec {
    pub name: String,
    pub waterline_length_m: f64,
    pub beam_m: f64,
    pub draft_m: f64,
    pub wetted_surface_m2: f64,
    pub displacement_kg: f64,
    pub metacentric_height_m: f64,
    pub form_factor: f64,
    pub wave_drag_coeff: f64,
    pub keel_area_m2: f64,
    pub keel_clr_depth_m: f64,
    pub keel_polar: FoilPolar,
    #[serde(default = "default_water_density")]
    pub seawater_density: f64,
    #[serde(default = "default_kinematic_viscosity")]
    pub kinematic_viscosity: f64,
}

fn default_water_density() -> f64 {
    WATER_DENSITY
}
fn default_kinematic_viscosity() -> f64 {
    SEAWATER_KINEMATIC_VISCOSITY
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HydroForces {
    pub viscous_resistance_n: f64,
    pub wave_resistance_n: f64,
    pub keel_drag_n: f64,
    pub total_resistance_n: f64,
    pub keel_side_force_n: f64,
    pub reynolds_number: f64,
    pub froude_number: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PolarPoint {
    pub true_wind_speed_mps: f64,
    pub true_wind_angle_rad: f64,
    pub apparent_wind_speed_mps: f64,
    pub apparent_wind_angle_rad: f64,
    pub boat_speed_mps: f64,
    pub vmg_mps: f64,
    pub leeway_rad: f64,
    pub heel_rad: f64,
    pub driving_force_n: f64,
    pub total_resistance_n: f64,
    pub froude_number: f64,
}

impl HullHydroSpec {
    pub fn from_ron(text: &str) -> Result<Self, AeroError> {
        let hull: Self = ron::from_str(text).map_err(|e| AeroError::RonParse(e.to_string()))?;
        hull.validate()?;
        Ok(hull)
    }

    pub fn to_ron(&self) -> Result<String, AeroError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| AeroError::RonParse(e.to_string()))
    }

    pub fn validate(&self) -> Result<(), AeroError> {
        let ctx = format!("hull {:?}: ", self.name);
        for (n, v, hi) in [
            ("waterline_length_m", self.waterline_length_m, 1_000.0),
            ("beam_m", self.beam_m, 200.0),
            ("draft_m", self.draft_m, 100.0),
            ("wetted_surface_m2", self.wetted_surface_m2, 100_000.0),
            ("displacement_kg", self.displacement_kg, 1.0e9),
            ("metacentric_height_m", self.metacentric_height_m, 50.0),
            ("keel_area_m2", self.keel_area_m2, 10_000.0),
            ("seawater_density", self.seawater_density, 2_000.0),
            ("kinematic_viscosity", self.kinematic_viscosity, 1.0e-2),
        ] {
            check_positive(&ctx, n, v, hi)?;
        }
        check_range(&ctx, "form_factor", self.form_factor, 1.0, 5.0)?;
        check_range(&ctx, "wave_drag_coeff", self.wave_drag_coeff, 0.0, 5.0)?;
        check_range(&ctx, "keel_clr_depth_m", self.keel_clr_depth_m, 0.0, 100.0)?;
        self.keel_polar.validate()
    }

    #[inline]
    pub fn hull_speed_mps(&self) -> f64 {
        libm::sqrt(GRAVITY * self.waterline_length_m / TAU)
    }

    #[inline]
    pub fn froude_number(&self, speed_mps: f64) -> f64 {
        speed_mps / libm::sqrt(GRAVITY * self.waterline_length_m)
    }

    #[inline]
    pub fn reynolds_number(&self, speed_mps: f64) -> f64 {
        speed_mps * self.waterline_length_m / self.kinematic_viscosity
    }

    #[inline]
    pub fn wave_resistance_coeff(&self, froude: f64) -> f64 {
        if !froude.is_finite() || froude <= 0.0 {
            return 0.0;
        }
        let fn2 = froude * froude;
        self.wave_drag_coeff * fn2 * fn2 * (1.0 + libm::pow(froude / 0.38, 6.0))
    }

    #[inline]
    pub fn righting_moment_nm(&self, heel_rad: f64) -> f64 {
        self.displacement_kg * GRAVITY * self.metacentric_height_m * libm::sin(heel_rad)
    }

    /// Evaluates viscous, wave-making, and keel forces safely (sanitizing non-finite inputs).
    pub fn evaluate_hydro(&self, speed_mps: f64, leeway_rad: f64, heel_rad: f64) -> HydroForces {
        let v = if speed_mps.is_finite() { speed_mps.max(0.0) } else { 0.0 };
        let leeway = if leeway_rad.is_finite() { leeway_rad } else { 0.0 };
        let heel = if heel_rad.is_finite() { heel_rad } else { 0.0 };
        let (re, froude) = (self.reynolds_number(v), self.froude_number(v));
        if v <= 1e-9 {
            return HydroForces {
                viscous_resistance_n: 0.0,
                wave_resistance_n: 0.0,
                keel_drag_n: 0.0,
                total_resistance_n: 0.0,
                keel_side_force_n: 0.0,
                reynolds_number: re,
                froude_number: froude,
            };
        }
        let q = 0.5 * self.seawater_density * v * v;
        let viscous = q * self.wetted_surface_m2 * self.form_factor * ittc_1957_cf(re);
        let wave = q * self.wetted_surface_m2 * self.wave_resistance_coeff(froude);
        let keel = self.keel_polar.evaluate(leeway);
        let keel_side = q * self.keel_area_m2 * keel.cl * libm::cos(heel).max(0.1);
        let keel_drag = q * self.keel_area_m2 * keel.cd;
        HydroForces {
            viscous_resistance_n: viscous,
            wave_resistance_n: wave,
            keel_drag_n: keel_drag,
            total_resistance_n: viscous + wave + keel_drag,
            keel_side_force_n: keel_side,
            reynolds_number: re,
            froude_number: froude,
        }
    }

    /// Solves for the signed leeway angle in `[-25 deg, +25 deg]` where `keel_side_force == target_side_force_n`,
    /// handling both symmetric and asymmetric/cambered keel polars.
    pub fn solve_leeway(&self, speed_mps: f64, heel_rad: f64, target_side_force_n: f64) -> f64 {
        if !speed_mps.is_finite() || speed_mps <= 1e-4 || !heel_rad.is_finite() || !target_side_force_n.is_finite() {
            return 0.0;
        }
        if libm::fabs(target_side_force_n) <= 1e-9 && self.keel_polar.zero_lift_angle_rad == 0.0 {
            return 0.0;
        }
        let factor =
            0.5 * self.seawater_density * speed_mps * speed_mps * self.keel_area_m2 * libm::cos(heel_rad).max(0.1);
        let (mut lo, mut hi) = if self.keel_polar.reversible_camber {
            (
                -self.keel_polar.stall_angle_neg_rad.min(MAX_VPP_LEEWAY_RAD),
                self.keel_polar.stall_angle_pos_rad.min(MAX_VPP_LEEWAY_RAD),
            )
        } else {
            (
                (self.keel_polar.zero_lift_angle_rad - self.keel_polar.stall_angle_neg_rad).max(-MAX_VPP_LEEWAY_RAD),
                (self.keel_polar.zero_lift_angle_rad + self.keel_polar.stall_angle_pos_rad).min(MAX_VPP_LEEWAY_RAD),
            )
        };
        if target_side_force_n <= factor * self.keel_polar.evaluate(lo).cl {
            return lo;
        }
        if target_side_force_n >= factor * self.keel_polar.evaluate(hi).cl {
            return hi;
        }
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if factor * self.keel_polar.evaluate(mid).cl < target_side_force_n {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }

    pub fn displacement_hull() -> Self {
        Self {
            name: "Displacement Hull".into(),
            waterline_length_m: 28.0,
            beam_m: 7.6,
            draft_m: 3.4,
            wetted_surface_m2: 240.0,
            displacement_kg: 280_000.0,
            metacentric_height_m: 1.35,
            form_factor: 1.25,
            wave_drag_coeff: 0.16,
            keel_area_m2: 55.0,
            keel_clr_depth_m: 1.6,
            keel_polar: FoilPolar::keel_foil(),
            seawater_density: WATER_DENSITY,
            kinematic_viscosity: SEAWATER_KINEMATIC_VISCOSITY,
        }
    }

    pub fn sloop_hull() -> Self {
        Self {
            name: "12m Sloop Hull".into(),
            waterline_length_m: 12.0,
            beam_m: 3.6,
            draft_m: 2.1,
            wetted_surface_m2: 34.0,
            displacement_kg: 8_500.0,
            metacentric_height_m: 1.65,
            form_factor: 1.10,
            wave_drag_coeff: 0.14,
            keel_area_m2: 4.5,
            keel_clr_depth_m: 1.1,
            keel_polar: FoilPolar::keel_foil(),
            seawater_density: WATER_DENSITY,
            kinematic_viscosity: SEAWATER_KINEMATIC_VISCOSITY,
        }
    }
}

struct SpeedEval {
    net_thrust_n: f64,
    driving_force_n: f64,
    total_resistance_n: f64,
    heel_rad: f64,
    leeway_rad: f64,
    app_wind_speed: f64,
    app_wind_angle: f64,
}

fn evaluate_at_speed(
    rig: &SailRig,
    hull: &HullHydroSpec,
    v_wind_world: DVec3,
    air_density: f64,
    speed_mps: f64,
    fixed_controls: Option<&[SailControl]>,
    reef_factor: f64,
) -> Result<SpeedEval, AeroError> {
    let wind = UniformWind { velocity: v_wind_world, density: air_density };
    let max_sin_heel = libm::sin(MAX_VPP_HEEL_RAD);
    let righting_stiffness = hull.displacement_kg * GRAVITY * hull.metacentric_height_m;
    let (mut heel_rad, mut leeway_rad) = (0.0, 0.0);

    let eval_rig = |heel: f64, leeway: f64| -> Result<(DVec3, DVec3, DVec3, crate::sail::RigForces), AeroError> {
        let (sl, cl) = libm::sincos(leeway);
        let (v_hat, side_hat) = (DVec3::new(sl, 0.0, -cl), DVec3::new(cl, 0.0, sl));
        let v_body = v_hat * speed_mps;
        let pose = Pose { position: DVec3::ZERO, rotation: DQuat::from_rotation_z(-heel) };
        let v_app_world = v_wind_world - v_body;
        let auto_buf;
        let ctrls = match fixed_controls {
            Some(c) => c,
            None => {
                auto_buf = rig.auto_trim(pose.rotation.inverse() * v_app_world, reef_factor);
                &auto_buf
            }
        };
        let rf = rig.evaluate(pose, Motion { linear: v_body, angular: DVec3::ZERO }, &wind, ctrls)?;
        Ok((v_hat, side_hat, v_app_world, rf))
    };

    for _ in 0..32 {
        let (_, side_hat, _, rf) = eval_rig(heel_rad, leeway_rad)?;
        let heel_m = rf.heeling_moment_nm + rf.heeling_force_n * hull.keel_clr_depth_m;
        let next_heel = libm::asin((heel_m / righting_stiffness).clamp(-max_sin_heel, max_sin_heel));
        let next_leeway = hull.solve_leeway(speed_mps, next_heel, rf.force_world_n.dot(side_hat));
        let delta = libm::fabs(next_heel - heel_rad).max(libm::fabs(next_leeway - leeway_rad));
        heel_rad = 0.5 * (heel_rad + next_heel);
        leeway_rad = 0.5 * (leeway_rad + next_leeway);
        if delta < 1e-9 {
            break;
        }
    }

    // Final consistent evaluation of aero and hydro at the exact converged (heel, leeway).
    let (v_hat, _, v_app_world, rf) = eval_rig(heel_rad, leeway_rad)?;
    let driving_force_n = rf.force_world_n.dot(v_hat);
    let total_resistance_n = hull.evaluate_hydro(speed_mps, leeway_rad, heel_rad).total_resistance_n;

    Ok(SpeedEval {
        net_thrust_n: driving_force_n - total_resistance_n,
        driving_force_n,
        total_resistance_n,
        heel_rad,
        leeway_rad,
        app_wind_speed: libm::sqrt(v_app_world.x * v_app_world.x + v_app_world.z * v_app_world.z),
        app_wind_angle: libm::atan2(libm::fabs(v_app_world.x), v_app_world.z),
    })
}

pub fn solve_equilibrium(
    rig: &SailRig,
    hull: &HullHydroSpec,
    true_wind_speed_mps: f64,
    true_wind_angle_rad: f64,
    air_density: f64,
    fixed_controls: Option<&[SailControl]>,
    reef_factor: f64,
) -> Result<PolarPoint, AeroError> {
    rig.validate()?;
    hull.validate()?;
    check_range("vpp: ", "true_wind_speed_mps", true_wind_speed_mps, 0.0, 100.0)?;
    check_range("vpp: ", "true_wind_angle_rad", true_wind_angle_rad, 0.0, PI)?;
    check_positive("vpp: ", "air_density", air_density, 20.0)?;
    check_range("vpp: ", "reef_factor", reef_factor, 0.0, 1.0)?;

    let (sin_twa, cos_twa) = libm::sincos(true_wind_angle_rad);
    let v_wind = DVec3::new(true_wind_speed_mps * sin_twa, 0.0, true_wind_speed_mps * cos_twa);
    let eval_zero = evaluate_at_speed(rig, hull, v_wind, air_density, 0.0, fixed_controls, reef_factor)?;
    if eval_zero.net_thrust_n <= 0.0 || true_wind_speed_mps <= 1e-6 {
        return Ok(PolarPoint {
            true_wind_speed_mps,
            true_wind_angle_rad,
            apparent_wind_speed_mps: eval_zero.app_wind_speed,
            apparent_wind_angle_rad: eval_zero.app_wind_angle,
            boat_speed_mps: 0.0,
            vmg_mps: 0.0,
            leeway_rad: 0.0,
            heel_rad: eval_zero.heel_rad,
            driving_force_n: eval_zero.driving_force_n,
            total_resistance_n: 0.0,
            froude_number: 0.0,
        });
    }

    let (mut lo, mut hi, mut bracketed) = (0.0, hull.hull_speed_mps().max(2.0), false);
    for _ in 0..16 {
        if evaluate_at_speed(rig, hull, v_wind, air_density, hi, fixed_controls, reef_factor)?.net_thrust_n <= 0.0 {
            bracketed = true;
            break;
        }
        lo = hi;
        hi *= 1.5;
    }
    if !bracketed {
        return Err(AeroError::ConvergenceFailed(format!(
            "could not bracket equilibrium speed at tws={true_wind_speed_mps} m/s, twa={} deg",
            true_wind_angle_rad.to_degrees()
        )));
    }

    for _ in 0..38 {
        let mid = 0.5 * (lo + hi);
        if evaluate_at_speed(rig, hull, v_wind, air_density, mid, fixed_controls, reef_factor)?.net_thrust_n > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    let boat_speed_mps = 0.5 * (lo + hi);
    let ev = evaluate_at_speed(rig, hull, v_wind, air_density, boat_speed_mps, fixed_controls, reef_factor)?;
    Ok(PolarPoint {
        true_wind_speed_mps,
        true_wind_angle_rad,
        apparent_wind_speed_mps: ev.app_wind_speed,
        apparent_wind_angle_rad: ev.app_wind_angle,
        boat_speed_mps,
        vmg_mps: boat_speed_mps * libm::cos(true_wind_angle_rad + ev.leeway_rad),
        leeway_rad: ev.leeway_rad,
        heel_rad: ev.heel_rad,
        driving_force_n: ev.driving_force_n,
        total_resistance_n: ev.total_resistance_n,
        froude_number: hull.froude_number(boat_speed_mps),
    })
}

pub fn compute_sailing_polar(
    rig: &SailRig,
    hull: &HullHydroSpec,
    true_wind_speed_mps: f64,
    twa_angles_deg: &[f64],
) -> Result<Vec<PolarPoint>, AeroError> {
    twa_angles_deg
        .iter()
        .map(|&twa_deg| {
            check_range("sailing polar: ", "twa_deg", twa_deg, 0.0, 180.0)?;
            solve_equilibrium(rig, hull, true_wind_speed_mps, twa_deg.to_radians(), AIR_DENSITY_ISA, None, 1.0)
        })
        .collect()
}
