//! Deterministic CPU sky-visibility, bent-normal, and 1st-bounce diffuse transfer baker.
//!
//! Traces low-discrepancy Fibonacci/antithetic hemisphere or full-sphere rays against a [`Bvh`]
//! to precompute compact, RON-serializable light-transport metadata (`BakedSample`, `ProbeGrid`)
//! that can be relit live in microseconds without runtime ray tracing.

use crate::bvh::{Bvh, RayHit};
use crate::error::{
    IrradianceError, validate_albedo, validate_finite, validate_range, validate_unit_dir, validate_vec3_finite,
};
use crate::math::{
    GOLDEN_RATIO_CONJUGATE, cosine_hemisphere_dir, fract_pos, normalize_or, orthonormal_basis, try_normalize,
};
use crate::sh::{K0, SH9_COUNT, ShBasis, eval_sh9_unit};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Maximum ray distance (metres) used for sky-escape queries.
const SKY_RAY_MAX_T: f64 = 1.0e6;

/// Validated configuration controlling CPU sky-visibility and bounce-transfer baking.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BakeConfig {
    /// Number of primary rays traced per surface sample or volumetric probe (`8..=65536`).
    pub samples_per_probe: usize,
    /// Number of secondary hemisphere rays traced from each bounce hit surface to estimate
    /// whether that surface is exposed to the open sky/sun (`0..=1024`).
    ///
    /// Setting `0` skips secondary rays and assumes hit surfaces are fully exposed (`hit_sky_vis = 1.0`).
    pub bounce_sky_samples: usize,
    /// Surface ray-origin offset along the normal (metres) to avoid self-intersection (`(0, 1]`).
    pub ray_bias: f64,
    /// Maximum distance (metres) for a hit surface to contribute 1st-bounce transfer (`> 0`).
    pub max_bounce_distance: f64,
}

impl Default for BakeConfig {
    fn default() -> Self {
        Self { samples_per_probe: 128, bounce_sky_samples: 16, ray_bias: 1e-3, max_bounce_distance: 50.0 }
    }
}

impl BakeConfig {
    /// Deserializes and validates a `BakeConfig` from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, IrradianceError> {
        let cfg: Self = ron::from_str(ron_str)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serializes this `BakeConfig` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, IrradianceError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates all bake parameters against physical and numerical bounds.
    pub fn validate(&self) -> Result<(), IrradianceError> {
        if self.samples_per_probe < 8 || self.samples_per_probe > 65_536 {
            return Err(IrradianceError::OutOfRange {
                field: "bake_config.samples_per_probe",
                value: self.samples_per_probe as f64,
                min: 8.0,
                max: 65_536.0,
            });
        }
        if self.bounce_sky_samples > 1_024 {
            return Err(IrradianceError::OutOfRange {
                field: "bake_config.bounce_sky_samples",
                value: self.bounce_sky_samples as f64,
                min: 0.0,
                max: 1_024.0,
            });
        }
        validate_range("bake_config.ray_bias", self.ray_bias, 1e-9, 1.0)?;
        validate_range("bake_config.max_bounce_distance", self.max_bounce_distance, 1e-6, 1.0e6)?;
        Ok(())
    }
}

/// Directional 1st-bounce diffuse transfer summary for hit surfaces sharing a dominant normal bin.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BounceLobe {
    /// Fraction of primary rays hitting surfaces in this normal bin (`[0, 1]`).
    ///
    /// For hemisphere surface samples this is the exact cosine-weighted radiosity form factor;
    /// for full-sphere volumetric probes the solid angle is `4 * PI * weight`.
    pub weight: f64,
    /// Weighted-average linear RGB diffuse albedo of hit surfaces in `[0, 1]^3`.
    pub albedo: DVec3,
    /// Weighted-average unit normal of the hit surfaces (facing toward the sample/probe).
    pub surface_normal: DVec3,
    /// Weighted-average unit direction from the sample/probe *toward* the hit surfaces.
    pub incoming_dir: DVec3,
    /// Weighted-average sky visibility (`[0, 1]`) of the hit surfaces themselves.
    pub hit_sky_vis: f64,
    /// Weighted-average unoccluded sky direction from the hit surfaces.
    pub hit_bent_normal: DVec3,
}

