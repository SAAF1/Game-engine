//! Validated SI thermodynamic fuel profiles and built-in textbook presets.
//!
//! All properties use strict SI units (`K`, `J/kg`, `J/(kg*K)`, `kg/(m^2*s)`, `W/(m*K)`, `m^2/kg`).

use crate::error::{FireError, check_gt, check_range};
use serde::{Deserialize, Serialize};

/// Latent heat of vaporization of liquid water at 100 C (373.15 K), J/kg.
pub const WATER_LATENT_HEAT_J_KG: f64 = 2.26e6;

/// Specific heat capacity of liquid water, J/(kg*K).
pub const WATER_SPECIFIC_HEAT_J_KG_K: f64 = 4_184.0;

/// Boiling point of water at 1 atm, K.
pub const WATER_BOILING_K: f64 = 373.15;

/// Default specific mass extinction coefficient for flaming cellulosic smoke, m^2/kg
/// (Mulholland & Croarkin 2000, SFPE Handbook).
pub const DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG: f64 = 7_600.0;

/// Default specific mass extinction coefficient for dense black-powder particulate smoke, m^2/kg.
pub const BLACK_POWDER_SMOKE_EXTINCTION_M2_KG: f64 = 4_500.0;

fn default_latent_heat() -> f64 {
    WATER_LATENT_HEAT_J_KG
}

fn default_mass_extinction() -> f64 {
    DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG
}

/// Thermodynamic and combustion properties of a solid, liquid, or inert material.
///
/// Serializes cleanly to/from RON text files (`*.fuel.ron`) and rejects NaNs, infinities,
/// and non-physical values via [`FuelProfile::validate`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelProfile {
    /// Human-readable material identifier (e.g. `"dry_oak_deck"`).
    pub name: String,
    /// Whether this material can sustain exothermic combustion. `false` acts as a thermal firebreak.
    pub combustible: bool,
    /// Minimum piloted ignition temperature, K.
    pub ignition_temp_k: f64,
    /// Effective lower heat of combustion Delta H_c, J/kg.
    pub heat_of_combustion_j_kg: f64,
    /// Solid/bulk specific heat capacity c_p, J/(kg*K).
    pub specific_heat_j_kg_k: f64,
    /// Steady flaming mass-loss flux per unit exposed burning area m_dot'', kg/(m^2*s).
    pub burn_rate_kg_m2_s: f64,
    /// Smoke particulate yield fraction y_s, kg_smoke / kg_fuel_burned.
    pub smoke_yield: f64,
    /// Residual char mass fraction remaining after pyrolysis (0..1).
    pub char_fraction: f64,
    /// Surface thermal emissivity epsilon (0..=1) for Stefan-Boltzmann radiation.
    pub emissivity: f64,
    /// Bulk thermal conductivity k, W/(m*K), used for conductive heat links.
    pub thermal_conductivity_w_m_k: f64,
    /// Maximum liquid water retained per kg of dry material before runoff, kg_water / kg_fuel.
    pub water_absorption_capacity: f64,
    /// Moisture ratio (kg_water / kg_dry_fuel) at or above which flaming combustion extinguishes.
    pub extinguish_wetness: f64,
    /// Latent heat of vaporization of absorbed water, J/kg (default 2.26e6 J/kg).
    #[serde(default = "default_latent_heat")]
    pub latent_heat_vaporization_j_kg: f64,
    /// Characteristic luminous flame temperature when actively burning, K.
    pub flame_temperature_k: f64,
    /// Specific optical extinction cross-section K_m of emitted smoke particulates, m^2/kg.
    #[serde(default = "default_mass_extinction")]
    pub mass_extinction_m2_kg: f64,
    /// Soot darkness factor (0 = light gray/white smoke, 1 = dense black oil/tar soot).
    pub soot_density_factor: f64,
}

impl FuelProfile {
    /// Parses a RON-formatted fuel profile and validates every field.
    pub fn from_ron(text: &str) -> Result<Self, FireError> {
        let profile: Self = ron::from_str(text).map_err(|e| FireError::ParseError(e.to_string()))?;
        profile.validate()?;
        Ok(profile)
    }

