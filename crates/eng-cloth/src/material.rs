use crate::ClothError;
use serde::{Deserialize, Serialize};

fn check_positive(field: &'static str, value: f64) -> Result<(), ClothError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(ClothError::InvalidMaterial { field, reason: "must be finite and > 0" });
    }
    Ok(())
}

fn check_non_negative(field: &'static str, value: f64) -> Result<(), ClothError> {
    if !value.is_finite() || value < 0.0 {
        return Err(ClothError::InvalidMaterial { field, reason: "must be finite and >= 0" });
    }
    Ok(())
}

/// Physical parameters for a woven cloth, sail, flag, tarp, or cape.
///
/// All values are SI units and serializable to/from RON text files.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClothMaterial {
    /// Dry mass per unit area, kg/m^2 (e.g. 0.55 for linen sail canvas, 0.40 for wool cape).
    pub areal_density_kg_m2: f64,
    /// Membrane stretch stiffness `E * thickness`, N/m. Higher values resist stretching.
    pub stretch_stiffness_n_m: f64,
    /// Diagonal in-plane shear stiffness, N/m.
    pub shear_stiffness_n_m: f64,
    /// Dihedral bending compliance, rad^2 / (N * m). Lower values make stiffer fabric.
    pub bend_compliance: f64,
    /// Normal aerodynamic drag coefficient `C_d` (flat plate normal to flow is ~1.28).
    pub drag_coeff: f64,
    /// Thin-airfoil aerodynamic lift slope factor (flat plate peaks near C_l ~ 0.8-1.0).
    pub lift_coeff: f64,
    /// Viscous velocity damping rate, 1/s.
    pub damping: f64,
    /// Half-thickness used to keep cloth clear of colliders, metres.
    pub thickness_m: f64,
    /// Water absorbed at wetness = 1.0 as a fraction of dry mass (e.g. 0.70 for untreated canvas).
    pub max_water_absorption: f64,
    /// Extra damping multiplier at wetness = 1.0 (wet cloth flutters less).
    pub wet_damping_scale: f64,
    /// Optional ultimate tensile strength per metre of edge width, N/m. `None` disables tearing.
    pub breaking_strength_n_m: Option<f64>,
}

impl ClothMaterial {
    /// Heavy woven linen/hemp sail canvas (~550 g/m^2).
    pub fn sail_canvas() -> Self {
        Self {
            areal_density_kg_m2: 0.55,
            stretch_stiffness_n_m: 120_000.0,
            shear_stiffness_n_m: 25_000.0,
            bend_compliance: 1.5e-2,
            drag_coeff: 1.28,
            lift_coeff: 0.90,
            damping: 0.35,
            thickness_m: 0.008,
            max_water_absorption: 0.70,
            wet_damping_scale: 1.6,
            breaking_strength_n_m: Some(18_000.0),
        }
    }

    /// Medium wool cloak / cape / land awning (~400 g/m^2).
    pub fn wool_cape() -> Self {
        Self {
            areal_density_kg_m2: 0.40,
            stretch_stiffness_n_m: 25_000.0,
            shear_stiffness_n_m: 6_000.0,
            // Flexural rigidity B ~ 0.012 N*m so wool drapes naturally over spheres, shoulders, and spars.
            bend_compliance: 40.0,
            drag_coeff: 1.20,
            lift_coeff: 0.65,
            damping: 0.55,
            thickness_m: 0.006,
            max_water_absorption: 0.85,
            wet_damping_scale: 1.8,
            breaking_strength_n_m: Some(4_500.0),
        }
    }

    /// Lightweight silk flag / pennant (~80 g/m^2).
    pub fn silk_banner() -> Self {
        Self {
            areal_density_kg_m2: 0.08,
            stretch_stiffness_n_m: 18_000.0,
            shear_stiffness_n_m: 4_000.0,
            // Low flexural rigidity for fluid rippling silk flags and pennants.
            bend_compliance: 250.0,
            drag_coeff: 1.15,
            lift_coeff: 0.75,
            damping: 0.25,
            thickness_m: 0.003,
            max_water_absorption: 0.35,
            wet_damping_scale: 1.4,
            breaking_strength_n_m: Some(2_200.0),
        }
    }

    /// Loads and validates a material from RON text.
    pub fn from_ron(text: &str) -> Result<Self, ClothError> {
        let material: Self = ron::from_str(text)?;
        material.validate()?;
        Ok(material)
    }

