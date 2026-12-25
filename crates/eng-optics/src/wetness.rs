//! Physically-based wet surface appearance (Lekner & Dorf 1988) and exact piecewise-analytical
//! wetting/drying integrator driven by `eng-env` precipitation, shade drying, solar radiation, and sea spray.

use crate::error::{OpticsError, check_range, check_vec3_range, parse_ron};
use crate::solar::smoothstep;
use eng_env::{Surface, Weather};
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Normal-incidence Fresnel reflectance `F0 = ((n - 1)/(n + 1))^2` of pure water (`n = 1.333`).
pub const WATER_F0: f64 = 0.020_373_187_84;
const REC709_LUMA: DVec3 = DVec3::new(0.212_672_9, 0.715_152_2, 0.072_175_0);
fn default_one() -> f64 {
    1.0
}

/// Material-specific wet-surface darkening, micro-roughness, clearcoat, and water-holding parameters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceWetnessSpec {
    pub porosity_darkening_k: f64,
    pub wet_roughness: f64,
    pub max_clearcoat: f64,
    pub clearcoat_roughness: f64,
    pub water_capacity_mm: f64,
    pub drainage_mm_h: f64,
    #[serde(default = "default_one")]
    pub solar_drying_efficiency: f64,
}

impl Default for SurfaceWetnessSpec {
    fn default() -> Self {
        Self::weathered_oak()
    }
}

impl SurfaceWetnessSpec {
    const fn preset(k: f64, wr: f64, cc: f64, ccr: f64, cap: f64, drain: f64, solar: f64) -> Self {
        Self {
            porosity_darkening_k: k,
            wet_roughness: wr,
            max_clearcoat: cc,
            clearcoat_roughness: ccr,
            water_capacity_mm: cap,
            drainage_mm_h: drain,
            solar_drying_efficiency: solar,
        }
    }

    pub fn weathered_oak() -> Self {
        Self::preset(0.52, 0.09, 0.82, 0.05, 1.5, 0.8, 1.0)
    }
    pub fn porous_stone() -> Self {
        Self::preset(0.58, 0.08, 0.85, 0.04, 2.0, 0.6, 1.0)
    }
    pub fn painted_surface() -> Self {
        Self::preset(0.12, 0.05, 0.85, 0.04, 0.45, 1.8, 1.0)
    }
    pub fn woven_canvas() -> Self {
        Self::preset(0.46, 0.32, 0.25, 0.14, 1.2, 0.5, 1.15)
    }

    pub fn from_ron(text: &str) -> Result<Self, OpticsError> {
        let spec: Self = parse_ron(text)?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), OpticsError> {
        check_range("wetness.porosity_darkening_k", self.porosity_darkening_k, 0.0, 2.5)?;
        check_range("wetness.wet_roughness", self.wet_roughness, 0.02, 0.8)?;
        check_range("wetness.max_clearcoat", self.max_clearcoat, 0.0, 1.0)?;
        check_range("wetness.clearcoat_roughness", self.clearcoat_roughness, 0.01, 0.5)?;
        check_range("wetness.water_capacity_mm", self.water_capacity_mm, 0.05, 50.0)?;
        check_range("wetness.drainage_mm_h", self.drainage_mm_h, 0.0, 100.0)?;
        check_range("wetness.solar_drying_efficiency", self.solar_drying_efficiency, 0.0, 3.0)
    }
}

/// Evaluated wet-surface PBR response ready for material uniform upload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WetMaterialResponse {
    pub wetness: f64,
    pub albedo_linear: DVec3,
    pub roughness: f64,
    pub clearcoat: f64,
    pub clearcoat_roughness: f64,
    pub water_f0: f64,
    pub luma_ratio: f64,
}

