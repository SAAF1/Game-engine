//! Validated SI thermodynamic fuel profiles and built-in textbook presets.

use crate::error::{FireError, check_gt, check_ranges, dump_ron, parse_ron};
use serde::{Deserialize, Serialize};

/// Latent heat of vaporization of liquid water at 100 C (373.15 K), J/kg.
pub const WATER_LATENT_HEAT_J_KG: f64 = 2.26e6;
/// Specific heat capacity of liquid water, J/(kg*K).
pub const WATER_SPECIFIC_HEAT_J_KG_K: f64 = 4_184.0;
/// Boiling point of water at 1 atm, K.
pub const WATER_BOILING_K: f64 = 373.15;
/// Default specific mass extinction coefficient for flaming cellulosic smoke, m^2/kg.
pub const DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG: f64 = 7_600.0;
/// Default specific mass extinction coefficient for dense black-powder smoke, m^2/kg.
pub const BLACK_POWDER_SMOKE_EXTINCTION_M2_KG: f64 = 4_500.0;

const WOOD_KM: f64 = DEFAULT_WOOD_SMOKE_EXTINCTION_M2_KG;
const BP_KM: f64 = BLACK_POWDER_SMOKE_EXTINCTION_M2_KG;

fn default_latent_heat() -> f64 {
    WATER_LATENT_HEAT_J_KG
}
fn default_mass_extinction() -> f64 {
    WOOD_KM
}

/// Thermodynamic and combustion properties of a solid, liquid, or inert material (strict SI units).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelProfile {
    pub name: String,
    pub combustible: bool,
    pub ignition_temp_k: f64,
    pub heat_of_combustion_j_kg: f64,
    pub specific_heat_j_kg_k: f64,
    pub burn_rate_kg_m2_s: f64,
    pub smoke_yield: f64,
    pub char_fraction: f64,
    pub emissivity: f64,
    pub thermal_conductivity_w_m_k: f64,
    pub water_absorption_capacity: f64,
    pub extinguish_wetness: f64,
    #[serde(default = "default_latent_heat")]
    pub latent_heat_vaporization_j_kg: f64,
    pub flame_temperature_k: f64,
    #[serde(default = "default_mass_extinction")]
    pub mass_extinction_m2_kg: f64,
    pub soot_density_factor: f64,
}

impl FuelProfile {
    pub fn from_ron(text: &str) -> Result<Self, FireError> {
        parse_ron(text, Self::validate)
    }

    pub fn to_ron(&self) -> Result<String, FireError> {
        dump_ron(self, Self::validate)
    }

    pub fn validate(&self) -> Result<(), FireError> {
        if self.name.trim().is_empty() {
            return Err(FireError::InvalidConfig("fuel profile name must not be empty".into()));
        }
        check_ranges(&[
            ("ignition_temp_k", self.ignition_temp_k, 250.0, 5_000.0),
            ("heat_of_combustion_j_kg", self.heat_of_combustion_j_kg, 0.0, 1.5e8),
            ("specific_heat_j_kg_k", self.specific_heat_j_kg_k, 100.0, 20_000.0),
            ("burn_rate_kg_m2_s", self.burn_rate_kg_m2_s, 0.0, 50.0),
            ("smoke_yield", self.smoke_yield, 0.0, 1.0),
            ("char_fraction", self.char_fraction, 0.0, 0.95),
            ("emissivity", self.emissivity, 0.01, 1.0),
            ("thermal_conductivity_w_m_k", self.thermal_conductivity_w_m_k, 0.001, 500.0),
            ("water_absorption_capacity", self.water_absorption_capacity, 0.0, 10.0),
            ("extinguish_wetness", self.extinguish_wetness, 0.0, 10.0),
            ("flame_temperature_k", self.flame_temperature_k, 250.0, 4_000.0),
            ("mass_extinction_m2_kg", self.mass_extinction_m2_kg, 100.0, 50_000.0),
            ("soot_density_factor", self.soot_density_factor, 0.0, 1.0),
        ])?;
        check_gt("latent_heat_vaporization_j_kg", self.latent_heat_vaporization_j_kg, 0.0)?;
        if self.combustible {
            check_gt("heat_of_combustion_j_kg", self.heat_of_combustion_j_kg, 0.0)?;
            check_gt("burn_rate_kg_m2_s", self.burn_rate_kg_m2_s, 0.0)?;
            check_gt("extinguish_wetness", self.extinguish_wetness, 0.0)?;
            if self.flame_temperature_k <= self.ignition_temp_k {
                return Err(FireError::InvalidConfig(format!(
                    "flame_temperature_k ({}) must exceed ignition_temp_k ({})",
                    self.flame_temperature_k, self.ignition_temp_k
                )));
            }
        }
        Ok(())
    }

    fn preset(name: &str, combustible: bool, p: [f64; 13]) -> Self {
        Self {
            name: name.into(),
            combustible,
            ignition_temp_k: p[0],
            heat_of_combustion_j_kg: p[1],
            specific_heat_j_kg_k: p[2],
            burn_rate_kg_m2_s: p[3],
            smoke_yield: p[4],
            char_fraction: p[5],
            emissivity: p[6],
            thermal_conductivity_w_m_k: p[7],
            water_absorption_capacity: p[8],
            extinguish_wetness: p[9],
            latent_heat_vaporization_j_kg: WATER_LATENT_HEAT_J_KG,
            flame_temperature_k: p[10],
            mass_extinction_m2_kg: p[11],
            soot_density_factor: p[12],
        }
    }

    pub fn dry_oak_deck() -> Self {
        Self::preset(
            "dry_oak_deck",
            true,
            [573.15, 17e6, 1700.0, 0.011, 0.015, 0.25, 0.90, 0.17, 0.60, 0.30, 1150.0, WOOD_KM, 0.45],
        )
    }
    pub fn pine_timber() -> Self {
        Self::preset(
            "pine_timber",
            true,
            [543.15, 18.5e6, 1600.0, 0.014, 0.022, 0.18, 0.90, 0.14, 0.70, 0.30, 1180.0, WOOD_KM, 0.50],
        )
    }
    pub fn tarred_canvas_sail() -> Self {
        Self::preset(
            "tarred_canvas_sail",
            true,
            [483.15, 24e6, 1400.0, 0.024, 0.085, 0.12, 0.88, 0.08, 0.50, 0.35, 1250.0, 8700.0, 0.85],
        )
    }
    pub fn dry_grass_brush() -> Self {
        Self::preset(
            "dry_grass_brush",
            true,
            [503.15, 16e6, 1500.0, 0.035, 0.030, 0.05, 0.92, 0.06, 1.00, 0.25, 1080.0, WOOD_KM, 0.35],
        )
    }
    pub fn lamp_oil() -> Self {
        Self::preset(
            "lamp_oil",
            true,
            [453.15, 43e6, 2000.0, 0.045, 0.095, 0.0, 0.92, 0.13, 0.05, 0.60, 1380.0, 8700.0, 0.95],
        )
    }
    pub fn black_powder_charge() -> Self {
        Self::preset(
            "black_powder_charge",
            true,
            [573.15, 2.8e6, 900.0, 1.20, 0.55, 0.0, 0.95, 0.20, 0.25, 0.08, 1800.0, BP_KM, 0.15],
        )
    }
    pub fn non_combustible_stone() -> Self {
        Self::preset(
            "non_combustible_stone",
            false,
            [2000.0, 0.0, 840.0, 0.0, 0.0, 0.0, 0.85, 1.80, 0.05, 0.0, 300.0, WOOD_KM, 0.0],
        )
    }
}
