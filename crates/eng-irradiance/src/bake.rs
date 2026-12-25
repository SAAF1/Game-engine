//! Deterministic CPU sky-visibility, bent-normal, octahedral depth, and 1st-bounce transfer baker.

use crate::bvh::{Bvh, RayHit};
use crate::error::{
    IrradianceError, validate_albedo, validate_finite, validate_range, validate_unit_dir, validate_vec3_finite,
};
use crate::math::{
    GOLDEN_RATIO_CONJUGATE, OCT_RES, cosine_hemisphere_dir, fract_pos, normalize_or, oct_decode, orthonormal_basis,
    try_normalize, vec_len,
};
use crate::sh::{K0, SH9_COUNT, ShBasis, eval_sh9_unit};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const SKY_RAY_MAX_T: f64 = 1.0e6;
const DODEC_A: f64 = 0.525_731_112_119_133_6;
const DODEC_B: f64 = 0.850_650_808_352_04;
const DODEC_NORMALS: [DVec3; 12] = [
    DVec3::new(0.0, DODEC_A, DODEC_B),
    DVec3::new(0.0, -DODEC_A, DODEC_B),
    DVec3::new(0.0, DODEC_A, -DODEC_B),
    DVec3::new(0.0, -DODEC_A, -DODEC_B),
    DVec3::new(DODEC_A, DODEC_B, 0.0),
    DVec3::new(-DODEC_A, DODEC_B, 0.0),
    DVec3::new(DODEC_A, -DODEC_B, 0.0),
    DVec3::new(-DODEC_A, -DODEC_B, 0.0),
    DVec3::new(DODEC_B, 0.0, DODEC_A),
    DVec3::new(-DODEC_B, 0.0, DODEC_A),
    DVec3::new(DODEC_B, 0.0, -DODEC_A),
    DVec3::new(-DODEC_B, 0.0, -DODEC_A),
];

/// Validated configuration controlling CPU sky-visibility and bounce-transfer baking.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BakeConfig {
    pub samples_per_probe: usize,
    pub bounce_sky_samples: usize,
    pub ray_bias: f64,
    pub max_bounce_distance: f64,
}

impl Default for BakeConfig {
    fn default() -> Self {
        Self { samples_per_probe: 128, bounce_sky_samples: 16, ray_bias: 1e-3, max_bounce_distance: 1_000.0 }
    }
}

impl BakeConfig {
    pub fn from_ron(ron_str: &str) -> Result<Self, IrradianceError> {
        let cfg: Self = ron::from_str(ron_str)?;
        cfg.validate()?;
        Ok(cfg)
    }
    pub fn to_ron(&self) -> Result<String, IrradianceError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_range("bake_config.samples_per_probe", self.samples_per_probe as f64, 8.0, 65_536.0)?;
        validate_range("bake_config.bounce_sky_samples", self.bounce_sky_samples as f64, 0.0, 1_024.0)?;
        validate_range("bake_config.ray_bias", self.ray_bias, 1e-9, 1.0)?;
        validate_range("bake_config.max_bounce_distance", self.max_bounce_distance, 1e-6, 1.0e6)?;
        Ok(())
    }
}

/// Directional 1st-bounce diffuse transfer summary for hit surfaces sharing a dodecahedral normal bin.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BounceLobe {
    pub weight: f64,
    pub albedo: DVec3,
    pub surface_normal: DVec3,
    pub incoming_dir: DVec3,
    pub incoming_sh: ShBasis,
    pub hit_sky_vis: f64,
    pub hit_bent_normal: DVec3,
}

impl BounceLobe {
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_range("bounce_lobe.weight", self.weight, 0.0, 1.0)?;
        validate_albedo("bounce_lobe.albedo", self.albedo)?;
        validate_unit_dir("bounce_lobe.surface_normal", self.surface_normal)?;
        validate_unit_dir("bounce_lobe.incoming_dir", self.incoming_dir)?;
        self.incoming_sh.iter().try_for_each(|&v| validate_finite("bounce_lobe.incoming_sh", v).map(|_| ()))?;
        validate_range("bounce_lobe.hit_sky_vis", self.hit_sky_vis, 0.0, 1.0)?;
        validate_unit_dir("bounce_lobe.hit_bent_normal", self.hit_bent_normal)?;
        Ok(())
    }
}