/// Evaluates physically-based wet PBR material properties via Lekner & Dorf (1988).
pub fn evaluate_wet_surface(
    dry_albedo_linear: DVec3,
    dry_roughness: f64,
    dry_clearcoat: f64,
    wetness: f64,
    spec: &SurfaceWetnessSpec,
) -> Result<WetMaterialResponse, OpticsError> {
    spec.validate()?;
    check_vec3_range("dry_albedo_linear", dry_albedo_linear, 0.0, 1.0)?;
    check_range("dry_roughness", dry_roughness, 0.0, 1.0)?;
    check_range("dry_clearcoat", dry_clearcoat, 0.0, 1.0)?;
    check_range("wetness", wetness, 0.0, 1.0)?;

    let power = 1.0 + spec.porosity_darkening_k * wetness;
    let darken = |c: f64| {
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
    let coat_blend = smoothstep(0.10, 1.0, wetness);
    let dry_luma = dry_albedo_linear.dot(REC709_LUMA);

    Ok(WetMaterialResponse {
        wetness,
        albedo_linear,
        roughness: dry_roughness
            + (spec.wet_roughness.min(dry_roughness) - dry_roughness) * smoothstep(0.0, 1.0, wetness),
        clearcoat: dry_clearcoat + (dry_clearcoat.max(spec.max_clearcoat) - dry_clearcoat) * coat_blend,
        clearcoat_roughness: (spec.clearcoat_roughness + 0.08 * (1.0 - coat_blend)).clamp(0.01, 1.0),
        water_f0: WATER_F0,
        luma_ratio: if dry_luma > 1e-12 { albedo_linear.dot(REC709_LUMA) / dry_luma } else { 1.0 },
    })
}

/// Estimates wind-driven marine spray wetting rate (mm/h) over [`Surface::Sea`].
pub fn sea_spray_wetting_mm_h(surface: Surface, wind_speed_10m: f64, height_above_surface_m: f64) -> f64 {
    if !wind_speed_10m.is_finite() || !height_above_surface_m.is_finite() {
        return 0.0;
    }
    match surface {
        Surface::Sea if wind_speed_10m > 8.0 => {
            0.008 * libm::pow(wind_speed_10m - 8.0, 2.2) * libm::exp(-height_above_surface_m.max(0.0) / 10.0)
        }
        _ => 0.0,
    }
}

/// Stateful per-surface water-film integrator driven by `eng-env` rain, drying, solar heating, and spray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceWetnessState {
    spec: SurfaceWetnessSpec,
    water_film_mm: f64,
}

impl SurfaceWetnessState {
    pub fn new(spec: SurfaceWetnessSpec) -> Result<Self, OpticsError> {
        spec.validate()?;
        Ok(Self { spec, water_film_mm: 0.0 })
    }

    pub fn with_initial_wetness(spec: SurfaceWetnessSpec, initial_wetness: f64) -> Result<Self, OpticsError> {
        spec.validate()?;
        check_range("initial_wetness", initial_wetness, 0.0, 1.0)?;
        Ok(Self { spec, water_film_mm: initial_wetness * spec.water_capacity_mm })
    }

    pub fn spec(&self) -> SurfaceWetnessSpec {
        self.spec
    }
    pub fn water_film_mm(&self) -> f64 {
        self.water_film_mm
    }
    pub fn wetness(&self) -> f64 {
        (self.water_film_mm / self.spec.water_capacity_mm).clamp(0.0, 1.0)
    }

    /// Advances the surface water balance by `dt_s` seconds via exact piecewise-analytical ODE integration.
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

        let solar_evap =
            (sun_horizontal_lux / 115.0 * 0.30 * 3600.0 / 2.45e6) * self.spec.solar_drying_efficiency * exposure;
        let net_flux = (weather.rain_mm_h + spray_mm_h) * exposure - (weather.drying_mm_h + solar_evap);
        let (cap, f_pore, k_drain) = (
            self.spec.water_capacity_mm,
            0.65 * self.spec.water_capacity_mm,
            self.spec.drainage_mm_h / (0.35 * self.spec.water_capacity_mm),
        );
        let (mut dt_h, mut f) = (dt_s / 3600.0, self.water_film_mm);

        if f < f_pore {
            if net_flux > 0.0 && (f_pore - f) < net_flux * dt_h {
                dt_h -= (f_pore - f) / net_flux;
                f = f_pore;
            } else {
                f += net_flux * dt_h;
                dt_h = 0.0;
            }
        }
        if dt_h > 0.0 {
            if k_drain <= 1e-12 || (net_flux < 0.0 && f <= f_pore) {
                f += net_flux * dt_h;
            } else {
                let f_eq = f_pore + net_flux / k_drain;
                let t_cross =
                    if net_flux < 0.0 { libm::log((f - f_eq) / (f_pore - f_eq)) / k_drain } else { f64::INFINITY };
                f = if t_cross < dt_h {
                    f_pore + net_flux * (dt_h - t_cross)
                } else {
                    f_eq + (f - f_eq) * libm::exp(-k_drain * dt_h)
                };
            }
        }
        self.water_film_mm = f.clamp(0.0, cap);
        Ok(self.wetness())
    }

    pub fn evaluate(
        &self,
        dry_albedo_linear: DVec3,
        dry_roughness: f64,
        dry_clearcoat: f64,
    ) -> Result<WetMaterialResponse, OpticsError> {
        evaluate_wet_surface(dry_albedo_linear, dry_roughness, dry_clearcoat, self.wetness(), &self.spec)
    }
}
