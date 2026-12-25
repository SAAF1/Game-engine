//! Projectile physical specifications, RON serialization, historical presets, and
//! Reynolds + Mach aerodynamic drag curves.

use std::f64::consts::{FRAC_PI_2, PI};

use serde::{Deserialize, Serialize};

use crate::error::{BallisticsError, require_non_negative, require_positive, require_range};

/// Standard sea-level ISA kinematic viscosity of dry air, m^2/s (15 deg C, 101325 Pa).
pub const ISA_SEA_LEVEL_KINEMATIC_VISCOSITY_M2_S: f64 = 1.460_7e-5;

/// One sample point on a custom Mach drag multiplier curve.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachPoint {
    /// Mach number `Ma = v / a >= 0`.
    pub mach: f64,
    /// Dimensionless multiplier applied to `ProjectileSpec::base_cd`.
    pub cd_multiplier: f64,
}

/// Aerodynamic drag-coefficient dependence on Mach number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MachDragCurve {
    /// Constant drag coefficient `C_d = base_cd` regardless of Mach or Reynolds number.
    /// Useful for analytical verification against closed-form quadratic drag solutions.
    Constant,
    /// Smooth transonic sphere drag curve (Miller & Bailey 1979; Carlucci & Jacobson).
    /// Subsonic `C_d ≈ 0.47` rising smoothly across `Ma 0.7 -> 1.2` toward `~0.95` supersonic.
    SphereTransonic,
    /// G1 standard ogive-cylinder artillery shell curve (Mayevski / Ingalls / Siacci).
    /// Low subsonic drag rising sharply across the transonic wave-drag barrier (`Ma 0.9 -> 1.2`).
    G1Standard,
    /// Subsonic bluff body / fletched projectile curve with mild compressibility rise above `Ma 0.6`.
    SubsonicBluff,
    /// Custom piecewise-smooth Mach multiplier table (strictly increasing `mach`, positive multipliers).
    Table(Vec<MachPoint>),
}

/// Sphere transonic drag multipliers normalized to subsonic `base_cd = 0.47`.
/// Reference: D. G. Miller & A. B. Bailey (1979), J. Fluid Mech. 93(3), 449-464.
const SPHERE_MACH_KNOTS: [(f64, f64); 13] = [
    (0.00, 1.000),
    (0.50, 1.000),
    (0.65, 1.043),
    (0.80, 1.191),
    (0.90, 1.383),
    (1.00, 1.660),
    (1.10, 1.872),
    (1.20, 1.979),
    (1.35, 2.043),
    (1.60, 2.043),
    (2.00, 2.000),
    (3.00, 1.957),
    (4.00, 1.936),
];

/// G1 standard artillery shell drag multipliers normalized to subsonic `base_cd = 0.23`.
/// Reference: Carlucci & Jacobson, *Ballistics: Theory and Design of Guns and Ammunition*, Ch. 9.
const G1_MACH_KNOTS: [(f64, f64); 13] = [
    (0.00, 1.000),
    (0.60, 1.000),
    (0.80, 1.087),
    (0.90, 1.304),
    (0.95, 1.652),
    (1.00, 2.174),
    (1.05, 2.478),
    (1.15, 2.609),
    (1.30, 2.478),
    (1.60, 2.174),
    (2.00, 1.826),
    (3.00, 1.478),
    (4.00, 1.304),
];

/// Subsonic bluff body / arrow drag multipliers.
const SUBSONIC_BLUFF_KNOTS: [(f64, f64); 6] =
    [(0.00, 1.000), (0.60, 1.000), (0.80, 1.100), (1.00, 1.450), (1.30, 1.700), (2.00, 1.650)];