impl Default for BounceLobe {
    fn default() -> Self {
        Self {
            weight: 0.0,
            albedo: DVec3::ZERO,
            surface_normal: DVec3::Y,
            incoming_dir: DVec3::NEG_Y,
            hit_sky_vis: 0.0,
            hit_bent_normal: DVec3::Y,
        }
    }
}

impl BounceLobe {
    /// Validates finite values and physical ranges on this bounce lobe.
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_range("bounce_lobe.weight", self.weight, 0.0, 1.0)?;
        validate_albedo("bounce_lobe.albedo", self.albedo)?;
        validate_unit_dir("bounce_lobe.surface_normal", self.surface_normal)?;
        validate_unit_dir("bounce_lobe.incoming_dir", self.incoming_dir)?;
        validate_range("bounce_lobe.hit_sky_vis", self.hit_sky_vis, 0.0, 1.0)?;
        validate_unit_dir("bounce_lobe.hit_bent_normal", self.hit_bent_normal)?;
        Ok(())
    }
}

/// Compact 6-lobe (`+X, -X, +Y, -Y, +Z, -Z` hit-normal bins) 1st-bounce surface transfer record.
///
/// Bucketing occluding geometry by its surface normal avoids cancelling opposite walls/floors and
/// lets live relighting compute sun-driven diffuse color bounce for arbitrary sun directions in
/// nanoseconds without runtime ray tracing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BounceTransfer {
    /// Six cardinal hit-normal lobes (`0=+X, 1=-X, 2=+Y, 3=-Y, 4=+Z, 5=-Z`).
    pub lobes: [BounceLobe; 6],
    /// Sum of lobe weights in `[0, 1]`.
    pub total_weight: f64,
    /// Weight-averaged linear RGB albedo across all hit surfaces.
    pub average_albedo: DVec3,
    /// Normalized weight-averaged hit surface normal (or `+Y` if `total_weight == 0`).
    pub dominant_normal: DVec3,
    /// Normalized weight-averaged direction toward hit surfaces (or `-Y` if `total_weight == 0`).
    pub dominant_incoming_dir: DVec3,
}

impl Default for BounceTransfer {
    fn default() -> Self {
        Self {
            lobes: [BounceLobe::default(); 6],
            total_weight: 0.0,
            average_albedo: DVec3::ZERO,
            dominant_normal: DVec3::Y,
            dominant_incoming_dir: DVec3::NEG_Y,
        }
    }
}

impl BounceTransfer {
    /// Validates all bounce lobes and aggregate summary fields.
    pub fn validate(&self) -> Result<(), IrradianceError> {
        for lobe in &self.lobes {
            lobe.validate()?;
        }
        validate_range("bounce_transfer.total_weight", self.total_weight, 0.0, 1.0 + 1e-9)?;
        validate_albedo("bounce_transfer.average_albedo", self.average_albedo)?;
        validate_unit_dir("bounce_transfer.dominant_normal", self.dominant_normal)?;
        validate_unit_dir("bounce_transfer.dominant_incoming_dir", self.dominant_incoming_dir)?;
        Ok(())
    }
}

/// Precomputed sky visibility, bent normal, SH visibility/transfer, and 1st-bounce surface data
/// baked at a single 3D point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BakedSample {
    /// World-space sample/probe position in metres.
    pub position: DVec3,
    /// Surface normal for a hemisphere surface sample ([`bake_sample`]), or `None` for a
    /// full-sphere volumetric probe ([`bake_probe`], [`bake_probe_grid`]).
    pub normal: Option<DVec3>,
    /// Sky visibility in `[0, 1]` (`1.0` = completely open sky, `0.0` = completely enclosed).
    pub sky_vis: f64,
    /// Average unoccluded incoming sky direction (Landis 2002 bent normal).
    pub bent_normal: DVec3,
    /// Scalar Order-2 SH projection of the unoccluded visibility mask $V(\omega) \in \{0, 1\}$.
    pub visibility_sh: ShBasis,
    /// Exact cosine-weighted PRT sky transfer vector $T_j = \frac{\pi}{N} \sum_{i \in \text{sky}} Y_j(\omega_i)$
    /// for surface samples (or upper-hemisphere sky transfer for volumetric probes).
    pub sky_transfer_sh: ShBasis,
    /// Precomputed 1st-bounce diffuse transfer from nearby occluding geometry.
    pub bounce: BounceTransfer,
}

