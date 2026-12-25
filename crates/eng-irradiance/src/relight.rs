//! Microsecond live relighting solver for precomputed [`BakedSample`]s and [`ProbeGrid`]s.
//!
//! Converts live atmospheric/sun/local-light state ([`LightEnvironment`]) into ready-to-evaluate
//! Order-2 [`Sh9`] irradiance probes without any runtime ray tracing.

use crate::bake::{BakedSample, BounceLobe, ProbeGrid, trilinear_coords};
use crate::error::{
    IrradianceError, validate_range, validate_rgb_non_negative, validate_unit_dir, validate_vec3_finite,
};
use crate::math::{normalize_or, smoothstep};
use crate::sh::{K0, SH9_COUNT, Sh9, eval_sh9_unit};
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Non-negative band-1 window weight for directional irradiance impulse projection (`H(mu) > 0` everywhere).
const NONNEG_IMPULSE_W1: f64 = 0.80;
/// Non-negative band-2 window weight for directional irradiance impulse projection (`H(mu) > 0` everywhere).
const NONNEG_IMPULSE_W2: f64 = 0.55;

/// A local omnidirectional point light (e.g. lantern, torch, hearth, work lamp).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointLightSpec {
    /// World-space light position in metres.
    pub position: DVec3,
    /// Linear RGB radiant intensity in `W / sr` (irradiance at 1 m is `intensity_rgb / (1 + soft_radius^2)`).
    pub intensity_rgb: DVec3,
    /// Smooth falloff cutoff distance in metres (`> 0`).
    pub range: f64,
    /// Softening radius in metres preventing inverse-square singularities near `d = 0` (`> 0`).
    pub soft_radius: f64,
}

impl PointLightSpec {
    /// Creates a new point light with default softening radius `0.25 m`.
    #[inline]
    pub const fn new(position: DVec3, intensity_rgb: DVec3, range: f64) -> Self {
        Self { position, intensity_rgb, range, soft_radius: 0.25 }
    }

    /// Validates all parameters of this point light.
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_vec3_finite("point_light.position", self.position)?;
        validate_rgb_non_negative("point_light.intensity_rgb", self.intensity_rgb)?;
        validate_range("point_light.range", self.range, 1e-4, 1.0e5)?;
        validate_range("point_light.soft_radius", self.soft_radius, 1e-4, 1.0e3)?;
        Ok(())
    }
}

/// Live lighting environment driving per-frame probe relighting.
///
/// Designed to plug directly into atmospheric/optics outputs (sun direction & irradiance, sky
/// radiance SH, ground radiance, and active local point lights).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightEnvironment {
    /// Unit direction pointing *toward* the sun (right-handed Y-up).
    pub sun_dir: DVec3,
    /// Direct solar normal-incidence irradiance (`W / m^2`, linear RGB, `>= 0`).
    pub sun_rgb: DVec3,
    /// Incident sky + ground **radiance** environment projected into Order-2 SH (`W / (m^2 sr)`).
    pub sky_sh: Sh9,
    /// Uniform lower-hemisphere ground radiance (`W / (m^2 sr)`, linear RGB, `>= 0`).
    pub ground_rgb: DVec3,
    /// Active local point lights (lanterns, torches, interior lamps).
    pub local_lights: Vec<PointLightSpec>,
    /// Global multiplier on 1st-bounce surface transfer (`1.0` = physically conserved single bounce).
    pub bounce_gain: f64,
}

impl Default for LightEnvironment {
    fn default() -> Self {
        let zenith = DVec3::new(0.25, 0.45, 0.90);
        let horizon = DVec3::new(0.65, 0.78, 0.95);
        let ground = DVec3::new(0.12, 0.14, 0.16);
        Self {
            sun_dir: normalize_or(DVec3::new(0.4, 0.8, 0.45), DVec3::Y),
            sun_rgb: DVec3::new(3.2, 2.9, 2.5),
            sky_sh: Sh9::project_hemisphere_sky(zenith, horizon, ground),
            ground_rgb: ground,
            local_lights: Vec::new(),
            bounce_gain: 1.0,
        }
    }
}