/// Compact sparse list of active dodecahedral 1st-bounce surface transfer lobes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BounceTransfer {
    pub lobes: Vec<BounceLobe>,
    pub total_weight: f64,
}

impl BounceTransfer {
    pub fn validate(&self) -> Result<(), IrradianceError> {
        self.lobes.iter().try_for_each(BounceLobe::validate)?;
        validate_range("bounce_transfer.total_weight", self.total_weight, 0.0, 1.0 + 1e-9)?;
        Ok(())
    }
}

/// Precomputed sky visibility, bent normal, SH masks, bounce lobes, and octahedral depth map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BakedSample {
    pub position: DVec3,
    pub normal: Option<DVec3>,
    pub sky_vis: f64,
    pub bent_normal: DVec3,
    pub visibility_sh: ShBasis,
    pub sky_transfer_sh: ShBasis,
    pub bounce: BounceTransfer,
    pub oct_dist: [[f32; OCT_RES]; OCT_RES],
}

impl BakedSample {
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_vec3_finite("baked_sample.position", self.position)?;
        if let Some(n) = self.normal {
            validate_unit_dir("baked_sample.normal", n)?;
        }
        validate_range("baked_sample.sky_vis", self.sky_vis, 0.0, 1.0)?;
        validate_unit_dir("baked_sample.bent_normal", self.bent_normal)?;
        for &v in self.visibility_sh.iter().chain(&self.sky_transfer_sh) {
            validate_finite("baked_sample.sh", v)?;
        }
        for row in &self.oct_dist {
            for &d in row {
                validate_range("baked_sample.oct_dist", d as f64, 0.0, 1.0e7)?;
            }
        }
        self.bounce.validate()
    }
}

/// RON-serializable 3D regular grid of baked volumetric probes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProbeGrid {
    pub origin: DVec3,
    pub extent: DVec3,
    pub dims: [usize; 3],
    pub samples: Vec<BakedSample>,
}

impl ProbeGrid {
    pub fn from_ron(ron_str: &str) -> Result<Self, IrradianceError> {
        let grid: Self = ron::from_str(ron_str)?;
        grid.validate()?;
        Ok(grid)
    }
    pub fn to_ron(&self) -> Result<String, IrradianceError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_grid_spec(self.origin, self.extent, self.dims)?;
        let expected = self.dims[0] * self.dims[1] * self.dims[2];
        if self.samples.len() != expected {
            return Err(IrradianceError::SampleCountMismatch { expected, actual: self.samples.len() });
        }
        self.samples.iter().try_for_each(BakedSample::validate)
    }
    #[inline]
    pub const fn probe_index(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.dims[1] + y) * self.dims[0] + x
    }
    #[inline]
    pub fn probe_position(&self, x: usize, y: usize, z: usize) -> DVec3 {
        probe_grid_position(self.origin, self.extent, self.dims, x, y, z)
    }
    #[inline]
    pub fn probe_at(&self, x: usize, y: usize, z: usize) -> &BakedSample {
        &self.samples[self.probe_index(x, y, z)]
    }
}

