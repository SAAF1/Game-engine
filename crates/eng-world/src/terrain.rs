//! Hybrid procedural + hand-authored terrain heightfield composer.

use crate::error::{
    WorldError, check_all, check_finite, check_lod, check_non_negative, check_positive, check_ranges, invalid,
    parse_ron, to_ron_pretty,
};
use crate::origin::{ChunkCoord, MAX_LOD};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

const MAX_SMOOTHING_PASSES: u32 = 256;
const MAX_GRID_VERTICES: usize = 1025;
const NORMAL_EPS_M: f64 = 0.05;
const G_C: f64 = 0.923_879_532_511_286_7;
const G_S: f64 = 0.382_683_432_365_089_8;
const G_D: f64 = FRAC_1_SQRT_2;

const GRADIENTS_2D: [[f64; 2]; 16] = [
    [1.0, 0.0],
    [G_C, G_S],
    [G_D, G_D],
    [G_S, G_C],
    [0.0, 1.0],
    [-G_S, G_C],
    [-G_D, G_D],
    [-G_C, G_S],
    [-1.0, 0.0],
    [-G_C, -G_S],
    [-G_D, -G_D],
    [-G_S, -G_C],
    [0.0, -1.0],
    [G_S, -G_C],
    [G_D, -G_D],
    [G_C, -G_S],
];

#[inline]
pub(crate) fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[inline]
pub(crate) fn hash2(seed: u64, ix: i64, iz: i64) -> u64 {
    let hx = splitmix64((ix as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ seed);
    let hz = splitmix64((iz as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ hx);
    splitmix64(hx ^ hz.rotate_left(29))
}

#[inline]
fn quintic(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    if edge1 <= edge0 {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn rotate_octave(x: f64, z: f64, lac: f64) -> (f64, f64) {
    ((0.8 * x - 0.6 * z) * lac, (0.6 * x + 0.8 * z) * lac)
}

#[inline]
fn normal_from_diff(dh_x: f64, dh_z: f64, two_step: f64) -> DVec3 {
    let len = libm::hypot(libm::hypot(dh_x, dh_z), two_step);
    if !len.is_finite() || len == 0.0 { DVec3::Y } else { DVec3::new(-dh_x / len, two_step / len, -dh_z / len) }
}

#[inline]
fn grad_noise_2d(seed: u64, x: f64, z: f64) -> f64 {
    if !x.is_finite() || !z.is_finite() {
        return 0.0;
    }
    let (x0, z0) = (libm::floor(x), libm::floor(z));
    let (fx, fz) = (x - x0, z - z0);
    if !fx.is_finite() || !fz.is_finite() {
        return 0.0;
    }
    let (ix, iz) = (x0 as i64, z0 as i64);
    let (ix1, iz1) = (ix.wrapping_add(1), iz.wrapping_add(1));
    let dot = |gx: i64, gz: i64, dx: f64, dz: f64| {
        let g = GRADIENTS_2D[(hash2(seed, gx, gz) & 15) as usize];
        g[0] * dx + g[1] * dz
    };
    let (u, v) = (quintic(fx), quintic(fz));
    let nx0 = dot(ix, iz, fx, fz) + u * (dot(ix1, iz, fx - 1.0, fz) - dot(ix, iz, fx, fz));
    let nx1 = dot(ix, iz1, fx, fz - 1.0) + u * (dot(ix1, iz1, fx - 1.0, fz - 1.0) - dot(ix, iz1, fx, fz - 1.0));
    (nx0 + v * (nx1 - nx0)) * std::f64::consts::SQRT_2
}

/// Biome classification assigned to every terrain sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BiomeKind {
    Seabed,
    Beach,
    Grassland,
    Forest,
    AlpineRock,
}

/// How a hand-authored [`HeightStamp`] modifies terrain elevation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StampOp {
    Add,
    Set,
    Flatten,
    Carve,
}

/// Radial falloff curve from `inner_radius_m` (`weight = 1`) to `outer_radius_m` (`weight = 0`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StampFalloff {
    Cubic,
    #[default]
    Quintic,
    Cosine,
}

impl StampFalloff {
    #[inline]
    fn weight(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Cubic => 1.0 - t * t * (3.0 - 2.0 * t),
            Self::Quintic => 1.0 - quintic(t),
            Self::Cosine => 0.5 * (1.0 + libm::cos(PI * t)),
        }
    }
}

