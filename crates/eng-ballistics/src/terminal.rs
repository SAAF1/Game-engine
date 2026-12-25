//! Terminal ballistics: Birkhoff / Rosellini water-skip ricochet, solid oblique ricochet,
//! and Poncelet / de Marre penetration with residual velocity and splinter-cone modeling.

use std::f64::consts::FRAC_PI_2;

use eng_core::{GRAVITY, WATER_DENSITY};
use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::error::{
    BallisticsError, require_finite_vec3, require_non_negative, require_positive, require_range, require_unit_normal,
};
use crate::math::{clamp, vec_len, vec_len_sq};
use crate::projectile::ProjectileSpec;

/// Empirical Birkhoff / Hutchings / Rosellini sphere water-skip scaling constant, rad.
///
/// Classical Birkhoff (1944) yields `theta_crit ~ 18 deg / sqrt(rho_p / rho_w)` for non-spinning
/// smooth spheres; Hutchings (1976) and historical naval gunnery trials (Douglas 1820) observe
/// `7–10 deg` critical ricochet angles for high-speed cast-iron round shot (`rho_p / rho_w ~ 7.0`).
/// `K = 22 deg = 0.38397 rad` yields `8.30 deg` for cast iron, `6.61 deg` for lead, and `13.68 deg`
/// for granite stone.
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

    /// Constructs a [`WaterImpactSurface`] from a wave normal and surface orbital velocity
    /// (matching the fields of `eng_ocean::WaterSample`).
    pub fn from_wave_sample(normal: DVec3, velocity_m_s: DVec3) -> Self {
        Self { normal, velocity_m_s, water_density_kg_m3: WATER_DENSITY }
    }

    /// Validates surface parameters.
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
        /// World-space post-skip velocity vector, m/s.
        exit_velocity: DVec3,
        /// Grazing angle relative to the local wave tangent plane, rad.
        grazing_angle_rad: f64,
        /// Computed Birkhoff / Rosellini critical grazing angle for this impact, rad.
        critical_angle_rad: f64,
        /// Kinetic energy dissipated into hydrodynamic drag and wave splash, J.
        energy_loss_j: f64,
        /// Estimated mass of displaced spray plume thrown upward, kg.
        spray_mass_kg: f64,
    },
    /// Projectile breaches and plunges into the water column.
    Plunge {
        /// Initial underwater velocity immediately after entry added-mass impulse, m/s.
        underwater_velocity: DVec3,
        /// Grazing angle relative to the local wave tangent plane, rad.
        grazing_angle_rad: f64,
        /// Computed Birkhoff / Rosellini critical grazing angle for this impact, rad.
        critical_angle_rad: f64,
        /// Immediate hydrodynamic drag deceleration magnitude underwater, m/s^2.
        drag_decel: f64,
    },
}

/// Computes the Birkhoff / Rosellini critical water-skip grazing angle (rad) for `spec`
/// impacting water of density `water_density_kg_m3` at relative speed `relative_speed_m_s`.
///
/// Scales as `theta_crit = K * sqrt(rho_water / rho_proj) * sqrt(max(0, 1 - (v_min / v)^2))`
/// where `v_min` is the Rosellini / Clanet minimum skipping speed below which hydrodynamic lift
/// cannot overcome projectile weight.
pub fn critical_water_skip_angle_rad(spec: &ProjectileSpec, relative_speed_m_s: f64, water_density_kg_m3: f64) -> f64 {
    let density_ratio = water_density_kg_m3 / spec.density_kg_m3;
    let theta_inf = clamp(BIRKHOFF_CRITICAL_CONSTANT_RAD * libm::sqrt(density_ratio), 0.0, 0.55);

    // Minimum hydrodynamic lift speed (Rosellini et al. 2005 / Clanet et al. 2004):
    // lift force 0.5 * rho_w * A * C_L * v^2 must exceed weight m * g (with C_L ~ 0.65).
    const HYDRO_LIFT_COEFF: f64 = 0.65;
    let v_min_sq = (2.0 * spec.mass_kg * GRAVITY) / (water_density_kg_m3 * spec.reference_area_m2 * HYDRO_LIFT_COEFF);
    let v_sq = relative_speed_m_s * relative_speed_m_s;
    if v_sq <= v_min_sq {
        return 0.0;
    }
    theta_inf * libm::sqrt(1.0 - v_min_sq / v_sq)
}