    /// Checks every physical parameter is finite and in range.
    pub fn validate(&self) -> Result<(), ClothError> {
        check_positive("areal_density_kg_m2", self.areal_density_kg_m2)?;
        check_positive("stretch_stiffness_n_m", self.stretch_stiffness_n_m)?;
        check_positive("shear_stiffness_n_m", self.shear_stiffness_n_m)?;
        check_non_negative("bend_compliance", self.bend_compliance)?;
        check_non_negative("drag_coeff", self.drag_coeff)?;
        check_non_negative("lift_coeff", self.lift_coeff)?;
        check_non_negative("damping", self.damping)?;
        check_non_negative("thickness_m", self.thickness_m)?;
        check_non_negative("max_water_absorption", self.max_water_absorption)?;
        check_positive("wet_damping_scale", self.wet_damping_scale)?;
        if let Some(limit) = self.breaking_strength_n_m {
            check_positive("breaking_strength_n_m", limit)?;
        }
        Ok(())
    }

    /// Effective areal mass density at wetness in `[0, 1]`, kg/m^2.
    pub fn effective_density(&self, wetness: f64) -> f64 {
        let w = wetness.clamp(0.0, 1.0);
        self.areal_density_kg_m2 * (1.0 + w * self.max_water_absorption)
    }

    /// Effective velocity damping rate at wetness in `[0, 1]`, 1/s.
    pub fn effective_damping(&self, wetness: f64) -> f64 {
        let w = wetness.clamp(0.0, 1.0);
        self.damping * (1.0 + w * (self.wet_damping_scale - 1.0))
    }
}

/// Physical parameters for a 1D rope, cable, stay, sheet, halyard, or tether.
///
/// Axial elasticity uses true axial rigidity `EA = youngs_modulus_pa * area_m2` (in Newtons),
/// so a uniform rope under tension `F` obeys Hooke's law `dL = F * L / EA`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RopeMaterial {
    /// Dry mass per unit length, kg/m (e.g. 0.38 kg/m for 24 mm three-strand hemp rope).
    pub linear_density_kg_m: f64,
    /// Outer diameter, metres (used for collision thickness and wind drag area).
    pub diameter_m: f64,
    /// Axial rigidity `E * A`, Newtons (Young's modulus * cross-sectional area).
    pub axial_rigidity_n: f64,
    /// Bending compliance for triple-node curvature resistance, m^2 / N.
    pub bend_compliance: f64,
    /// Cross-flow cylindrical aerodynamic drag coefficient (~1.1-1.2 for a circular rope).
    pub drag_coeff: f64,
    /// Viscous velocity damping rate, 1/s.
    pub damping: f64,
    /// Water absorbed at wetness = 1.0 as a fraction of dry mass.
    pub max_water_absorption: f64,
    /// Optional breaking tension in Newtons. `None` disables snapping.
    pub breaking_load_n: Option<f64>,
}

impl RopeMaterial {
    /// Traditional 24 mm three-strand hemp / manila rope.
    ///
    /// Reference: nominal diameter 24 mm, linear density ~0.38 kg/m, axial modulus E ~ 1.5 GPa,
    /// effective fiber area ~3.1e-4 m^2 -> EA ~ 4.6e5 N, breaking load ~36 kN.
    pub fn hemp_rope() -> Self {
        Self {
            linear_density_kg_m: 0.38,
            diameter_m: 0.024,
            axial_rigidity_n: 460_000.0,
            bend_compliance: 2.5e-2,
            drag_coeff: 1.15,
            damping: 0.45,
            max_water_absorption: 0.65,
            breaking_load_n: Some(36_000.0),
        }
    }

    /// 12 mm braided steel wire rope / standing rigging / winch cable.
    pub fn steel_cable() -> Self {
        Self {
            linear_density_kg_m: 0.58,
            diameter_m: 0.012,
            axial_rigidity_n: 8_500_000.0,
            bend_compliance: 4.0e-3,
            drag_coeff: 1.10,
            damping: 0.30,
            max_water_absorption: 0.02,
            breaking_load_n: Some(85_000.0),
        }
    }

    /// Loads and validates a rope material from RON text.
    pub fn from_ron(text: &str) -> Result<Self, ClothError> {
        let material: Self = ron::from_str(text)?;
        material.validate()?;
        Ok(material)
    }

    /// Checks every physical parameter is finite and in range.
    pub fn validate(&self) -> Result<(), ClothError> {
        check_positive("linear_density_kg_m", self.linear_density_kg_m)?;
        check_positive("diameter_m", self.diameter_m)?;
        check_positive("axial_rigidity_n", self.axial_rigidity_n)?;
        check_non_negative("bend_compliance", self.bend_compliance)?;
        check_non_negative("drag_coeff", self.drag_coeff)?;
        check_non_negative("damping", self.damping)?;
        check_non_negative("max_water_absorption", self.max_water_absorption)?;
        if let Some(limit) = self.breaking_load_n {
            check_positive("breaking_load_n", limit)?;
        }
        Ok(())
    }

    /// Effective linear mass density at wetness in `[0, 1]`, kg/m.
    pub fn effective_density(&self, wetness: f64) -> f64 {
        let w = wetness.clamp(0.0, 1.0);
        self.linear_density_kg_m * (1.0 + w * self.max_water_absorption)
    }
}
