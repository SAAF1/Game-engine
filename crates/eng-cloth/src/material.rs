use crate::ClothError;
use serde::{Deserialize, Serialize};

fn validate_fields(fields: &[(&'static str, f64, bool)], opt: Option<(&'static str, f64)>) -> Result<(), ClothError> {
    let check = |field: &'static str, v: f64, pos: bool| {
        if v.is_finite() && if pos { v > 0.0 } else { v >= 0.0 } {
            Ok(())
        } else {
            Err(ClothError::InvalidMaterial {
                field,
                reason: if pos { "must be finite and > 0" } else { "must be finite and >= 0" },
            })
        }
    };
    for &(field, val, pos) in fields {
        check(field, val, pos)?;
    }
    if let Some((field, val)) = opt {
        check(field, val, true)?;
    }
    Ok(())
}

#[inline]
fn unit(v: f64) -> f64 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

/// Physical parameters for a woven cloth, sail, flag, tarp, or cape (SI units, RON-serializable).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClothMaterial {
    pub areal_density_kg_m2: f64,
    pub stretch_stiffness_n_m: f64,
    pub shear_stiffness_n_m: f64,
    pub bend_compliance: f64,
    pub drag_coeff: f64,
    pub lift_coeff: f64,
    pub damping: f64,
    pub thickness_m: f64,
    pub max_water_absorption: f64,
    pub wet_damping_scale: f64,
    pub breaking_strength_n_m: Option<f64>,
}

macro_rules! cloth_preset {
    ($ad:expr, $st:expr, $sh:expr, $bc:expr, $cd:expr, $cl:expr, $da:expr, $th:expr, $wa:expr, $wd:expr, $br:expr) => {
        Self {
            areal_density_kg_m2: $ad,
            stretch_stiffness_n_m: $st,
            shear_stiffness_n_m: $sh,
            bend_compliance: $bc,
            drag_coeff: $cd,
            lift_coeff: $cl,
            damping: $da,
            thickness_m: $th,
            max_water_absorption: $wa,
            wet_damping_scale: $wd,
            breaking_strength_n_m: Some($br),
        }
    };
}

impl ClothMaterial {
    pub fn sail_canvas() -> Self {
        cloth_preset!(0.55, 120_000.0, 25_000.0, 1.5e-2, 1.28, 0.90, 0.35, 0.008, 0.70, 1.6, 18_000.0)
    }
    pub fn wool_cape() -> Self {
        cloth_preset!(0.40, 25_000.0, 6_000.0, 40.0, 1.20, 0.65, 0.55, 0.006, 0.85, 1.8, 4_500.0)
    }
    pub fn silk_banner() -> Self {
        cloth_preset!(0.08, 18_000.0, 4_000.0, 250.0, 1.15, 0.75, 0.25, 0.003, 0.35, 1.4, 2_200.0)
    }
    pub fn from_ron(text: &str) -> Result<Self, ClothError> {
        let m: Self = ron::from_str(text)?;
        m.validate()?;
        Ok(m)
    }
    pub fn validate(&self) -> Result<(), ClothError> {
        validate_fields(
            &[
                ("areal_density_kg_m2", self.areal_density_kg_m2, true),
                ("stretch_stiffness_n_m", self.stretch_stiffness_n_m, true),
                ("shear_stiffness_n_m", self.shear_stiffness_n_m, true),
                ("bend_compliance", self.bend_compliance, false),
                ("drag_coeff", self.drag_coeff, false),
                ("lift_coeff", self.lift_coeff, false),
                ("damping", self.damping, false),
                ("thickness_m", self.thickness_m, false),
                ("max_water_absorption", self.max_water_absorption, false),
                ("wet_damping_scale", self.wet_damping_scale, true),
            ],
            self.breaking_strength_n_m.map(|v| ("breaking_strength_n_m", v)),
        )
    }
    pub fn effective_density(&self, wetness: f64) -> f64 {
        self.areal_density_kg_m2 * (1.0 + unit(wetness) * self.max_water_absorption)
    }
    pub fn effective_damping(&self, wetness: f64) -> f64 {
        self.damping * (1.0 + unit(wetness) * (self.wet_damping_scale - 1.0))
    }
}

/// Physical parameters for a 1D rope, cable, stay, sheet, halyard, or tether (SI units, RON-serializable).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RopeMaterial {
    pub linear_density_kg_m: f64,
    pub diameter_m: f64,
    pub axial_rigidity_n: f64,
    pub bend_compliance: f64,
    pub drag_coeff: f64,
    pub damping: f64,
    pub max_water_absorption: f64,
    pub breaking_load_n: Option<f64>,
}

macro_rules! rope_preset {
    ($ld:expr, $dm:expr, $ea:expr, $bc:expr, $cd:expr, $da:expr, $wa:expr, $br:expr) => {
        Self {
            linear_density_kg_m: $ld,
            diameter_m: $dm,
            axial_rigidity_n: $ea,
            bend_compliance: $bc,
            drag_coeff: $cd,
            damping: $da,
            max_water_absorption: $wa,
            breaking_load_n: Some($br),
        }
    };
}

impl RopeMaterial {
    pub fn hemp_rope() -> Self {
        rope_preset!(0.38, 0.024, 460_000.0, 2.5e-2, 1.15, 0.45, 0.65, 36_000.0)
    }
    pub fn steel_cable() -> Self {
        rope_preset!(0.58, 0.012, 8_500_000.0, 4.0e-3, 1.10, 0.30, 0.02, 85_000.0)
    }
    pub fn from_ron(text: &str) -> Result<Self, ClothError> {
        let m: Self = ron::from_str(text)?;
        m.validate()?;
        Ok(m)
    }
    pub fn validate(&self) -> Result<(), ClothError> {
        validate_fields(
            &[
                ("linear_density_kg_m", self.linear_density_kg_m, true),
                ("diameter_m", self.diameter_m, true),
                ("axial_rigidity_n", self.axial_rigidity_n, true),
                ("bend_compliance", self.bend_compliance, false),
                ("drag_coeff", self.drag_coeff, false),
                ("damping", self.damping, false),
                ("max_water_absorption", self.max_water_absorption, false),
            ],
            self.breaking_load_n.map(|v| ("breaking_load_n", v)),
        )
    }
    pub fn effective_density(&self, wetness: f64) -> f64 {
        self.linear_density_kg_m * (1.0 + unit(wetness) * self.max_water_absorption)
    }
}
