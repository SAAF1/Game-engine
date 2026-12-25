//! Microsecond live relighting solver and Chebyshev wall-leak-resistant probe grid queries.

use crate::bake::{BakedSample, BounceLobe, ProbeGrid, probe_grid_position, trilinear_coords};
use crate::error::{
    IrradianceError, validate_range, validate_rgb_non_negative, validate_unit_dir, validate_vec3_finite,
};
use crate::math::{OCT_RES, normalize_or, oct_sample_moments, smoothstep, vec_len};
use crate::sh::{COSINE_L0, COSINE_L1, COSINE_L2, K0, SH9_COUNT, Sh9, ShBasis, eval_sh9_unit};
use glam::DVec3;
use serde::{Deserialize, Serialize};

const NONNEG_IMPULSE_W1: f64 = 0.80;
const NONNEG_IMPULSE_W2: f64 = 0.55;

/// Local omnidirectional point light (lantern, torch, interior lamp).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointLightSpec {
    pub position: DVec3,
    pub intensity_rgb: DVec3,
    pub range: f64,
    pub soft_radius: f64,
}

impl PointLightSpec {
    #[inline]
    pub const fn new(position: DVec3, intensity_rgb: DVec3, range: f64) -> Self {
        Self { position, intensity_rgb, range, soft_radius: 0.25 }
    }
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_vec3_finite("point_light.position", self.position)?;
        validate_rgb_non_negative("point_light.intensity_rgb", self.intensity_rgb)?;
        validate_range("point_light.range", self.range, 1e-4, 1.0e5)?;
        validate_range("point_light.soft_radius", self.soft_radius, 1e-4, 1.0e3)?;
        Ok(())
    }
}

/// Live lighting environment driving per-frame probe relighting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightEnvironment {
    pub sun_dir: DVec3,
    pub sun_rgb: DVec3,
    pub sky_sh: Sh9,
    pub ground_rgb: DVec3,
    pub local_lights: Vec<PointLightSpec>,
    pub bounce_gain: f64,
}

impl Default for LightEnvironment {
    fn default() -> Self {
        Self::from_sky_and_sun(
            DVec3::new(0.4, 0.8, 0.45),
            DVec3::new(3.2, 2.9, 2.5),
            DVec3::new(0.25, 0.45, 0.90),
            DVec3::new(0.65, 0.78, 0.95),
            DVec3::new(0.12, 0.14, 0.16),
        )
    }
}

impl LightEnvironment {
    pub fn from_sky_and_sun(sun_dir: DVec3, sun_rgb: DVec3, zenith: DVec3, horizon: DVec3, ground: DVec3) -> Self {
        Self {
            sun_dir: normalize_or(sun_dir, DVec3::Y),
            sun_rgb,
            sky_sh: Sh9::project_hemisphere_sky(zenith, horizon, ground),
            ground_rgb: ground,
            local_lights: Vec::new(),
            bounce_gain: 1.0,
        }
    }
    pub fn from_ron(ron_str: &str) -> Result<Self, IrradianceError> {
        let env: Self = ron::from_str(ron_str)?;
        env.validate()?;
        Ok(env)
    }
    pub fn to_ron(&self) -> Result<String, IrradianceError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_unit_dir("light_environment.sun_dir", self.sun_dir)?;
        validate_rgb_non_negative("light_environment.sun_rgb", self.sun_rgb)?;
        self.sky_sh.validate()?;
        validate_rgb_non_negative("light_environment.ground_rgb", self.ground_rgb)?;
        validate_range("light_environment.bounce_gain", self.bounce_gain, 0.0, 4.0)?;
        self.local_lights.iter().try_for_each(PointLightSpec::validate)
    }
}

/// Decomposed live irradiance components produced by [`relight_sample_breakdown`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RelightBreakdown {
    pub sky: Sh9,
    pub sun_bounce: Sh9,
    pub sky_bounce: Sh9,
    pub local_lights: Sh9,
}

