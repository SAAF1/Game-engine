//! Terminal ballistics: Birkhoff / Rosellini water-skip ricochet, solid oblique ricochet,
//! and Poncelet / de Marre penetration with residual velocity and splinter-cone modeling.

use std::f64::consts::FRAC_PI_2;

use eng_core::{GRAVITY, WATER_DENSITY};
use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::error::{
    BallisticsError, parse_ron_validated, require_finite_vec3, require_non_negative, require_positive, require_range,
    require_unit_normal, to_ron_validated,
};
use crate::math::{clamp, vec_len, vec_len_sq};
use crate::projectile::ProjectileSpec;

/// Empirical Birkhoff / Hutchings / Rosellini sphere water-skip constant (`22 deg` in rad).
const BIRKHOFF_CRITICAL_CONSTANT_RAD: f64 = 22.0 * std::f64::consts::PI / 180.0;

/// Local water surface state at the point of impact (compatible with `eng_ocean::WaterSample`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterImpactSurface {
    /// Outward upward wave surface normal at the impact point (will be normalized).
    pub normal: DVec3,
    /// Local water orbital/current velocity vector at the surface, m/s.
    pub velocity_m_s: DVec3,
    /// Water density, kg/m^3 (defaults to `eng_core::WATER_DENSITY` = 1025.0 for seawater).
    pub water_density_kg_m3: f64,
}

impl WaterImpactSurface {
    /// Calm flat seawater (`normal = +Y`, zero surface velocity, `1025 kg/m^3`).
    pub fn calm_sea() -> Self {
        Self { normal: DVec3::Y, velocity_m_s: DVec3::ZERO, water_density_kg_m3: WATER_DENSITY }
    }

    /// Calm freshwater (`normal = +Y`, zero surface velocity, `1000 kg/m^3`).
    pub fn calm_freshwater() -> Self {
        Self { normal: DVec3::Y, velocity_m_s: DVec3::ZERO, water_density_kg_m3: 1000.0 }
    }

    /// Constructs a [`WaterImpactSurface`] from a wave normal and surface orbital velocity.
    pub fn from_wave_sample(normal: DVec3, velocity_m_s: DVec3) -> Self {
        Self { normal, velocity_m_s, water_density_kg_m3: WATER_DENSITY }
    }

    /// Validates surface parameters and returns the normalized outward normal.
    pub fn validate(&self) -> Result<DVec3, BallisticsError> {
        let n = require_unit_normal("water_surface.normal", self.normal)?;
        require_finite_vec3("water_surface.velocity_m_s", self.velocity_m_s)?;
        require_positive("water_surface.water_density_kg_m3", self.water_density_kg_m3)?;
        Ok(n)
    }
}

/// Outcome of a projectile impacting a water surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WaterSkipOutcome {
    /// Projectile ricochets cleanly across the water surface.
    Ricochet {
        exit_velocity: DVec3,
        grazing_angle_rad: f64,
        critical_angle_rad: f64,
        energy_loss_j: f64,
        spray_mass_kg: f64,
    },
    /// Projectile breaches and plunges into the water column.
    Plunge { underwater_velocity: DVec3, grazing_angle_rad: f64, critical_angle_rad: f64, drag_decel: f64 },
}

/// Validates approaching relative velocity against outward unit `normal`, returning `(speed, vn_signed)`.
fn require_approach(v_rel: DVec3, normal: DVec3, label: &str) -> Result<(f64, f64), BallisticsError> {
    let speed = vec_len(v_rel);
    if speed <= 1e-12 {
        return Err(BallisticsError::InvalidConfig(format!("{label} speed must be > 0")));
    }
    let vn_signed = v_rel.dot(normal);
    if vn_signed >= 0.0 {
        return Err(BallisticsError::InvalidConfig(format!(
            "projectile is not moving into {label} (v dot normal >= 0)"
        )));
    }
    Ok((speed, vn_signed))
}

/// Computes the Birkhoff / Rosellini critical water-skip grazing angle (rad) for `spec`
/// impacting water of density `water_density_kg_m3` at relative speed `relative_speed_m_s`.
pub fn critical_water_skip_angle_rad(spec: &ProjectileSpec, relative_speed_m_s: f64, water_density_kg_m3: f64) -> f64 {
    let positive_inputs =
        [relative_speed_m_s, water_density_kg_m3, spec.density_kg_m3, spec.mass_kg, spec.reference_area_m2];
    if positive_inputs.iter().any(|&x| !x.is_finite() || x <= 0.0) {
        return 0.0;
    }
    let theta_inf =
        clamp(BIRKHOFF_CRITICAL_CONSTANT_RAD * libm::sqrt(water_density_kg_m3 / spec.density_kg_m3), 0.0, 0.55);
    let v_min_sq = (2.0 * spec.mass_kg * GRAVITY) / (water_density_kg_m3 * spec.reference_area_m2 * 0.65);
    let v_sq = relative_speed_m_s * relative_speed_m_s;
    if v_sq <= v_min_sq { 0.0 } else { theta_inf * libm::sqrt((1.0 - v_min_sq / v_sq).max(0.0)) }
}