/// Evaluates Birkhoff / Rosellini water-skip ricochet vs. plunge against a local wave surface.
///
/// `impact_velocity` is the projectile's world-space velocity (m/s) immediately prior to contact.
/// Returns an error if the projectile is not moving into the water surface (`v_rel dot normal >= 0`).
pub fn evaluate_water_skip(
    spec: &ProjectileSpec,
    impact_velocity: DVec3,
    surface: &WaterImpactSurface,
) -> Result<WaterSkipOutcome, BallisticsError> {
    spec.validate()?;
    require_finite_vec3("impact_velocity", impact_velocity)?;
    let normal = surface.validate()?;

    let v_rel = impact_velocity - surface.velocity_m_s;
    let speed_rel = vec_len(v_rel);
    if speed_rel <= 1e-12 {
        return Err(BallisticsError::InvalidConfig("relative water impact speed must be > 0".to_owned()));
    }

    let vn_signed = v_rel.dot(normal);
    if vn_signed >= 0.0 {
        return Err(BallisticsError::InvalidConfig(
            "projectile is not moving into the water surface (v_rel dot normal >= 0)".to_owned(),
        ));
    }

    let vn_in = -vn_signed;
    let sin_grazing = clamp(vn_in / speed_rel, 0.0, 1.0);
    let grazing_angle_rad = libm::asin(sin_grazing);
    let critical_angle_rad = critical_water_skip_angle_rad(spec, speed_rel, surface.water_density_kg_m3);

    if critical_angle_rad > 0.0 && grazing_angle_rad <= critical_angle_rad {
        // Grazing water ricochet!
        let u = clamp(grazing_angle_rad / critical_angle_rad, 0.0, 1.0);
        let v_tangent = v_rel - normal * vn_signed;

        // Tangential hydrodynamic drag loss increases quadratically as theta -> theta_crit.
        // At u = 0.60 (~5 deg for iron shot), eta_t ~ 0.86 (> 85% speed retained).
        let eta_t = 1.0 - 0.38 * u * u;
        // Normal hydrodynamic rebound impulse redirects projectile cleanly upward.
        let e_n = 0.85 * (1.0 - 0.35 * u * u);
        let exit_rel = v_tangent * eta_t + normal * (e_n * vn_in);
        let exit_velocity = surface.velocity_m_s + exit_rel;

        let e_in = 0.5 * spec.mass_kg * vec_len_sq(v_rel);
        let e_out = 0.5 * spec.mass_kg * vec_len_sq(exit_rel);
        let energy_loss_j = (e_in - e_out).max(0.0);

        // Displaced trough spray mass scales monotonically with spherical-cap immersion depth
        // (~d * u) and contact chord (~sqrt(d * h) ~ d * sqrt(u)), giving ~u^1.5 scaling:
        // ~1.2 kg for a 1 deg skim up to ~26 kg for a near-critical 8 deg 24-pdr splash.
        let spray_mass_kg =
            surface.water_density_kg_m3 * spec.reference_area_m2 * spec.diameter_m * (12.0 * u * libm::sqrt(u));

        Ok(WaterSkipOutcome::Ricochet {
            exit_velocity,
            grazing_angle_rad,
            critical_angle_rad,
            energy_loss_j,
            spray_mass_kg,
        })
    } else {
        // Plunge into water column: momentum conservation with sphere added water mass
        // m_added = 0.5 * rho_w * V_proj = 0.5 * (rho_w / rho_p) * m_proj.
        let added_mass_kg = 0.5 * (surface.water_density_kg_m3 / spec.density_kg_m3) * spec.mass_kg;
        let total_effective_mass = spec.mass_kg + added_mass_kg;
        let underwater_rel = v_rel * (spec.mass_kg / total_effective_mass);
        let underwater_velocity = surface.velocity_m_s + underwater_rel;

        let uw_speed_sq = vec_len_sq(underwater_rel);
        let cd_water = spec.base_cd.max(0.30);
        let drag_force = 0.5 * surface.water_density_kg_m3 * spec.reference_area_m2 * cd_water * uw_speed_sq;
        let drag_decel = drag_force / total_effective_mass;

        Ok(WaterSkipOutcome::Plunge { underwater_velocity, grazing_angle_rad, critical_angle_rad, drag_decel })
    }
}