impl BakedSample {
    /// Returns `true` if this sample was baked over a surface hemisphere (`normal.is_some()`).
    #[inline]
    pub const fn is_surface(&self) -> bool {
        self.normal.is_some()
    }

    /// Validates all fields of this baked sample.
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_vec3_finite("baked_sample.position", self.position)?;
        if let Some(n) = self.normal {
            validate_unit_dir("baked_sample.normal", n)?;
        }
        validate_range("baked_sample.sky_vis", self.sky_vis, 0.0, 1.0)?;
        validate_unit_dir("baked_sample.bent_normal", self.bent_normal)?;
        for v in &self.visibility_sh {
            validate_finite("baked_sample.visibility_sh", *v)?;
        }
        for v in &self.sky_transfer_sh {
            validate_finite("baked_sample.sky_transfer_sh", *v)?;
        }
        self.bounce.validate()?;
        Ok(())
    }
}

/// RON-serializable 3D regular grid of baked volumetric probes supporting exact trilinear queries.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProbeGrid {
    /// World-space minimum corner of the grid in metres.
    pub origin: DVec3,
    /// World-space grid dimensions `(dx, dy, dz)` in metres.
    pub extent: DVec3,
    /// Probe counts `[nx, ny, nz]` along X, Y, Z (all `>= 1`).
    pub dims: [usize; 3],
    /// Flat row-major probe array indexed by `(z * ny + y) * nx + x`.
    pub samples: Vec<BakedSample>,
}

impl ProbeGrid {
    /// Deserializes and validates a `ProbeGrid` from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, IrradianceError> {
        let grid: Self = ron::from_str(ron_str)?;
        grid.validate()?;
        Ok(grid)
    }

    /// Serializes this `ProbeGrid` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, IrradianceError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates grid dimensions, bounds, sample count, and every contained [`BakedSample`].
    pub fn validate(&self) -> Result<(), IrradianceError> {
        validate_grid_spec(self.origin, self.extent, self.dims)?;
        let expected = self.dims[0] * self.dims[1] * self.dims[2];
        if self.samples.len() != expected {
            return Err(IrradianceError::SampleCountMismatch { expected, actual: self.samples.len() });
        }
        for sample in &self.samples {
            sample.validate()?;
        }
        Ok(())
    }

    /// Computes the flat index into [`ProbeGrid::samples`] for grid coordinates `(x, y, z)`.
    #[inline]
    pub const fn probe_index(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.dims[1] + y) * self.dims[0] + x
    }

    /// Computes the world-space position (metres) of grid vertex `(x, y, z)`.
    #[inline]
    pub fn probe_position(&self, x: usize, y: usize, z: usize) -> DVec3 {
        probe_grid_position(self.origin, self.extent, self.dims, x, y, z)
    }

    /// Returns a reference to the baked sample at grid coordinates `(x, y, z)`.
    #[inline]
    pub fn probe_at(&self, x: usize, y: usize, z: usize) -> &BakedSample {
        &self.samples[self.probe_index(x, y, z)]
    }

    /// Trilinearly interpolates precomputed `sky_vis` at world-space `position` (clamped to bounds).
    pub fn sample_sky_vis(&self, position: DVec3) -> f64 {
        let (x0, x1, tx, y0, y1, ty, z0, z1, tz) = trilinear_coords(self.origin, self.extent, self.dims, position);

        let c000 = self.probe_at(x0, y0, z0).sky_vis;
        let c100 = self.probe_at(x1, y0, z0).sky_vis;
        let c010 = self.probe_at(x0, y1, z0).sky_vis;
        let c110 = self.probe_at(x1, y1, z0).sky_vis;
        let c001 = self.probe_at(x0, y0, z1).sky_vis;
        let c101 = self.probe_at(x1, y0, z1).sky_vis;
        let c011 = self.probe_at(x0, y1, z1).sky_vis;
        let c111 = self.probe_at(x1, y1, z1).sky_vis;

        let c00 = lerp_f64(c000, c100, tx);
        let c10 = lerp_f64(c010, c110, tx);
        let c01 = lerp_f64(c001, c101, tx);
        let c11 = lerp_f64(c011, c111, tx);
        let c0 = lerp_f64(c00, c10, ty);
        let c1 = lerp_f64(c01, c11, ty);
        lerp_f64(c0, c1, tz).clamp(0.0, 1.0)
    }

    /// Trilinearly interpolates and normalizes the precomputed bent normal at world-space `position`.
    pub fn sample_bent_normal(&self, position: DVec3) -> DVec3 {
        let (x0, x1, tx, y0, y1, ty, z0, z1, tz) = trilinear_coords(self.origin, self.extent, self.dims, position);

        let c000 = self.probe_at(x0, y0, z0).bent_normal;
        let c100 = self.probe_at(x1, y0, z0).bent_normal;
        let c010 = self.probe_at(x0, y1, z0).bent_normal;
        let c110 = self.probe_at(x1, y1, z0).bent_normal;
        let c001 = self.probe_at(x0, y0, z1).bent_normal;
        let c101 = self.probe_at(x1, y0, z1).bent_normal;
        let c011 = self.probe_at(x0, y1, z1).bent_normal;
        let c111 = self.probe_at(x1, y1, z1).bent_normal;

        let c00 = c000.lerp(c100, tx);
        let c10 = c010.lerp(c110, tx);
        let c01 = c001.lerp(c101, tx);
        let c11 = c011.lerp(c111, tx);
        let c0 = c00.lerp(c10, ty);
        let c1 = c01.lerp(c11, ty);
        normalize_or(c0.lerp(c1, tz), DVec3::Y)
    }
}