impl LightEnvironment {
    /// Convenience constructor building a `LightEnvironment` from analytical sky/ground colors and
    /// direct sun parameters.
    pub fn from_sky_and_sun(
        sun_dir: DVec3,
        sun_rgb: DVec3,
        zenith_rgb: DVec3,
        horizon_rgb: DVec3,
        ground_rgb: DVec3,
    ) -> Self {
        Self {
            sun_dir: normalize_or(sun_dir, DVec3::Y),
            sun_rgb,
            sky_sh: Sh9::project_hemisphere_sky(zenith_rgb, horizon_rgb, ground_rgb),
            ground_rgb,
            local_lights: Vec::new(),
            bounce_gain: 1.0,
        }
    }

    /// Deserializes and validates a `LightEnvironment` from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, IrradianceError> {
        let env: Self = ron::from_str(ron_str)?;
        env.validate()?;
        Ok(env)
    }

    /// Serializes this `LightEnvironment` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, IrradianceError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates all fields and every local point light.
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_unit_dir("light_environment.sun_dir", self.sun_dir)?;
        validate_rgb_non_negative("light_environment.sun_rgb", self.sun_rgb)?;
        self.sky_sh.validate()?;
        validate_rgb_non_negative("light_environment.ground_rgb", self.ground_rgb)?;
        validate_range("light_environment.bounce_gain", self.bounce_gain, 0.0, 4.0)?;
        for light in &self.local_lights {
            light.validate()?;
        }
        Ok(())
    }
}

/// Decomposed live irradiance components produced by [`relight_sample_breakdown`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RelightBreakdown {
    /// Direct sky/environment irradiance transmitted through unoccluded visibility.
    pub sky: Sh9,
    /// 1st-bounce irradiance driven by live sunlight illuminating nearby occluding geometry.
    pub sun_bounce: Sh9,
    /// 1st-bounce irradiance driven by ambient sky light illuminating nearby occluding geometry.
    pub sky_bounce: Sh9,
    /// Irradiance from local point lights (lanterns, torches, lamps).
    pub local_lights: Sh9,
}

impl RelightBreakdown {
    /// Combines all irradiance terms into a single `Sh9` irradiance probe.
    #[inline]
    pub fn total(&self) -> Sh9 {
        self.sky + self.sun_bounce + self.sky_bounce + self.local_lights
    }
}

/// Relit 3D irradiance probe grid ready for fast runtime trilinear queries or GPU buffer upload.
#[derive(Clone, Debug, PartialEq)]
pub struct LitProbeGrid {
    /// World-space minimum corner of the grid in metres.
    pub origin: DVec3,
    /// World-space grid dimensions `(dx, dy, dz)` in metres.
    pub extent: DVec3,
    /// Probe counts `[nx, ny, nz]` along X, Y, Z.
    pub dims: [usize; 3],
    /// Flat row-major array of cosine-convolved irradiance `Sh9` probes.
    pub probes: Vec<Sh9>,
}

impl LitProbeGrid {
    /// Creates an empty (all-zero) `LitProbeGrid` matching the geometry of `grid`.
    pub fn allocate_for(grid: &ProbeGrid) -> Self {
        Self { origin: grid.origin, extent: grid.extent, dims: grid.dims, probes: vec![Sh9::ZERO; grid.samples.len()] }
    }

    /// Returns a slice of all relit `Sh9` irradiance probes.
    #[inline]
    pub fn probes(&self) -> &[Sh9] {
        &self.probes
    }

