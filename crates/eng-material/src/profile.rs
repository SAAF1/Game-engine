use crate::MaterialError;
use serde::{Deserialize, Serialize};

fn check_bound(field: &'static str, v: f64, strict_pos: bool) -> Result<(), MaterialError> {
    let ok = v.is_finite() && if strict_pos { v > 0.0 } else { v >= 0.0 };
    if !ok {
        let reason = if strict_pos { "must be finite and > 0" } else { "must be finite and >= 0" };
        return Err(MaterialError::InvalidProperty { field, reason });
    }
    Ok(())
}

/// Primary physical failure/deformation family for a material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialClass {
    Ductile,
    AnisotropicFibrous,
    Brittle,
    WovenTensile,
    GranularSoft,
}

/// Local environmental state (`wetness` in `[0, 1]`, `temperature_c >= -273.15`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnvironmentState {
    pub wetness: f64,
    pub temperature_c: f64,
}

impl Default for EnvironmentState {
    fn default() -> Self {
        Self { wetness: 0.0, temperature_c: 15.0 }
    }
}

impl EnvironmentState {
    pub fn validate(&self) -> Result<(), MaterialError> {
        if !self.wetness.is_finite() || !(0.0..=1.0).contains(&self.wetness) {
            return Err(MaterialError::InvalidImpact("environment wetness must be finite and in [0, 1]"));
        }
        if !self.temperature_c.is_finite() || self.temperature_c < -273.15 {
            return Err(MaterialError::InvalidImpact("environment temperature_c must be finite and >= -273.15"));
        }
        Ok(())
    }

    /// Smooth freezing factor in `[0.0, 1.0]` as surface temperature drops below 0 deg C when wet.
    pub fn ice_fraction(&self) -> f64 {
        if !self.wetness.is_finite() || !self.temperature_c.is_finite() || self.temperature_c >= 0.0 {
            return 0.0;
        }
        let w = self.wetness.clamp(0.0, 1.0);
        if w <= 0.0 { 0.0 } else { (w * (-self.temperature_c / 4.0).clamp(0.0, 1.0)).clamp(0.0, 1.0) }
    }
}

/// Unified physical material profile in SI units (`kg`, `m`, `s`, `N`, `Pa`, `J`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialProfile {
    pub name: String,
    pub class: MaterialClass,
    pub density_kg_m3: f64,
    pub youngs_modulus_pa: f64,
    pub transverse_modulus_pa: f64,
    pub yield_strength_pa: f64,
    pub ultimate_strength_pa: f64,
    pub shear_strength_pa: f64,
    pub hardness_pa: f64,
    pub fracture_energy_j_m2: f64,
    pub restitution: f64,
    pub friction_dry: f64,
    pub friction_wet: f64,
    pub friction_icy: f64,
    pub moisture_density_gain: f64,
    pub wet_strength_multiplier: f64,
    pub wet_toughness_multiplier: f64,
}

/// Effective material properties after applying local [`EnvironmentState`] (wetness & freezing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectiveProperties {
    pub density_kg_m3: f64,
    pub youngs_modulus_pa: f64,
    pub transverse_modulus_pa: f64,
    pub yield_strength_pa: f64,
    pub ultimate_strength_pa: f64,
    pub shear_strength_pa: f64,
    pub hardness_pa: f64,
    pub fracture_energy_j_m2: f64,
    pub friction: f64,
}

macro_rules! define_presets {
    ($( $fn_name:ident => ($name:expr, $cls:ident, [$rho:expr, $el:expr, $et:expr, $sy:expr, $su:expr, $tau:expr, $h:expr, $gc:expr, $e:expr, $fd:expr, $fw:expr, $fi:expr, $mg:expr, $ws:expr, $wt:expr]) ),* $(,)?) => {
        $(
            pub fn $fn_name() -> Self {
                Self {
                    name: $name.into(), class: MaterialClass::$cls,
                    density_kg_m3: $rho, youngs_modulus_pa: $el, transverse_modulus_pa: $et,
                    yield_strength_pa: $sy, ultimate_strength_pa: $su, shear_strength_pa: $tau,
                    hardness_pa: $h, fracture_energy_j_m2: $gc, restitution: $e,
                    friction_dry: $fd, friction_wet: $fw, friction_icy: $fi,
                    moisture_density_gain: $mg, wet_strength_multiplier: $ws, wet_toughness_multiplier: $wt,
                }
            }
        )*
    };
}

