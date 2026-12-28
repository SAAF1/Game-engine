//! Physically-based wet surface appearance (Lekner & Dorf 1988) and stateful
//! wetting/drying integrator driven by `eng-env` precipitation, shade drying, solar radiation, and sea spray.
//!
//! # Published References
//! - J. Lekner & M. C. Dorf (1988), *Why some things are darker when wet*, Applied Optics 27(7): 1278–1280.
//! - H. L. Penman (1948), *Natural evaporation from open water, bare soil and grass*, Proc. R. Soc. A 193: 120–145
//!   (shade drying supplied by `eng-env::Weather::drying_mm_h`, augmented here with radiative solar drying).

use crate::error::{OpticsError, check_range, check_rgb_unit};
use crate::solar::smoothstep;
use eng_env::{Surface, Weather};
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Normal-incidence Fresnel reflectance `F0 = ((n - 1)/(n + 1))^2` of pure water (`n = 1.333`).
pub const WATER_F0: f64 = 0.020_373_187_84;

/// Material-specific wet-surface darkening, micro-roughness, clearcoat, and water-holding parameters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceWetnessSpec {
    /// Lekner-Dorf porosity darkening exponent `k` in `albedo_wet = albedo_dry^(1 + k * w)`.
    /// Porous timber/stone: `0.45–0.65` (~35–55% darkening when soaked);
    /// painted/sealed hull: `0.08–0.18` (~10–18% darkening).
    pub porosity_darkening_k: f64,
    /// Target micro-roughness of a saturated water film (`0.05–0.12` for glossy wet wood/stone).
    pub wet_roughness: f64,
    /// Peak Fresnel clearcoat weight as water film/puddling saturates (`~0.80–0.85`).
    pub max_clearcoat: f64,
    /// Roughness of the specular water clearcoat lobe (`~0.04–0.08`).
    pub clearcoat_roughness: f64,
    /// Water film & pore holding capacity at `wetness = 1.0`, millimetres of liquid water (`1 mm = 1 kg/m²`).
    pub water_capacity_mm: f64,
    /// Gravity runoff drainage rate once free surface water exceeds pore saturation, mm/h.
    pub drainage_mm_h: f64,
    /// Scalar multiplier on radiative solar evaporation (`1.0` = nominal exposed horizontal deck/ground).
    #[serde(default = "default_one")]
    pub solar_drying_efficiency: f64,
}

fn default_one() -> f64 {
    1.0
}

impl Default for SurfaceWetnessSpec {
    fn default() -> Self {
        Self::weathered_oak()
    }
}

impl SurfaceWetnessSpec {
    /// Weathered ship-deck oak planking: strong porous darkening (~40–50%), glossy wet film.
    pub fn weathered_oak() -> Self {
        Self {
            porosity_darkening_k: 0.52,
            wet_roughness: 0.09,
            max_clearcoat: 0.82,
            clearcoat_roughness: 0.05,
            water_capacity_mm: 1.5,
            drainage_mm_h: 0.8,
            solar_drying_efficiency: 1.0,
        }
    }

    /// Rough porous masonry / cobblestone: deep Lekner-Dorf TIR darkening (~45–55%), high puddle clearcoat.
    pub fn porous_stone() -> Self {
        Self {
            porosity_darkening_k: 0.58,
            wet_roughness: 0.08,
            max_clearcoat: 0.85,
            clearcoat_roughness: 0.04,
            water_capacity_mm: 2.0,
            drainage_mm_h: 0.6,
            solar_drying_efficiency: 1.0,
        }
    }

    /// Painted or varnished hull timber / sealed metal: minimal diffuse darkening, sharp mirror-like water film.
    pub fn painted_hull() -> Self {
        Self {
            porosity_darkening_k: 0.12,
            wet_roughness: 0.05,
            max_clearcoat: 0.85,
            clearcoat_roughness: 0.04,
            water_capacity_mm: 0.45,
            drainage_mm_h: 1.8,
            solar_drying_efficiency: 1.0,
        }
    }

    /// Woven linen/hemp canvas sailcloth: noticeable darkening when soaked, matte fiber texture limits clearcoat.
    pub fn canvas_sail() -> Self {
        Self {
            porosity_darkening_k: 0.46,
            wet_roughness: 0.32,
            max_clearcoat: 0.25,
            clearcoat_roughness: 0.14,
            water_capacity_mm: 1.2,
            drainage_mm_h: 0.5,
            solar_drying_efficiency: 1.15,
        }
    }

    /// Parses and validates a [`SurfaceWetnessSpec`] from RON text.
    pub fn from_ron(text: &str) -> Result<Self, OpticsError> {
        let spec: Self = ron::from_str(text).map_err(|e| OpticsError::ParseRon(e.to_string()))?;
        spec.validate()?;
        Ok(spec)
    }