/// Complete physical and aerodynamic specification of a projectile.
///
/// All quantities use SI units (`kg`, `m`, `m^2`, `s^-1`, `rad`, `kg/m^3`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectileSpec {
    /// Human-readable identifier (e.g., `"24-pdr Cast-Iron Round Shot"`).
    pub name: String,
    /// Projectile mass, kg.
    pub mass_kg: f64,
    /// Characteristic caliber / diameter, m.
    pub diameter_m: f64,
    /// Aerodynamic reference cross-sectional area `A`, m^2.
    pub reference_area_m2: f64,
    /// Subsonic incompressible reference drag coefficient `C_{d,0}`.
    pub base_cd: f64,
    /// Transonic / supersonic Mach drag multiplier model.
    pub mach_drag_curve: MachDragCurve,
    /// Dimensionless Magnus lift-to-spin coefficient `C_m` in
    /// `F_m = 0.5 * rho * A * r * C_m * (omega x v_rel)`.
    pub magnus_coeff: f64,
    /// Exponential angular-velocity damping rate `lambda_omega`, s^-1 (`d(omega)/dt = -lambda * omega`).
    pub spin_decay_rate: f64,
    /// Baseline solid-surface grazing ricochet angle, rad (`0 < angle < PI/2`).
    /// Smaller values indicate pointed/hard projectiles that bite into surfaces at shallower grazing angles.
    pub ricochet_crit_angle_rad: f64,
    /// Projectile normal restitution coefficient `e in [0, 1]` on solid ricochet/rebound.
    pub restitution: f64,
    /// Bulk material density of the projectile, kg/m^3 (used in Birkhoff water-skip physics).
    pub density_kg_m3: f64,
}

impl ProjectileSpec {
    /// Parses a [`ProjectileSpec`] from a RON string and validates all fields.
    pub fn from_ron(text: &str) -> Result<Self, BallisticsError> {
        let spec: Self = ron::from_str(text).map_err(|e| BallisticsError::RonParse(e.to_string()))?;
        spec.validate()?;
        Ok(spec)
    }