/// Hand-authored circular terrain modifier blended onto procedural terrain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightStamp {
    pub name: String,
    pub center_xz: [f64; 2],
    pub inner_radius_m: f64,
    pub outer_radius_m: f64,
    pub op: StampOp,
    pub value_m: f64,
    pub falloff: StampFalloff,
}

impl HeightStamp {
    pub fn validate(&self) -> Result<(), WorldError> {
        check_all(
            &[
                ("stamp.center_xz[0]", self.center_xz[0]),
                ("stamp.center_xz[1]", self.center_xz[1]),
                ("stamp.value_m", self.value_m),
            ],
            check_finite,
        )?;
        check_non_negative("stamp.inner_radius_m", self.inner_radius_m)?;
        check_positive("stamp.outer_radius_m", self.outer_radius_m)?;
        if self.outer_radius_m <= self.inner_radius_m {
            return Err(invalid(
                "stamp.outer_radius_m",
                format!("{} <= inner_radius_m {}", self.outer_radius_m, self.inner_radius_m),
            ));
        }
        Ok(())
    }

    #[inline]
    fn apply(&self, x: f64, z: f64, h: f64) -> f64 {
        let r = libm::hypot(x - self.center_xz[0], z - self.center_xz[1]);
        if !r.is_finite() || r >= self.outer_radius_m {
            return h;
        }
        let w = if r <= self.inner_radius_m {
            1.0
        } else {
            self.falloff.weight((r - self.inner_radius_m) / (self.outer_radius_m - self.inner_radius_m))
        };
        match self.op {
            StampOp::Add => h + w * self.value_m,
            StampOp::Set | StampOp::Flatten => h + w * (self.value_m - h),
            StampOp::Carve => h.min(h + w * (self.value_m - h)),
        }
    }
}

/// Control point along a [`RoadSpline`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadPoint {
    pub x: f64,
    pub z: f64,
    pub elevation_m: Option<f64>,
}

/// Curve tessellation mode for [`RoadSpline`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoadInterpolation {
    Polyline,
    CatmullRom { subdivisions_per_segment: u32 },
}

/// Hand-authored road corridor that grades terrain and excludes foliage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadSpline {
    pub name: String,
    pub points: Vec<RoadPoint>,
    pub half_width_m: f64,
    pub embankment_width_m: f64,
    pub interpolation: RoadInterpolation,
    pub min_elevation_m: Option<f64>,
    pub profile_smoothing_passes: u32,
}

impl RoadSpline {
    pub fn validate(&self) -> Result<(), WorldError> {
        if self.points.len() < 2 {
            return Err(WorldError::TooFewElements { field: "road.points", min_len: 2, actual: self.points.len() });
        }
        check_all(
            &[("road.half_width_m", self.half_width_m), ("road.embankment_width_m", self.embankment_width_m)],
            check_positive,
        )?;
        if let Some(min_y) = self.min_elevation_m {
            check_finite("road.min_elevation_m", min_y)?;
        }
        if self.profile_smoothing_passes > MAX_SMOOTHING_PASSES {
            return Err(WorldError::OutOfRange {
                field: "road.profile_smoothing_passes",
                value: f64::from(self.profile_smoothing_passes),
                min: 0.0,
                max: f64::from(MAX_SMOOTHING_PASSES),
            });
        }
        if let RoadInterpolation::CatmullRom { subdivisions_per_segment: s } = self.interpolation
            && !(1..=128).contains(&s)
        {
            return Err(invalid("road.interpolation.subdivisions_per_segment", format!("must be in 1..=128, got {s}")));
        }
        for p in &self.points {
            check_all(&[("road.points[].x", p.x), ("road.points[].z", p.z)], check_finite)?;
            if let Some(y) = p.elevation_m {
                check_finite("road.points[].elevation_m", y)?;
            }
        }
        Ok(())
    }
}

