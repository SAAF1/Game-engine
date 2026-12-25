//! Projectile physical specifications, RON serialization, historical presets, and
//! Reynolds + Mach aerodynamic drag curves.

use std::f64::consts::{FRAC_PI_2, PI};

use serde::{Deserialize, Serialize};

use crate::error::{
    BallisticsError, parse_ron_validated, require_non_negative, require_positive, require_range, to_ron_validated,
};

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
    Constant,
    /// Smooth transonic sphere drag curve (Miller & Bailey 1979; Carlucci & Jacobson).
    SphereTransonic,
    /// G1 standard ogive-cylinder artillery shell curve (Mayevski / Ingalls / Siacci).
    G1Standard,
    /// Subsonic bluff body / fletched projectile curve with mild compressibility rise above `Ma 0.6`.
    SubsonicBluff,
    /// Custom piecewise-smooth Mach multiplier table (strictly increasing `mach`, positive multipliers).
    Table(Vec<MachPoint>),
}

/// Sphere transonic drag multipliers normalized to subsonic `base_cd = 0.47` (Miller & Bailey 1979).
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

/// Complete physical and aerodynamic specification of a projectile (SI units).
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
    /// Dimensionless Magnus lift-to-spin coefficient `C_m`.
    pub magnus_coeff: f64,
    /// Sea-level exponential angular-velocity damping rate `lambda_omega`, s^-1.
    pub spin_decay_rate: f64,
    /// Baseline solid-surface grazing ricochet angle, rad (`0 <= angle <= PI/2`).
    pub ricochet_crit_angle_rad: f64,
    /// Projectile normal restitution coefficient `e in [0, 1]` on solid ricochet/rebound.
    pub restitution: f64,
    /// Bulk material density of the projectile, kg/m^3.
    pub density_kg_m3: f64,
}

impl ProjectileSpec {
    /// Parses a [`ProjectileSpec`] from a RON string and validates all fields.
    pub fn from_ron(text: &str) -> Result<Self, BallisticsError> {
        parse_ron_validated(text, Self::validate)
    }

    /// Serializes this [`ProjectileSpec`] into pretty-formatted RON text.
    pub fn to_ron(&self) -> Result<String, BallisticsError> {
        to_ron_validated(self, Self::validate)
    }

    /// Validates all fields for finiteness and physical range invariants.
    pub fn validate(&self) -> Result<(), BallisticsError> {
        if self.name.trim().is_empty() {
            return Err(BallisticsError::InvalidConfig("projectile `name` must not be empty".to_owned()));
        }
        require_positive("mass_kg", self.mass_kg)?;
        require_positive("diameter_m", self.diameter_m)?;
        require_positive("reference_area_m2", self.reference_area_m2)?;
        require_range("base_cd", self.base_cd, 0.0, 20.0)?;
        require_range("magnus_coeff", self.magnus_coeff, 0.0, 10.0)?;
        require_non_negative("spin_decay_rate", self.spin_decay_rate)?;
        require_range("ricochet_crit_angle_rad", self.ricochet_crit_angle_rad, 0.0, FRAC_PI_2)?;
        require_range("restitution", self.restitution, 0.0, 1.0)?;
        require_positive("density_kg_m3", self.density_kg_m3)?;
        self.mach_drag_curve.validate()
    }

    /// Characteristic radius `r = diameter_m / 2`, m.
    #[inline]
    pub fn radius_m(&self) -> f64 {
        0.5 * self.diameter_m
    }

    /// Computes total drag coefficient `C_d(Ma, Re)` using standard ISA sea-level kinematic viscosity.
    #[inline]
    pub fn drag_coeff(&self, speed_m_s: f64, speed_of_sound_m_s: f64) -> f64 {
        self.drag_coeff_with_viscosity(speed_m_s, speed_of_sound_m_s, ISA_SEA_LEVEL_KINEMATIC_VISCOSITY_M2_S)
    }