/// Bakes sky visibility, bent normal, PRT sky transfer, and 1st-bounce surface transfer for a
/// single surface point at `position` with unit surface `normal`.
pub fn bake_sample(
    bvh: &Bvh,
    position: DVec3,
    normal: DVec3,
    config: &BakeConfig,
) -> Result<BakedSample, IrradianceError> {
    validate_vec3_finite("position", position)?;
    let n = validate_unit_dir("normal", normal)?;
    config.validate()?;

    let ray_origin = position + n * config.ray_bias;
    let (tangent, bitangent) = orthonormal_basis(n);
    let sample_count = config.samples_per_probe;
    let inv_n = 1.0 / (sample_count as f64);

    let mut sky_hits = 0usize;
    let mut bent_sum = DVec3::ZERO;
    let mut sky_transfer_sh = [0.0; SH9_COUNT];
    let mut visibility_sh = [0.0; SH9_COUNT];
    let mut accum = BounceAccumulator::default();

    for i in 0..sample_count {
        let dir = cosine_hemisphere_dir(i, sample_count, n, tangent, bitangent);
        if let Some(hit) = bvh.intersect(ray_origin, dir, 0.0, SKY_RAY_MAX_T) {
            if hit.t <= config.max_bounce_distance {
                let (hit_sky_vis, hit_bent) = estimate_hit_sky(bvh, &hit, config);
                accum.record(&hit, dir, hit_sky_vis, hit_bent);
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

    let sky_vis = (sky_hits as f64) * inv_n;
    let bent_normal = try_normalize(bent_sum).unwrap_or(n);

    // Exact cosine-weighted PRT sky transfer: T_j = (PI / N) * sum_{sky} Y_j(w_i).
    let transfer_scale = PI * inv_n;
    let vis_scale = 2.0 * PI * inv_n;
    for j in 0..SH9_COUNT {
        sky_transfer_sh[j] *= transfer_scale;
        visibility_sh[j] *= vis_scale;
    }

    let bounce = accum.finalize(sample_count);

    Ok(BakedSample {
        position,
        normal: Some(n),
        sky_vis: sky_vis.clamp(0.0, 1.0),
        bent_normal,
        visibility_sh,
        sky_transfer_sh,
        bounce,
    })
}

/// Bakes a full-sphere volumetric irradiance probe at `position`.
///
/// Unlike [`bake_sample`], a volumetric probe has no fixed surface normal: it records the full
/// $4\pi$-sr environment visibility SH (`visibility_sh`), upper-hemisphere `sky_vis` &
/// `bent_normal`, and 6-lobe directional 1st-bounce transfer so [`crate::relight_sample`] can
/// synthesize an omnidirectional `Sh9` irradiance probe queryable for any surface normal at runtime.
pub fn bake_probe(bvh: &Bvh, position: DVec3, config: &BakeConfig) -> Result<BakedSample, IrradianceError> {
    validate_vec3_finite("position", position)?;
    config.validate()?;

    let sample_count = config.samples_per_probe;
    let inv_n = 1.0 / (sample_count as f64);

    let mut total_escaped = 0usize;
    let mut upper_total = 0usize;
    let mut upper_escaped = 0usize;
    let mut bent_sum = DVec3::ZERO;
    let mut visibility_sh = [0.0; SH9_COUNT];
    let mut sky_transfer_sh = [0.0; SH9_COUNT];
    let mut accum = BounceAccumulator::default();

    for i in 0..sample_count {
        let dir = stratified_sphere_dir(i, sample_count);
        let is_upper = dir.y >= 0.0;
        if is_upper {
            upper_total += 1;
        }

        if let Some(hit) = bvh.intersect(position, dir, config.ray_bias, SKY_RAY_MAX_T) {
            if hit.t <= config.max_bounce_distance {
                let (hit_sky_vis, hit_bent) = estimate_hit_sky(bvh, &hit, config);
                accum.record(&hit, dir, hit_sky_vis, hit_bent);
            }
        } else {
            total_escaped += 1;
            let basis = eval_sh9_unit(dir);
            for j in 0..SH9_COUNT {
                visibility_sh[j] += basis[j];
            }
            if is_upper {
                upper_escaped += 1;
                bent_sum += dir;
                let w = dir.y; // cosine weight relative to +Y zenith
                for j in 0..SH9_COUNT {
                    sky_transfer_sh[j] += basis[j] * w;
                }
            }
        }
    }

    // Exact analytical visibility SH when completely open or completely enclosed (zero quadrature error).
    if total_escaped == sample_count {
        visibility_sh = [0.0; SH9_COUNT];
        visibility_sh[0] = 4.0 * PI * K0; // 2 * sqrt(PI)
    } else if total_escaped == 0 {
        visibility_sh = [0.0; SH9_COUNT];
    } else {
        let solid_angle = 4.0 * PI * inv_n;
        for v in &mut visibility_sh {
            *v *= solid_angle;
        }
    }

    let sky_transfer_scale = 4.0 * PI * inv_n;
    for v in &mut sky_transfer_sh {
        *v *= sky_transfer_scale;
    }

    let sky_vis = if upper_total > 0 { (upper_escaped as f64) / (upper_total as f64) } else { 0.0 };
    let bent_normal = try_normalize(bent_sum).unwrap_or(DVec3::Y);
    let bounce = accum.finalize(sample_count);

    Ok(BakedSample {
        position,
        normal: None,
        sky_vis: sky_vis.clamp(0.0, 1.0),
        bent_normal,
        visibility_sh,
        sky_transfer_sh,
        bounce,
    })
}

/// Bakes a regular 3D [`ProbeGrid`] of volumetric probes covering `[origin, origin + extent]` with
/// resolution `dims = [nx, ny, nz]`.
pub fn bake_probe_grid(
    bvh: &Bvh,
    origin: DVec3,
    extent: DVec3,
    dims: [usize; 3],
    config: &BakeConfig,
) -> Result<ProbeGrid, IrradianceError> {
    validate_grid_spec(origin, extent, dims)?;
    config.validate()?;

    let total = dims[0] * dims[1] * dims[2];
    let mut samples = Vec::with_capacity(total);

    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let pos = probe_grid_position(origin, extent, dims, x, y, z);
                samples.push(bake_probe(bvh, pos, config)?);
            }
        }
    }

    Ok(ProbeGrid { origin, extent, dims, samples })
}