/// Bakes sky visibility, bent normal, PRT sky transfer, and 1st-bounce transfer for a surface point.
pub fn bake_sample(
    bvh: &Bvh,
    position: DVec3,
    normal: DVec3,
    config: &BakeConfig,
) -> Result<BakedSample, IrradianceError> {
    validate_vec3_finite("position", position)?;
    let n = validate_unit_dir("normal", normal)?;
    config.validate()?;
    let (ray_origin, (t, b), count) = (position + n * config.ray_bias, orthonormal_basis(n), config.samples_per_probe);
    let inv_n = 1.0 / (count as f64);
    let (mut sky_hits, mut bent_sum) = (0usize, DVec3::ZERO);
    let (mut sky_transfer_sh, mut visibility_sh) = ([0.0; SH9_COUNT], [0.0; SH9_COUNT]);
    let mut accum = BounceAccumulator::default();

    for i in 0..count {
        let dir = cosine_hemisphere_dir(i, count, n, t, b);
        if let Some(hit) = bvh.intersect(ray_origin, dir, 0.0, SKY_RAY_MAX_T) {
            if hit.t <= config.max_bounce_distance {
                let (hv, hb) = estimate_hit_sky(bvh, &hit, config);
                accum.record(&hit, dir, hv, hb);
            }
        } else {
            sky_hits += 1;
            bent_sum += dir;
            let basis = eval_sh9_unit(dir);
            for j in 0..SH9_COUNT {
                sky_transfer_sh[j] += basis[j];
                visibility_sh[j] += basis[j];
            }
        }
    }
    for j in 0..SH9_COUNT {
        sky_transfer_sh[j] *= PI * inv_n;
        visibility_sh[j] *= 2.0 * PI * inv_n;
    }
    Ok(BakedSample {
        position,
        normal: Some(n),
        sky_vis: ((sky_hits as f64) * inv_n).clamp(0.0, 1.0),
        bent_normal: try_normalize(bent_sum).unwrap_or(n),
        visibility_sh,
        sky_transfer_sh,
        bounce: accum.finalize(count, 2.0 * PI * inv_n),
        oct_dist: [[config.max_bounce_distance as f32; OCT_RES]; OCT_RES],
    })
}

/// Bakes a full-sphere volumetric irradiance probe at `position`.
pub fn bake_probe(bvh: &Bvh, position: DVec3, config: &BakeConfig) -> Result<BakedSample, IrradianceError> {
    bake_probe_with_vis_dist(bvh, position, config, config.max_bounce_distance)
}

fn bake_probe_with_vis_dist(
    bvh: &Bvh,
    position: DVec3,
    config: &BakeConfig,
    max_vis_dist: f64,
) -> Result<BakedSample, IrradianceError> {
    validate_vec3_finite("position", position)?;
    config.validate()?;
    let count = config.samples_per_probe;
    let solid_angle = 4.0 * PI / (count as f64);
    let (mut total_esc, mut upper_tot, mut upper_esc, mut bent_sum) = (0usize, 0usize, 0usize, DVec3::ZERO);
    let mut visibility_sh = [0.0; SH9_COUNT];
    let mut accum = BounceAccumulator::default();

    for i in 0..count {
        let dir = stratified_sphere_dir(i, count);
        if dir.y >= 0.0 {
            upper_tot += 1;
        }
        if let Some(hit) = bvh.intersect(position, dir, config.ray_bias, SKY_RAY_MAX_T) {
            if hit.t <= config.max_bounce_distance {
                let (hv, hb) = estimate_hit_sky(bvh, &hit, config);
                accum.record(&hit, dir, hv, hb);
            }
        } else {
            total_esc += 1;
            let basis = eval_sh9_unit(dir);
            for j in 0..SH9_COUNT {
                visibility_sh[j] += basis[j];
            }
            if dir.y >= 0.0 {
                upper_esc += 1;
                bent_sum += dir;
            }
        }
    }
    if total_esc == count {
        visibility_sh = [0.0; SH9_COUNT];
        visibility_sh[0] = 4.0 * PI * K0;
    } else if total_esc == 0 {
        visibility_sh = [0.0; SH9_COUNT];
    } else {
        visibility_sh.iter_mut().for_each(|v| *v *= solid_angle);
    }
    Ok(BakedSample {
        position,
        normal: None,
        sky_vis: if upper_tot > 0 { (upper_esc as f64) / (upper_tot as f64) } else { 0.0 }.clamp(0.0, 1.0),
        bent_normal: try_normalize(bent_sum).unwrap_or(DVec3::Y),
        visibility_sh,
        sky_transfer_sh: [0.0; SH9_COUNT],
        bounce: accum.finalize(count, solid_angle),
        oct_dist: bake_oct_dist(bvh, position, config.ray_bias, max_vis_dist),
    })
}