/// Biome elevation, slope, and moisture thresholds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BiomeSpec {
    pub beach_max_height_m: f64,
    pub beach_max_slope_rad: f64,
    pub alpine_min_elevation_m: f64,
    pub rock_min_slope_rad: f64,
    pub moisture_frequency_per_m: f64,
    pub forest_moisture_threshold: f64,
}

impl Default for BiomeSpec {
    fn default() -> Self {
        Self {
            beach_max_height_m: 3.5,
            beach_max_slope_rad: 0.30,
            alpine_min_elevation_m: 140.0,
            rock_min_slope_rad: 0.62,
            moisture_frequency_per_m: 1.0 / 600.0,
            forest_moisture_threshold: 0.42,
        }
    }
}

impl BiomeSpec {
    pub fn validate(&self) -> Result<(), WorldError> {
        check_non_negative("biome.beach_max_height_m", self.beach_max_height_m)?;
        check_finite("biome.alpine_min_elevation_m", self.alpine_min_elevation_m)?;
        check_positive("biome.moisture_frequency_per_m", self.moisture_frequency_per_m)?;
        check_ranges(&[
            ("biome.beach_max_slope_rad", self.beach_max_slope_rad, 0.0, FRAC_PI_2),
            ("biome.rock_min_slope_rad", self.rock_min_slope_rad, 0.0, FRAC_PI_2),
            ("biome.forest_moisture_threshold", self.forest_moisture_threshold, 0.0, 1.0),
        ])
    }
}

/// Complete RON-serializable hybrid terrain specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainSpec {
    pub seed: u64,
    pub sea_level_m: f64,
    pub base_elevation_offset_m: f64,
    pub fbm_octaves: u8,
    pub base_frequency_per_m: f64,
    pub lacunarity: f64,
    pub persistence: f64,
    pub base_amplitude_m: f64,
    pub ridge_octaves: u8,
    pub ridge_frequency_per_m: f64,
    pub ridge_amplitude_m: f64,
    pub ridge_gain: f64,
    pub ridge_land_mask: bool,
    pub domain_warp_m: f64,
    pub domain_warp_frequency_per_m: f64,
    pub biome: BiomeSpec,
    pub stamps: Vec<HeightStamp>,
    pub roads: Vec<RoadSpline>,
}

impl TerrainSpec {
    pub fn archipelago(seed: u64) -> Self {
        Self {
            seed,
            sea_level_m: 0.0,
            base_elevation_offset_m: -14.0,
            fbm_octaves: 5,
            base_frequency_per_m: 1.0 / 1800.0,
            lacunarity: 2.02,
            persistence: 0.5,
            base_amplitude_m: 95.0,
            ridge_octaves: 4,
            ridge_frequency_per_m: 1.0 / 1100.0,
            ridge_amplitude_m: 140.0,
            ridge_gain: 1.8,
            ridge_land_mask: true,
            domain_warp_m: 120.0,
            domain_warp_frequency_per_m: 1.0 / 2200.0,
            biome: BiomeSpec::default(),
            stamps: Vec::new(),
            roads: Vec::new(),
        }
    }

    pub fn continental(seed: u64) -> Self {
        Self {
            base_elevation_offset_m: 28.0,
            fbm_octaves: 6,
            base_frequency_per_m: 1.0 / 3200.0,
            lacunarity: 2.05,
            persistence: 0.48,
            base_amplitude_m: 140.0,
            ridge_octaves: 5,
            ridge_frequency_per_m: 1.0 / 1600.0,
            ridge_amplitude_m: 280.0,
            ridge_gain: 2.0,
            domain_warp_m: 220.0,
            domain_warp_frequency_per_m: 1.0 / 3600.0,
            biome: BiomeSpec { alpine_min_elevation_m: 210.0, ..BiomeSpec::default() },
            ..Self::archipelago(seed)
        }
    }

    pub fn from_ron(ron_str: &str) -> Result<Self, WorldError> {
        parse_ron(ron_str, Self::validate)
    }
    pub fn to_ron(&self) -> Result<String, WorldError> {
        to_ron_pretty(self, Self::validate)
    }

