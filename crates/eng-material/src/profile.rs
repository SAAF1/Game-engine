use crate::MaterialError;
use serde::{Deserialize, Serialize};

fn check_pos(field: &'static str, v: f64) -> Result<(), MaterialError> {
    if !v.is_finite() || v <= 0.0 {
        return Err(MaterialError::InvalidProperty { field, reason: "must be finite and > 0" });
    }
    Ok(())
}

fn check_non_neg(field: &'static str, v: f64) -> Result<(), MaterialError> {
    if !v.is_finite() || v < 0.0 {
        return Err(MaterialError::InvalidProperty { field, reason: "must be finite and >= 0" });
    }
    Ok(())
}

/// Primary physical failure/deformation family for a material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialClass {
    /// Metals (iron, steel, bronze, copper): elastic flex -> live plastic denting/bending -> tearing/shearing.
    Ductile,
    /// Woods & bone (oak, pine, bamboo): localized sharp-wedge notching + grain-aligned bending/shear splitting.
    AnisotropicFibrous,
    /// Stone, brick, mortar, glass, ceramic, ice: micro-cracking -> energy-scaled angular fracture/shatter.
    Brittle,
    /// Canvas, cloth, leather, rope: elastic stretch -> weave/seam tearing.
    WovenTensile,
    /// Mud, sand, snow, loose dirt: indentation, tracks, craters, and ballistic scatter.
    GranularSoft,
}

/// Local environmental state (sourced from `eng-env::Weather` / surface wetness) that modifies
/// material friction, density, strength, and brittleness identically across land and sea.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnvironmentState {
    /// Surface/material moisture saturation in `[0.0, 1.0]` (`0` = dry, `1` = soaked).
    pub wetness: f64,
    /// Ambient material temperature, degrees Celsius (`<= 0` freezes surface moisture into ice).
    pub temperature_c: f64,
}

impl Default for EnvironmentState {
    fn default() -> Self {
        Self { wetness: 0.0, temperature_c: 15.0 }
    }
}

impl EnvironmentState {
    /// Smooth freezing factor in `[0.0, 1.0]` as surface temperature drops below 0 deg C when wet.
    pub fn ice_fraction(&self) -> f64 {
        let w = self.wetness.clamp(0.0, 1.0);
        if self.temperature_c >= 0.0 || w <= 0.0 {
            return 0.0;
        }
        // Full surface icing once temperature is <= -4 C and surface is wet.
        let cold = (-self.temperature_c / 4.0).clamp(0.0, 1.0);
        (w * cold).clamp(0.0, 1.0)
    }
}

/// Unified physical material profile in SI units (`kg`, `m`, `s`, `N`, `Pa`, `J`).
///
/// Serializable to/from validated RON text files. No arbitrary "HP" fields: every deformation,
/// notch, bend, crack, and shatter derives from these engineering constants.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialProfile {
    pub name: String,
    pub class: MaterialClass,
    /// Dry bulk density, kg/m^3.
    pub density_kg_m3: f64,
    /// Young's modulus along the primary (grain/longitudinal) axis, Pa.
    pub youngs_modulus_pa: f64,
    /// Transverse modulus perpendicular to grain, Pa (equals `youngs_modulus_pa` for isotropic solids).
    pub transverse_modulus_pa: f64,
    /// Yield strength `sigma_y` (plastic onset for ductile metals; proportional limit for wood), Pa.
    pub yield_strength_pa: f64,
    /// Ultimate tensile / flexural strength (MOR for wood, tensile strength for metal/stone), Pa.
    pub ultimate_strength_pa: f64,
    /// Shear strength (parallel-to-grain shear for wood; shear failure for metals/stone), Pa.
    pub shear_strength_pa: f64,
    /// Indentation flow pressure / bearing hardness (Brinell ~3*sigma_y for metals, side hardness for wood,
    /// compressive bearing pressure for stone/soil), Pa.
    pub hardness_pa: f64,
    /// Critical fracture energy `G_c` per unit newly created fracture surface area, J/m^2.
    pub fracture_energy_j_m2: f64,
    /// Coefficient of restitution in pure elastic contact `[0, 1]`.
    pub restitution: f64,
    /// Static/sliding Coulomb friction when dry.
    pub friction_dry: f64,
    /// Coulomb friction when wet (`wetness = 1.0`, above freezing).
    pub friction_wet: f64,
    /// Coulomb friction when glazed with ice (`wetness = 1.0`, sub-zero).
    pub friction_icy: f64,
    /// Fractional mass increase at `wetness = 1.0` (e.g. `0.35` for porous wood, `0.0` for solid steel).
    pub moisture_density_gain: f64,
    /// Multiplier applied to `yield_strength_pa`, `ultimate_strength_pa`, and `hardness_pa` at `wetness = 1.0`
    /// (e.g. `0.70` for waterlogged oak per USDA Wood Handbook Ch. 4; `0.35` for wet mud; `1.0` for steel).
    pub wet_strength_multiplier: f64,
    /// Multiplier applied to `fracture_energy_j_m2` when wet (`> 1.0` for tougher green wood; `< 1.0` for soft clay).
    pub wet_toughness_multiplier: f64,
}