    /// Serializes this [`ProjectileSpec`] into pretty-formatted RON text.
    pub fn to_ron(&self) -> Result<String, BallisticsError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| BallisticsError::RonParse(e.to_string()))
    }

    /// Validates all fields for finiteness and physical range invariants.
    pub fn validate(&self) -> Result<(), BallisticsError> {
        if self.name.trim().is_empty() {
            return Err(BallisticsError::InvalidConfig("projectile `name` must not be empty".to_owned()));
        }
        require_positive("mass_kg", self.mass_kg)?;
        require_positive("diameter_m", self.diameter_m)?;
        require_positive("reference_area_m2", self.reference_area_m2)?;
        require_non_negative("base_cd", self.base_cd)?;
        require_range("base_cd", self.base_cd, 0.0, 20.0)?;
        require_range("magnus_coeff", self.magnus_coeff, 0.0, 10.0)?;
        require_non_negative("spin_decay_rate", self.spin_decay_rate)?;
        require_range("ricochet_crit_angle_rad", self.ricochet_crit_angle_rad, 0.0, FRAC_PI_2)?;
        require_range("restitution", self.restitution, 0.0, 1.0)?;
        require_positive("density_kg_m3", self.density_kg_m3)?;
        self.mach_drag_curve.validate()?;
        Ok(())
    }

    /// Characteristic radius `r = diameter_m / 2`, m.
    #[inline]
    pub fn radius_m(&self) -> f64 {
        0.5 * self.diameter_m
    }

    /// Computes total drag coefficient `C_d(Ma, Re)` at the given airspeed and speed of sound,
    /// using standard ISA sea-level air kinematic viscosity for the Reynolds number term.
    #[inline]
    pub fn drag_coeff(&self, speed_m_s: f64, speed_of_sound_m_s: f64) -> f64 {
        self.drag_coeff_with_viscosity(speed_m_s, speed_of_sound_m_s, ISA_SEA_LEVEL_KINEMATIC_VISCOSITY_M2_S)
    }

    /// Computes total drag coefficient `C_d(Ma, Re)` using explicit local kinematic viscosity `nu` (m^2/s).
    ///
    /// - For [`MachDragCurve::Constant`], returns exact `self.base_cd` with no Mach or Reynolds perturbation.
    /// - For physical curves, combines the smooth Mach compressibility multiplier with a low-Reynolds
    ///   Schiller-Naumann viscous correction (`24/Re * (1 + 0.15 Re^0.687)` blended smoothly out at
    ///   turbulent Reynolds numbers `Re > 1e4`). At typical cannon/musket/arrow speeds (`Re ~ 1e5..1e7`),
    ///   the viscous correction is `< 1e-4`.
    pub fn drag_coeff_with_viscosity(
        &self,
        speed_m_s: f64,
        speed_of_sound_m_s: f64,
        kinematic_viscosity_m2_s: f64,
    ) -> f64 {
        if matches!(self.mach_drag_curve, MachDragCurve::Constant) {
            return self.base_cd;
        }
        let v = libm::fabs(speed_m_s);
        let mach = if speed_of_sound_m_s > 1e-9 { v / speed_of_sound_m_s } else { 0.0 };
        let mach_mult = self.mach_drag_curve.multiplier(mach);
        let cd_mach = self.base_cd * mach_mult;

        // Low-Reynolds viscous addition (Schiller-Naumann 1933), smoothly tapered above Re = 1000
        // and bounded cleanly as v -> 0 so `drag_coeff(0.0, a)` remains finite.
        if v <= 1e-9 || kinematic_viscosity_m2_s <= 0.0 {
            return cd_mach;
        }
        let re = (v * self.diameter_m) / kinematic_viscosity_m2_s;
        if re >= 1.0e5 {
            // Turbulent Newtonian regime: viscous term is negligible (< 2.5e-4).
            cd_mach
        } else {
            let re_eff = if re < 1.0 { 1.0 } else { re };
            let stokes_oseen = (24.0 / re_eff) * (1.0 + 0.15 * libm::pow(re_eff, 0.687));
            // Smooth exponential fade-out so Re > 1e4 seamlessly joins Newtonian drag.
            let viscous_weight = libm::exp(-re_eff / 1500.0);
            cd_mach + stokes_oseen * viscous_weight
        }
    }

    // -------------------------------------------------------------------------
    // Historical & general-purpose presets
    // -------------------------------------------------------------------------

    /// 12-pounder cast-iron smoothbore round shot (5.443 kg, 113 mm diameter).
    pub fn round_shot_12lb() -> Self {
        let d = 0.1130;
        Self {
            name: "12-pdr Cast-Iron Round Shot".to_owned(),
            mass_kg: 5.443,
            diameter_m: d,
            reference_area_m2: 0.25 * PI * d * d,
            base_cd: 0.47,
            mach_drag_curve: MachDragCurve::SphereTransonic,
            magnus_coeff: 0.25,
            spin_decay_rate: 0.08,
            ricochet_crit_angle_rad: 15.0_f64.to_radians(),
            restitution: 0.35,
            density_kg_m3: 7200.0,
        }
    }

    /// 24-pounder cast-iron smoothbore naval round shot (10.886 kg, 142.4 mm diameter).
    pub fn round_shot_24lb() -> Self {
        let d = 0.1424;
        Self {
            name: "24-pdr Cast-Iron Round Shot".to_owned(),
            mass_kg: 10.886,
            diameter_m: d,
            reference_area_m2: 0.25 * PI * d * d,
            base_cd: 0.47,
            mach_drag_curve: MachDragCurve::SphereTransonic,
            magnus_coeff: 0.25,
            spin_decay_rate: 0.06,
            ricochet_crit_angle_rad: 15.0_f64.to_radians(),
            restitution: 0.35,
            density_kg_m3: 7200.0,
        }
    }

    /// .69-caliber smoothbore lead musket ball (32 g, 17.53 mm diameter, Charleville/Brown Bess class).
    pub fn musket_ball_69cal() -> Self {
        let d = 0.01753;
        Self {
            name: ".69-cal Lead Musket Ball".to_owned(),
            mass_kg: 0.032,
            diameter_m: d,
            reference_area_m2: 0.25 * PI * d * d,
            base_cd: 0.47,
            mach_drag_curve: MachDragCurve::SphereTransonic,
            magnus_coeff: 0.25,
            spin_decay_rate: 0.35,
            ricochet_crit_angle_rad: 13.0_f64.to_radians(),
            restitution: 0.15,
            density_kg_m3: 11340.0,
        }
    }

    /// Heavy English warbow arrow (75 g ash shaft with bodkin iron head & goose fletching).
    ///
    /// `base_cd = 1.65` is referenced to the 11 mm shaft frontal area and accounts for
    /// shaft skin friction and fletching drag, matching historical ~220–250 m warbow range
    /// at ~55–60 m/s launch speed.
    pub fn longbow_arrow() -> Self {
        let d = 0.011;
        Self {
            name: "English Warbow Arrow".to_owned(),
            mass_kg: 0.075,
            diameter_m: d,
            reference_area_m2: 0.25 * PI * d * d,
            base_cd: 1.65,
            mach_drag_curve: MachDragCurve::SubsonicBluff,
            magnus_coeff: 0.02,
            spin_decay_rate: 0.15,
            ricochet_crit_angle_rad: 12.0_f64.to_radians(),
            restitution: 0.12,
            density_kg_m3: 1450.0,
        }
    }

    /// Heavy trebuchet / siege boulder (60 kg dressed limestone/granite stone sphere, 351 mm diameter).
    pub fn siege_boulder() -> Self {
        let d = 0.351;
        Self {
            name: "60-kg Siege Boulder".to_owned(),
            mass_kg: 60.0,
            diameter_m: d,
            reference_area_m2: 0.25 * PI * d * d,
            base_cd: 0.62,
            mach_drag_curve: MachDragCurve::SubsonicBluff,
            magnus_coeff: 0.18,
            spin_decay_rate: 0.05,
            ricochet_crit_angle_rad: 14.0_f64.to_radians(),
            restitution: 0.20,
            density_kg_m3: 2650.0,
        }
    }

    /// Spin-stabilized 105 mm rifled artillery shell (15 kg steel ogive-cylinder, G1 drag model).
    pub fn rifled_shell() -> Self {
        let d = 0.105;
        Self {
            name: "105mm Rifled Artillery Shell".to_owned(),
            mass_kg: 15.0,
            diameter_m: d,
            reference_area_m2: 0.25 * PI * d * d,
            base_cd: 0.23,
            mach_drag_curve: MachDragCurve::G1Standard,
            magnus_coeff: 0.06,
            spin_decay_rate: 0.03,
            ricochet_crit_angle_rad: 10.0_f64.to_radians(),
            restitution: 0.25,
            density_kg_m3: 7850.0,
        }
    }

    /// Naval 12-pounder tumbling chain shot (two linked cast-iron hemispheres; high tumbling drag).
    pub fn chain_shot_12lb() -> Self {
        let d = 0.1130;
        Self {
            name: "12-pdr Naval Chain Shot".to_owned(),
            mass_kg: 5.443,
            diameter_m: d,
            // Time-averaged projected swept area of tumbling hemispheres + chain links.
            reference_area_m2: 0.45 * PI * d * d,
            base_cd: 1.05,
            mach_drag_curve: MachDragCurve::SubsonicBluff,
            magnus_coeff: 0.05,
            spin_decay_rate: 0.12,
            ricochet_crit_angle_rad: 16.0_f64.to_radians(),
            restitution: 0.20,
            density_kg_m3: 7200.0,
        }
    }

    /// Single naval 2-lb cast-iron grapeshot sub-ball (0.907 kg, 62.2 mm diameter).
    pub fn grapeshot_ball() -> Self {
        let d = 0.0622;
        Self {
            name: "2-lb Cast-Iron Grapeshot Ball".to_owned(),
            mass_kg: 0.907,
            diameter_m: d,
            reference_area_m2: 0.25 * PI * d * d,
            base_cd: 0.47,
            mach_drag_curve: MachDragCurve::SphereTransonic,
            magnus_coeff: 0.25,
            spin_decay_rate: 0.14,
            ricochet_crit_angle_rad: 15.0_f64.to_radians(),
            restitution: 0.35,
            density_kg_m3: 7200.0,
        }
    }
}