    pub fn validate(&self) -> Result<(), WorldError> {
        check_all(
            &[("sea_level_m", self.sea_level_m), ("base_elevation_offset_m", self.base_elevation_offset_m)],
            check_finite,
        )?;
        if !(1..=12).contains(&self.fbm_octaves) {
            return Err(invalid("fbm_octaves", format!("must be in 1..=12, got {}", self.fbm_octaves)));
        }
        if self.ridge_octaves > 10 {
            return Err(invalid("ridge_octaves", format!("must be in 0..=10, got {}", self.ridge_octaves)));
        }
        check_all(
            &[
                ("base_frequency_per_m", self.base_frequency_per_m),
                ("ridge_frequency_per_m", self.ridge_frequency_per_m),
                ("domain_warp_frequency_per_m", self.domain_warp_frequency_per_m),
            ],
            check_positive,
        )?;
        check_all(
            &[
                ("base_amplitude_m", self.base_amplitude_m),
                ("ridge_amplitude_m", self.ridge_amplitude_m),
                ("domain_warp_m", self.domain_warp_m),
            ],
            check_non_negative,
        )?;
        check_ranges(&[
            ("lacunarity", self.lacunarity, 1.0, 8.0),
            ("persistence", self.persistence, 0.0, 1.0),
            ("ridge_gain", self.ridge_gain, 0.0, 4.0),
        ])?;
        self.biome.validate()?;
        self.stamps.iter().try_for_each(HeightStamp::validate)?;
        self.roads.iter().try_for_each(RoadSpline::validate)
    }
}

/// Point query result returned by [`TerrainField::sample`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainSample {
    pub elevation_m: f64,
    pub normal: DVec3,
    pub slope_rad: f64,
    pub water_depth_m: f64,
    pub distance_to_road_m: f64,
    pub distance_to_road_edge_m: f64,
    pub biome: BiomeKind,
}

/// Sampled heightmap grid for a single terrain chunk.
#[derive(Clone, Debug, PartialEq)]
pub struct ChunkHeightGrid {
    pub coord: ChunkCoord,
    pub base_chunk_m: f64,
    pub vertices_per_side: usize,
    pub elevations_m: Vec<f64>,
    pub normals: Vec<DVec3>,
    pub biomes: Vec<BiomeKind>,
    pub min_elevation_m: f64,
    pub max_elevation_m: f64,
}

impl ChunkHeightGrid {
    #[inline]
    pub const fn index(&self, ix: usize, iz: usize) -> usize {
        iz * self.vertices_per_side + ix
    }
}

#[derive(Clone, Copy, Debug)]
struct RoadSegment {
    a: DVec2,
    y_a: f64,
    y_b: f64,
    ab: DVec2,
    inv_len_sq: f64,
}

#[derive(Clone, Debug)]
struct CompiledRoad {
    half_width_m: f64,
    embankment_width_m: f64,
    influence_radius_m: f64,
    aabb_min: DVec2,
    aabb_max: DVec2,
    segments: Vec<RoadSegment>,
}