/// Effective material properties after accounting for local [`EnvironmentState`] (wetness & freezing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectiveProperties {
    pub density_kg_m3: f64,
    pub youngs_modulus_pa: f64,
    pub yield_strength_pa: f64,
    pub ultimate_strength_pa: f64,
    pub shear_strength_pa: f64,
    pub hardness_pa: f64,
    pub fracture_energy_j_m2: f64,
    pub friction: f64,
}

impl MaterialProfile {
    /// Structural mild carbon steel (A36 / wrought iron approximate): E = 200 GPa, sigma_y = 250 MPa,
    /// sigma_u = 400 MPa, Brinell flow pressure H ~ 750 MPa.
    pub fn mild_steel() -> Self {
        Self {
            name: "mild_steel".into(),
            class: MaterialClass::Ductile,
            density_kg_m3: 7_850.0,
            youngs_modulus_pa: 200.0e9,
            transverse_modulus_pa: 200.0e9,
            yield_strength_pa: 250.0e6,
            ultimate_strength_pa: 400.0e6,
            shear_strength_pa: 230.0e6,
            hardness_pa: 750.0e6,
            fracture_energy_j_m2: 120_000.0,
            restitution: 0.45,
            friction_dry: 0.55,
            friction_wet: 0.35,
            friction_icy: 0.08,
            moisture_density_gain: 0.0,
            wet_strength_multiplier: 1.0,
            wet_toughness_multiplier: 1.0,
        }
    }

    /// Cast naval bronze / brass fittings: softer and more easily dented than steel (sigma_y = 140 MPa).
    pub fn cast_bronze() -> Self {
        Self {
            name: "cast_bronze".into(),
            class: MaterialClass::Ductile,
            density_kg_m3: 8_800.0,
            youngs_modulus_pa: 110.0e9,
            transverse_modulus_pa: 110.0e9,
            yield_strength_pa: 140.0e6,
            ultimate_strength_pa: 275.0e6,
            shear_strength_pa: 165.0e6,
            hardness_pa: 420.0e6,
            fracture_energy_j_m2: 65_000.0,
            restitution: 0.40,
            friction_dry: 0.48,
            friction_wet: 0.30,
            friction_icy: 0.08,
            moisture_density_gain: 0.0,
            wet_strength_multiplier: 1.0,
            wet_toughness_multiplier: 1.0,
        }
    }

    /// Seasoned white oak timber (USDA Wood Handbook, 12% MC):
    /// rho = 750 kg/m^3, E_L = 12.3 GPa, MOR = 105 MPa, parallel shear = 13.8 MPa,
    /// wet/green MOR drops ~35% (to ~68 MPa) while fracture energy increases slightly.
    pub fn white_oak() -> Self {
        Self {
            name: "white_oak".into(),
            class: MaterialClass::AnisotropicFibrous,
            density_kg_m3: 750.0,
            youngs_modulus_pa: 12.3e9,
            transverse_modulus_pa: 1.1e9,
            yield_strength_pa: 52.0e6,
            ultimate_strength_pa: 105.0e6,
            shear_strength_pa: 13.8e6,
            hardness_pa: 60.0e6,
            fracture_energy_j_m2: 6_500.0,
            restitution: 0.35,
            friction_dry: 0.62,
            friction_wet: 0.32,
            friction_icy: 0.09,
            moisture_density_gain: 0.35,
            wet_strength_multiplier: 0.68,
            wet_toughness_multiplier: 1.15,
        }
    }