/// Evaluates Birkhoff / Rosellini water-skip ricochet vs. plunge against a local wave surface.
pub fn evaluate_water_skip(
    spec: &ProjectileSpec,
    impact_velocity: DVec3,
    surface: &WaterImpactSurface,
) -> Result<WaterSkipOutcome, BallisticsError> {
    spec.validate()?;
    require_finite_vec3("impact_velocity", impact_velocity)?;
    let normal = surface.validate()?;
    let v_rel = impact_velocity - surface.velocity_m_s;
    let (speed_rel, vn_signed) = require_approach(v_rel, normal, "water surface")?;
    let vn_in = -vn_signed;
    let grazing_angle_rad = libm::asin(clamp(vn_in / speed_rel, 0.0, 1.0));
    let critical_angle_rad = critical_water_skip_angle_rad(spec, speed_rel, surface.water_density_kg_m3);

    if critical_angle_rad > 0.0 && grazing_angle_rad <= critical_angle_rad {
        let u = clamp(grazing_angle_rad / critical_angle_rad, 0.0, 1.0);
        let exit_rel =
            (v_rel - normal * vn_signed) * (1.0 - 0.38 * u * u) + normal * (0.85 * (1.0 - 0.35 * u * u) * vn_in);
        Ok(WaterSkipOutcome::Ricochet {
            exit_velocity: surface.velocity_m_s + exit_rel,
            grazing_angle_rad,
            critical_angle_rad,
            energy_loss_j: (0.5 * spec.mass_kg * (vec_len_sq(v_rel) - vec_len_sq(exit_rel))).max(0.0),
            spray_mass_kg: surface.water_density_kg_m3
                * spec.reference_area_m2
                * spec.diameter_m
                * (12.0 * u * libm::sqrt(u)),
        })
    } else {
        let total_mass = spec.mass_kg * (1.0 + 0.5 * surface.water_density_kg_m3 / spec.density_kg_m3);
        let underwater_rel = v_rel * (spec.mass_kg / total_mass);
        let drag_decel = (0.5
            * surface.water_density_kg_m3
            * spec.reference_area_m2
            * spec.base_cd.max(0.30)
            * vec_len_sq(underwater_rel))
            / total_mass;
        Ok(WaterSkipOutcome::Plunge {
            underwater_velocity: surface.velocity_m_s + underwater_rel,
            grazing_angle_rad,
            critical_angle_rad,
            drag_decel,
        })
    }
}

/// Physical and Poncelet/de Marre penetration specification for a solid structural target.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PenetrationTarget {
    /// Material / structure name (e.g., `"Seasoned White Oak"`).
    pub name: String,
    /// Structural plate / planking / masonry wall thickness along surface normal, m.
    pub thickness_m: f64,
    /// Target material bulk density, kg/m^3.
    pub density_kg_m3: f64,
    /// Poncelet static/cohesive resistance pressure `a`, Pa (`N/m^2`).
    pub poncelet_a_pa: f64,
    /// Poncelet inertial/hydrodynamic resistance coefficient `b`, kg/m^3.
    pub poncelet_b_kg_m3: f64,
    /// Critical obliquity angle measured from the surface normal, rad (`0.05 <= phi <= PI/2`).
    pub crit_obliquity_rad: f64,
    /// Surface normal restitution coefficient `e in [0, 1]` on ricochet.
    pub restitution: f64,
    /// Dimensionless rear-face splinter / spall intensity factor in `[0, 2]`.
    pub splinter_factor: f64,
    /// Optional SI de Marre metallic armor constant `K_si`.
    #[serde(default)]
    pub de_marre_k_si: Option<f64>,
}

impl PenetrationTarget {
    /// Parses a [`PenetrationTarget`] from RON text and validates all fields.
    pub fn from_ron(text: &str) -> Result<Self, BallisticsError> {
        parse_ron_validated(text, Self::validate)
    }

    /// Serializes this [`PenetrationTarget`] to pretty RON text.
    pub fn to_ron(&self) -> Result<String, BallisticsError> {
        to_ron_validated(self, Self::validate)
    }