impl CompiledRoad {
    fn closest_point(&self, pt: DVec2) -> (f64, f64) {
        self.segments.iter().fold((f64::INFINITY, 0.0), |best, s| {
            let t = if s.inv_len_sq > 0.0 {
                (((pt.x - s.a.x) * s.ab.x + (pt.y - s.a.y) * s.ab.y) * s.inv_len_sq).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = libm::hypot(pt.x - (s.a.x + t * s.ab.x), pt.y - (s.a.y + t * s.ab.y));
            if d < best.0 { (d, s.y_a + t * (s.y_b - s.y_a)) } else { best }
        })
    }
}

/// Compiled, immutable, thread-safe hybrid terrain field.
#[derive(Clone, Debug)]
pub struct TerrainField {
    spec: TerrainSpec,
    fbm_seed: u64,
    ridge_seed: u64,
    warp_seed_x: u64,
    warp_seed_z: u64,
    moisture_seed: u64,
    fbm_norm: f64,
    ridge_norm: f64,
    roads: Vec<CompiledRoad>,
}

impl TerrainField {
    pub fn new(spec: TerrainSpec) -> Result<Self, WorldError> {
        spec.validate()?;
        let norm = |n: u8, decay: f64| {
            let s = (0..n).fold((0.0, 1.0), |(s, a), _| (s + a, a * decay)).0;
            if s > 0.0 { 1.0 / s } else { 1.0 }
        };
        let mut field = Self {
            fbm_seed: splitmix64(spec.seed ^ 0x243f_6a88_85a3_08d3),
            ridge_seed: splitmix64(spec.seed ^ 0x1319_8a2e_0370_7344),
            warp_seed_x: splitmix64(spec.seed ^ 0xa409_3822_299f_31d0),
            warp_seed_z: splitmix64(spec.seed ^ 0x082e_fa98_ec4e_6c89),
            moisture_seed: splitmix64(spec.seed ^ 0x4528_21e6_38d0_1377),
            fbm_norm: norm(spec.fbm_octaves, spec.persistence),
            ridge_norm: norm(spec.ridge_octaves, 0.5),
            spec,
            roads: Vec::new(),
        };
        field.roads = field.spec.roads.iter().map(|r| field.compile_road(r)).collect();
        Ok(field)
    }

    #[inline]
    pub fn spec(&self) -> &TerrainSpec {
        &self.spec
    }

    fn base_and_stamps_elevation(&self, x: f64, z: f64) -> f64 {
        let (mut qx, mut qz) = (x, z);
        if self.spec.domain_warp_m > 0.0 {
            let wf = self.spec.domain_warp_frequency_per_m;
            qx += grad_noise_2d(self.warp_seed_x, x * wf, z * wf) * self.spec.domain_warp_m;
            qz += grad_noise_2d(self.warp_seed_z, x * wf + 17.3, z * wf - 11.7) * self.spec.domain_warp_m;
        }
        let (mut fbm, mut amp) = (0.0, 1.0);
        let (mut px, mut pz) = (qx * self.spec.base_frequency_per_m, qz * self.spec.base_frequency_per_m);
        for oct in 0..self.spec.fbm_octaves {
            fbm += amp * grad_noise_2d(splitmix64(self.fbm_seed.wrapping_add(u64::from(oct) * 0x9e37_79b9)), px, pz);
            (px, pz) = rotate_octave(px, pz, self.spec.lacunarity);
            amp *= self.spec.persistence;
        }
        let base_h = self.spec.base_elevation_offset_m + fbm * self.fbm_norm * self.spec.base_amplitude_m;
        let mut h = base_h;
        if self.spec.ridge_octaves > 0 && self.spec.ridge_amplitude_m > 0.0 {
            let (mut r_sum, mut w, mut r_amp) = (0.0, 1.0, 1.0);
            let (mut rx, mut rz) = (qx * self.spec.ridge_frequency_per_m, qz * self.spec.ridge_frequency_per_m);
            for oct in 0..self.spec.ridge_octaves {
                let n = grad_noise_2d(splitmix64(self.ridge_seed.wrapping_add(u64::from(oct) * 0xbf58_476d)), rx, rz);
                let s = (1.0 - libm::sqrt(n * n + 1e-4)).powi(2) * w;
                w = (s * self.spec.ridge_gain).clamp(0.0, 1.0);
                r_sum += s * r_amp;
                (rx, rz) = rotate_octave(rx, rz, self.spec.lacunarity);
                r_amp *= 0.5;
            }
            let mask = if self.spec.ridge_land_mask {
                smoothstep(self.spec.sea_level_m - 10.0, self.spec.sea_level_m + 35.0, base_h)
            } else {
                1.0
            };
            h += r_sum * self.ridge_norm * self.spec.ridge_amplitude_m * mask;
        }
        self.spec.stamps.iter().fold(h, |acc, s| s.apply(x, z, acc))
    }