    /// Validates all parameters against physical bounds.
    pub fn validate(&self) -> Result<(), OpticsError> {
        check_range("wetness.porosity_darkening_k", self.porosity_darkening_k, 0.0, 2.5)?;
        check_range("wetness.wet_roughness", self.wet_roughness, 0.02, 0.8)?;
        check_range("wetness.max_clearcoat", self.max_clearcoat, 0.0, 1.0)?;
        check_range("wetness.clearcoat_roughness", self.clearcoat_roughness, 0.01, 0.5)?;
        check_range("wetness.water_capacity_mm", self.water_capacity_mm, 0.05, 50.0)?;
        check_range("wetness.drainage_mm_h", self.drainage_mm_h, 0.0, 100.0)?;
        check_range("wetness.solar_drying_efficiency", self.solar_drying_efficiency, 0.0, 3.0)?;
        Ok(())
    }
}

/// Evaluated wet-surface PBR response ready for material uniform upload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WetMaterialResponse {
    /// Normalized wetness `[0.0, 1.0]` (`0.0` = bone dry, `1.0` = saturated film/puddle).
    pub wetness: f64,
    /// Lekner-Dorf darkened linear sRGB diffuse albedo (`albedo_dry^(1 + k * w)`).
    pub albedo_linear: DVec3,
    /// Effective PBR micro-roughness smoothly lowered toward `wet_roughness`.
    pub roughness: f64,
    /// Fresnel water-film clearcoat weight `[0.0, 1.0]`.
    pub clearcoat: f64,
    /// Roughness of the clearcoat water layer.
    pub clearcoat_roughness: f64,
    /// Normal-incidence Fresnel `F0` of water (`~0.0204`).
    pub water_f0: f64,
    /// Relative linear luminance ratio `luma(albedo_wet) / luma(albedo_dry)` (`1.0` when dry).
    pub luma_ratio: f64,
}

/// Evaluates physically-based wet PBR material properties from dry parameters and normalized wetness `w ∈ [0, 1]`.
///
/// Follows Lekner & Dorf (1988) total-internal-reflection darkening `albedo_wet = albedo_dry^(1 + k * w)`,
/// smooth micro-roughness reduction toward the thin water film, and Fresnel clearcoat buildup.
pub fn evaluate_wet_surface(
    dry_albedo_linear: DVec3,
    dry_roughness: f64,
    dry_clearcoat: f64,
    wetness: f64,
    spec: &SurfaceWetnessSpec,
) -> Result<WetMaterialResponse, OpticsError> {
    spec.validate()?;
    check_rgb_unit("dry_albedo_linear", dry_albedo_linear)?;
    check_range("dry_roughness", dry_roughness, 0.0, 1.0)?;
    check_range("dry_clearcoat", dry_clearcoat, 0.0, 1.0)?;
    check_range("wetness", wetness, 0.0, 1.0)?;

    let power = 1.0 + spec.porosity_darkening_k * wetness;
    let darken = |c: f64| -> f64 {
        if c <= 0.0 {
            0.0
        } else if wetness == 0.0 {
            c
        } else {
            libm::pow(c, power)
        }
    };

    let albedo_linear =
        DVec3::new(darken(dry_albedo_linear.x), darken(dry_albedo_linear.y), darken(dry_albedo_linear.z));

    // Water fills pores first, then smooths micro-roughness and builds a specular clearcoat film.
    let film_blend = smoothstep(0.0, 1.0, wetness);
    let target_roughness = spec.wet_roughness.min(dry_roughness);
    let roughness = dry_roughness + (target_roughness - dry_roughness) * film_blend;

    let clearcoat_blend = smoothstep(0.10, 1.0, wetness);
    let target_clearcoat = dry_clearcoat.max(spec.max_clearcoat);
    let clearcoat = dry_clearcoat + (target_clearcoat - dry_clearcoat) * clearcoat_blend;
    let clearcoat_roughness = (spec.clearcoat_roughness + 0.08 * (1.0 - clearcoat_blend)).clamp(0.01, 1.0);

    let dry_luma = rec709_luma(dry_albedo_linear);
    let wet_luma = rec709_luma(albedo_linear);
    let luma_ratio = if dry_luma > 1e-12 { wet_luma / dry_luma } else { 1.0 };

    Ok(WetMaterialResponse {
        wetness,
        albedo_linear,
        roughness,
        clearcoat,
        clearcoat_roughness,
        water_f0: WATER_F0,
        luma_ratio,
    })
}

/// Estimates wind-driven marine spray wetting rate (mm/h) at `height_above_surface_m` over [`Surface::Sea`].
///
/// Strictly `0.0` over [`Surface::Land`] or when `wind_speed_10m <= 8.0 m/s`.
pub fn sea_spray_wetting_mm_h(surface: Surface, wind_speed_10m: f64, height_above_surface_m: f64) -> f64 {
    match surface {
        Surface::Sea => {
            let excess = (wind_speed_10m - 8.0).max(0.0);
            if excess <= 0.0 {
                return 0.0;
            }
            let h = height_above_surface_m.max(0.0);
            // Spray concentration falls rapidly with elevation above wave crests (~10 m e-folding height).
            let height_decay = libm::exp(-h / 10.0);
            0.008 * libm::pow(excess, 2.2) * height_decay
        }
        Surface::Land { .. } => 0.0,
    }
}