    /// Scots pine / spruce spar timber (USDA Wood Handbook, 12% MC):
    /// lighter and easier to notch/split than oak (rho = 510 kg/m^3, E_L = 10.0 GPa, MOR = 80 MPa).
    pub fn scots_pine() -> Self {
        Self {
            name: "scots_pine".into(),
            class: MaterialClass::AnisotropicFibrous,
            density_kg_m3: 510.0,
            youngs_modulus_pa: 10.0e9,
            transverse_modulus_pa: 0.8e9,
            yield_strength_pa: 38.0e6,
            ultimate_strength_pa: 80.0e6,
            shear_strength_pa: 9.8e6,
            hardness_pa: 32.0e6,
            fracture_energy_j_m2: 3_800.0,
            restitution: 0.32,
            friction_dry: 0.58,
            friction_wet: 0.30,
            friction_icy: 0.09,
            moisture_density_gain: 0.42,
            wet_strength_multiplier: 0.65,
            wet_toughness_multiplier: 1.12,
        }
    }

    /// Structural granite masonry (E = 50 GPa, tensile/flexural strength ~12 MPa, G_c ~ 120 J/m^2).
    pub fn granite() -> Self {
        Self {
            name: "granite".into(),
            class: MaterialClass::Brittle,
            density_kg_m3: 2_650.0,
            youngs_modulus_pa: 50.0e9,
            transverse_modulus_pa: 50.0e9,
            yield_strength_pa: 12.0e6,
            ultimate_strength_pa: 14.0e6,
            shear_strength_pa: 22.0e6,
            hardness_pa: 140.0e6,
            fracture_energy_j_m2: 120.0,
            restitution: 0.25,
            friction_dry: 0.70,
            friction_wet: 0.42,
            friction_icy: 0.08,
            moisture_density_gain: 0.02,
            wet_strength_multiplier: 0.94,
            wet_toughness_multiplier: 0.95,
        }
    }

    /// Limestone / ashlar masonry block (softer brittle stone than granite: flexural ~6 MPa, G_c ~ 55 J/m^2).
    pub fn limestone() -> Self {
        Self {
            name: "limestone".into(),
            class: MaterialClass::Brittle,
            density_kg_m3: 2_300.0,
            youngs_modulus_pa: 30.0e9,
            transverse_modulus_pa: 30.0e9,
            yield_strength_pa: 5.5e6,
            ultimate_strength_pa: 6.5e6,
            shear_strength_pa: 11.0e6,
            hardness_pa: 60.0e6,
            fracture_energy_j_m2: 55.0,
            restitution: 0.20,
            friction_dry: 0.68,
            friction_wet: 0.40,
            friction_icy: 0.08,
            moisture_density_gain: 0.06,
            wet_strength_multiplier: 0.85,
            wet_toughness_multiplier: 0.88,
        }
    }

    /// Window / lantern soda-lime glass (very low fracture energy G_c ~ 8 J/m^2).
    pub fn soda_lime_glass() -> Self {
        Self {
            name: "soda_lime_glass".into(),
            class: MaterialClass::Brittle,
            density_kg_m3: 2_500.0,
            youngs_modulus_pa: 70.0e9,
            transverse_modulus_pa: 70.0e9,
            yield_strength_pa: 33.0e6,
            ultimate_strength_pa: 35.0e6,
            shear_strength_pa: 28.0e6,
            hardness_pa: 5.5e9,
            fracture_energy_j_m2: 8.0,
            restitution: 0.55,
            friction_dry: 0.40,
            friction_wet: 0.22,
            friction_icy: 0.06,
            moisture_density_gain: 0.0,
            wet_strength_multiplier: 0.92,
            wet_toughness_multiplier: 0.90,
        }
    }

    /// Compacted clay / earth (softens dramatically when wet; stiffens when frozen).
    pub fn earth_clay() -> Self {
        Self {
            name: "earth_clay".into(),
            class: MaterialClass::GranularSoft,
            density_kg_m3: 1_750.0,
            youngs_modulus_pa: 45.0e6,
            transverse_modulus_pa: 45.0e6,
            yield_strength_pa: 180_000.0,
            ultimate_strength_pa: 250_000.0,
            shear_strength_pa: 120_000.0,
            hardness_pa: 350_000.0,
            fracture_energy_j_m2: 15.0,
            restitution: 0.05,
            friction_dry: 0.65,
            friction_wet: 0.24,
            friction_icy: 0.10,
            moisture_density_gain: 0.25,
            wet_strength_multiplier: 0.25,
            wet_toughness_multiplier: 0.40,
        }
    }