    /// Evaluates exact terrain elevation in metres at `(x, z)`.
    pub fn elevation_at(&self, x: f64, z: f64) -> f64 {
        if !x.is_finite() || !z.is_finite() {
            return self.spec.sea_level_m;
        }
        let mut h = self.base_and_stamps_elevation(x, z);
        if self.roads.is_empty() {
            return h;
        }
        let pt = DVec2::new(x, z);
        let (mut max_w, mut sum_w, mut sum_wy) = (0.0_f64, 0.0_f64, 0.0_f64);
        for road in &self.roads {
            if x < road.aabb_min.x || x > road.aabb_max.x || z < road.aabb_min.y || z > road.aabb_max.y {
                continue;
            }
            let (dist, road_y) = road.closest_point(pt);
            if dist >= road.influence_radius_m {
                continue;
            }
            let w = if dist <= road.half_width_m {
                1.0
            } else {
                1.0 - quintic(((dist - road.half_width_m) / road.embankment_width_m).clamp(0.0, 1.0))
            };
            if w > 0.0 {
                max_w = max_w.max(w);
                sum_w += w;
                sum_wy += w * road_y;
            }
        }
        if sum_w > 0.0 {
            h += max_w * (sum_wy / sum_w - h);
        }
        h
    }

    /// Returns `(distance_to_road_centerline_m, signed_distance_to_road_edge_m)` at `(x, z)`.
    pub fn road_distances_at(&self, x: f64, z: f64) -> (f64, f64) {
        if self.roads.is_empty() || !x.is_finite() || !z.is_finite() {
            return (f64::INFINITY, f64::INFINITY);
        }
        let pt = DVec2::new(x, z);
        self.roads.iter().fold((f64::INFINITY, f64::INFINITY), |(mc, me), r| {
            let (d, _) = r.closest_point(pt);
            (mc.min(d), me.min(d - r.half_width_m))
        })
    }

    #[inline]
    fn classify_biome(&self, x: f64, z: f64, elevation_m: f64, slope_rad: f64) -> BiomeKind {
        let (sea, b) = (self.spec.sea_level_m, &self.spec.biome);
        if elevation_m < sea {
            BiomeKind::Seabed
        } else if elevation_m < sea + b.beach_max_height_m && slope_rad <= b.beach_max_slope_rad {
            BiomeKind::Beach
        } else if elevation_m >= b.alpine_min_elevation_m || slope_rad >= b.rock_min_slope_rad {
            BiomeKind::AlpineRock
        } else {
            let f = b.moisture_frequency_per_m;
            let m1 = grad_noise_2d(self.moisture_seed, x * f, z * f);
            let m2 = grad_noise_2d(splitmix64(self.moisture_seed ^ 0x517c_c1b7), x * f * 2.1, z * f * 2.1);
            if (0.5 + 0.5 * (0.72 * m1 + 0.28 * m2)).clamp(0.0, 1.0) >= b.forest_moisture_threshold {
                BiomeKind::Forest
            } else {
                BiomeKind::Grassland
            }
        }
    }

    pub fn sample(&self, x: f64, z: f64) -> TerrainSample {
        self.sample_with_elevation(x, z, self.elevation_at(x, z))
    }

    pub(crate) fn sample_with_elevation(&self, x: f64, z: f64, elevation_m: f64) -> TerrainSample {
        let valid = x.is_finite() && z.is_finite() && elevation_m.is_finite();
        let (sx, sz, elev) = if valid { (x, z, elevation_m) } else { (0.0, 0.0, self.spec.sea_level_m) };
        let normal = if valid {
            normal_from_diff(
                self.elevation_at(x + NORMAL_EPS_M, z) - self.elevation_at(x - NORMAL_EPS_M, z),
                self.elevation_at(x, z + NORMAL_EPS_M) - self.elevation_at(x, z - NORMAL_EPS_M),
                2.0 * NORMAL_EPS_M,
            )
        } else {
            DVec3::Y
        };
        let slope_rad = if valid { libm::acos(normal.y.clamp(-1.0, 1.0)) } else { 0.0 };
        let (distance_to_road_m, distance_to_road_edge_m) =
            if valid { self.road_distances_at(x, z) } else { (f64::INFINITY, f64::INFINITY) };
        TerrainSample {
            elevation_m: elev,
            normal,
            slope_rad,
            water_depth_m: (self.spec.sea_level_m - elev).max(0.0),
            distance_to_road_m,
            distance_to_road_edge_m,
            biome: self.classify_biome(sx, sz, elev, slope_rad),
        }
    }