    /// Computes the flat index for grid coordinates `(x, y, z)`.
    #[inline]
    pub const fn probe_index(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.dims[1] + y) * self.dims[0] + x
    }

    /// Returns the relit irradiance probe at grid coordinates `(x, y, z)`.
    #[inline]
    pub fn probe_at(&self, x: usize, y: usize, z: usize) -> &Sh9 {
        &self.probes[self.probe_index(x, y, z)]
    }

    /// Exact trilinear interpolation of the relit irradiance `Sh9` at world-space `position`
    /// (clamped smoothly to the grid bounds).
    #[inline]
    pub fn sample_sh(&self, position: DVec3) -> Sh9 {
        let (x0, x1, tx, y0, y1, ty, z0, z1, tz) = trilinear_coords(self.origin, self.extent, self.dims, position);

        let ux = 1.0 - tx;
        let uy = 1.0 - ty;
        let uz = 1.0 - tz;

        let w000 = ux * uy * uz;
        let w100 = tx * uy * uz;
        let w010 = ux * ty * uz;
        let w110 = tx * ty * uz;
        let w001 = ux * uy * tz;
        let w101 = tx * uy * tz;
        let w011 = ux * ty * tz;
        let w111 = tx * ty * tz;

        let c000 = &self.probe_at(x0, y0, z0).coeffs;
        let c100 = &self.probe_at(x1, y0, z0).coeffs;
        let c010 = &self.probe_at(x0, y1, z0).coeffs;
        let c110 = &self.probe_at(x1, y1, z0).coeffs;
        let c001 = &self.probe_at(x0, y0, z1).coeffs;
        let c101 = &self.probe_at(x1, y0, z1).coeffs;
        let c011 = &self.probe_at(x0, y1, z1).coeffs;
        let c111 = &self.probe_at(x1, y1, z1).coeffs;

        Sh9 {
            coeffs: core::array::from_fn(|i| {
                c000[i] * w000
                    + c100[i] * w100
                    + c010[i] * w010
                    + c110[i] * w110
                    + c001[i] * w001
                    + c101[i] * w101
                    + c011[i] * w011
                    + c111[i] * w111
            }),
        }
    }

    /// Evaluates trilinearly interpolated diffuse irradiance (`W / m^2`, clamped `>= 0`) at
    /// world-space `position` for surface normal `normal`.
    #[inline]
    pub fn sample_irradiance(&self, position: DVec3, normal: DVec3) -> DVec3 {
        self.sample_sh(position).evaluate_clamped(normal)
    }
}

/// Evaluates diffuse irradiance (`W / m^2`) at world-space `position` and surface `normal` by
/// trilinearly interpolating a relit [`LitProbeGrid`].
#[inline]
pub fn sample_probe_grid(grid: &LitProbeGrid, position: DVec3, normal: DVec3) -> DVec3 {
    grid.sample_irradiance(position, normal)
}

/// Precomputed per-frame environment invariants shared across all probes in a grid relight pass.
struct PreparedEnvironment<'a> {
    env: &'a LightEnvironment,
    sun_dir: DVec3,
    sky_irradiance_sh: Sh9,
    has_sun: bool,
    has_sky: bool,
}

impl<'a> PreparedEnvironment<'a> {
    #[inline]
    fn new(env: &'a LightEnvironment) -> Self {
        let sun_dir = normalize_or(env.sun_dir, DVec3::Y);
        let sky_irradiance_sh = env.sky_sh.convolve_cosine();
        let has_sun = env.sun_rgb.x > 0.0 || env.sun_rgb.y > 0.0 || env.sun_rgb.z > 0.0;
        let has_sky = env.sky_sh.coeffs.iter().any(|c| c.x != 0.0 || c.y != 0.0 || c.z != 0.0);
        Self { env, sun_dir, sky_irradiance_sh, has_sun, has_sky }
    }
}

/// Relights a single [`BakedSample`] into a decomposed [`RelightBreakdown`] of irradiance `Sh9` terms.
pub fn relight_sample_breakdown(sample: &BakedSample, env: &LightEnvironment) -> RelightBreakdown {
    let prep = PreparedEnvironment::new(env);
    relight_sample_prepared(sample, &prep)
}

/// Relights a single [`BakedSample`] into a live Order-2 [`Sh9`] irradiance probe.
#[inline]
pub fn relight_sample(sample: &BakedSample, env: &LightEnvironment) -> Sh9 {
    let prep = PreparedEnvironment::new(env);
    relight_sample_fast(sample, &prep)
}