    /// Packed snow (low bearing strength, deep tracks/craters).
    pub fn packed_snow() -> Self {
        Self {
            name: "packed_snow".into(),
            class: MaterialClass::GranularSoft,
            density_kg_m3: 350.0,
            youngs_modulus_pa: 5.0e6,
            transverse_modulus_pa: 5.0e6,
            yield_strength_pa: 25_000.0,
            ultimate_strength_pa: 40_000.0,
            shear_strength_pa: 20_000.0,
            hardness_pa: 60_000.0,
            fracture_energy_j_m2: 3.0,
            restitution: 0.02,
            friction_dry: 0.30,
            friction_wet: 0.18,
            friction_icy: 0.07,
            moisture_density_gain: 0.50,
            wet_strength_multiplier: 0.60,
            wet_toughness_multiplier: 0.70,
        }
    }

    /// Loads and validates a material profile from RON text.
    pub fn from_ron(text: &str) -> Result<Self, MaterialError> {
        let profile: Self = ron::from_str(text)?;
        profile.validate()?;
        Ok(profile)
    }

    /// Validates all physical constants are finite and physically sensible.
    pub fn validate(&self) -> Result<(), MaterialError> {
        check_pos("density_kg_m3", self.density_kg_m3)?;
        check_pos("youngs_modulus_pa", self.youngs_modulus_pa)?;
        check_pos("transverse_modulus_pa", self.transverse_modulus_pa)?;
        check_pos("yield_strength_pa", self.yield_strength_pa)?;
        check_pos("ultimate_strength_pa", self.ultimate_strength_pa)?;
        if self.ultimate_strength_pa < self.yield_strength_pa {
            return Err(MaterialError::InvalidProperty {
                field: "ultimate_strength_pa",
                reason: "must be >= yield_strength_pa",
            });
        }
        check_pos("shear_strength_pa", self.shear_strength_pa)?;
        check_pos("hardness_pa", self.hardness_pa)?;
        check_pos("fracture_energy_j_m2", self.fracture_energy_j_m2)?;
        if !self.restitution.is_finite() || !(0.0..=1.0).contains(&self.restitution) {
            return Err(MaterialError::InvalidProperty { field: "restitution", reason: "must be in [0, 1]" });
        }
        check_non_neg("friction_dry", self.friction_dry)?;
        check_non_neg("friction_wet", self.friction_wet)?;
        check_non_neg("friction_icy", self.friction_icy)?;
        check_non_neg("moisture_density_gain", self.moisture_density_gain)?;
        check_pos("wet_strength_multiplier", self.wet_strength_multiplier)?;
        check_pos("wet_toughness_multiplier", self.wet_toughness_multiplier)?;
        Ok(())
    }

    /// Computes effective physical constants under the given [`EnvironmentState`].
    pub fn effective(&self, env: EnvironmentState) -> EffectiveProperties {
        let w = env.wetness.clamp(0.0, 1.0);
        let ice = env.ice_fraction();

        // Friction smoothly interpolates dry -> wet, then wet -> icy when sub-zero.
        let wet_friction = self.friction_dry + w * (self.friction_wet - self.friction_dry);
        let friction = wet_friction + ice * (self.friction_icy - wet_friction);

        // Wetness modulates strength and fracture toughness.
        let mut strength_scale = 1.0 + w * (self.wet_strength_multiplier - 1.0);
        let mut toughness_scale = 1.0 + w * (self.wet_toughness_multiplier - 1.0);

        // Frozen wet soil/wood stiffens while losing fracture toughness (more brittle when frozen).
        if ice > 0.0 {
            if self.class == MaterialClass::GranularSoft {
                strength_scale *= 1.0 + 4.0 * ice;
            }
            toughness_scale *= 1.0 - 0.25 * ice;
        }

        EffectiveProperties {
            density_kg_m3: self.density_kg_m3 * (1.0 + w * self.moisture_density_gain),
            youngs_modulus_pa: self.youngs_modulus_pa * (1.0 + 0.5 * (strength_scale - 1.0)).max(0.2),
            yield_strength_pa: self.yield_strength_pa * strength_scale,
            ultimate_strength_pa: self.ultimate_strength_pa * strength_scale,
            shear_strength_pa: self.shear_strength_pa * strength_scale,
            hardness_pa: self.hardness_pa * strength_scale,
            fracture_energy_j_m2: (self.fracture_energy_j_m2 * toughness_scale).max(1.0),
            friction,
        }
    }
}