/// Bakes a regular 3D [`ProbeGrid`] of volumetric probes covering `[origin, origin + extent]`.
pub fn bake_probe_grid(
    bvh: &Bvh,
    origin: DVec3,
    extent: DVec3,
    dims: [usize; 3],
    config: &BakeConfig,
) -> Result<ProbeGrid, IrradianceError> {
    validate_grid_spec(origin, extent, dims)?;
    config.validate()?;
    let step =
        DVec3::from_array(core::array::from_fn(|a| if dims[a] > 1 { extent[a] / ((dims[a] - 1) as f64) } else { 0.0 }));
    let max_vis_dist = (vec_len(step).max(0.5) * 2.0).min(config.max_bounce_distance);
    let mut samples = Vec::with_capacity(dims[0] * dims[1] * dims[2]);
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                samples.push(bake_probe_with_vis_dist(
                    bvh,
                    probe_grid_position(origin, extent, dims, x, y, z),
                    config,
                    max_vis_dist,
                )?);
            }
        }
    }
    Ok(ProbeGrid { origin, extent, dims, samples })
}

fn bake_oct_dist(bvh: &Bvh, position: DVec3, ray_bias: f64, max_dist: f64) -> [[f32; OCT_RES]; OCT_RES] {
    let mut map = [[max_dist as f32; OCT_RES]; OCT_RES];
    let inv_n = 2.0 / (OCT_RES as f64);
    for (iz, row) in map.iter_mut().enumerate() {
        let oz = -1.0 + (iz as f64 + 0.5) * inv_n;
        for (ix, cell) in row.iter_mut().enumerate() {
            let dir = oct_decode(-1.0 + (ix as f64 + 0.5) * inv_n, oz);
            *cell = bvh.intersect(position, dir, ray_bias, max_dist).map_or(max_dist, |h| h.t) as f32;
        }
    }
    map
}

fn estimate_hit_sky(bvh: &Bvh, hit: &RayHit, config: &BakeConfig) -> (f64, DVec3) {
    if config.bounce_sky_samples == 0 {
        return (1.0, hit.normal);
    }
    let (n, origin, (t, b), count) = (
        hit.normal,
        hit.position + hit.normal * config.ray_bias,
        orthonormal_basis(hit.normal),
        config.bounce_sky_samples,
    );
    let (mut escaped, mut bent_sum) = (0usize, DVec3::ZERO);
    for i in 0..count {
        let dir = cosine_hemisphere_dir(i, count, n, t, b);
        if !bvh.any_hit(origin, dir, 0.0, SKY_RAY_MAX_T) {
            escaped += 1;
            bent_sum += dir;
        }
    }
    ((escaped as f64) / (count as f64), try_normalize(bent_sum).unwrap_or(n))
}

fn stratified_sphere_dir(index: usize, count: usize) -> DVec3 {
    let (quads, qi) = (count / 4, index / 4);
    if qi < quads {
        let y = (qi as f64 + 0.5) / (quads as f64);
        let r = libm::sqrt((1.0 - y * y).max(0.0));
        let phi = 2.0 * PI * fract_pos(qi as f64 * GOLDEN_RATIO_CONJUGATE);
        let (cx, sz) = (r * libm::cos(phi), r * libm::sin(phi));
        return match index % 4 {
            0 => DVec3::new(cx, y, sz),
            1 => DVec3::new(-cx, y, -sz),
            2 => DVec3::new(cx, -y, sz),
            _ => DVec3::new(-cx, -y, -sz),
        };
    }
    if (index - quads * 4).is_multiple_of(2) { DVec3::Y } else { DVec3::NEG_Y }
}

#[derive(Default)]
struct LobeAccum {
    hits: usize,
    albedo: DVec3,
    normal: DVec3,
    incoming: DVec3,
    incoming_sh: ShBasis,
    hit_sky_vis: f64,
    hit_bent: DVec3,
}

#[derive(Default)]
struct BounceAccumulator {
    bins: [LobeAccum; 12],
}

