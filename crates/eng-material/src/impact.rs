use crate::MaterialError;
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Contact geometry of the striking body, which governs stress concentration and cut vs. crush behavior.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ContactShape {
    /// Sharp blade / axe / hatchet / chisel / prow edge.
    /// Small `edge_radius_m` concentrates force into a narrow line, enabling wood notching and metal gouging.
    SharpEdge {
        /// Cutting edge contact length, metres (e.g. `0.09 m` for a hand hatchet, `0.13 m` for a felling axe).
        blade_length_m: f64,
        /// Half-angle of the wedge cross-section, radians (e.g. `0.22 rad` ~ 12.5 deg for a hatchet).
        wedge_half_angle_rad: f64,
        /// Tip rounding radius, metres (e.g. `0.0005 m` sharp, `0.003 m` dull).
        edge_radius_m: f64,
    },
    /// Spherical or rounded striker (cannonball, hammer peen, rock, pommel, fist).
    BluntSphere {
        /// Effective contact radius, metres.
        radius_m: f64,
    },
    /// Broad flat impact (crate face, timber ram, heavy boulder face, broad slam).
    FlatFace {
        /// Nominal contact area, m^2.
        area_m2: f64,
    },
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
            Self::BluntSphere { radius_m } => {
                if !radius_m.is_finite() || radius_m <= 0.0 {
                    return Err(MaterialError::InvalidImpact("radius_m must be > 0"));
                }
            }
            Self::FlatFace { area_m2 } => {
                if !area_m2.is_finite() || area_m2 <= 0.0 {
                    return Err(MaterialError::InvalidImpact("area_m2 must be > 0"));
                }
            }
        }
        Ok(())
    }

    /// Initial nominal contact footprint area at first touch, m^2.
    pub fn initial_contact_area_m2(&self) -> f64 {
        match *self {
            Self::SharpEdge { blade_length_m, edge_radius_m, .. } => blade_length_m * (2.0 * edge_radius_m),
            Self::BluntSphere { radius_m } => {
                // Small initial Hertzian patch (~10% of radius) used for yield onset screening.
                let r_patch = 0.1 * radius_m;
                std::f64::consts::PI * r_patch * r_patch
            }
            Self::FlatFace { area_m2 } => area_m2,
        }
    }
}

/// Physical description of a collision or strike (derived from real mass, velocity, direction, and contact shape).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Impact {
    /// World or local impact point, metres.
    pub contact_point: DVec3,
    /// Outward unit surface normal of the struck object at `contact_point`.
    pub surface_normal: DVec3,
    /// Unit direction of striker motion into the target (should oppose `surface_normal`).
    pub strike_direction: DVec3,
    /// Effective mass behind the strike, kg (e.g. `0.85 kg` hatchet head + hand coupling, `11 kg` 24-lb shot).
    pub striker_mass_kg: f64,
    /// Relative closing speed along `strike_direction`, m/s.
    pub relative_speed_m_s: f64,
    /// Contact shape of the striker.
    pub shape: ContactShape,
}

impl Impact {
    pub fn validate(&self) -> Result<(), MaterialError> {
        if !self.contact_point.is_finite() || !self.surface_normal.is_finite() || !self.strike_direction.is_finite() {
            return Err(MaterialError::InvalidImpact("impact vectors must be finite"));
        }
        if self.surface_normal.length_squared() < 0.25 || self.strike_direction.length_squared() < 0.25 {
            return Err(MaterialError::InvalidImpact("normal and direction must be non-zero"));
        }
        if !self.striker_mass_kg.is_finite() || self.striker_mass_kg <= 0.0 {
            return Err(MaterialError::InvalidImpact("striker_mass_kg must be > 0"));
        }
        if !self.relative_speed_m_s.is_finite() || self.relative_speed_m_s < 0.0 {
            return Err(MaterialError::InvalidImpact("relative_speed_m_s must be >= 0"));
        }
        self.shape.validate()
    }

    /// Normal closing speed into the surface, m/s (`0.0` for glancing/separating hits).
    pub fn normal_speed_m_s(&self) -> f64 {
        let n = self.surface_normal.normalize_or(DVec3::Y);
        let d = self.strike_direction.normalize_or(-n);
        let cos_inc = (-d.dot(n)).clamp(0.0, 1.0);
        self.relative_speed_m_s * cos_inc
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