    /// Validates all target parameters for finiteness and physical ranges.
    pub fn validate(&self) -> Result<(), BallisticsError> {
        if self.name.trim().is_empty() {
            return Err(BallisticsError::InvalidConfig("target `name` must not be empty".to_owned()));
        }
        require_positive("thickness_m", self.thickness_m)?;
        require_positive("density_kg_m3", self.density_kg_m3)?;
        require_positive("poncelet_a_pa", self.poncelet_a_pa)?;
        require_positive("poncelet_b_kg_m3", self.poncelet_b_kg_m3)?;
        require_range("crit_obliquity_rad", self.crit_obliquity_rad, 0.05, FRAC_PI_2)?;
        require_range("restitution", self.restitution, 0.0, 1.0)?;
        require_range("splinter_factor", self.splinter_factor, 0.0, 2.0)?;
        if let Some(k) = self.de_marre_k_si {
            require_positive("de_marre_k_si", k)?;
        }
        Ok(())
    }

    fn from_row(name: &str, thickness_m: f64, de_marre_k_si: Option<f64>, p: [f64; 6]) -> Self {
        Self {
            name: name.to_owned(),
            thickness_m,
            density_kg_m3: p[0],
            poncelet_a_pa: p[1],
            poncelet_b_kg_m3: p[2],
            crit_obliquity_rad: p[3].to_radians(),
            restitution: p[4],
            splinter_factor: p[5],
            de_marre_k_si,
        }
    }

    /// Seasoned white oak hull planking (`750 kg/m^3`), calibrated to Metz (1834) / Douglas (1820).
    pub fn white_oak(thickness_m: f64) -> Self {
        Self::from_row("Seasoned White Oak", thickness_m, None, [750.0, 4.5e7, 100.0, 70.0, 0.25, 0.45])
    }

    /// Seasoned Douglas fir / pine timber (`530 kg/m^3`) for decking, spars, and palisades.
    pub fn douglas_fir(thickness_m: f64) -> Self {
        Self::from_row("Douglas Fir", thickness_m, None, [530.0, 3.2e7, 75.0, 72.0, 0.22, 0.50])
    }

    /// Dressed limestone fortress masonry (`2300 kg/m^3`), calibrated to Metz (1834) siege tables.
    pub fn limestone(thickness_m: f64) -> Self {
        Self::from_row("Dressed Limestone Masonry", thickness_m, None, [2300.0, 8.5e7, 1850.0, 66.0, 0.28, 0.38])
    }

    /// Dense granite fortification scarp (`2650 kg/m^3`).
    pub fn granite(thickness_m: f64) -> Self {
        Self::from_row("Granite Masonry", thickness_m, None, [2650.0, 1.6e8, 2400.0, 62.0, 0.32, 0.35])
    }

    /// Homogeneous mild steel / wrought-iron armor plate (`7850 kg/m^3`, SI de Marre `K = 5.0e4`).
    pub fn mild_steel(thickness_m: f64) -> Self {
        Self::from_row("Mild Steel Plate", thickness_m, Some(5.0e4), [7850.0, 6.5e8, 7850.0, 60.0, 0.35, 0.15])
    }
}

/// Outcome of a projectile striking a solid target surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PenetrationOutcome {
    /// Glancing oblique strike (`obliquity > effective_crit_obliquity`) deflects off the surface.
    Ricochet { exit_velocity: DVec3, obliquity_rad: f64, surface_gouge_energy_j: f64 },
    /// Projectile bites into the material and comes to rest inside without punching through.
    Embedded { depth_m: f64, normal_depth_m: f64, obliquity_rad: f64, energy_absorbed_j: f64 },
    /// Projectile punches completely through the target thickness with residual velocity and spall/splinters.
    Perforated {
        residual_velocity: DVec3,
        exit_energy_j: f64,
        obliquity_rad: f64,
        splinter_cone_half_angle_rad: f64,
        splinter_mass_kg: f64,
    },
}

#[inline]
fn poncelet_depth_unchecked(spec: &ProjectileSpec, target: &PenetrationTarget, vn: f64) -> f64 {
    let (a, b) = (target.poncelet_a_pa, target.poncelet_b_kg_m3);
    let prefix = spec.mass_kg / (2.0 * spec.reference_area_m2 * b);
    let ratio = (b / a) * vn * vn;
    if ratio.is_finite() { prefix * libm::log1p(ratio) } else { prefix * (2.0 * libm::log(vn) + libm::log(b / a)) }
}

/// Exact analytical Poncelet penetration depth in a semi-infinite target:
/// `P = (m / (2 * A * b)) * ln(1 + b * v_n^2 / a)`.
pub fn poncelet_penetration_depth_m(
    spec: &ProjectileSpec,
    target: &PenetrationTarget,
    normal_speed_m_s: f64,
) -> Result<f64, BallisticsError> {
    spec.validate()?;
    target.validate()?;
    require_non_negative("normal_speed_m_s", normal_speed_m_s)?;
    Ok(poncelet_depth_unchecked(spec, target, normal_speed_m_s))
}