/// Relights every probe in `grid` into a newly allocated [`LitProbeGrid`].
pub fn relight_grid(grid: &ProbeGrid, env: &LightEnvironment) -> LitProbeGrid {
    let prep = PreparedEnvironment::new(env);
    let mut probes = Vec::with_capacity(grid.samples.len());
    for sample in &grid.samples {
        probes.push(relight_sample_fast(sample, &prep));
    }
    LitProbeGrid { origin: grid.origin, extent: grid.extent, dims: grid.dims, probes }
}

/// Relights every probe in `grid` in-place into an existing [`LitProbeGrid`] with zero heap
/// allocations per frame.
pub fn relight_grid_into(
    grid: &ProbeGrid,
    env: &LightEnvironment,
    out: &mut LitProbeGrid,
) -> Result<(), IrradianceError> {
    if out.dims != grid.dims || out.probes.len() != grid.samples.len() {
        return Err(IrradianceError::GridDimensionMismatch { expected: grid.dims, actual: out.dims });
    }
    out.origin = grid.origin;
    out.extent = grid.extent;
    let prep = PreparedEnvironment::new(env);
    for (dst, sample) in out.probes.iter_mut().zip(grid.samples.iter()) {
        *dst = relight_sample_fast(sample, &prep);
    }
    Ok(())
}

/// Fused single-accumulator relighting hot path used by [`relight_sample`], [`relight_grid`],
/// and [`relight_grid_into`].
#[inline]
fn relight_sample_fast(sample: &BakedSample, prep: &PreparedEnvironment<'_>) -> Sh9 {
    let env = prep.env;
    let mut out = if prep.has_sky {
        if let Some(n) = sample.normal {
            let mut e_sky = DVec3::ZERO;
            for j in 0..SH9_COUNT {
                e_sky += env.sky_sh.coeffs[j] * sample.sky_transfer_sh[j];
            }
            e_sky = e_sky.max(DVec3::ZERO);
            if e_sky != DVec3::ZERO {
                let denom = (0.5 + 0.5 * sample.bent_normal.dot(n)).max(0.25);
                Sh9::project_soft_lobe(sample.bent_normal, e_sky / denom)
            } else {
                Sh9::ZERO
            }
        } else {
            env.sky_sh.mul_scalar_sh(&sample.visibility_sh).convolve_cosine()
        }
    } else {
        Sh9::ZERO
    };

    if env.bounce_gain > 0.0 && sample.bounce.total_weight > 0.0 {
        for lobe in &sample.bounce.lobes {
            if lobe.weight <= 0.0 || lobe.hit_sky_vis <= 0.0 {
                continue;
            }

            let mut total_hit_irr = DVec3::ZERO;
            if prep.has_sun {
                let n_dot_s = lobe.surface_normal.dot(prep.sun_dir);
                if n_dot_s > 0.0 {
                    let reach = sun_reach_on_lobe(lobe, prep.sun_dir);
                    if reach > 0.0 {
                        total_hit_irr += env.sun_rgb * (n_dot_s * reach);
                    }
                }
            }
            if prep.has_sky {
                total_hit_irr += prep.sky_irradiance_sh.evaluate_unit_clamped(lobe.surface_normal) * lobe.hit_sky_vis;
            }
            if total_hit_irr == DVec3::ZERO {
                continue;
            }

            if let Some(n) = sample.normal {
                let denom = (0.5 + 0.5 * lobe.incoming_dir.dot(n)).max(0.25);
                let e_bounce = lobe.albedo * total_hit_irr * (lobe.weight * env.bounce_gain / denom);
                out += Sh9::project_soft_lobe(lobe.incoming_dir, e_bounce);
            } else {
                let impulse = lobe.albedo * total_hit_irr * (4.0 * lobe.weight * env.bounce_gain);
                add_nonneg_irradiance_impulse(&mut out, lobe.incoming_dir, impulse);
            }
        }
    }

    for light in &env.local_lights {
        let delta = light.position - sample.position;
        let dist_sq = delta.length_squared();
        let range_sq = light.range * light.range;
        if dist_sq >= range_sq {
            continue;
        }
        let dist = libm::sqrt(dist_sq);
        let ratio = dist / light.range;
        let r2 = ratio * ratio;
        let win = (1.0 - r2 * r2).max(0.0);
        let atten = (win * win) / (dist_sq + light.soft_radius * light.soft_radius);
        let irradiance = light.intensity_rgb * atten;

        if dist > 1e-9 {
            let to_light = delta * (1.0 / dist);
            add_nonneg_irradiance_impulse(&mut out, to_light, irradiance);
        } else {
            out.coeffs[0] += irradiance * (0.25 / K0);
        }
    }

    out
}