impl RelightBreakdown {
    #[inline]
    pub fn total(&self) -> Sh9 {
        self.sky + self.sun_bounce + self.sky_bounce + self.local_lights
    }
}

/// Relit 3D irradiance probe grid supporting Chebyshev visibility-weighted trilinear queries.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LitProbeGrid {
    pub origin: DVec3,
    pub extent: DVec3,
    pub dims: [usize; 3],
    pub probes: Vec<Sh9>,
    pub oct_dist: Vec<[[f32; OCT_RES]; OCT_RES]>,
}

impl LitProbeGrid {
    pub fn allocate_for(grid: &ProbeGrid) -> Self {
        Self {
            origin: grid.origin,
            extent: grid.extent,
            dims: grid.dims,
            probes: vec![Sh9::ZERO; grid.samples.len()],
            oct_dist: grid.samples.iter().map(|s| s.oct_dist).collect(),
        }
    }
    #[inline]
    pub const fn probe_index(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.dims[1] + y) * self.dims[0] + x
    }
    #[inline]
    pub fn probe_at(&self, x: usize, y: usize, z: usize) -> &Sh9 {
        &self.probes[self.probe_index(x, y, z)]
    }
    #[inline]
    pub fn sample_sh(&self, position: DVec3) -> Sh9 {
        self.sample_weighted_sh(position, None)
    }
    #[inline]
    pub fn sample_irradiance(&self, position: DVec3, normal: DVec3) -> DVec3 {
        let unit_n = normalize_or(normal, DVec3::Y);
        self.sample_weighted_sh(position, Some(unit_n)).evaluate_unit_clamped(unit_n)
    }

    fn sample_weighted_sh(&self, position: DVec3, normal: Option<DVec3>) -> Sh9 {
        let [(x0, x1, tx), (y0, y1, ty), (z0, z1, tz)] =
            trilinear_coords(self.origin, self.extent, self.dims, position);
        let q_pos = position.clamp(self.origin, self.origin + self.extent);
        let has_vis = self.oct_dist.len() == self.probes.len();
        let min_step = (0..3)
            .filter(|&a| self.dims[a] > 1)
            .map(|a| self.extent[a] / ((self.dims[a] - 1) as f64))
            .fold(f64::INFINITY, f64::min);
        let vis_bias = if min_step.is_finite() { (0.02 * min_step).clamp(0.005, 0.03) } else { 0.01 };

        let (mut acc, mut fallback, mut w_sum) = ([DVec3::ZERO; SH9_COUNT], [DVec3::ZERO; SH9_COUNT], 0.0);
        for &(cz, wz) in &[(z0, 1.0 - tz), (z1, tz)] {
            for &(cy, wy) in &[(y0, 1.0 - ty), (y1, ty)] {
                for &(cx, wx) in &[(x0, 1.0 - tx), (x1, tx)] {
                    let w_tri = wx * wy * wz;
                    if w_tri <= 0.0 {
                        continue;
                    }
                    let idx = self.probe_index(cx, cy, cz);
                    let coeffs = &self.probes[idx].coeffs;
                    for i in 0..SH9_COUNT {
                        fallback[i] += coeffs[i] * w_tri;
                    }
                    let mut w = w_tri;
                    if has_vis {
                        let delta = q_pos - probe_grid_position(self.origin, self.extent, self.dims, cx, cy, cz);
                        let dist = vec_len(delta);
                        if dist > vis_bias {
                            let dir = delta * (1.0 / dist);
                            let (mean, mean2) = oct_sample_moments(&self.oct_dist[idx], dir);
                            let d_eff = (dist - vis_bias).max(0.0);
                            if d_eff > mean {
                                let (diff, var) = (d_eff - mean, (mean2 - mean * mean).max(0.0));
                                let mut cheb = var / (var + diff * diff);
                                if cheb < 0.25 {
                                    let r = cheb * 4.0;
                                    cheb *= r * r;
                                }
                                w *= cheb;
                            }
                            if let Some(n) = normal {
                                let t = 0.5 * ((-dir).dot(n) + 1.0);
                                w *= 0.05 + 0.95 * t * t;
                            }
                        }
                    }
                    w_sum += w;
                    for i in 0..SH9_COUNT {
                        acc[i] += coeffs[i] * w;
                    }
                }
            }
        }
        if w_sum > 1e-12 { Sh9 { coeffs: acc } * (1.0 / w_sum) } else { Sh9 { coeffs: fallback } }
    }
}