    /// Serializes this fuel profile to pretty RON text after validating it.
    pub fn to_ron(&self) -> Result<String, FireError> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| FireError::ParseError(e.to_string()))
    }

    /// Rejects NaNs, infinities, and out-of-range physical parameters.
    pub fn validate(&self) -> Result<(), FireError> {
        if self.name.trim().is_empty() {
            return Err(FireError::InvalidConfig("fuel profile name must not be empty".into()));
        }
        check_range("ignition_temp_k", self.ignition_temp_k, 250.0, 5_000.0)?;
        check_range("heat_of_combustion_j_kg", self.heat_of_combustion_j_kg, 0.0, 1.5e8)?;
        check_range("specific_heat_j_kg_k", self.specific_heat_j_kg_k, 100.0, 20_000.0)?;
        check_range("burn_rate_kg_m2_s", self.burn_rate_kg_m2_s, 0.0, 50.0)?;
        check_range("smoke_yield", self.smoke_yield, 0.0, 1.0)?;
        check_range("char_fraction", self.char_fraction, 0.0, 0.95)?;
        check_range("emissivity", self.emissivity, 0.01, 1.0)?;
        check_range("thermal_conductivity_w_m_k", self.thermal_conductivity_w_m_k, 0.001, 500.0)?;
        check_range("water_absorption_capacity", self.water_absorption_capacity, 0.0, 10.0)?;
        check_range("extinguish_wetness", self.extinguish_wetness, 0.0, 10.0)?;
        check_gt("latent_heat_vaporization_j_kg", self.latent_heat_vaporization_j_kg, 0.0)?;
        check_range("flame_temperature_k", self.flame_temperature_k, 250.0, 4_000.0)?;
        check_range("mass_extinction_m2_kg", self.mass_extinction_m2_kg, 100.0, 50_000.0)?;
        check_range("soot_density_factor", self.soot_density_factor, 0.0, 1.0)?;

        if self.combustible {
            if self.heat_of_combustion_j_kg <= 0.0 {
                return Err(FireError::InvalidConfig("combustible fuel must have heat_of_combustion_j_kg > 0".into()));
            }
            if self.burn_rate_kg_m2_s <= 0.0 {
                return Err(FireError::InvalidConfig("combustible fuel must have burn_rate_kg_m2_s > 0".into()));
            }
            if self.flame_temperature_k <= self.ignition_temp_k {
                return Err(FireError::InvalidConfig(format!(
                    "combustible fuel flame_temperature_k ({}) must exceed ignition_temp_k ({})",
                    self.flame_temperature_k, self.ignition_temp_k
                )));
            }
        }
        Ok(())
    }

    /// Seasoned white/red oak ship deck planking (SFPE Handbook hardwood values).
    pub fn dry_oak_deck() -> Self {
        Self {
            name: "dry_oak_deck".into(),
            combustible: true,
            ignition_temp_k: 573.15,         // 300 C piloted ignition
            heat_of_combustion_j_kg: 17.0e6, // 17 MJ/kg
            specific_heat_j_kg_k: 1_700.0,
            burn_rate_kg_m2_s: 0.011,
            smoke_yield: 0.015,
            char_fraction: 0.25,
            emissivity: 0.90,
            thermal_conductivity_w_m_k: 0.17,
            water_absorption_capacity: 0.60,
            extinguish_wetness: 0.30,
            latent_heat_vaporization_j_kg: WATER_LATENT_HEAT_J_KG,
            flame_temperature_k: 1_150.0,
            mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
            soot_density_factor: 0.45,
        }
    }

    /// Dry softwood / pine timber framing, masts, and buildings.
    pub fn pine_timber() -> Self {
        Self {
            name: "pine_timber".into(),
            combustible: true,
            ignition_temp_k: 543.15, // 270 C
            heat_of_combustion_j_kg: 18.5e6,
            specific_heat_j_kg_k: 1_600.0,
            burn_rate_kg_m2_s: 0.014,
            smoke_yield: 0.022,
            char_fraction: 0.18,
            emissivity: 0.90,
            thermal_conductivity_w_m_k: 0.14,
            water_absorption_capacity: 0.70,
            extinguish_wetness: 0.30,
            latent_heat_vaporization_j_kg: WATER_LATENT_HEAT_J_KG,
            flame_temperature_k: 1_180.0,
            mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
            soot_density_factor: 0.50,
        }
    }

    /// Tarred hemp/linen canvas sails and rigging (fast flame spread, dark smoky plumes).
    pub fn tarred_canvas_sail() -> Self {
        Self {
            name: "tarred_canvas_sail".into(),
            combustible: true,
            ignition_temp_k: 483.15, // 210 C (pine tar volatiles)
            heat_of_combustion_j_kg: 24.0e6,
            specific_heat_j_kg_k: 1_400.0,
            burn_rate_kg_m2_s: 0.024,
            smoke_yield: 0.085,
            char_fraction: 0.12,
            emissivity: 0.88,
            thermal_conductivity_w_m_k: 0.08,
            water_absorption_capacity: 0.50,
            extinguish_wetness: 0.35,
            latent_heat_vaporization_j_kg: WATER_LATENT_HEAT_J_KG,
            flame_temperature_k: 1_250.0,
            mass_extinction_m2_kg: 8_700.0,
            soot_density_factor: 0.85,
        }
    }

    /// Cured dry meadow grass and light coastal brush (rapid wind-driven flame front).
    pub fn dry_grass_brush() -> Self {
        Self {
            name: "dry_grass_brush".into(),
            combustible: true,
            ignition_temp_k: 503.15, // 230 C
            heat_of_combustion_j_kg: 16.0e6,
            specific_heat_j_kg_k: 1_500.0,
            burn_rate_kg_m2_s: 0.035,
            smoke_yield: 0.030,
            char_fraction: 0.05,
            emissivity: 0.92,
            thermal_conductivity_w_m_k: 0.06,
            water_absorption_capacity: 1.00,
            extinguish_wetness: 0.25,
            latent_heat_vaporization_j_kg: WATER_LATENT_HEAT_J_KG,
            flame_temperature_k: 1_080.0,
            mass_extinction_m2_kg: 7_600.0,
            soot_density_factor: 0.35,
        }
    }

    /// Liquid hydrocarbon / whale or pitch lamp oil pool fire (hydrophobic, very high heat & soot).
    pub fn lamp_oil() -> Self {
        Self {
            name: "lamp_oil".into(),
            combustible: true,
            ignition_temp_k: 453.15, // 180 C
            heat_of_combustion_j_kg: 43.0e6,
            specific_heat_j_kg_k: 2_000.0,
            burn_rate_kg_m2_s: 0.045,
            smoke_yield: 0.095,
            char_fraction: 0.0,
            emissivity: 0.92,
            thermal_conductivity_w_m_k: 0.13,
            water_absorption_capacity: 0.05,
            extinguish_wetness: 0.60,
            latent_heat_vaporization_j_kg: WATER_LATENT_HEAT_J_KG,
            flame_temperature_k: 1_380.0,
            mass_extinction_m2_kg: 8_700.0,
            soot_density_factor: 0.95,
        }
    }

    /// Granular black-powder propellant charge (75% KNO3 / 15% C / 10% S): fast deflagration,
    /// ~55% solid smoke particulate yield, easily spoiled by moisture.
    pub fn black_powder_charge() -> Self {
        Self {
            name: "black_powder_charge".into(),
            combustible: true,
            ignition_temp_k: 573.15, // ~300 C deflagration point
            heat_of_combustion_j_kg: 2.8e6,
            specific_heat_j_kg_k: 900.0,
            burn_rate_kg_m2_s: 1.20,
            smoke_yield: 0.55,
            char_fraction: 0.0,
            emissivity: 0.95,
            thermal_conductivity_w_m_k: 0.20,
            water_absorption_capacity: 0.25,
            extinguish_wetness: 0.08,
            latent_heat_vaporization_j_kg: WATER_LATENT_HEAT_J_KG,
            flame_temperature_k: 1_800.0,
            mass_extinction_m2_kg: BLACK_POWDER_SMOKE_EXTINCTION_M2_KG,
            soot_density_factor: 0.15,
        }
    }

    /// Inert stone / masonry / cobblestone firebreak: conducts and radiates heat, never ignites.
    pub fn non_combustible_stone() -> Self {
        Self {
            name: "non_combustible_stone".into(),
            combustible: false,
            ignition_temp_k: 2_000.0,
            heat_of_combustion_j_kg: 0.0,
            specific_heat_j_kg_k: 840.0,
            burn_rate_kg_m2_s: 0.0,
            smoke_yield: 0.0,
            char_fraction: 0.0,
            emissivity: 0.85,
            thermal_conductivity_w_m_k: 1.80,
            water_absorption_capacity: 0.05,
            extinguish_wetness: 0.0,
            latent_heat_vaporization_j_kg: WATER_LATENT_HEAT_J_KG,
            flame_temperature_k: 300.0,
            mass_extinction_m2_kg: DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG,
            soot_density_factor: 0.0,
        }
    }
}
