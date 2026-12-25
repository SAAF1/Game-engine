use crate::MaterialError;
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

fn safe_unit(v: DVec3, fallback: DVec3) -> DVec3 {
    let max_c = libm::fabs(v.x).max(libm::fabs(v.y)).max(libm::fabs(v.z));
    if !max_c.is_finite() || max_c == 0.0 {
        return fallback;
    }
    let scaled = v / max_c;
    scaled.normalize_or(fallback)
}

/// Contact geometry of the striking body, governing stress concentration and cut vs. crush behavior.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ContactShape {
    /// Sharp blade / axe / hatchet / chisel edge.
    SharpEdge { blade_length_m: f64, wedge_half_angle_rad: f64, edge_radius_m: f64 },
    /// Spherical or rounded striker (cannonball, hammer peen, rock, fist).
    BluntSphere { radius_m: f64 },
    /// Broad flat impact (crate face, timber ram, boulder face, bootsole).
    FlatFace { area_m2: f64 },
}

impl ContactShape {
    pub fn validate(&self) -> Result<(), MaterialError> {
        match *self {
            Self::SharpEdge { blade_length_m, wedge_half_angle_rad, edge_radius_m } => {
                if !blade_length_m.is_finite() || blade_length_m <= 0.0 {
                    return Err(MaterialError::InvalidImpact("blade_length_m must be > 0"));
                }
                if !wedge_half_angle_rad.is_finite() || !(0.02..1.4).contains(&wedge_half_angle_rad) {
                    return Err(MaterialError::InvalidImpact("wedge_half_angle_rad must be in [0.02, 1.4)"));
                }
                if !edge_radius_m.is_finite() || edge_radius_m <= 0.0 {
                    return Err(MaterialError::InvalidImpact("edge_radius_m must be > 0"));
                }
            }
            Self::BluntSphere { radius_m } if !radius_m.is_finite() || radius_m <= 0.0 => {
                return Err(MaterialError::InvalidImpact("radius_m must be > 0"));
            }
            Self::FlatFace { area_m2 } if !area_m2.is_finite() || area_m2 <= 0.0 => {
                return Err(MaterialError::InvalidImpact("area_m2 must be > 0"));
            }
            _ => {}
        }
        Ok(())
    }

    /// Initial nominal contact footprint area at first touch, m^2.
    pub fn initial_contact_area_m2(&self) -> f64 {
        match *self {
            Self::SharpEdge { blade_length_m, edge_radius_m, .. } => blade_length_m * 2.0 * edge_radius_m,
            Self::BluntSphere { radius_m } => PI * (0.1 * radius_m) * (0.1 * radius_m),
            Self::FlatFace { area_m2 } => area_m2,
        }
    }
}

/// Physical description of a collision or strike (mass, velocity, direction, and contact shape).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Impact {
    pub contact_point: DVec3,
    pub surface_normal: DVec3,
    pub strike_direction: DVec3,
    pub striker_mass_kg: f64,
    pub relative_speed_m_s: f64,
    pub shape: ContactShape,
}

impl Impact {
    pub fn validate(&self) -> Result<(), MaterialError> {
        if !self.contact_point.is_finite() || !self.surface_normal.is_finite() || !self.strike_direction.is_finite() {
            return Err(MaterialError::InvalidImpact("impact vectors must be finite"));
        }
        let n_len2 = self.surface_normal.length_squared();
        let d_len2 = self.strike_direction.length_squared();
        if !n_len2.is_finite() || n_len2 < 0.25 || !d_len2.is_finite() || d_len2 < 0.25 {
            return Err(MaterialError::InvalidImpact("normal and direction must be finite and non-zero"));
        }
        if !self.striker_mass_kg.is_finite() || self.striker_mass_kg <= 0.0 {
            return Err(MaterialError::InvalidImpact("striker_mass_kg must be > 0"));
        }
        if !self.relative_speed_m_s.is_finite() || self.relative_speed_m_s < 0.0 {
            return Err(MaterialError::InvalidImpact("relative_speed_m_s must be >= 0"));
        }
        if !(0.5 * self.striker_mass_kg * self.relative_speed_m_s * self.relative_speed_m_s).is_finite() {
            return Err(MaterialError::InvalidImpact("impact kinetic energy overflows f64"));
        }
        self.shape.validate()
    }

    /// Normal closing speed into the surface, m/s (`0.0` for glancing/separating hits).
    pub fn normal_speed_m_s(&self) -> f64 {
        let n = safe_unit(self.surface_normal, DVec3::Y);
        let d = safe_unit(self.strike_direction, -n);
        self.relative_speed_m_s * (-d.dot(n)).clamp(0.0, 1.0)
    }

    /// Normal kinetic energy delivered into the surface, Joules (`0.5 * m * v_n^2`).
    pub fn normal_kinetic_energy_j(&self) -> f64 {
        let vn = self.normal_speed_m_s();
        0.5 * self.striker_mass_kg * vn * vn
    }

    /// Normal linear momentum of the strike, N*s (`m * v_n`).
    pub fn normal_momentum_n_s(&self) -> f64 {
        self.striker_mass_kg * self.normal_speed_m_s()
    }
}