    /// Samples a regular `vertices_per_side × vertices_per_side` heightmap grid with bit-exact seams.
    pub fn sample_chunk_grid(
        &self,
        coord: ChunkCoord,
        base_chunk_m: f64,
        vertices_per_side: usize,
    ) -> Result<ChunkHeightGrid, WorldError> {
        check_positive("base_chunk_m", base_chunk_m)?;
        check_lod(coord.lod, MAX_LOD)?;
        if !(2..=MAX_GRID_VERTICES).contains(&vertices_per_side) {
            return Err(invalid(
                "vertices_per_side",
                format!("must be in 2..={MAX_GRID_VERTICES}, got {vertices_per_side}"),
            ));
        }
        let n = vertices_per_side;
        let (min, max) = (coord.min_world_xz(base_chunk_m), coord.max_world_xz(base_chunk_m));
        let step = coord.size_m(base_chunk_m) / ((n - 1) as f64);
        if !min.is_finite() || !max.is_finite() || !step.is_finite() || step <= 0.0 {
            return Err(invalid("coord", "chunk bounds overflowed finite f64 range"));
        }

        let axis = |lo: f64, hi: f64| -> Vec<f64> {
            (0..n + 2)
                .map(|k| match k {
                    0 => lo - step,
                    1 => lo,
                    k if k == n - 1 => hi - step,
                    k if k == n => hi,
                    k if k == n + 1 => hi + step,
                    k => lo + ((k - 1) as f64) * step,
                })
                .collect()
        };
        let (xs, zs, apron_n) = (axis(min.x, max.x), axis(min.y, max.y), n + 2);
        let apron_h: Vec<f64> = zs.iter().flat_map(|&z| xs.iter().map(move |&x| self.elevation_at(x, z))).collect();

        let (mut elevations_m, mut normals, mut biomes) =
            (Vec::with_capacity(n * n), Vec::with_capacity(n * n), Vec::with_capacity(n * n));
        let (mut min_elevation_m, mut max_elevation_m, two_step) = (f64::INFINITY, f64::NEG_INFINITY, 2.0 * step);
        for iz in 0..n {
            let (az, z) = (iz + 1, zs[iz + 1]);
            for ix in 0..n {
                let (ax, x) = (ix + 1, xs[ix + 1]);
                let h = apron_h[az * apron_n + ax];
                let normal = normal_from_diff(
                    apron_h[az * apron_n + ax + 1] - apron_h[az * apron_n + ax - 1],
                    apron_h[(az + 1) * apron_n + ax] - apron_h[(az - 1) * apron_n + ax],
                    two_step,
                );
                min_elevation_m = min_elevation_m.min(h);
                max_elevation_m = max_elevation_m.max(h);
                elevations_m.push(h);
                normals.push(normal);
                biomes.push(self.classify_biome(x, z, h, libm::acos(normal.y.clamp(-1.0, 1.0))));
            }
        }
        Ok(ChunkHeightGrid {
            coord,
            base_chunk_m,
            vertices_per_side,
            elevations_m,
            normals,
            biomes,
            min_elevation_m,
            max_elevation_m,
        })
    }