#[inline]
fn relight_sample_prepared(sample: &BakedSample, prep: &PreparedEnvironment<'_>) -> RelightBreakdown {
    let env = prep.env;
    let mut out = RelightBreakdown::default();

    // 1. Direct occluded sky irradiance.
    if prep.has_sky {
        if let Some(n) = sample.normal {
            // Exact PRT cosine-weighted sky irradiance at `n`, steered along `bent_normal`.
            let mut e_sky = DVec3::ZERO;
            for j in 0..SH9_COUNT {
                e_sky += env.sky_sh.coeffs[j] * sample.sky_transfer_sh[j];
            }
            e_sky = e_sky.max(DVec3::ZERO);
            if e_sky != DVec3::ZERO {
                let denom = (0.5 + 0.5 * sample.bent_normal.dot(n)).max(0.25);
                out.sky = Sh9::project_soft_lobe(sample.bent_normal, e_sky / denom);
            }
        } else {
            // Volumetric full-sphere probe: exact Order-2 SH visibility product convolved with cosine.
            let occ_rad = env.sky_sh.mul_scalar_sh(&sample.visibility_sh);
            out.sky = occ_rad.convolve_cosine();
        }
    }

    // 2. Live 1st-bounce surface transfer from nearby occluding geometry.
    if env.bounce_gain > 0.0 && sample.bounce.total_weight > 0.0 {
        for lobe in &sample.bounce.lobes {
            if lobe.weight <= 0.0 || lobe.hit_sky_vis <= 0.0 {
                continue;
            }

            let sun_irr_on_hit = if prep.has_sun {
                let n_dot_s = lobe.surface_normal.dot(prep.sun_dir).max(0.0);
                if n_dot_s > 0.0 {
                    let reach = sun_reach_on_lobe(lobe, prep.sun_dir);
                    env.sun_rgb * (n_dot_s * reach)
                } else {
                    DVec3::ZERO
                }
            } else {
                DVec3::ZERO
            };

            let sky_irr_on_hit = if prep.has_sky {
                prep.sky_irradiance_sh.evaluate_clamped(lobe.surface_normal) * lobe.hit_sky_vis
            } else {
                DVec3::ZERO
            };

            if let Some(n) = sample.normal {
                let scale = lobe.weight * env.bounce_gain;
                let denom = (0.5 + 0.5 * lobe.incoming_dir.dot(n)).max(0.25);
                if sun_irr_on_hit != DVec3::ZERO {
                    let e_sun = lobe.albedo * sun_irr_on_hit * scale;
                    out.sun_bounce += Sh9::project_soft_lobe(lobe.incoming_dir, e_sun / denom);
                }
                if sky_irr_on_hit != DVec3::ZERO {
                    let e_sky = lobe.albedo * sky_irr_on_hit * scale;
                    out.sky_bounce += Sh9::project_soft_lobe(lobe.incoming_dir, e_sky / denom);
                }
            } else {
                // Full-sphere volumetric probe: solid angle 4*PI*weight * (albedo/PI) = 4*weight*albedo.
                let scale = 4.0 * lobe.weight * env.bounce_gain;
                if sun_irr_on_hit != DVec3::ZERO {
                    let impulse = lobe.albedo * sun_irr_on_hit * scale;
                    out.sun_bounce += project_nonneg_irradiance_impulse(lobe.incoming_dir, impulse);
                }
                if sky_irr_on_hit != DVec3::ZERO {
                    let impulse = lobe.albedo * sky_irr_on_hit * scale;
                    out.sky_bounce += project_nonneg_irradiance_impulse(lobe.incoming_dir, impulse);
                }
            }
        }
    }

    // 3. Local point lights (smooth inverse-square falloff + Epic/Frostbite range window).
    for light in &env.local_lights {
        let delta = light.position - sample.position;
        let dist_sq = delta.length_squared();
        let range_sq = light.range * light.range;
        if dist_sq >= range_sq {
            continue;
        }
        let dist = libm::sqrt(dist_sq);
        let ratio = dist / light.range;
        let r2 = ratio * ratio;
        let win = (1.0 - r2 * r2).max(0.0);
        let atten = (win * win) / (dist_sq + light.soft_radius * light.soft_radius);
        let irradiance = light.intensity_rgb * atten;

        if dist > 1e-9 {
            let to_light = delta * (1.0 / dist);
            out.local_lights += project_nonneg_irradiance_impulse(to_light, irradiance);
        } else {
            // Light coincident with probe: isotropic average over sphere (0.25 * irradiance).
            out.local_lights.coeffs[0] += irradiance * (0.25 / K0);
        }
    }

    out
}