/// Estimates how much open sky is visible from a bounce hit surface (`[0, 1]`) and its bent normal.
fn estimate_hit_sky(bvh: &Bvh, hit: &RayHit, config: &BakeConfig) -> (f64, DVec3) {
    if config.bounce_sky_samples == 0 {
        return (1.0, hit.normal);
    }

    let n = hit.normal;
    let origin = hit.position + n * config.ray_bias;
    let (tangent, bitangent) = orthonormal_basis(n);
    let count = config.bounce_sky_samples;
    let mut escaped = 0usize;
    let mut bent_sum = DVec3::ZERO;

    for i in 0..count {
        let dir = cosine_hemisphere_dir(i, count, n, tangent, bitangent);
        if !bvh.any_hit(origin, dir, 0.0, SKY_RAY_MAX_T) {
            escaped += 1;
            bent_sum += dir;
        }
    }

    let vis = (escaped as f64) / (count as f64);
    let bent = try_normalize(bent_sum).unwrap_or(n);
    (vis, bent)
}

/// Generates a deterministic full-sphere sample with antithetic azimuthal symmetry in both the
/// upper (`y > 0`) and lower (`y < 0`) hemispheres so that `bent_normal == +Y` to machine
/// precision in open sky.
fn stratified_sphere_dir(index: usize, count: usize) -> DVec3 {
    // Structure samples as mirrored upper/lower antithetic quads (4 samples per ring):
    //   0: (+r cos phi, +y, +r sin phi)
    //   1: (-r cos phi, +y, -r sin phi)
    //   2: (+r cos phi, -y, +r sin phi)
    //   3: (-r cos phi, -y, -r sin phi)
    let quads = count / 4;
    let quad_idx = index / 4;
    let sub = index % 4;

    if quad_idx < quads {
        let y = (quad_idx as f64 + 0.5) / (quads as f64);
        let r = libm::sqrt((1.0 - y * y).max(0.0));
        let phi = 2.0 * PI * fract_pos(quad_idx as f64 * GOLDEN_RATIO_CONJUGATE);
        let cx = r * libm::cos(phi);
        let sz = r * libm::sin(phi);
        return match sub {
            0 => DVec3::new(cx, y, sz),
            1 => DVec3::new(-cx, y, -sz),
            2 => DVec3::new(cx, -y, sz),
            _ => DVec3::new(-cx, -y, -sz),
        };
    }

    // Remainder samples (when `count` is not a multiple of 4): alternate +Y and -Y poles.
    if (index - quads * 4).is_multiple_of(2) { DVec3::Y } else { DVec3::NEG_Y }
}