    fn compile_road(&self, road: &RoadSpline) -> CompiledRoad {
        let mut resolved: Vec<(DVec2, f64, bool)> = road
            .points
            .iter()
            .map(|p| {
                let (y, pinned) = p.elevation_m.map_or_else(
                    || {
                        let s = self.base_and_stamps_elevation(p.x, p.z);
                        (road.min_elevation_m.map_or(s, |m| s.max(m)), false)
                    },
                    |y| (y, true),
                );
                (DVec2::new(p.x, p.z), y, pinned)
            })
            .collect();

        let mut vertices = match road.interpolation {
            RoadInterpolation::Polyline => resolved,
            RoadInterpolation::CatmullRom { subdivisions_per_segment: subs } => {
                let n = resolved.len();
                let mut out = Vec::with_capacity((n - 1) * subs as usize + 1);
                for i in 0..(n - 1) {
                    let (p1, p2) = (resolved[i], resolved[i + 1]);
                    let p0 = if i == 0 { (p1.0 * 2.0 - p2.0, 2.0 * p1.1 - p2.1, p1.2) } else { resolved[i - 1] };
                    let p3 = if i + 2 >= n { (p2.0 * 2.0 - p1.0, 2.0 * p2.1 - p1.1, p2.2) } else { resolved[i + 2] };
                    let both_pinned = p1.2 && p2.2;
                    for s in 0..subs {
                        let (pos, y) = centripetal_catmull_rom(
                            (p0.0, p0.1),
                            (p1.0, p1.1),
                            (p2.0, p2.1),
                            (p3.0, p3.1),
                            f64::from(s) / f64::from(subs),
                        );
                        let yc = road.min_elevation_m.filter(|_| !both_pinned).map_or(y, |m| y.max(m));
                        out.push((pos, yc, (s == 0 && p1.2) || both_pinned));
                    }
                }
                out.extend(resolved.pop());
                out
            }
        };

        if vertices.len() >= 3 {
            for _ in 0..road.profile_smoothing_passes {
                let prev: Vec<f64> = vertices.iter().map(|v| v.1).collect();
                for i in 1..(vertices.len() - 1) {
                    if !vertices[i].2 {
                        let s = 0.25 * prev[i - 1] + 0.5 * prev[i] + 0.25 * prev[i + 1];
                        vertices[i].1 = road.min_elevation_m.map_or(s, |m| s.max(m));
                    }
                }
            }
        }

        let r = road.half_width_m + road.embankment_width_m;
        let (mut min_x, mut min_z, mut max_x, mut max_z) =
            (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        let segments = vertices
            .windows(2)
            .map(|w| {
                let ((a, y_a, _), (b, y_b, _)) = (w[0], w[1]);
                (min_x, min_z, max_x, max_z) = (
                    min_x.min(a.x).min(b.x),
                    min_z.min(a.y).min(b.y),
                    max_x.max(a.x).max(b.x),
                    max_z.max(a.y).max(b.y),
                );
                let ab = b - a;
                let len_sq = ab.x * ab.x + ab.y * ab.y;
                RoadSegment {
                    a,
                    y_a,
                    y_b,
                    ab,
                    inv_len_sq: if len_sq > 1e-24 && len_sq.is_finite() { 1.0 / len_sq } else { 0.0 },
                }
            })
            .collect();

        CompiledRoad {
            half_width_m: road.half_width_m,
            embankment_width_m: road.embankment_width_m,
            influence_radius_m: r,
            aabb_min: DVec2::new(min_x - r, min_z - r),
            aabb_max: DVec2::new(max_x + r, max_z + r),
            segments,
        }
    }
}

fn centripetal_catmull_rom(
    p0: (DVec2, f64),
    p1: (DVec2, f64),
    p2: (DVec2, f64),
    p3: (DVec2, f64),
    u: f64,
) -> (DVec2, f64) {
    let knot = |a: DVec2, b: DVec2| libm::sqrt(libm::hypot(b.x - a.x, b.y - a.y)).max(1e-6);
    let t1 = knot(p0.0, p1.0);
    let t2 = t1 + knot(p1.0, p2.0);
    let t3 = t2 + knot(p2.0, p3.0);
    let t = t1 + u.clamp(0.0, 1.0) * (t2 - t1);
    let lerp = |a: (DVec2, f64), b: (DVec2, f64), ta: f64, tb: f64| {
        let w = (t - ta) / (tb - ta);
        (a.0 + (b.0 - a.0) * w, a.1 + (b.1 - a.1) * w)
    };
    let (a1, a2, a3) = (lerp(p0, p1, 0.0, t1), lerp(p1, p2, t1, t2), lerp(p2, p3, t2, t3));
    lerp(lerp(a1, a2, 0.0, t2), lerp(a2, a3, t1, t3), t1, t2)
}