/// Smoothly estimates the fraction of direct sunlight reaching a bounce surface lobe from its
/// precomputed cosine-weighted sky visibility `v` and bent normal `hit_bent_normal`.
///
/// A circular sky aperture of half-angle $\alpha$ has cosine-weighted sky visibility
/// $v = \sin^2\alpha$, giving exact cone cosine $\cos\alpha = \sqrt{1 - v}$.
#[inline]
fn sun_reach_on_lobe(lobe: &BounceLobe, sun_dir: DVec3) -> f64 {
    if sun_dir.y <= 0.0 {
        return 0.0;
    }
    let v = lobe.hit_sky_vis;
    if v <= 0.0 {
        return 0.0;
    }
    if v >= 0.999 {
        return 1.0;
    }
    let cos_alpha = libm::sqrt((1.0 - v).clamp(0.0, 1.0));
    let penumbra = 0.20 * libm::sqrt(v.clamp(0.0, 1.0));
    let alignment = sun_dir.dot(lobe.hit_bent_normal);
    smoothstep(cos_alpha - penumbra, cos_alpha + penumbra, alignment)
}

/// Accumulates a directional irradiance impulse into `out` using strictly non-negative
/// (`H(mu) > 0`), DC-energy-conserving Order-2 irradiance SH weights.
#[inline]
fn add_nonneg_irradiance_impulse(out: &mut Sh9, unit_dir: DVec3, irradiance_rgb: DVec3) {
    let b = eval_sh9_unit(unit_dir);
    let w0 = crate::sh::COSINE_L0;
    let w1 = crate::sh::COSINE_L1 * NONNEG_IMPULSE_W1;
    let w2 = crate::sh::COSINE_L2 * NONNEG_IMPULSE_W2;
    out.coeffs[0] += irradiance_rgb * (b[0] * w0);
    out.coeffs[1] += irradiance_rgb * (b[1] * w1);
    out.coeffs[2] += irradiance_rgb * (b[2] * w1);
    out.coeffs[3] += irradiance_rgb * (b[3] * w1);
    out.coeffs[4] += irradiance_rgb * (b[4] * w2);
    out.coeffs[5] += irradiance_rgb * (b[5] * w2);
    out.coeffs[6] += irradiance_rgb * (b[6] * w2);
    out.coeffs[7] += irradiance_rgb * (b[7] * w2);
    out.coeffs[8] += irradiance_rgb * (b[8] * w2);
}

/// Projects a directional irradiance impulse into a strictly non-negative (`H(mu) > 0`),
/// DC-energy-conserving Order-2 irradiance `Sh9`.
#[inline]
fn project_nonneg_irradiance_impulse(unit_dir: DVec3, irradiance_rgb: DVec3) -> Sh9 {
    let mut sh = Sh9::ZERO;
    add_nonneg_irradiance_impulse(&mut sh, unit_dir, irradiance_rgb);
    sh
}
