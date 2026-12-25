//! Physically grounded full-range `[-pi, pi]` aerodynamic and hydrodynamic foil polars.
//!
//! Pre-stall lift and induced drag follow Prandtl finite-wing lifting-line theory
//! (Anderson, *Fundamentals of Aerodynamics*; Abbott & von Doenhoff, *Theory of Wing Sections*).
//! Post-stall lift, drag, and center-of-pressure shift follow Hoerner's bluff-body / flat-plate
//! equations (*Fluid-Dynamic Drag*; *Fluid-Dynamic Lift*), smoothly blended across the stall
//! region with a `C^2` quintic smoothstep.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use serde::{Deserialize, Serialize};

use crate::error::{AeroError, check_positive, check_range};

/// Characteristic angle over which a soft cloth sail fills with camber when leaving luff (`alpha = 0`), radians.
const REVERSIBLE_CAMBER_FILL_RAD: f64 = 0.06;

/// Aerodynamic coefficients evaluated at a single angle of attack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PolarSample {
    /// Lift coefficient `C_l`, perpendicular to relative flow toward the foil's suction side.
    pub cl: f64,
    /// Drag coefficient `C_d`, parallel to relative flow.
    pub cd: f64,
    /// Pitching moment coefficient `C_m` about quarter-chord (positive nose-up).
    pub cm: f64,
    /// Stall blend weight in `[0.0, 1.0]` (`0.0` = attached lifting-line flow, `1.0` = fully stalled bluff-body flow).
    pub stall_factor: f64,
}

/// Parametric aerodynamic or hydrodynamic polar curve valid across the full `[-pi, pi]` angle-of-attack range.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoilPolar {
    /// Descriptive foil name (e.g. `"NACA 0012"`, `"Square Sail"`).
    pub name: String,
    /// Effective aspect ratio `AR = b^2 / S`, dimensionless (`> 0`).
    pub aspect_ratio: f64,
    /// Oswald / span efficiency factor `e` in `(0, 1]`.
    pub oswald_efficiency: f64,
    /// 2D section lift slope `a_0` in `1/rad` (thin-airfoil theory: `2 * pi`).
    pub section_lift_slope: f64,
    /// Zero-lift angle of attack `alpha_0` in radians (`0` for symmetric foils, negative for positive camber).
    pub zero_lift_angle_rad: f64,
    /// Parasitic / profile zero-lift drag coefficient `C_d0 >= 0`.
    pub cd0: f64,
    /// Positive stall onset angle above `alpha_0` (or `0` for reversible sails), radians (`> 0`).
    pub stall_angle_pos_rad: f64,
    /// Negative stall onset angle magnitude below `alpha_0` (stored as positive radians, `> 0`).
    pub stall_angle_neg_rad: f64,
    /// Angular width of the smooth stall transition region, radians (`> 0`).
    pub stall_width_rad: f64,
    /// Bluff-body normal drag coefficient `C_d90` at `|alpha| = pi/2`.
    pub cd90: f64,
    /// Post-stall flat-plate lift coefficient amplitude `k` in `C_l_post = k * sin(2 * alpha)`.
    pub post_stall_cl_coeff: f64,
    /// Zero-lift pitching moment coefficient `C_m0` about quarter-chord (`0` for symmetric, negative for camber).
    pub cm0: f64,
    /// Pitching moment slope `dC_m / d(alpha)` about reference point in `1/rad` (`0` at aerodynamic center `0.25c`).
    pub cm_slope: f64,
    /// If `true`, camber reverses symmetrically with the sign of `alpha` (soft cloth sails that billow on either tack).
    /// If `false`, camber is structurally fixed (rigid wings, keels, rudders).
    #[serde(default)]
    pub reversible_camber: bool,
}

impl FoilPolar {
    /// Reads and validates a `FoilPolar` from RON text.
    pub fn from_ron(text: &str) -> Result<Self, AeroError> {
        let polar: Self = ron::from_str(text).map_err(|e| AeroError::RonParse(e.to_string()))?;
        polar.validate()?;
        Ok(polar)
    }