impl MaterialProfile {
    define_presets! {
        mild_steel      => ("mild_steel",      Ductile,            [7_850.0, 200e9, 200e9, 250e6, 400e6, 230e6, 750e6, 120_000.0, 0.45, 0.55, 0.35, 0.08, 0.00, 1.00, 1.00]),
        cast_bronze     => ("cast_bronze",     Ductile,            [8_800.0, 110e9, 110e9, 140e6, 275e6, 165e6, 420e6,  65_000.0, 0.40, 0.48, 0.30, 0.08, 0.00, 1.00, 1.00]),
        white_oak       => ("white_oak",       AnisotropicFibrous, [  750.0, 12.3e9, 1.1e9, 52e6, 105e6, 13.8e6, 60e6,   6_500.0, 0.35, 0.62, 0.32, 0.09, 0.35, 0.68, 1.15]),
        scots_pine      => ("scots_pine",      AnisotropicFibrous, [  510.0, 10.0e9, 0.8e9, 38e6,  80e6,  9.8e6, 32e6,   3_800.0, 0.32, 0.58, 0.30, 0.09, 0.42, 0.65, 1.12]),
        granite         => ("granite",         Brittle,            [2_650.0,  50e9,  50e9,  12e6,  14e6,  22e6, 140e6,     120.0, 0.25, 0.70, 0.42, 0.08, 0.02, 0.94, 0.95]),
        limestone       => ("limestone",       Brittle,            [2_300.0,  30e9,  30e9, 5.5e6, 6.5e6,  11e6,  60e6,      55.0, 0.20, 0.68, 0.40, 0.08, 0.06, 0.85, 0.88]),
        soda_lime_glass => ("soda_lime_glass", Brittle,            [2_500.0,  70e9,  70e9,  33e6,  35e6,  28e6, 5.5e9,       8.0, 0.55, 0.40, 0.22, 0.06, 0.00, 0.92, 0.90]),
        earth_clay      => ("earth_clay",      GranularSoft,       [1_750.0,  45e6,  45e6, 180e3, 250e3, 120e3, 350e3,      15.0, 0.05, 0.65, 0.24, 0.10, 0.25, 0.25, 0.40]),
        packed_snow     => ("packed_snow",     GranularSoft,       [  350.0,   5e6,   5e6,  25e3,  40e3,  20e3,  60e3,       3.0, 0.02, 0.30, 0.18, 0.07, 0.50, 0.60, 0.70]),
    }

    pub fn from_ron(text: &str) -> Result<Self, MaterialError> {
        let profile: Self = ron::from_str(text)?;
        profile.validate()?;
        Ok(profile)
    }

    pub fn validate(&self) -> Result<(), MaterialError> {
        for (f, v) in [
            ("density_kg_m3", self.density_kg_m3),
            ("youngs_modulus_pa", self.youngs_modulus_pa),
            ("transverse_modulus_pa", self.transverse_modulus_pa),
            ("yield_strength_pa", self.yield_strength_pa),
            ("ultimate_strength_pa", self.ultimate_strength_pa),
            ("shear_strength_pa", self.shear_strength_pa),
            ("hardness_pa", self.hardness_pa),
            ("fracture_energy_j_m2", self.fracture_energy_j_m2),
            ("wet_strength_multiplier", self.wet_strength_multiplier),
            ("wet_toughness_multiplier", self.wet_toughness_multiplier),
        ] {
            check_bound(f, v, true)?;
        }
        if self.ultimate_strength_pa < self.yield_strength_pa {
            return Err(MaterialError::InvalidProperty {
                field: "ultimate_strength_pa",
                reason: "must be >= yield_strength_pa",
            });
        }
        if !self.restitution.is_finite() || !(0.0..=1.0).contains(&self.restitution) {
            return Err(MaterialError::InvalidProperty { field: "restitution", reason: "must be in [0, 1]" });
        }
        for (f, v) in [
            ("friction_dry", self.friction_dry),
            ("friction_wet", self.friction_wet),
            ("friction_icy", self.friction_icy),
            ("moisture_density_gain", self.moisture_density_gain),
        ] {
            check_bound(f, v, false)?;
        }
        Ok(())
    }

    /// Computes effective physical constants under the given [`EnvironmentState`].
    pub fn effective(&self, env: EnvironmentState) -> EffectiveProperties {
        let w = if env.wetness.is_finite() { env.wetness.clamp(0.0, 1.0) } else { 0.0 };
        let ice = env.ice_fraction();
        let wet_f = self.friction_dry + w * (self.friction_wet - self.friction_dry);
        let mut s_scale = 1.0 + w * (self.wet_strength_multiplier - 1.0);
        let mut t_scale = 1.0 + w * (self.wet_toughness_multiplier - 1.0);
        if ice > 0.0 {
            if self.class == MaterialClass::GranularSoft {
                s_scale *= 1.0 + 4.0 * ice;
            }
            t_scale *= 1.0 - 0.25 * ice;
        }
        let m_scale = (1.0 + 0.5 * (s_scale - 1.0)).max(0.2);

        EffectiveProperties {
            density_kg_m3: self.density_kg_m3 * (1.0 + w * self.moisture_density_gain),
            youngs_modulus_pa: self.youngs_modulus_pa * m_scale,
            transverse_modulus_pa: self.transverse_modulus_pa * m_scale,
            yield_strength_pa: self.yield_strength_pa * s_scale,
            ultimate_strength_pa: self.ultimate_strength_pa * s_scale,
            shear_strength_pa: self.shear_strength_pa * s_scale,
            hardness_pa: self.hardness_pa * s_scale,
            fracture_energy_j_m2: (self.fracture_energy_j_m2 * t_scale).max(1e-12),
            friction: wet_f + ice * (self.friction_icy - wet_f),
        }
    }
}