    /// Computes continuous total drag coefficient `C_d(Ma, Re)` using explicit kinematic viscosity `nu` (m^2/s).
    pub fn drag_coeff_with_viscosity(&self, speed_m_s: f64, speed_of_sound_m_s: f64, nu: f64) -> f64 {
        if matches!(self.mach_drag_curve, MachDragCurve::Constant) || !speed_m_s.is_finite() {
            return self.base_cd.max(0.0);
        }
        let v = libm::fabs(speed_m_s);
        let mach =
            if speed_of_sound_m_s.is_finite() && speed_of_sound_m_s > 1e-9 { v / speed_of_sound_m_s } else { 0.0 };
        let cd_mach = self.base_cd * self.mach_drag_curve.multiplier(mach);
        if !nu.is_finite() || nu <= 0.0 {
            return cd_mach;
        }
        let re = (v * self.diameter_m) / nu;
        if !re.is_finite() || re >= 1.0e5 {
            cd_mach
        } else {
            let re_eff = if re < 1.0 { 1.0 } else { re };
            cd_mach + (24.0 / re_eff) * (1.0 + 0.15 * libm::pow(re_eff, 0.687)) * libm::exp(-re_eff / 1500.0)
        }
    }

    fn from_row(name: &str, curve: MachDragCurve, p: [f64; 9]) -> Self {
        Self {
            name: name.to_owned(),
            mass_kg: p[0],
            diameter_m: p[1],
            reference_area_m2: p[2] * PI * p[1] * p[1],
            base_cd: p[3],
            mach_drag_curve: curve,
            magnus_coeff: p[4],
            spin_decay_rate: p[5],
            ricochet_crit_angle_rad: p[6].to_radians(),
            restitution: p[7],
            density_kg_m3: p[8],
        }
    }

    /// 12-pounder cast-iron smoothbore round shot (5.443 kg, 113 mm diameter).
    pub fn round_shot_12lb() -> Self {
        Self::from_row(
            "12-pdr Cast-Iron Round Shot",
            MachDragCurve::SphereTransonic,
            [5.443, 0.113, 0.25, 0.47, 0.25, 0.08, 15.0, 0.35, 7200.0],
        )
    }

    /// 24-pounder cast-iron smoothbore naval round shot (10.886 kg, 142.4 mm diameter).
    pub fn round_shot_24lb() -> Self {
        Self::from_row(
            "24-pdr Cast-Iron Round Shot",
            MachDragCurve::SphereTransonic,
            [10.886, 0.1424, 0.25, 0.47, 0.25, 0.06, 15.0, 0.35, 7200.0],
        )
    }

    /// .69-caliber smoothbore lead musket ball (32 g, 17.53 mm diameter, Charleville/Brown Bess class).
    pub fn musket_ball_69cal() -> Self {
        Self::from_row(
            ".69-cal Lead Musket Ball",
            MachDragCurve::SphereTransonic,
            [0.032, 0.01753, 0.25, 0.47, 0.25, 0.35, 13.0, 0.15, 11340.0],
        )
    }

    /// Heavy English warbow arrow (75 g ash shaft with bodkin iron head & goose fletching).
    pub fn longbow_arrow() -> Self {
        Self::from_row(
            "English Warbow Arrow",
            MachDragCurve::SubsonicBluff,
            [0.075, 0.011, 0.25, 1.65, 0.02, 0.15, 12.0, 0.12, 1450.0],
        )
    }

    /// Heavy trebuchet / siege boulder (60 kg dressed limestone/granite stone sphere, 351 mm diameter).
    pub fn siege_boulder() -> Self {
        Self::from_row(
            "60-kg Siege Boulder",
            MachDragCurve::SubsonicBluff,
            [60.0, 0.351, 0.25, 0.62, 0.18, 0.05, 14.0, 0.20, 2650.0],
        )
    }

    /// Spin-stabilized 105 mm rifled artillery shell (15 kg steel ogive-cylinder, G1 drag model).
    pub fn rifled_shell() -> Self {
        Self::from_row(
            "105mm Rifled Artillery Shell",
            MachDragCurve::G1Standard,
            [15.0, 0.105, 0.25, 0.23, 0.06, 0.03, 10.0, 0.25, 7850.0],
        )
    }

