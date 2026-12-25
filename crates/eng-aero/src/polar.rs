//! Full-range `[-pi, pi]` aerodynamic/hydrodynamic foil polars (Prandtl lifting-line + Hoerner bluff-body stall).

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use serde::{Deserialize, Serialize};

use crate::error::{AeroError, check_positive, check_range};

/// Base angular width over which soft cloth camber fills leaving luff (`alpha = 0`), radians (~10.3 deg).
const REVERSIBLE_CAMBER_FILL_RAD: f64 = 0.18;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PolarSample {
    pub cl: f64,
    pub cd: f64,
    pub cm: f64,
    pub stall_factor: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoilPolar {
    pub name: String,
    pub aspect_ratio: f64,
    pub oswald_efficiency: f64,
    pub section_lift_slope: f64,
    pub zero_lift_angle_rad: f64,
    pub cd0: f64,
    pub stall_angle_pos_rad: f64,
    pub stall_angle_neg_rad: f64,
    pub stall_width_rad: f64,
    pub cd90: f64,
    pub post_stall_cl_coeff: f64,
    pub cm0: f64,
    pub cm_slope: f64,
    #[serde(default)]
    pub reversible_camber: bool,
}

impl FoilPolar {
    pub fn from_ron(text: &str) -> Result<Self, AeroError> {
        let polar: Self = ron::from_str(text).map_err(|e| AeroError::RonParse(e.to_string()))?;
        polar.validate()?;
        Ok(polar)
    }

    pub fn to_ron(&self) -> Result<String, AeroError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| AeroError::RonParse(e.to_string()))
    }

    pub fn validate(&self) -> Result<(), AeroError> {
        let ctx = "polar: ";
        for (n, v, hi) in [
            ("aspect_ratio", self.aspect_ratio, 200.0),
            ("oswald_efficiency", self.oswald_efficiency, 1.0),
            ("section_lift_slope", self.section_lift_slope, 4.0 * PI),
            ("stall_angle_pos_rad", self.stall_angle_pos_rad, FRAC_PI_2 * 0.85),
            ("stall_angle_neg_rad", self.stall_angle_neg_rad, FRAC_PI_2 * 0.85),
            ("stall_width_rad", self.stall_width_rad, FRAC_PI_2 * 0.75),
            ("cd90", self.cd90, 4.0),
        ] {
            check_positive(ctx, n, v, hi)?;
        }
        for (n, v, lo, hi) in [
            ("zero_lift_angle_rad", self.zero_lift_angle_rad, -FRAC_PI_2 * 0.5, FRAC_PI_2 * 0.5),
            ("cd0", self.cd0, 0.0, 2.0),
            ("post_stall_cl_coeff", self.post_stall_cl_coeff, 0.0, 2.5),
            ("cm0", self.cm0, -1.0, 1.0),
            ("cm_slope", self.cm_slope, -5.0, 5.0),
        ] {
            check_range(ctx, n, v, lo, hi)?;
        }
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
        let induced = self.section_lift_slope / (PI * self.oswald_efficiency * self.aspect_ratio);
        self.section_lift_slope / (1.0 + induced)
    }

    pub fn evaluate(&self, alpha_rad: f64) -> PolarSample {
        self.evaluate_with_shift(alpha_rad, 0.0, 0.0)
    }

    /// Evaluates `(C_l, C_d, C_m, stall_factor)` with control-surface zero-lift shifts.
    /// Non-finite inputs safely fall back to zero-angle profile drag instead of emitting `NaN`.
    pub fn evaluate_with_shift(&self, alpha_rad: f64, delta_alpha0_rad: f64, delta_cm0: f64) -> PolarSample {
        if !alpha_rad.is_finite() {
            return PolarSample { cl: 0.0, cd: self.cd0.max(0.0), cm: 0.0, stall_factor: 0.0 };
        }
        let alpha = wrap_pi(alpha_rad);
        let da0 = if delta_alpha0_rad.is_finite() { delta_alpha0_rad.clamp(-PI, PI) } else { 0.0 };
        let dcm0 = if delta_cm0.is_finite() { delta_cm0.clamp(-10.0, 10.0) } else { 0.0 };
        let a = self.finite_lift_slope();
        let inv_pi_e_ar = 1.0 / (PI * self.oswald_efficiency * self.aspect_ratio);

        let (eff_alpha0, eff_cm0) = if self.reversible_camber {
            // Keep dCl/dalpha|_0 = a * (1 + |alpha_0| / fill_scale) <= 2*pi (thin-airfoil bound).
            let abs_a0 = libm::fabs(self.zero_lift_angle_rad);
            let min_fill = if a < TAU { abs_a0 * a / (TAU - a) } else { abs_a0 * 4.0 };
            let fill = libm::tanh(alpha / REVERSIBLE_CAMBER_FILL_RAD.max(min_fill * 1.05));
            (self.zero_lift_angle_rad * fill + da0, self.cm0 * fill + dcm0)
        } else {
            (self.zero_lift_angle_rad + da0, self.cm0 + dcm0)
        };

        let alpha_eff = alpha - eff_alpha0;
        let excess = if self.reversible_camber {
            libm::fabs(alpha) - if alpha >= 0.0 { self.stall_angle_pos_rad } else { self.stall_angle_neg_rad }
        } else if alpha_eff >= 0.0 {
            alpha_eff - self.stall_angle_pos_rad
        } else {
            (-alpha_eff) - self.stall_angle_neg_rad
        };
        let stall_factor = quintic_smoothstep(excess / self.stall_width_rad);

        let cl_pre = a * libm::sin(alpha_eff);
        let cd_pre = self.cd0 + cl_pre * cl_pre * inv_pi_e_ar;
        let cm_pre = eff_cm0 + self.cm_slope * alpha_eff;

        let (sin_a, cos_a) = libm::sincos(alpha);
        let cl_post = self.post_stall_cl_coeff * 2.0 * sin_a * cos_a;
        let cd_post = self.cd0 * cos_a * cos_a + self.cd90 * sin_a * sin_a;
        let cm_post = -0.25 * (cl_post * cos_a + cd_post * sin_a);

        let attached = 1.0 - stall_factor;
        PolarSample {
            cl: attached * cl_pre + stall_factor * cl_post,
            cd: (attached * cd_pre + stall_factor * cd_post).max(0.0),
            cm: attached * cm_pre + stall_factor * cm_post,
            stall_factor,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn preset(
        name: &str,
        ar: f64,
        e: f64,
        a0: f64,
        alpha0_deg: f64,
        cd0: f64,
        stall_pos_deg: f64,
        stall_neg_deg: f64,
        stall_w_deg: f64,
        cd90: f64,
        post_cl: f64,
        cm0: f64,
        reversible_camber: bool,
    ) -> Self {
        Self {
            name: name.into(),
            aspect_ratio: ar,
            oswald_efficiency: e,
            section_lift_slope: a0,
            zero_lift_angle_rad: alpha0_deg.to_radians(),
            cd0,
            stall_angle_pos_rad: stall_pos_deg.to_radians(),
            stall_angle_neg_rad: stall_neg_deg.to_radians(),
            stall_width_rad: stall_w_deg.to_radians(),
            cd90,
            post_stall_cl_coeff: post_cl,
            cm0,
            cm_slope: 0.0,
            reversible_camber,
        }
    }

    pub fn square_sail() -> Self {
        Self::preset("Square Sail", 1.6, 0.72, 5.4, -5.0, 0.04, 24.0, 24.0, 12.0, 1.30, 1.0, -0.08, true)
    }
    pub fn fore_and_aft_jib() -> Self {
        Self::preset("Fore-and-Aft Jib", 3.2, 0.78, 5.8, -6.0, 0.025, 22.0, 22.0, 10.0, 1.25, 1.05, -0.09, true)
    }
    pub fn gaff_mainsail() -> Self {
        Self::preset("Gaff Mainsail", 2.8, 0.76, 5.7, -6.5, 0.028, 22.0, 22.0, 10.0, 1.28, 1.02, -0.09, true)
    }
    pub fn naca_0012() -> Self {
        Self::preset("NACA 0012", 6.0, 0.85, TAU, 0.0, 0.008, 14.0, 14.0, 8.0, 1.98, 1.0, 0.0, false)
    }
    pub fn naca_2412() -> Self {
        Self::preset("NACA 2412", 6.0, 0.85, TAU, -2.1, 0.009, 15.0, 12.0, 8.0, 1.98, 1.0, -0.05, false)
    }
    pub fn high_camber_wing() -> Self {
        Self::preset("High-Camber Glider Wing", 14.0, 0.90, TAU, -4.5, 0.0075, 14.0, 10.0, 7.0, 2.0, 1.0, -0.10, false)
    }
    pub fn keel_foil() -> Self {
        Self::preset("Keel Hydrofoil", 1.4, 0.75, TAU, 0.0, 0.012, 16.0, 16.0, 8.0, 1.35, 0.95, 0.0, false)
    }
}

#[inline]
pub(crate) fn wrap_pi(angle_rad: f64) -> f64 {
    libm::remainder(angle_rad, TAU)
}

#[inline]
fn quintic_smoothstep(t: f64) -> f64 {
    if !t.is_finite() || t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        t * t * t * (10.0 + t * (-15.0 + 6.0 * t))
    }
}