/// Maps a unit surface normal to one of the 6 cardinal bounce bins (`+X, -X, +Y, -Y, +Z, -Z`).
#[inline]
fn normal_bin(n: DVec3) -> usize {
    let ax = n.x.abs();
    let ay = n.y.abs();
    let az = n.z.abs();
    if ax >= ay && ax >= az {
        if n.x >= 0.0 { 0 } else { 1 }
    } else if ay >= az {
        if n.y >= 0.0 { 2 } else { 3 }
    } else if n.z >= 0.0 {
        4
    } else {
        5
    }
}

const CARDINAL_NORMALS: [DVec3; 6] = [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z];

#[derive(Default)]
struct LobeAccum {
    hits: usize,
    albedo_sum: DVec3,
    normal_sum: DVec3,
    incoming_sum: DVec3,
    hit_sky_vis_sum: f64,
    hit_bent_sum: DVec3,
}

#[derive(Default)]
struct BounceAccumulator {
    bins: [LobeAccum; 6],
}

impl BounceAccumulator {
    #[inline]
    fn record(&mut self, hit: &RayHit, ray_dir: DVec3, hit_sky_vis: f64, hit_bent_normal: DVec3) {
        let b = normal_bin(hit.normal);
        let acc = &mut self.bins[b];
        acc.hits += 1;
        acc.albedo_sum += hit.albedo;
        acc.normal_sum += hit.normal;
        acc.incoming_sum += ray_dir;
        acc.hit_sky_vis_sum += hit_sky_vis;
        acc.hit_bent_sum += hit_bent_normal;
    }