    /// Serializes this `FoilPolar` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, AeroError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| AeroError::RonParse(e.to_string()))
    }

    /// Validates all physical parameters against NaN, infinity, and out-of-range values.
    pub fn validate(&self) -> Result<(), AeroError> {
        let ctx = "polar: ";
        check_positive(ctx, "aspect_ratio", self.aspect_ratio, 200.0)?;
        check_positive(ctx, "oswald_efficiency", self.oswald_efficiency, 1.0)?;
        check_positive(ctx, "section_lift_slope", self.section_lift_slope, 4.0 * PI)?;
        check_range(ctx, "zero_lift_angle_rad", self.zero_lift_angle_rad, -FRAC_PI_2 * 0.5, FRAC_PI_2 * 0.5)?;
        check_range(ctx, "cd0", self.cd0, 0.0, 2.0)?;
        check_positive(ctx, "stall_angle_pos_rad", self.stall_angle_pos_rad, FRAC_PI_2 * 0.85)?;
        check_positive(ctx, "stall_angle_neg_rad", self.stall_angle_neg_rad, FRAC_PI_2 * 0.85)?;
        check_positive(ctx, "stall_width_rad", self.stall_width_rad, FRAC_PI_2 * 0.75)?;
        check_positive(ctx, "cd90", self.cd90, 4.0)?;
        check_range(ctx, "post_stall_cl_coeff", self.post_stall_cl_coeff, 0.0, 2.5)?;
        check_range(ctx, "cm0", self.cm0, -1.0, 1.0)?;
        check_range(ctx, "cm_slope", self.cm_slope, -5.0, 5.0)?;
        if self.cd90 < self.cd0 {
            return Err(AeroError::InvalidConfig(format!("polar: cd90 ({}) must be >= cd0 ({})", self.cd90, self.cd0)));
        }
        if self.reversible_camber && self.zero_lift_angle_rad > 0.0 {
            return Err(AeroError::InvalidConfig(format!(
                "polar: reversible_camber sail expects zero_lift_angle_rad <= 0, got {}",
                self.zero_lift_angle_rad
            )));
        }
        Ok(())
    }

    /// Prandtl finite-wing lift slope `a = a_0 / (1 + a_0 / (pi * e * AR))` in `1/rad`.
    pub fn finite_lift_slope(&self) -> f64 {
        let induced_term = self.section_lift_slope / (PI * self.oswald_efficiency * self.aspect_ratio);
        self.section_lift_slope / (1.0 + induced_term)
    }

    /// Evaluates `(C_l, C_d, C_m, stall_factor)` at angle of attack `alpha_rad` (wrapped into `[-pi, pi]`).
    pub fn evaluate(&self, alpha_rad: f64) -> PolarSample {
        self.evaluate_with_shift(alpha_rad, 0.0, 0.0)
    }

    /// Evaluates the polar with an additive shift to zero-lift angle (`delta_alpha0_rad`)
    /// and zero-lift pitching moment (`delta_cm0`), as produced by control surface deflections.
    pub fn evaluate_with_shift(&self, alpha_rad: f64, delta_alpha0_rad: f64, delta_cm0: f64) -> PolarSample {
        let alpha = wrap_pi(alpha_rad);
        let a = self.finite_lift_slope();
        let inv_pi_e_ar = 1.0 / (PI * self.oswald_efficiency * self.aspect_ratio);

        // Effective zero-lift angle and zero-lift pitching moment.
        // For soft cloth sails (`reversible_camber = true`), camber flips smoothly across alpha = 0
        // so that luffing at alpha = 0 gives Cl = 0 and both tacks are mirror-symmetric.
        let (eff_alpha0, eff_cm0) = if self.reversible_camber {
            let fill = libm::tanh(alpha / REVERSIBLE_CAMBER_FILL_RAD);
            (self.zero_lift_angle_rad * fill + delta_alpha0_rad, self.cm0 * fill + delta_cm0)
        } else {
            (self.zero_lift_angle_rad + delta_alpha0_rad, self.cm0 + delta_cm0)
        };

        let alpha_eff = alpha - eff_alpha0;

        // Stall blend factor: strictly 0.0 inside attached pre-stall region, smoothly transitioning
        // to 1.0 over `stall_width_rad` using a C^2 quintic smoothstep.
        let excess = if self.reversible_camber {
            let abs_a = libm::fabs(alpha);
            if alpha >= 0.0 { abs_a - self.stall_angle_pos_rad } else { abs_a - self.stall_angle_neg_rad }
        } else if alpha_eff >= 0.0 {
            alpha_eff - self.stall_angle_pos_rad
        } else {
            (-alpha_eff) - self.stall_angle_neg_rad
        };

        let stall_factor = quintic_smoothstep(excess / self.stall_width_rad);

        // Pre-stall: Prandtl finite-wing lifting-line model.
        let cl_pre = a * libm::sin(alpha_eff);
        let cd_pre = self.cd0 + cl_pre * cl_pre * inv_pi_e_ar;
        let cm_pre = eff_cm0 + self.cm_slope * alpha_eff;

        // Post-stall: Hoerner / flat-plate bluff-body curves across [-pi, pi].
        let (sin_a, cos_a) = libm::sincos(alpha);
        let sin_2a = 2.0 * sin_a * cos_a;
        let sin2_a = sin_a * sin_a;
        let cos2_a = cos_a * cos_a;

        let cl_post = self.post_stall_cl_coeff * sin_2a;
        let cd_post = self.cd0 * cos2_a + self.cd90 * sin2_a;
        // Center of pressure shifts from 0.25c (attached) toward 0.50c (fully separated),
        // producing a nose-down restoring moment -0.25 * C_n about the quarter-chord.
        let cn_post = cl_post * cos_a + cd_post * sin_a;
        let cm_post = -0.25 * cn_post;

        let attached = 1.0 - stall_factor;
        PolarSample {
            cl: attached * cl_pre + stall_factor * cl_post,
            cd: attached * cd_pre + stall_factor * cd_post,
            cm: attached * cm_pre + stall_factor * cm_post,
            stall_factor,
        }
    }

    // ---- Built-in validated presets ----

    /// Historic square sail (low aspect ratio, reversible camber, high downwind bluff drag).
    /// Calibrated against Marchaj (*Aero-Hydrodynamics of Sailing*) wind-tunnel square-rig data.
    pub fn square_sail() -> Self {
        Self {
            name: "Square Sail".into(),
            aspect_ratio: 1.6,
            oswald_efficiency: 0.72,
            section_lift_slope: 5.4,
            zero_lift_angle_rad: -5.0_f64.to_radians(),
            cd0: 0.04,
            stall_angle_pos_rad: 24.0_f64.to_radians(),
            stall_angle_neg_rad: 24.0_f64.to_radians(),
            stall_width_rad: 12.0_f64.to_radians(),
            cd90: 1.30,
            post_stall_cl_coeff: 1.0,
            cm0: -0.08,
            cm_slope: 0.0,
            reversible_camber: true,
        }
    }

    /// Fore-and-aft triangular jib / headsail (moderate aspect ratio, reversible camber, clean slot flow).
    pub fn fore_and_aft_jib() -> Self {
        Self {
            name: "Fore-and-Aft Jib".into(),
            aspect_ratio: 3.2,
            oswald_efficiency: 0.78,
            section_lift_slope: 5.8,
            zero_lift_angle_rad: -6.0_f64.to_radians(),
            cd0: 0.025,
            stall_angle_pos_rad: 22.0_f64.to_radians(),
            stall_angle_neg_rad: 22.0_f64.to_radians(),
            stall_width_rad: 10.0_f64.to_radians(),
            cd90: 1.25,
            post_stall_cl_coeff: 1.05,
            cm0: -0.09,
            cm_slope: 0.0,
            reversible_camber: true,
        }
    }

    /// Gaff-rigged mainsail / spanker (moderate aspect ratio, deep camber, strong driving power on reach).
    pub fn gaff_mainsail() -> Self {
        Self {
            name: "Gaff Mainsail".into(),
            aspect_ratio: 2.8,
            oswald_efficiency: 0.76,
            section_lift_slope: 5.7,
            zero_lift_angle_rad: -6.5_f64.to_radians(),
            cd0: 0.028,
            stall_angle_pos_rad: 22.0_f64.to_radians(),
            stall_angle_neg_rad: 22.0_f64.to_radians(),
            stall_width_rad: 10.0_f64.to_radians(),
            cd90: 1.28,
            post_stall_cl_coeff: 1.02,
            cm0: -0.09,
            cm_slope: 0.0,
            reversible_camber: true,
        }
    }

    /// Symmetric NACA 0012 wing / tail / fin section (`AR = 6.0`, `e = 0.85`).
    /// Reference: Abbott & von Doenhoff, *Theory of Wing Sections*.
    pub fn naca_0012() -> Self {
        Self {
            name: "NACA 0012".into(),
            aspect_ratio: 6.0,
            oswald_efficiency: 0.85,
            section_lift_slope: TAU,
            zero_lift_angle_rad: 0.0,
            cd0: 0.008,
            stall_angle_pos_rad: 14.0_f64.to_radians(),
            stall_angle_neg_rad: 14.0_f64.to_radians(),
            stall_width_rad: 8.0_f64.to_radians(),
            cd90: 1.98,
            post_stall_cl_coeff: 1.0,
            cm0: 0.0,
            cm_slope: 0.0,
            reversible_camber: false,
        }
    }

    /// Classic cambered NACA 2412 general-aviation wing (`alpha_0 = -2.1 deg`, `C_m0 = -0.05`, `AR = 6.0`).
    /// Reference: Abbott & von Doenhoff, *Theory of Wing Sections*.
    pub fn naca_2412() -> Self {
        Self {
            name: "NACA 2412".into(),
            aspect_ratio: 6.0,
            oswald_efficiency: 0.85,
            section_lift_slope: TAU,
            zero_lift_angle_rad: -2.1_f64.to_radians(),
            cd0: 0.009,
            stall_angle_pos_rad: 15.0_f64.to_radians(),
            stall_angle_neg_rad: 12.0_f64.to_radians(),
            stall_width_rad: 8.0_f64.to_radians(),
            cd90: 1.98,
            post_stall_cl_coeff: 1.0,
            cm0: -0.05,
            cm_slope: 0.0,
            reversible_camber: false,
        }
    }

    /// High-aspect-ratio cambered sailplane / glider wing (`AR = 14.0`, `e = 0.90`, max `L/D ~ 36`).
    pub fn high_camber_wing() -> Self {
        Self {
            name: "High-Camber Glider Wing".into(),
            aspect_ratio: 14.0,
            oswald_efficiency: 0.90,
            section_lift_slope: TAU,
            zero_lift_angle_rad: -4.5_f64.to_radians(),
            cd0: 0.0075,
            stall_angle_pos_rad: 14.0_f64.to_radians(),
            stall_angle_neg_rad: 10.0_f64.to_radians(),
            stall_width_rad: 7.0_f64.to_radians(),
            cd90: 2.0,
            post_stall_cl_coeff: 1.0,
            cm0: -0.10,
            cm_slope: 0.0,
            reversible_camber: false,
        }
    }

    /// Symmetric underwater ship keel / hull lateral hydrofoil (`AR = 1.4`, `e = 0.75`).
    pub fn ship_keel_foil() -> Self {
        Self {
            name: "Ship Keel Hydrofoil".into(),
            aspect_ratio: 1.4,
            oswald_efficiency: 0.75,
            section_lift_slope: TAU,
            zero_lift_angle_rad: 0.0,
            cd0: 0.012,
            stall_angle_pos_rad: 16.0_f64.to_radians(),
            stall_angle_neg_rad: 16.0_f64.to_radians(),
            stall_width_rad: 8.0_f64.to_radians(),
            cd90: 1.35,
            post_stall_cl_coeff: 0.95,
            cm0: 0.0,
            cm_slope: 0.0,
            reversible_camber: false,
        }
    }
}

/// Wraps an angle in radians into `[-pi, pi]` deterministically via `libm::remainder`.
#[inline]
pub(crate) fn wrap_pi(angle_rad: f64) -> f64 {
    libm::remainder(angle_rad, TAU)
}

/// Quintic smoothstep mapping `t <= 0 -> 0`, `t >= 1 -> 1`, with zero first and second derivatives at endpoints.
#[inline]
fn quintic_smoothstep(t: f64) -> f64 {
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        t * t * t * (10.0 + t * (-15.0 + 6.0 * t))
    }
}