    /// Naval 12-pounder tumbling chain shot (two linked cast-iron hemispheres; high tumbling drag).
    pub fn chain_shot_12lb() -> Self {
        Self::from_row(
            "12-pdr Naval Chain Shot",
            MachDragCurve::SubsonicBluff,
            [5.443, 0.113, 0.45, 1.05, 0.05, 0.12, 16.0, 0.20, 7200.0],
        )
    }

    /// Single naval 2-lb cast-iron grapeshot sub-ball (0.907 kg, 62.2 mm diameter).
    pub fn grapeshot_ball() -> Self {
        Self::from_row(
            "2-lb Cast-Iron Grapeshot Ball",
            MachDragCurve::SphereTransonic,
            [0.907, 0.0622, 0.25, 0.47, 0.25, 0.14, 15.0, 0.35, 7200.0],
        )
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
            let mut prev = -1.0;
            for (i, pt) in points.iter().enumerate() {
                require_non_negative(&format!("mach_drag_curve[{i}].mach"), pt.mach)?;
                require_positive(&format!("mach_drag_curve[{i}].cd_multiplier"), pt.cd_multiplier)?;
                if pt.mach <= prev {
                    return Err(BallisticsError::InvalidConfig(format!(
                        "MachDragCurve::Table must have strictly increasing Mach numbers at index {i} ({} <= {prev})",
                        pt.mach
                    )));
                }
                prev = pt.mach;
            }
        }
        Ok(())
    }

    /// Evaluates the smooth dimensionless Mach multiplier at Mach number `mach >= 0`.
    pub fn multiplier(&self, mach: f64) -> f64 {
        let m = if mach.is_finite() && mach > 0.0 {
            mach
        } else if mach.is_infinite() && mach > 0.0 {
            f64::MAX
        } else {
            0.0
        };
        match self {
            Self::Constant => 1.0,
            Self::SphereTransonic => eval_hermite(SPHERE_MACH_KNOTS.len(), |i| SPHERE_MACH_KNOTS[i], m),
            Self::G1Standard => eval_hermite(G1_MACH_KNOTS.len(), |i| G1_MACH_KNOTS[i], m),
            Self::SubsonicBluff => eval_hermite(SUBSONIC_BLUFF_KNOTS.len(), |i| SUBSONIC_BLUFF_KNOTS[i], m),
            Self::Table(pts) => eval_hermite(pts.len(), |i| (pts[i].mach, pts[i].cd_multiplier), m),
        }
    }
}

/// Evaluates monotone Fritsch-Carlson cubic Hermite interpolation over sampled `(x, y)` knots.
fn eval_hermite(n: usize, knot: impl Fn(usize) -> (f64, f64), x: f64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    let (x_first, y_first) = knot(0);
    if n == 1 || x <= x_first {
        return y_first;
    }
    let (x_last, y_last) = knot(n - 1);
    if x >= x_last {
        return y_last;
    }
    let (mut lo, mut hi) = (0, n - 1);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if knot(mid).0 <= x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let ((x0, y0), (x1, y1)) = (knot(lo), knot(lo + 1));
    let h = x1 - x0;
    if h <= 1e-15 {
        return y0;
    }
    let slope = |idx: usize| -> f64 {
        let sec = |a: usize, b: usize| -> Option<(f64, f64)> {
            let ((xa, ya), (xb, yb)) = (knot(a), knot(b));
            let dx = xb - xa;
            (dx > 1e-15).then_some((dx, (yb - ya) / dx))
        };
        if idx == 0 {
            sec(0, 1).map_or(0.0, |(_, s)| s)
        } else if idx == n - 1 {
            sec(n - 2, n - 1).map_or(0.0, |(_, s)| s)
        } else {
            match (sec(idx - 1, idx), sec(idx, idx + 1)) {
                (Some((hp, sp)), Some((hn, sn))) if sp * sn > 0.0 => {
                    let (w1, w2) = (2.0 * hn + hp, hn + 2.0 * hp);
                    (w1 + w2) / (w1 / sp + w2 / sn)
                }
                _ => 0.0,
            }
        }
    };
    let t = (x - x0) / h;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0
        + (t3 - 2.0 * t2 + t) * (slope(lo) * h)
        + (-2.0 * t3 + 3.0 * t2) * y1
        + (t3 - t2) * (slope(lo + 1) * h)
}