/// Physical and Poncelet/de Marre penetration specification for a solid structural target.
///
/// Designed to accept parameters directly from `eng-material` (timber planking, stone masonry,
/// wrought iron / mild steel plate) or standalone RON files.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PenetrationTarget {
    /// Material / structure name (e.g., `"Seasoned White Oak Hull Planking"`).
    pub name: String,
    /// Structural plate / planking / masonry wall thickness along surface normal, m.
    pub thickness_m: f64,
    /// Target material bulk density, kg/m^3.
    pub density_kg_m3: f64,
    /// Poncelet static/cohesive resistance pressure `a`, Pa (`N/m^2`).
    pub poncelet_a_pa: f64,
    /// Poncelet inertial/hydrodynamic resistance coefficient `b`, kg/m^3.
    pub poncelet_b_kg_m3: f64,
    /// Critical obliquity angle measured from the surface normal, rad (`0 < phi < PI/2`).
    /// Oblique impacts steeper than this threshold (`obliquity > crit_obliquity_rad`) ricochet.
    pub crit_obliquity_rad: f64,
    /// Surface normal restitution coefficient `e in [0, 1]` on ricochet.
    pub restitution: f64,
    /// Dimensionless rear-face splinter / spall intensity factor in `[0, 2]`.
    pub splinter_factor: f64,
    /// Optional SI de Marre metallic armor constant `K_si` (in `v_bl = K_si * d^0.75 * T^0.7 / m^0.5`).
    #[serde(default)]
    pub de_marre_k_si: Option<f64>,
}

impl PenetrationTarget {
    /// Parses a [`PenetrationTarget`] from RON text and validates all fields.
    pub fn from_ron(text: &str) -> Result<Self, BallisticsError> {
        let target: Self = ron::from_str(text).map_err(|e| BallisticsError::RonParse(e.to_string()))?;
        target.validate()?;
        Ok(target)
    }

    /// Serializes this [`PenetrationTarget`] to pretty RON text.
    pub fn to_ron(&self) -> Result<String, BallisticsError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| BallisticsError::RonParse(e.to_string()))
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

    // -------------------------------------------------------------------------
    // Historical & engineering material presets
    // -------------------------------------------------------------------------

    /// Seasoned white oak hull planking (`750 kg/m^3`), calibrated to USDA Wood Handbook
    /// crushing strength (`a = 45 MPa`) and Metz (1834) / Douglas (1820) 18th-century naval
    /// ordnance tables: a 24-lb iron shot penetrates `~1.04 m` at 400 m/s (point-blank),
    /// `~0.57 m` at 500 m range (`~286 m/s`), and `~0.33 m` at 915 m (`~215 m/s`).
    pub fn white_oak(thickness_m: f64) -> Self {
        Self {
            name: "Seasoned White Oak".to_owned(),
            thickness_m,
            density_kg_m3: 750.0,
            poncelet_a_pa: 4.5e7,
            poncelet_b_kg_m3: 100.0,
            crit_obliquity_rad: 70.0_f64.to_radians(),
            restitution: 0.25,
            splinter_factor: 0.45,
            de_marre_k_si: None,
        }
    }

    /// Seasoned Douglas fir / pine timber (`530 kg/m^3`) for decking, spars, and palisades.
    pub fn douglas_fir(thickness_m: f64) -> Self {
        Self {
            name: "Douglas Fir".to_owned(),
            thickness_m,
            density_kg_m3: 530.0,
            poncelet_a_pa: 3.2e7,
            poncelet_b_kg_m3: 75.0,
            crit_obliquity_rad: 72.0_f64.to_radians(),
            restitution: 0.22,
            splinter_factor: 0.50,
            de_marre_k_si: None,
        }
    }

    /// Dressed limestone fortress masonry (`2300 kg/m^3`), calibrated to Metz (1834) siege tables.
    pub fn limestone(thickness_m: f64) -> Self {
        Self {
            name: "Dressed Limestone Masonry".to_owned(),
            thickness_m,
            density_kg_m3: 2300.0,
            poncelet_a_pa: 8.5e7,
            poncelet_b_kg_m3: 1850.0,
            crit_obliquity_rad: 66.0_f64.to_radians(),
            restitution: 0.28,
            splinter_factor: 0.38,
            de_marre_k_si: None,
        }
    }

    /// Dense granite fortification scarp (`2650 kg/m^3`).
    pub fn granite(thickness_m: f64) -> Self {
        Self {
            name: "Granite Masonry".to_owned(),
            thickness_m,
            density_kg_m3: 2650.0,
            poncelet_a_pa: 1.6e8,
            poncelet_b_kg_m3: 2400.0,
            crit_obliquity_rad: 62.0_f64.to_radians(),
            restitution: 0.32,
            splinter_factor: 0.35,
            de_marre_k_si: None,
        }
    }

    /// Homogeneous mild steel / wrought-iron armor plate (`7850 kg/m^3`), with SI de Marre
    /// constant `K_si = 5.0e4` (matching Shoeburyness wrought-iron trials: ~45–47 mm for 24-pdr at 400 m/s).
    pub fn mild_steel(thickness_m: f64) -> Self {
        Self {
            name: "Mild Steel Plate".to_owned(),
            thickness_m,
            density_kg_m3: 7850.0,
            poncelet_a_pa: 6.5e8,
            poncelet_b_kg_m3: 7850.0,
            crit_obliquity_rad: 60.0_f64.to_radians(),
            restitution: 0.35,
            splinter_factor: 0.15,
            de_marre_k_si: Some(5.0e4),
        }
    }
}