#[inline]
pub fn sample_probe_grid(grid: &LitProbeGrid, position: DVec3, normal: DVec3) -> DVec3 {
    grid.sample_irradiance(position, normal)
}

struct PreparedEnv<'a> {
    env: &'a LightEnvironment,
    sun_dir: DVec3,
    sky_irr: Sh9,
    has_sun: bool,
    has_sky: bool,
}

impl<'a> PreparedEnv<'a> {
    #[inline]
    fn new(env: &'a LightEnvironment) -> Self {
        Self {
            env,
            sun_dir: normalize_or(env.sun_dir, DVec3::Y),
            sky_irr: env.sky_sh.convolve_cosine(),
            has_sun: env.sun_rgb.max_element() > 0.0,
            has_sky: env.sky_sh.coeffs.iter().any(|c| *c != DVec3::ZERO),
        }
    }
}

pub fn relight_sample_breakdown(sample: &BakedSample, env: &LightEnvironment) -> RelightBreakdown {
    relight_prepared(sample, &PreparedEnv::new(env))
}

#[inline]
pub fn relight_sample(sample: &BakedSample, env: &LightEnvironment) -> Sh9 {
    relight_prepared(sample, &PreparedEnv::new(env)).total()
}

pub fn relight_grid(grid: &ProbeGrid, env: &LightEnvironment) -> LitProbeGrid {
    let mut out = LitProbeGrid::allocate_for(grid);
    let _ = relight_grid_into(grid, env, &mut out);
    out
}

pub fn relight_grid_into(
    grid: &ProbeGrid,
    env: &LightEnvironment,
    out: &mut LitProbeGrid,
) -> Result<(), IrradianceError> {
    if out.dims != grid.dims || out.probes.len() != grid.samples.len() {
        return Err(IrradianceError::GridDimensionMismatch { expected: grid.dims, actual: out.dims });
    }
    (out.origin, out.extent) = (grid.origin, grid.extent);
    if out.oct_dist.len() != grid.samples.len() {
        out.oct_dist = grid.samples.iter().map(|s| s.oct_dist).collect();
    }
    let prep = PreparedEnv::new(env);
    for (dst, s) in out.probes.iter_mut().zip(&grid.samples) {
        *dst = relight_prepared(s, &prep).total();
    }
    Ok(())
}