    fn finalize(self, total_samples: usize) -> BounceTransfer {
        let inv_total = 1.0 / (total_samples.max(1) as f64);
        let mut lobes = [BounceLobe::default(); 6];

        let mut total_hits = 0usize;
        let mut albedo_all = DVec3::ZERO;
        let mut normal_all = DVec3::ZERO;
        let mut incoming_all = DVec3::ZERO;

        for (idx, acc) in self.bins.into_iter().enumerate() {
            if acc.hits == 0 {
                lobes[idx].surface_normal = CARDINAL_NORMALS[idx];
                lobes[idx].incoming_dir = -CARDINAL_NORMALS[idx];
                lobes[idx].hit_bent_normal = CARDINAL_NORMALS[idx];
                continue;
            }
            let inv_h = 1.0 / (acc.hits as f64);
            let avg_albedo = (acc.albedo_sum * inv_h).clamp(DVec3::ZERO, DVec3::ONE);
            let avg_normal = normalize_or(acc.normal_sum, CARDINAL_NORMALS[idx]);
            let avg_incoming = normalize_or(acc.incoming_sum, -CARDINAL_NORMALS[idx]);
            let avg_sky_vis = (acc.hit_sky_vis_sum * inv_h).clamp(0.0, 1.0);
            let avg_bent = normalize_or(acc.hit_bent_sum, avg_normal);

            lobes[idx] = BounceLobe {
                weight: ((acc.hits as f64) * inv_total).clamp(0.0, 1.0),
                albedo: avg_albedo,
                surface_normal: avg_normal,
                incoming_dir: avg_incoming,
                hit_sky_vis: avg_sky_vis,
                hit_bent_normal: avg_bent,
            };

            total_hits += acc.hits;
            albedo_all += acc.albedo_sum;
            normal_all += acc.normal_sum;
            incoming_all += acc.incoming_sum;
        }

        if total_hits == 0 {
            return BounceTransfer { lobes, ..BounceTransfer::default() };
        }

        let inv_all = 1.0 / (total_hits as f64);
        BounceTransfer {
            lobes,
            total_weight: ((total_hits as f64) * inv_total).clamp(0.0, 1.0),
            average_albedo: (albedo_all * inv_all).clamp(DVec3::ZERO, DVec3::ONE),
            dominant_normal: normalize_or(normal_all, DVec3::Y),
            dominant_incoming_dir: normalize_or(incoming_all, DVec3::NEG_Y),
        }
    }
}

pub(crate) fn validate_grid_spec(origin: DVec3, extent: DVec3, dims: [usize; 3]) -> Result<(), IrradianceError> {
    validate_vec3_finite("grid.origin", origin)?;
    validate_vec3_finite("grid.extent", extent)?;
    if dims[0] == 0 || dims[1] == 0 || dims[2] == 0 {
        return Err(IrradianceError::InvalidGridDimensions { dims });
    }
    let ext = [extent.x, extent.y, extent.z];
    for axis in 0..3 {
        if ext[axis] < 0.0 || (dims[axis] > 1 && ext[axis] <= 0.0) {
            return Err(IrradianceError::InvalidBounds {
                min: [origin.x, origin.y, origin.z],
                max: [origin.x + extent.x, origin.y + extent.y, origin.z + extent.z],
            });
        }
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
    let fx = if dims[0] <= 1 { 0.5 } else { (x as f64) / ((dims[0] - 1) as f64) };
    let fy = if dims[1] <= 1 { 0.5 } else { (y as f64) / ((dims[1] - 1) as f64) };
    let fz = if dims[2] <= 1 { 0.5 } else { (z as f64) / ((dims[2] - 1) as f64) };
    DVec3::new(origin.x + extent.x * fx, origin.y + extent.y * fy, origin.z + extent.z * fz)
}

#[inline]
pub(crate) fn trilinear_coords(
    origin: DVec3,
    extent: DVec3,
    dims: [usize; 3],
    position: DVec3,
) -> (usize, usize, f64, usize, usize, f64, usize, usize, f64) {
    #[inline]
    fn axis_coord(p: f64, o: f64, e: f64, n: usize) -> (usize, usize, f64) {
        if n <= 1 || e <= 1e-18 {
            return (0, 0, 0.0);
        }
        let u = ((p - o) / e).clamp(0.0, 1.0) * ((n - 1) as f64);
        let i0 = (libm::floor(u) as usize).min(n - 1);
        let i1 = (i0 + 1).min(n - 1);
        let t = (u - (i0 as f64)).clamp(0.0, 1.0);
        (i0, i1, t)
    }

    let (x0, x1, tx) = axis_coord(position.x, origin.x, extent.x, dims[0]);
    let (y0, y1, ty) = axis_coord(position.y, origin.y, extent.y, dims[1]);
    let (z0, z1, tz) = axis_coord(position.z, origin.z, extent.z, dims[2]);
    (x0, x1, tx, y0, y1, ty, z0, z1, tz)
}

#[inline]
fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