/// Outcome of a projectile striking a solid target surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PenetrationOutcome {
    /// Glancing oblique strike (`obliquity > effective_crit_obliquity`) deflects off the surface.
    Ricochet {
        /// World-space post-ricochet velocity vector, m/s.
        exit_velocity: DVec3,
        /// Impact obliquity measured from the surface normal, rad.
        obliquity_rad: f64,
        /// Kinetic energy lost to surface gouging and plastic deformation, J.
        surface_gouge_energy_j: f64,
    },
    /// Projectile bites into the material and comes to rest inside without punching through.
    Embedded {
        /// Total penetration depth along the projectile's bore channel, m.
        depth_m: f64,
        /// Perpendicular penetration depth measured along the inward surface normal, m.
        normal_depth_m: f64,
        /// Impact obliquity measured from the surface normal, rad.
        obliquity_rad: f64,
        /// Total kinetic energy absorbed by the target, J.
        energy_absorbed_j: f64,
    },
    /// Projectile punches completely through the target thickness with residual velocity and spall/splinters.
    Perforated {
        /// World-space residual velocity emerging from the rear face, m/s.
        residual_velocity: DVec3,
        /// Residual translational kinetic energy of the projectile, J.
        exit_energy_j: f64,
        /// Impact obliquity measured from the surface normal, rad.
        obliquity_rad: f64,
        /// Half-angle of the rear-face splinter / spall cone, rad.
        splinter_cone_half_angle_rad: f64,
        /// Estimated total mass of ejected rear-face splinters / spall fragments, kg.
        splinter_mass_kg: f64,
    },
}

/// Exact analytical Poncelet penetration depth in a semi-infinite target:
///
/// `P = (m / (2 * A * b)) * ln(1 + b * v_n^2 / a)`
///
/// Reference: J.-V. Poncelet (1829); Carlucci & Jacobson, *Ballistics*, Ch. 16.
pub fn poncelet_penetration_depth_m(
    spec: &ProjectileSpec,
    target: &PenetrationTarget,
    normal_speed_m_s: f64,
) -> Result<f64, BallisticsError> {
    spec.validate()?;
    target.validate()?;
    require_non_negative("normal_speed_m_s", normal_speed_m_s)?;

    let a = target.poncelet_a_pa;
    let b = target.poncelet_b_kg_m3;
    let prefix = spec.mass_kg / (2.0 * spec.reference_area_m2 * b);
    let arg = 1.0 + (b * normal_speed_m_s * normal_speed_m_s) / a;
    Ok(prefix * libm::log(arg))
}