impl BounceAccumulator {
    #[inline]
    fn record(&mut self, hit: &RayHit, ray_dir: DVec3, hit_sky_vis: f64, hit_bent: DVec3) {
        let bin = DODEC_NORMALS
            .iter()
            .enumerate()
            .fold((0, f64::NEG_INFINITY), |(bi, bd), (i, &ax)| {
                let d = hit.normal.dot(ax);
                if d > bd { (i, d) } else { (bi, bd) }
            })
            .0;
        let acc = &mut self.bins[bin];
        acc.hits += 1;
        acc.albedo += hit.albedo;
        acc.normal += hit.normal;
        acc.incoming += ray_dir;
        for (dst, &b) in acc.incoming_sh.iter_mut().zip(&eval_sh9_unit(ray_dir)) {
            *dst += b;
        }
        acc.hit_sky_vis += hit_sky_vis;
        acc.hit_bent += hit_bent;
    }

    fn finalize(self, total_samples: usize, solid_angle: f64) -> BounceTransfer {
        let inv_total = 1.0 / (total_samples.max(1) as f64);
        let (mut lobes, mut total_hits) = (Vec::new(), 0usize);
        for (idx, acc) in self.bins.into_iter().enumerate() {
            if acc.hits == 0 {
                continue;
            }
            let inv_h = 1.0 / (acc.hits as f64);
            let surface_normal = normalize_or(acc.normal, DODEC_NORMALS[idx]);
            lobes.push(BounceLobe {
                weight: ((acc.hits as f64) * inv_total).clamp(0.0, 1.0),
                albedo: (acc.albedo * inv_h).clamp(DVec3::ZERO, DVec3::ONE),
                surface_normal,
                incoming_dir: normalize_or(acc.incoming, -DODEC_NORMALS[idx]),
                incoming_sh: core::array::from_fn(|j| acc.incoming_sh[j] * solid_angle),
                hit_sky_vis: (acc.hit_sky_vis * inv_h).clamp(0.0, 1.0),
                hit_bent_normal: normalize_or(acc.hit_bent, surface_normal),
            });
            total_hits += acc.hits;
        }
        BounceTransfer { lobes, total_weight: ((total_hits as f64) * inv_total).clamp(0.0, 1.0) }
    }
}

pub(crate) fn validate_grid_spec(origin: DVec3, extent: DVec3, dims: [usize; 3]) -> Result<(), IrradianceError> {
    validate_vec3_finite("grid.origin", origin)?;
    validate_vec3_finite("grid.extent", extent)?;
    if dims.contains(&0) {
        return Err(IrradianceError::InvalidGridDimensions { dims });
    }
    if (0..3).any(|a| extent[a] < 0.0 || (dims[a] > 1 && extent[a] <= 0.0)) {
        return Err(IrradianceError::InvalidBounds { min: origin.to_array(), max: (origin + extent).to_array() });
    }
    Ok(())
}

#[inline]
pub(crate) fn probe_grid_position(
    origin: DVec3,
    extent: DVec3,
    dims: [usize; 3],
    x: usize,
    y: usize,
    z: usize,
) -> DVec3 {
    let f = |i: usize, n: usize| if n <= 1 { 0.5 } else { (i as f64) / ((n - 1) as f64) };
    origin + extent * DVec3::new(f(x, dims[0]), f(y, dims[1]), f(z, dims[2]))
}

#[inline]
pub(crate) fn trilinear_coords(origin: DVec3, extent: DVec3, dims: [usize; 3], pos: DVec3) -> [(usize, usize, f64); 3] {
    core::array::from_fn(|a| {
        if dims[a] <= 1 || extent[a] <= 1e-18 {
            return (0, 0, 0.0);
        }
        let u = ((pos[a] - origin[a]) / extent[a]).clamp(0.0, 1.0) * ((dims[a] - 1) as f64);
        let i0 = (libm::floor(u) as usize).min(dims[a] - 1);
        (i0, (i0 + 1).min(dims[a] - 1), (u - (i0 as f64)).clamp(0.0, 1.0))
    })
}