/// Classical de Marre metallic armor perforation thickness limit (SI units):
/// `T = (v_n * m^0.5 / (K_si * d^0.75))^(1 / 0.7)`.
pub fn de_marre_penetration_depth_m(
    spec: &ProjectileSpec,
    normal_speed_m_s: f64,
    de_marre_k_si: f64,
) -> Result<f64, BallisticsError> {
    spec.validate()?;
    require_non_negative("normal_speed_m_s", normal_speed_m_s)?;
    require_positive("de_marre_k_si", de_marre_k_si)?;
    if normal_speed_m_s == 0.0 {
        return Ok(0.0);
    }
    let rhs = (normal_speed_m_s * libm::sqrt(spec.mass_kg)) / (de_marre_k_si * libm::pow(spec.diameter_m, 0.75));
    Ok(libm::pow(rhs, 1.0 / 0.7))
}

/// Evaluates solid oblique ricochet vs. Poncelet terminal penetration (embed or perforate)
/// for `spec` striking `target` with outward surface normal `surface_normal`.
pub fn evaluate_penetration(
    spec: &ProjectileSpec,
    impact_velocity: DVec3,
    surface_normal: DVec3,
    target: &PenetrationTarget,
) -> Result<PenetrationOutcome, BallisticsError> {
    spec.validate()?;
    target.validate()?;
    require_finite_vec3("impact_velocity", impact_velocity)?;
    let normal = require_unit_normal("surface_normal", surface_normal)?;
    let (speed_in, vn_signed) = require_approach(impact_velocity, normal, "target surface")?;

    let vn = -vn_signed;
    let cos_obliq = clamp(vn / speed_in, 0.0, 1.0);
    let obliquity_rad = libm::acos(cos_obliq);
    let crit_obliq = 0.5 * (target.crit_obliquity_rad + (FRAC_PI_2 - spec.ricochet_crit_angle_rad));
    let v_tangent = impact_velocity - normal * vn_signed;
    let e_in = 0.5 * spec.mass_kg * vec_len_sq(impact_velocity);

    if obliquity_rad > crit_obliq {
        let graze = clamp((obliquity_rad - crit_obliq) / (FRAC_PI_2 - crit_obliq).max(1e-6), 0.0, 1.0);
        let exit_velocity = v_tangent * (1.0 - 0.25 * (1.0 - graze))
            + normal * (libm::sqrt(spec.restitution * target.restitution) * vn);
        let e_out = 0.5 * spec.mass_kg * vec_len_sq(exit_velocity);
        return Ok(PenetrationOutcome::Ricochet {
            exit_velocity,
            obliquity_rad,
            surface_gouge_energy_j: (e_in - e_out).max(0.0),
        });
    }

    let (a, b) = (target.poncelet_a_pa, target.poncelet_b_kg_m3);
    let prefix = spec.mass_kg / (2.0 * spec.reference_area_m2 * b);
    let normal_depth_m = poncelet_depth_unchecked(spec, target, vn);

    if normal_depth_m <= target.thickness_m {
        Ok(PenetrationOutcome::Embedded {
            depth_m: normal_depth_m / cos_obliq.max(1e-6),
            normal_depth_m,
            obliquity_rad,
            energy_absorbed_j: e_in,
        })
    } else {
        let em1 = libm::expm1(-(target.thickness_m / prefix));
        let decay = (1.0 + em1).max(0.0);
        let vn_sq = vn * vn;
        let vn_res = if vn_sq.is_finite() {
            libm::sqrt((vn_sq * decay + (a / b) * em1).max(0.0))
        } else {
            vn * libm::sqrt(decay)
        };
        let residual_velocity = v_tangent * clamp(vn_res / vn, 0.0, 1.0) - normal * vn_res;
        let v_frac = clamp(vec_len(residual_velocity) / speed_in, 0.0, 1.0);
        let plug_mass = target.density_kg_m3 * spec.reference_area_m2 * (target.thickness_m / cos_obliq.max(0.15));
        Ok(PenetrationOutcome::Perforated {
            residual_velocity,
            exit_energy_j: 0.5 * spec.mass_kg * vec_len_sq(residual_velocity),
            obliquity_rad,
            splinter_cone_half_angle_rad: clamp(
                0.22 + 0.45 * target.splinter_factor * (1.0 - 0.5 * v_frac),
                0.15,
                0.85,
            ),
            splinter_mass_kg: plug_mass * (1.0 + target.splinter_factor * (1.0 + v_frac * v_frac)),
        })
    }
}