/// Classical de Marre metallic armor perforation thickness limit (SI units):
///
/// `T = (v_n * m^0.5 / (K_si * d^0.75))^(1 / 0.7)`
///
/// Reference: J. de Marre (1886), *Mémorial de l'Artillerie de la Marine*.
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
///
/// - `impact_velocity` is the projectile velocity immediately before impact (m/s).
/// - `surface_normal` points *outward* from the target toward the incoming projectile.
/// - Returns an error if the projectile is not moving into the surface (`v dot n >= 0`).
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

    let speed_in = vec_len(impact_velocity);
    if speed_in <= 1e-12 {
        return Err(BallisticsError::InvalidConfig("impact speed must be > 0".to_owned()));
    }

    let vn_signed = impact_velocity.dot(normal);
    if vn_signed >= 0.0 {
        return Err(BallisticsError::InvalidConfig(
            "projectile is not moving into the target surface (v dot normal >= 0)".to_owned(),
        ));
    }

    let vn = -vn_signed;
    let cos_obliquity = clamp(vn / speed_in, 0.0, 1.0);
    let obliquity_rad = libm::acos(cos_obliquity);

    // Combine target critical obliquity with projectile nose-shape ricochet tendency.
    let proj_crit_obliquity = FRAC_PI_2 - spec.ricochet_crit_angle_rad;
    let effective_crit_obliquity = 0.5 * (target.crit_obliquity_rad + proj_crit_obliquity);

    let v_tangent = impact_velocity - normal * vn_signed;
    let e_in = 0.5 * spec.mass_kg * speed_in * speed_in;

    // 1. Shallow oblique ricochet check (`obliquity > effective_crit_obliquity`).
    if obliquity_rad > effective_crit_obliquity {
        let span = (FRAC_PI_2 - effective_crit_obliquity).max(1e-6);
        let graze_frac = clamp((obliquity_rad - effective_crit_obliquity) / span, 0.0, 1.0);
        // Barely-ricocheting strikes gouge deeply (~25% tangential speed loss); ultra-shallow
        // grazes lose very little tangential speed.
        let gouge_loss = 0.25 * (1.0 - graze_frac);
        let eff_restitution = libm::sqrt(spec.restitution * target.restitution);
        let exit_velocity = v_tangent * (1.0 - gouge_loss) + normal * (eff_restitution * vn);
        let e_out = 0.5 * spec.mass_kg * vec_len_sq(exit_velocity);
        return Ok(PenetrationOutcome::Ricochet {
            exit_velocity,
            obliquity_rad,
            surface_gouge_energy_j: (e_in - e_out).max(0.0),
        });
    }

    // 2. Poncelet normal penetration depth: P = (m / (2 * A * b)) * ln(1 + b * v_n^2 / a).
    let a = target.poncelet_a_pa;
    let b = target.poncelet_b_kg_m3;
    let prefix = spec.mass_kg / (2.0 * spec.reference_area_m2 * b);
    let normal_penetration_m = prefix * libm::log(1.0 + (b * vn * vn) / a);

    if normal_penetration_m <= target.thickness_m {
        // Projectile embeds inside the target.
        let slant_depth_m = normal_penetration_m / cos_obliquity.max(1e-6);
        Ok(PenetrationOutcome::Embedded {
            depth_m: slant_depth_m,
            normal_depth_m: normal_penetration_m,
            obliquity_rad,
            energy_absorbed_j: e_in,
        })
    } else {
        // Projectile perforates completely through thickness T: exact Poncelet residual normal speed.
        let decay = libm::exp(-(target.thickness_m / prefix));
        let vn_res_sq = (((a + b * vn * vn) * decay - a) / b).max(0.0);
        let vn_res = libm::sqrt(vn_res_sq);

        // Channel friction damps tangential velocity in proportion to normal velocity retention.
        let speed_ratio = clamp(vn_res / vn, 0.0, 1.0);
        let residual_velocity = v_tangent * speed_ratio - normal * vn_res;
        let exit_energy_j = 0.5 * spec.mass_kg * vec_len_sq(residual_velocity);

        let residual_speed = vec_len(residual_velocity);
        let v_frac = clamp(residual_speed / speed_in, 0.0, 1.0);

        // Rear-face splinter / spall cone geometry & mass.
        let slant_thickness = target.thickness_m / cos_obliquity.max(0.15);
        let plug_mass_kg = target.density_kg_m3 * spec.reference_area_m2 * slant_thickness;
        let energy_ratio = clamp(exit_energy_j / e_in.max(1e-12), 0.0, 1.0);
        let splinter_mass_kg = plug_mass_kg * (1.0 + target.splinter_factor * (1.0 + energy_ratio));
        let splinter_cone_half_angle_rad =
            clamp(0.22 + 0.45 * target.splinter_factor * (1.0 - 0.5 * v_frac), 0.15, 0.85);

        Ok(PenetrationOutcome::Perforated {
            residual_velocity,
            exit_energy_j,
            obliquity_rad,
            splinter_cone_half_angle_rad,
            splinter_mass_kg,
        })
    }
}