impl MachDragCurve {
    /// Validates custom Mach tables for monotonicity and positive finite entries.
    pub fn validate(&self) -> Result<(), BallisticsError> {
        if let Self::Table(points) = self {
            if points.len() < 2 {
                return Err(BallisticsError::InvalidConfig(
                    "MachDragCurve::Table requires at least 2 points".to_owned(),
                ));
            }
            let mut prev_mach = -1.0;
            for (i, pt) in points.iter().enumerate() {
                require_non_negative(&format!("mach_drag_curve[{i}].mach"), pt.mach)?;
                require_positive(&format!("mach_drag_curve[{i}].cd_multiplier"), pt.cd_multiplier)?;
                if pt.mach <= prev_mach {
                    return Err(BallisticsError::InvalidConfig(format!(
                        "MachDragCurve::Table must have strictly increasing Mach numbers at index {i} ({} <= {prev_mach})",
                        pt.mach
                    )));
                }
                prev_mach = pt.mach;
            }
        }
        Ok(())
    }

    /// Evaluates the smooth dimensionless Mach multiplier at Mach number `mach >= 0`.
    pub fn multiplier(&self, mach: f64) -> f64 {
        let m = if mach > 0.0 { mach } else { 0.0 };
        match self {
            Self::Constant => 1.0,
            Self::SphereTransonic => eval_smooth_knots(&SPHERE_MACH_KNOTS, m),
            Self::G1Standard => eval_smooth_knots(&G1_MACH_KNOTS, m),
            Self::SubsonicBluff => eval_smooth_knots(&SUBSONIC_BLUFF_KNOTS, m),
            Self::Table(points) => eval_table_smooth(points, m),
        }
    }
}