/// Stateful per-surface water-film integrator driven by `eng-env` rain, shade drying, solar heating, and spray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceWetnessState {
    spec: SurfaceWetnessSpec,
    water_film_mm: f64,
}

impl SurfaceWetnessState {
    /// Creates a bone-dry [`SurfaceWetnessState`] for `spec`.
    pub fn new(spec: SurfaceWetnessSpec) -> Result<Self, OpticsError> {
        spec.validate()?;
        Ok(Self { spec, water_film_mm: 0.0 })
    }

    /// Creates a [`SurfaceWetnessState`] initialized at normalized wetness `initial_wetness ∈ [0, 1]`.
    pub fn with_initial_wetness(spec: SurfaceWetnessSpec, initial_wetness: f64) -> Result<Self, OpticsError> {
        spec.validate()?;
        check_range("initial_wetness", initial_wetness, 0.0, 1.0)?;
        Ok(Self { spec, water_film_mm: initial_wetness * spec.water_capacity_mm })
    }

    /// Returns the material [`SurfaceWetnessSpec`].
    pub fn spec(&self) -> SurfaceWetnessSpec {
        self.spec
    }

    /// Current liquid water film thickness on/in the surface, millimetres.
    pub fn water_film_mm(&self) -> f64 {
        self.water_film_mm
    }

    /// Current normalized wetness `[0.0, 1.0]`.
    pub fn wetness(&self) -> f64 {
        (self.water_film_mm / self.spec.water_capacity_mm).clamp(0.0, 1.0)
    }

    /// Advances the surface water balance by `dt_s` seconds and returns the updated normalized wetness `[0, 1]`.
    ///
    /// - `weather`: local `eng-env` [`Weather`] (`rain_mm_h` wets, `drying_mm_h` evaporates in shade).
    /// - `sun_horizontal_lux`: horizontal direct + diffuse solar illuminance (lux) driving radiative drying.
    /// - `spray_mm_h`: additional liquid water flux from marine spray or splash (mm/h).
    /// - `exposure`: sky/rain exposure factor `[0.0, 1.0]` (`1.0` = open horizontal deck/ground, `0.0` = sheltered).
    pub fn step(
        &mut self,
        dt_s: f64,
        weather: &Weather,
        sun_horizontal_lux: f64,
        spray_mm_h: f64,
        exposure: f64,
    ) -> Result<f64, OpticsError> {
        check_range("dt_s", dt_s, 0.0, 86_400.0)?;
        check_range("weather.rain_mm_h", weather.rain_mm_h, 0.0, 500.0)?;
        check_range("weather.drying_mm_h", weather.drying_mm_h, 0.0, 100.0)?;
        check_range("sun_horizontal_lux", sun_horizontal_lux, 0.0, 250_000.0)?;
        check_range("spray_mm_h", spray_mm_h, 0.0, 500.0)?;
        check_range("exposure", exposure, 0.0, 1.0)?;

        if dt_s == 0.0 {
            return Ok(self.wetness());
        }

        let inflow_mm_h = (weather.rain_mm_h + spray_mm_h) * exposure;

        // Radiative solar evaporation:
        // Broadband daylight luminous efficacy ~115 lm/W; absorbed radiative fraction ~0.30;
        // latent heat of vaporization L_v = 2.45e6 J/kg (1 mm water = 1 kg/m²).
        let irradiance_w_m2 = sun_horizontal_lux / 115.0;
        let solar_drying_mm_h =
            (irradiance_w_m2 * 0.30 * 3600.0 / 2.45e6) * self.spec.solar_drying_efficiency * exposure;

        let evap_mm_h = weather.drying_mm_h + solar_drying_mm_h;

        let w = self.wetness();
        let excess_film = ((w - 0.65) / 0.35).clamp(0.0, 1.0);
        let drainage_mm_h = self.spec.drainage_mm_h * excess_film;

        let net_rate_mm_h = inflow_mm_h - evap_mm_h - drainage_mm_h;
        let dt_h = dt_s / 3600.0;
        self.water_film_mm = (self.water_film_mm + net_rate_mm_h * dt_h).clamp(0.0, self.spec.water_capacity_mm);

        Ok(self.wetness())
    }

    /// Evaluates the wet PBR response for a dry material using this state's current wetness.
    pub fn evaluate(
        &self,
        dry_albedo_linear: DVec3,
        dry_roughness: f64,
        dry_clearcoat: f64,
    ) -> Result<WetMaterialResponse, OpticsError> {
        evaluate_wet_surface(dry_albedo_linear, dry_roughness, dry_clearcoat, self.wetness(), &self.spec)
    }
}

fn rec709_luma(rgb: DVec3) -> f64 {
    0.212_672_9 * rgb.x + 0.715_152_2 * rgb.y + 0.072_175_0 * rgb.z
}