#[inline]
fn relight_prepared(sample: &BakedSample, prep: &PreparedEnv<'_>) -> RelightBreakdown {
    let env = prep.env;
    let mut out = RelightBreakdown::default();

    if prep.has_sky {
        if let Some(n) = sample.normal {
            let e_sky = (0..SH9_COUNT)
                .fold(DVec3::ZERO, |acc, j| acc + env.sky_sh.coeffs[j] * sample.sky_transfer_sh[j])
                .max(DVec3::ZERO);
            if e_sky != DVec3::ZERO {
                out.sky = Sh9::project_soft_lobe(
                    sample.bent_normal,
                    e_sky / (0.5 + 0.5 * sample.bent_normal.dot(n)).max(0.25),
                );
            }
        } else {
            out.sky = env.sky_sh.mul_scalar_sh(&sample.visibility_sh).convolve_cosine();
        }
    }

    if env.bounce_gain > 0.0 && sample.bounce.total_weight > 0.0 {
        for lobe in &sample.bounce.lobes {
            if lobe.weight <= 0.0 || lobe.hit_sky_vis <= 0.0 {
                continue;
            }
            let sun_irr = if prep.has_sun {
                let nds = lobe.surface_normal.dot(prep.sun_dir);
                if nds > 0.0 { env.sun_rgb * (nds * sun_reach_on_lobe(lobe, prep.sun_dir)) } else { DVec3::ZERO }
            } else {
                DVec3::ZERO
            };
            let sky_irr = if prep.has_sky {
                prep.sky_irr.evaluate_unit_clamped(lobe.surface_normal) * lobe.hit_sky_vis
            } else {
                DVec3::ZERO
            };
            if let Some(n) = sample.normal {
                let scale = lobe.weight * env.bounce_gain / (0.5 + 0.5 * lobe.incoming_dir.dot(n)).max(0.25);
                if sun_irr != DVec3::ZERO {
                    out.sun_bounce += Sh9::project_soft_lobe(lobe.incoming_dir, lobe.albedo * sun_irr * scale);
                }
                if sky_irr != DVec3::ZERO {
                    out.sky_bounce += Sh9::project_soft_lobe(lobe.incoming_dir, lobe.albedo * sky_irr * scale);
                }
            } else {
                let k = lobe.albedo * env.bounce_gain;
                if sun_irr != DVec3::ZERO {
                    add_mask_cosine(&mut out.sun_bounce, &lobe.incoming_sh, k * sun_irr);
                }
                if sky_irr != DVec3::ZERO {
                    add_mask_cosine(&mut out.sky_bounce, &lobe.incoming_sh, k * sky_irr);
                }
            }
        }
    }

    for light in &env.local_lights {
        let delta = light.position - sample.position;
        let dist_sq = delta.length_squared();
        if dist_sq >= light.range * light.range {
            continue;
        }
        let dist = libm::sqrt(dist_sq);
        let r2 = (dist / light.range) * (dist / light.range);
        let win = (1.0 - r2 * r2).max(0.0);
        let irr = light.intensity_rgb * ((win * win) / (dist_sq + light.soft_radius * light.soft_radius));
        if dist > 1e-9 {
            add_nonneg_impulse(&mut out.local_lights, delta * (1.0 / dist), irr);
        } else {
            out.local_lights.coeffs[0] += irr * (0.25 / K0);
        }
    }
    out
}

#[inline]
fn sun_reach_on_lobe(lobe: &BounceLobe, sun_dir: DVec3) -> f64 {
    let v = lobe.hit_sky_vis;
    if v <= 0.0 {
        return 0.0;
    }
    if v >= 0.999 {
        return 1.0;
    }
    let cos_a = libm::sqrt((1.0 - v).clamp(0.0, 1.0));
    let pen = 0.20 * libm::sqrt(v.clamp(0.0, 1.0));
    smoothstep(cos_a - pen, cos_a + pen, sun_dir.dot(lobe.hit_bent_normal))
}

#[inline]
fn add_weighted_sh(dst: &mut Sh9, sh: &ShBasis, rgb: DVec3, w0: f64, w1: f64, w2: f64) {
    let w = [w0, w1, w1, w1, w2, w2, w2, w2, w2];
    for ((out, &b), &bw) in dst.coeffs.iter_mut().zip(sh).zip(&w) {
        *out += rgb * (b * bw);
    }
}

#[inline]
fn add_mask_cosine(dst: &mut Sh9, mask_sh: &ShBasis, rgb: DVec3) {
    add_weighted_sh(dst, mask_sh, rgb, 1.0, 2.0 / 3.0, 0.25);
}

#[inline]
fn add_nonneg_impulse(out: &mut Sh9, unit_dir: DVec3, irr: DVec3) {
    add_weighted_sh(
        out,
        &eval_sh9_unit(unit_dir),
        irr,
        COSINE_L0,
        COSINE_L1 * NONNEG_IMPULSE_W1,
        COSINE_L2 * NONNEG_IMPULSE_W2,
    );
}