/// Evaluates a monotonically-sampled knot table with C1 smoothstep-blended Hermite interpolation
/// (Fritsch-Carlson monotone tangents) so there is zero overshoot across the transonic rise.
fn eval_smooth_knots(knots: &[(f64, f64)], x: f64) -> f64 {
    let n = knots.len();
    debug_assert!(n >= 2);
    if x <= knots[0].0 {
        return knots[0].1;
    }
    if x >= knots[n - 1].0 {
        return knots[n - 1].1;
    }

    // Binary search for segment [i, i + 1] containing x.
    let mut lo = 0;
    let mut hi = n - 1;
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if knots[mid].0 <= x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let i = lo;
    let (x0, y0) = knots[i];
    let (x1, y1) = knots[i + 1];
    let h = x1 - x0;
    let t = (x - x0) / h;

    let d0 = secant_slope(knots, i);
    let d1 = secant_slope(knots, i + 1);
    cubic_hermite(y0, y1, d0 * h, d1 * h, t)
}

/// Monotone Fritsch-Carlson derivative estimate at knot `idx`.
fn secant_slope(knots: &[(f64, f64)], idx: usize) -> f64 {
    let n = knots.len();
    if idx == 0 {
        let (x0, y0) = knots[0];
        let (x1, y1) = knots[1];
        return (y1 - y0) / (x1 - x0);
    }
    if idx == n - 1 {
        let (x0, y0) = knots[n - 2];
        let (x1, y1) = knots[n - 1];
        return (y1 - y0) / (x1 - x0);
    }
    let s_prev = (knots[idx].1 - knots[idx - 1].1) / (knots[idx].0 - knots[idx - 1].0);
    let s_next = (knots[idx + 1].1 - knots[idx].1) / (knots[idx + 1].0 - knots[idx].0);
    if s_prev * s_next <= 0.0 {
        0.0
    } else {
        // Weighted harmonic mean guarantees monotonicity without overshoot.
        let h_prev = knots[idx].0 - knots[idx - 1].0;
        let h_next = knots[idx + 1].0 - knots[idx].0;
        let w1 = 2.0 * h_next + h_prev;
        let w2 = h_next + 2.0 * h_prev;
        (w1 + w2) / (w1 / s_prev + w2 / s_next)
    }
}

fn eval_table_smooth(points: &[MachPoint], x: f64) -> f64 {
    let n = points.len();
    if n == 0 {
        return 1.0;
    }
    if n == 1 || x <= points[0].mach {
        return points[0].cd_multiplier;
    }
    if x >= points[n - 1].mach {
        return points[n - 1].cd_multiplier;
    }
    let mut lo = 0;
    let mut hi = n - 1;
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if points[mid].mach <= x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let i = lo;
    let x0 = points[i].mach;
    let x1 = points[i + 1].mach;
    let y0 = points[i].cd_multiplier;
    let y1 = points[i + 1].cd_multiplier;
    let h = x1 - x0;
    let t = (x - x0) / h;

    let slope_at = |idx: usize| -> f64 {
        if idx == 0 {
            (points[1].cd_multiplier - points[0].cd_multiplier) / (points[1].mach - points[0].mach)
        } else if idx == n - 1 {
            (points[n - 1].cd_multiplier - points[n - 2].cd_multiplier) / (points[n - 1].mach - points[n - 2].mach)
        } else {
            let s_prev =
                (points[idx].cd_multiplier - points[idx - 1].cd_multiplier) / (points[idx].mach - points[idx - 1].mach);
            let s_next =
                (points[idx + 1].cd_multiplier - points[idx].cd_multiplier) / (points[idx + 1].mach - points[idx].mach);
            if s_prev * s_next <= 0.0 {
                0.0
            } else {
                let h_prev = points[idx].mach - points[idx - 1].mach;
                let h_next = points[idx + 1].mach - points[idx].mach;
                let w1 = 2.0 * h_next + h_prev;
                let w2 = h_next + 2.0 * h_prev;
                (w1 + w2) / (w1 / s_prev + w2 / s_next)
            }
        }
    };

    cubic_hermite(y0, y1, slope_at(i) * h, slope_at(i + 1) * h, t)
}

#[inline]
fn cubic_hermite(y0: f64, y1: f64, m0: f64, m1: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * y0 + h10 * m0 + h01 * y1 + h11 * m1
}
