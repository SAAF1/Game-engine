//! Hybrid procedural + hand-authored terrain heightfield composer.
//!
//! Combines deterministic pure-Rust (`libm`) multi-octave gradient fBm and smooth ridged-multifractal
//! noise with hand-authored [`HeightStamp`] overrides (`Add`, `Set`, `Flatten`, `Carve`) and
//! [`RoadSpline`] corridors (polyline or centripetal Catmull-Rom) that grade drivable roadbeds and
//! expose exact distance-to-road queries for foliage exclusion.

use crate::error::{WorldError, check_finite, check_non_negative, check_positive, check_range};
use crate::origin::{ChunkCoord, point_to_segment_dist};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

/// Sixteen exact unit-circle gradient directions (`22.5°` increments) for bit-exact, fast 2D noise.
const GRADIENTS_2D: [[f64; 2]; 16] = [
    [1.0, 0.0],
    [0.923_879_532_511_286_7, 0.382_683_432_365_089_8],
    [FRAC_1_SQRT_2, FRAC_1_SQRT_2],
    [0.382_683_432_365_089_8, 0.923_879_532_511_286_7],
    [0.0, 1.0],
    [-0.382_683_432_365_089_8, 0.923_879_532_511_286_7],
    [-FRAC_1_SQRT_2, FRAC_1_SQRT_2],
    [-0.923_879_532_511_286_7, 0.382_683_432_365_089_8],
    [-1.0, 0.0],
    [-0.923_879_532_511_286_7, -0.382_683_432_365_089_8],
    [-FRAC_1_SQRT_2, -FRAC_1_SQRT_2],
    [-0.382_683_432_365_089_8, -0.923_879_532_511_286_7],
    [0.0, -1.0],
    [0.382_683_432_365_089_8, -0.923_879_532_511_286_7],
    [FRAC_1_SQRT_2, -FRAC_1_SQRT_2],
    [0.923_879_532_511_286_7, -0.382_683_432_365_089_8],
];

/// Exact rational orthogonal rotation (`(3, 4, 5)` Pythagorean triple) applied between noise octaves
/// to eliminate axis-aligned grid artifacts with zero trigonometric drift.
const OCTAVE_COS: f64 = 0.8;
const OCTAVE_SIN: f64 = 0.6;

/// Step size in metres used for central-difference surface normal queries in [`TerrainField::sample`].
const NORMAL_EPS_M: f64 = 0.05;

/// Deterministic splitmix64 mixer (Vigna, 2015). Bit-identical across all architectures.
#[inline]
pub(crate) fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Deterministic 2D integer lattice hash.
#[inline]
pub(crate) fn hash2(seed: u64, ix: i64, iz: i64) -> u64 {
    let hx = splitmix64((ix as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ seed);
    let hz = splitmix64((iz as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ hx);
    splitmix64(hx ^ hz.rotate_left(29))
}

/// Quintic Perlin fade curve `6t^5 - 15t^4 + 10t^3` (`C^2` continuous at endpoints `0` and `1`).
#[inline]
fn quintic(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Smoothstep `3t^2 - 2t^3` clamped to `[0, 1]`.
#[inline]
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    if edge1 <= edge0 {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Deterministic `C^2`-smooth 2D gradient noise normalized to roughly `[-1.0, 1.0]`.
#[inline]
fn grad_noise_2d(seed: u64, x: f64, z: f64) -> f64 {
    let x0 = libm::floor(x);
    let z0 = libm::floor(z);
    let ix = x0 as i64;
    let iz = z0 as i64;
    let fx = x - x0;
    let fz = z - z0;

    let u = quintic(fx);
    let v = quintic(fz);

    let g00 = GRADIENTS_2D[(hash2(seed, ix, iz) & 15) as usize];
    let g10 = GRADIENTS_2D[(hash2(seed, ix + 1, iz) & 15) as usize];
    let g01 = GRADIENTS_2D[(hash2(seed, ix, iz + 1) & 15) as usize];
    let g11 = GRADIENTS_2D[(hash2(seed, ix + 1, iz + 1) & 15) as usize];

    let n00 = g00[0] * fx + g00[1] * fz;
    let n10 = g10[0] * (fx - 1.0) + g10[1] * fz;
    let n01 = g01[0] * fx + g01[1] * (fz - 1.0);
    let n11 = g11[0] * (fx - 1.0) + g11[1] * (fz - 1.0);

    let nx0 = n00 + u * (n10 - n00);
    let nx1 = n01 + u * (n11 - n01);
    let val = nx0 + v * (nx1 - nx0);
    // 2D gradient noise extrema lie in [-1/sqrt(2), +1/sqrt(2)]; scale by sqrt(2) to [-1, 1].
    val * std::f64::consts::SQRT_2
}

/// Biome classification assigned to every terrain sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BiomeKind {
    /// Below `sea_level_m`.
    Seabed,
    /// Low-elevation gentle coastal strip above sea level.
    Beach,
    /// Open meadow / coastal plain.
    Grassland,
    /// Moist mid-elevation woodland.
    Forest,
    /// High-altitude peaks or steep exposed cliff rock.
    AlpineRock,
}

/// How a hand-authored [`HeightStamp`] modifies the underlying terrain height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StampOp {
    /// Adds `value_m * weight` to the terrain elevation (positive raises, negative lowers).
    Add,
    /// Smoothly blends the terrain elevation toward `value_m` (`lerp(h, value_m, weight)`).
    Set,
    /// Flattens terrain to exact `value_m` inside `inner_radius_m` and blends smoothly across the rim.
    Flatten,
    /// Carves downward only: lowers terrain toward `value_m` where `h > value_m`, never raising seabed.
    Carve,
}

/// Radial falloff curve from `inner_radius_m` (`weight = 1`) to `outer_radius_m` (`weight = 0`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StampFalloff {
    /// Hermite smoothstep `3t^2 - 2t^3` (`C^1` smooth at boundaries).
    Cubic,
    /// Quintic fade `6t^5 - 15t^4 + 10t^3` (`C^2` smooth at boundaries).
    #[default]
    Quintic,
    /// Raised cosine `0.5 * (1 + cos(pi * t))` (`C^1` smooth at boundaries).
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
pub struct HeightStamp {
    /// Human-readable label for debugging and authoring tools.
    pub name: String,
    /// World-space horizontal center `[x, z]` in metres.
    pub center_xz: [f64; 2],
    /// Inner radius in metres where stamp weight is strictly `1.0` (`>= 0.0`).
    pub inner_radius_m: f64,
    /// Outer radius in metres where stamp weight reaches `0.0` (`> inner_radius_m`).
    pub outer_radius_m: f64,
    /// Blending operation.
    pub op: StampOp,
    /// Elevation delta (for `Add`) or target elevation in metres (for `Set`, `Flatten`, `Carve`).
    pub value_m: f64,
    /// Radial falloff curve across `[inner_radius_m, outer_radius_m]`.
    pub falloff: StampFalloff,
}

impl HeightStamp {
    /// Validates stamp parameters.
    pub fn validate(&self) -> Result<(), WorldError> {
        check_finite("stamp.center_xz[0]", self.center_xz[0])?;
        check_finite("stamp.center_xz[1]", self.center_xz[1])?;
        check_non_negative("stamp.inner_radius_m", self.inner_radius_m)?;
        check_positive("stamp.outer_radius_m", self.outer_radius_m)?;
        check_finite("stamp.value_m", self.value_m)?;
        if self.outer_radius_m <= self.inner_radius_m {
            return Err(WorldError::InvalidParameter {
                field: "stamp.outer_radius_m",
                message: format!(
                    "must be strictly greater than inner_radius_m ({} <= {})",
                    self.outer_radius_m, self.inner_radius_m
                ),
            });
        }
        Ok(())
    }

    #[inline]
    fn apply(&self, x: f64, z: f64, h: f64) -> f64 {
        let dx = x - self.center_xz[0];
        let dz = z - self.center_xz[1];
        let r_sq = dx * dx + dz * dz;
        let outer_sq = self.outer_radius_m * self.outer_radius_m;
        if r_sq >= outer_sq {
            return h;
        }
        let w = if r_sq <= self.inner_radius_m * self.inner_radius_m {
            1.0
        } else {
            let r = libm::sqrt(r_sq);
            let t = (r - self.inner_radius_m) / (self.outer_radius_m - self.inner_radius_m);
            self.falloff.weight(t)
        };
        match self.op {
            StampOp::Add => h + w * self.value_m,
            StampOp::Set | StampOp::Flatten => h + w * (self.value_m - h),
            StampOp::Carve => {
                if h > self.value_m {
                    h + w * (self.value_m - h)
                } else {
                    h
                }
            }
        }
    }
}

/// Control point along a [`RoadSpline`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoadPoint {
    /// World-space easting `x` in metres.
    pub x: f64,
    /// World-space southing `z` in metres (`-Z` is north).
    pub z: f64,
    /// Optional explicit roadbed elevation in metres. If `None`, sampled from pre-road terrain.
    pub elevation_m: Option<f64>,
}

/// Curve tessellation mode for [`RoadSpline`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoadInterpolation {
    /// Straight segments connecting control points directly.
    Polyline,
    /// Centripetal Catmull-Rom spline (`alpha = 0.5`, guaranteed cusp-free) subdivided into
    /// `subdivisions_per_segment` linear pieces per span.
    CatmullRom { subdivisions_per_segment: u32 },
}

/// Hand-authored road or shoreline promenade corridor that grades terrain and excludes foliage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoadSpline {
    /// Human-readable road name.
    pub name: String,
    /// Ordered control points (`>= 2`).
    pub points: Vec<RoadPoint>,
    /// Half-width of the flat drivable/walkable roadbed in metres (`> 0`).
    pub half_width_m: f64,
    /// Width of the graded embankment outside `half_width_m` in metres (`> 0`).
    pub embankment_width_m: f64,
    /// Curve tessellation mode.
    pub interpolation: RoadInterpolation,
    /// Optional minimum elevation in metres for auto-sampled road points (e.g., coastal causeways).
    pub min_elevation_m: Option<f64>,
    /// Longitudinal smoothing iterations applied to auto-sampled (`elevation_m: None`) vertices.
    pub profile_smoothing_passes: u32,
}

impl RoadSpline {
    /// Validates road spline parameters.
    pub fn validate(&self) -> Result<(), WorldError> {
        if self.points.len() < 2 {
            return Err(WorldError::TooFewElements { field: "road.points", min_len: 2, actual: self.points.len() });
        }
        check_positive("road.half_width_m", self.half_width_m)?;
        check_positive("road.embankment_width_m", self.embankment_width_m)?;
        if let Some(min_y) = self.min_elevation_m {
            check_finite("road.min_elevation_m", min_y)?;
        }
        if let RoadInterpolation::CatmullRom { subdivisions_per_segment } = self.interpolation
            && !(1..=128).contains(&subdivisions_per_segment)
        {
            return Err(WorldError::InvalidParameter {
                field: "road.interpolation.subdivisions_per_segment",
                message: format!("must be in 1..=128, got {subdivisions_per_segment}"),
            });
        }
        for p in &self.points {
            check_finite("road.points[].x", p.x)?;
            check_finite("road.points[].z", p.z)?;
            if let Some(y) = p.elevation_m {
                check_finite("road.points[].elevation_m", y)?;
            }
        }
        Ok(())
    }
}

/// Biome elevation, slope, and moisture thresholds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeSpec {
    /// Maximum height above `sea_level_m` classified as [`BiomeKind::Beach`].
    pub beach_max_height_m: f64,
    /// Maximum surface slope (radians) classified as [`BiomeKind::Beach`].
    pub beach_max_slope_rad: f64,
    /// Minimum elevation in metres classified as [`BiomeKind::AlpineRock`].
    pub alpine_min_elevation_m: f64,
    /// Minimum slope in radians classified as exposed [`BiomeKind::AlpineRock`].
    pub rock_min_slope_rad: f64,
    /// Moisture noise frequency in cycles per metre (`> 0`).
    pub moisture_frequency_per_m: f64,
    /// Moisture threshold in `[0, 1]` above which land becomes [`BiomeKind::Forest`].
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
    /// Validates biome thresholds.
    pub fn validate(&self) -> Result<(), WorldError> {
        check_non_negative("biome.beach_max_height_m", self.beach_max_height_m)?;
        check_range("biome.beach_max_slope_rad", self.beach_max_slope_rad, 0.0, FRAC_PI_2)?;
        check_finite("biome.alpine_min_elevation_m", self.alpine_min_elevation_m)?;
        check_range("biome.rock_min_slope_rad", self.rock_min_slope_rad, 0.0, FRAC_PI_2)?;
        check_positive("biome.moisture_frequency_per_m", self.moisture_frequency_per_m)?;
        check_range("biome.forest_moisture_threshold", self.forest_moisture_threshold, 0.0, 1.0)?;
        Ok(())
    }
}

/// Complete RON-serializable hybrid terrain specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainSpec {
    /// Deterministic world seed.
    pub seed: u64,
    /// Sea level elevation in metres (typically `0.0`).
    pub sea_level_m: f64,
    /// Baseline elevation offset in metres (negative produces archipelagos, positive produces continents).
    pub base_elevation_offset_m: f64,
    /// Number of fBm noise octaves (`1..=12`).
    pub fbm_octaves: u8,
    /// Base fBm spatial frequency in cycles per metre (`> 0`).
    pub base_frequency_per_m: f64,
    /// Frequency multiplier per octave (typically `2.0`).
    pub lacunarity: f64,
    /// Amplitude multiplier per octave (typically `0.5`).
    pub persistence: f64,
    /// Peak amplitude of base fBm layer in metres (`>= 0`).
    pub base_amplitude_m: f64,
    /// Number of ridged-multifractal mountain octaves (`0..=10`).
    pub ridge_octaves: u8,
    /// Base frequency of mountain ridge layer in cycles per metre (`> 0`).
    pub ridge_frequency_per_m: f64,
    /// Amplitude of mountain ridge layer in metres (`>= 0`).
    pub ridge_amplitude_m: f64,
    /// Multifractal ridge weight feedback gain (typically `1.5..2.5`).
    pub ridge_gain: f64,
    /// When true, mountain ridges fade out smoothly below sea level.
    pub ridge_land_mask: bool,
    /// Domain warp displacement amplitude in metres (`0.0` disables warping).
    pub domain_warp_m: f64,
    /// Domain warp spatial frequency in cycles per metre (`> 0`).
    pub domain_warp_frequency_per_m: f64,
    /// Biome classification thresholds.
    pub biome: BiomeSpec,
    /// Hand-authored terrain stamps applied in order over procedural terrain.
    pub stamps: Vec<HeightStamp>,
    /// Hand-authored road corridors applied after stamps.
    pub roads: Vec<RoadSpline>,
}

impl TerrainSpec {
    /// Returns a validated archipelago preset suited to sailing ships and island-hopping flight.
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

    /// Returns a validated continental mountain-and-valley preset suited to high-speed flight.
    pub fn continental(seed: u64) -> Self {
        Self {
            seed,
            sea_level_m: 0.0,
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
            ridge_land_mask: true,
            domain_warp_m: 220.0,
            domain_warp_frequency_per_m: 1.0 / 3600.0,
            biome: BiomeSpec { alpine_min_elevation_m: 210.0, ..BiomeSpec::default() },
            stamps: Vec::new(),
            roads: Vec::new(),
        }
    }

    /// Parses and validates a [`TerrainSpec`] from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, WorldError> {
        let spec: Self = ron::from_str(ron_str)?;
        spec.validate()?;
        Ok(spec)
    }

    /// Serializes this specification to pretty RON text.
    pub fn to_ron(&self) -> Result<String, WorldError> {
        self.validate()?;
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates all parameters, stamps, and roads.
    pub fn validate(&self) -> Result<(), WorldError> {
        check_finite("sea_level_m", self.sea_level_m)?;
        check_finite("base_elevation_offset_m", self.base_elevation_offset_m)?;
        if !(1..=12).contains(&self.fbm_octaves) {
            return Err(WorldError::InvalidParameter {
                field: "fbm_octaves",
                message: format!("must be in 1..=12, got {}", self.fbm_octaves),
            });
        }
        check_positive("base_frequency_per_m", self.base_frequency_per_m)?;
        check_range("lacunarity", self.lacunarity, 1.0, 8.0)?;
        check_range("persistence", self.persistence, 0.0, 1.0)?;
        check_non_negative("base_amplitude_m", self.base_amplitude_m)?;
        if self.ridge_octaves > 10 {
            return Err(WorldError::InvalidParameter {
                field: "ridge_octaves",
                message: format!("must be in 0..=10, got {}", self.ridge_octaves),
            });
        }
        check_positive("ridge_frequency_per_m", self.ridge_frequency_per_m)?;
        check_non_negative("ridge_amplitude_m", self.ridge_amplitude_m)?;
        check_range("ridge_gain", self.ridge_gain, 0.0, 4.0)?;
        check_non_negative("domain_warp_m", self.domain_warp_m)?;
        check_positive("domain_warp_frequency_per_m", self.domain_warp_frequency_per_m)?;
        self.biome.validate()?;
        for stamp in &self.stamps {
            stamp.validate()?;
        }
        for road in &self.roads {
            road.validate()?;
        }
        Ok(())
    }
}

/// Point query result returned by [`TerrainField::sample`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainSample {
    /// Ground or seabed elevation in metres relative to world `Y = 0`.
    pub elevation_m: f64,
    /// Unit outward surface normal (`+Y` up, `normal.y > 0`).
    pub normal: DVec3,
    /// Angle between surface normal and vertical `+Y` in radians (`[0, pi/2]`).
    pub slope_rad: f64,
    /// Positive water depth `max(0, sea_level_m - elevation_m)` in metres (`0` on dry land).
    pub water_depth_m: f64,
    /// Horizontal Euclidean distance in metres to the nearest road centerline (`f64::INFINITY` if no roads).
    pub distance_to_road_m: f64,
    /// Signed horizontal distance in metres to the nearest road edge (`dist - road.half_width_m`;
    /// negative on the roadbed, `0` at the road edge, `f64::INFINITY` if no roads).
    pub distance_to_road_edge_m: f64,
    /// Classified biome at this sample point.
    pub biome: BiomeKind,
}

/// Sampled heightmap grid for a single terrain chunk.
#[derive(Clone, Debug, PartialEq)]
pub struct ChunkHeightGrid {
    /// Chunk coordinate this grid represents.
    pub coord: ChunkCoord,
    /// Base LOD0 chunk size in metres.
    pub base_chunk_m: f64,
    /// Number of vertices along each axis (`N`, total `N * N` vertices).
    pub vertices_per_side: usize,
    /// Row-major (`iz * N + ix`) elevations in metres.
    pub elevations_m: Vec<f64>,
    /// Row-major (`iz * N + ix`) unit surface normals (`+Y` up).
    pub normals: Vec<DVec3>,
    /// Row-major (`iz * N + ix`) biome classifications.
    pub biomes: Vec<BiomeKind>,
    /// Minimum elevation across the chunk grid, useful for frustum culling AABBs.
    pub min_elevation_m: f64,
    /// Maximum elevation across the chunk grid, useful for frustum culling AABBs.
    pub max_elevation_m: f64,
}

impl ChunkHeightGrid {
    /// Returns the index into `elevations_m` / `normals` / `biomes` for grid vertex `(ix, iz)`.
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
    /// Returns `(distance_to_centerline_m, interpolated_road_y)`.
    fn closest_point(&self, pt: DVec2) -> (f64, f64) {
        let mut best_dist_sq = f64::INFINITY;
        let mut best_y = 0.0;
        for seg in &self.segments {
            let t = if seg.inv_len_sq > 0.0 {
                (((pt.x - seg.a.x) * seg.ab.x + (pt.y - seg.a.y) * seg.ab.y) * seg.inv_len_sq).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let px = seg.a.x + t * seg.ab.x;
            let pz = seg.a.y + t * seg.ab.y;
            let dx = pt.x - px;
            let dz = pt.y - pz;
            let d_sq = dx * dx + dz * dz;
            if d_sq < best_dist_sq {
                best_dist_sq = d_sq;
                best_y = seg.y_a + t * (seg.y_b - seg.y_a);
            }
        }
        (libm::sqrt(best_dist_sq), best_y)
    }

    #[inline]
    fn inside_influence_aabb(&self, x: f64, z: f64) -> bool {
        x >= self.aabb_min.x && x <= self.aabb_max.x && z >= self.aabb_min.y && z <= self.aabb_max.y
    }
}

/// Compiled, immutable, thread-safe hybrid terrain field.
///
/// Any thread may query [`TerrainField::sample`], [`TerrainField::elevation_at`], or
/// [`TerrainField::sample_chunk_grid`] in any order with bit-identical results.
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
    /// Builds and compiles a [`TerrainField`] from a validated [`TerrainSpec`].
    pub fn new(spec: TerrainSpec) -> Result<Self, WorldError> {
        spec.validate()?;

        let fbm_seed = splitmix64(spec.seed ^ 0x243f_6a88_85a3_08d3);
        let ridge_seed = splitmix64(spec.seed ^ 0x1319_8a2e_0370_7344);
        let warp_seed_x = splitmix64(spec.seed ^ 0xa409_3822_299f_31d0);
        let warp_seed_z = splitmix64(spec.seed ^ 0x082e_fa98_ec4e_6c89);
        let moisture_seed = splitmix64(spec.seed ^ 0x4528_21e6_38d0_1377);

        let mut fbm_weight_sum = 0.0;
        let mut amp = 1.0;
        for _ in 0..spec.fbm_octaves {
            fbm_weight_sum += amp;
            amp *= spec.persistence;
        }
        let fbm_norm = if fbm_weight_sum > 0.0 { 1.0 / fbm_weight_sum } else { 1.0 };

        let mut ridge_weight_sum = 0.0;
        let mut r_amp = 1.0;
        for _ in 0..spec.ridge_octaves {
            ridge_weight_sum += r_amp;
            r_amp *= 0.5;
        }
        let ridge_norm = if ridge_weight_sum > 0.0 { 1.0 / ridge_weight_sum } else { 1.0 };

        let mut field = Self {
            spec,
            fbm_seed,
            ridge_seed,
            warp_seed_x,
            warp_seed_z,
            moisture_seed,
            fbm_norm,
            ridge_norm,
            roads: Vec::new(),
        };

        let compiled_roads = field.spec.roads.iter().map(|road| field.compile_road(road)).collect();
        field.roads = compiled_roads;
        Ok(field)
    }

    /// Returns the underlying [`TerrainSpec`].
    #[inline]
    pub fn spec(&self) -> &TerrainSpec {
        &self.spec
    }

    /// Evaluates procedural terrain + hand-authored stamps (before roads).
    fn base_and_stamps_elevation(&self, x: f64, z: f64) -> f64 {
        let mut qx = x;
        let mut qz = z;
        if self.spec.domain_warp_m > 0.0 {
            let wf = self.spec.domain_warp_frequency_per_m;
            let wx = grad_noise_2d(self.warp_seed_x, x * wf, z * wf);
            let wz = grad_noise_2d(self.warp_seed_z, x * wf + 17.3, z * wf - 11.7);
            qx += wx * self.spec.domain_warp_m;
            qz += wz * self.spec.domain_warp_m;
        }

        // Base multi-octave fBm.
        let mut fbm = 0.0;
        let mut amp = 1.0;
        let mut px = qx * self.spec.base_frequency_per_m;
        let mut pz = qz * self.spec.base_frequency_per_m;
        for oct in 0..self.spec.fbm_octaves {
            let oct_seed = splitmix64(self.fbm_seed.wrapping_add(u64::from(oct) * 0x9e37_79b9));
            fbm += amp * grad_noise_2d(oct_seed, px, pz);
            // Rotate & scale for the next octave (exact Pythagorean orthogonal matrix).
            let rx = (OCTAVE_COS * px - OCTAVE_SIN * pz) * self.spec.lacunarity;
            let rz = (OCTAVE_SIN * px + OCTAVE_COS * pz) * self.spec.lacunarity;
            px = rx;
            pz = rz;
            amp *= self.spec.persistence;
        }
        let base_h = self.spec.base_elevation_offset_m + fbm * self.fbm_norm * self.spec.base_amplitude_m;

        // Smooth ridged multifractal mountain layer (Musgrave / Ebert et al. 2003).
        let mut h = base_h;
        if self.spec.ridge_octaves > 0 && self.spec.ridge_amplitude_m > 0.0 {
            let mut ridge_sum = 0.0;
            let mut weight = 1.0;
            let mut r_amp = 1.0;
            let mut rpx = qx * self.spec.ridge_frequency_per_m;
            let mut rpz = qz * self.spec.ridge_frequency_per_m;
            for oct in 0..self.spec.ridge_octaves {
                let oct_seed = splitmix64(self.ridge_seed.wrapping_add(u64::from(oct) * 0xbf58_476d));
                let n = grad_noise_2d(oct_seed, rpx, rpz);
                // Smooth abs sqrt(n^2 + eps) avoids derivative discontinuity along ridge crests.
                let mut signal = 1.0 - libm::sqrt(n * n + 1e-4);
                signal = (signal * signal) * weight;
                weight = (signal * self.spec.ridge_gain).clamp(0.0, 1.0);
                ridge_sum += signal * r_amp;

                let rx = (OCTAVE_COS * rpx - OCTAVE_SIN * rpz) * self.spec.lacunarity;
                let rz = (OCTAVE_SIN * rpx + OCTAVE_COS * rpz) * self.spec.lacunarity;
                rpx = rx;
                rpz = rz;
                r_amp *= 0.5;
            }
            let land_mask = if self.spec.ridge_land_mask {
                smoothstep(self.spec.sea_level_m - 10.0, self.spec.sea_level_m + 35.0, base_h)
            } else {
                1.0
            };
            h += ridge_sum * self.ridge_norm * self.spec.ridge_amplitude_m * land_mask;
        }

        // Apply hand-authored stamps in authored order.
        for stamp in &self.spec.stamps {
            h = stamp.apply(x, z, h);
        }
        h
    }

    /// Evaluates the exact terrain elevation in metres at world horizontal coordinates `(x, z)`.
    pub fn elevation_at(&self, x: f64, z: f64) -> f64 {
        let mut h = self.base_and_stamps_elevation(x, z);
        if self.roads.is_empty() {
            return h;
        }

        let pt = DVec2::new(x, z);
        let mut max_w = 0.0_f64;
        let mut sum_w = 0.0_f64;
        let mut sum_wy = 0.0_f64;

        for road in &self.roads {
            if !road.inside_influence_aabb(x, z) {
                continue;
            }
            let (dist, road_y) = road.closest_point(pt);
            if dist >= road.influence_radius_m {
                continue;
            }
            let w = if dist <= road.half_width_m {
                1.0
            } else {
                let t = (dist - road.half_width_m) / road.embankment_width_m;
                1.0 - quintic(t.clamp(0.0, 1.0))
            };
            if w > 0.0 {
                if w > max_w {
                    max_w = w;
                }
                sum_w += w;
                sum_wy += w * road_y;
            }
        }

        if sum_w > 0.0 {
            let target_y = sum_wy / sum_w;
            h += max_w * (target_y - h);
        }
        h
    }

    /// Returns `(distance_to_road_centerline_m, signed_distance_to_road_edge_m)` at `(x, z)`.
    ///
    /// Both values are `f64::INFINITY` if the terrain has no roads.
    pub fn road_distances_at(&self, x: f64, z: f64) -> (f64, f64) {
        if self.roads.is_empty() {
            return (f64::INFINITY, f64::INFINITY);
        }
        let pt = DVec2::new(x, z);
        let mut min_center = f64::INFINITY;
        let mut min_edge = f64::INFINITY;
        for road in &self.roads {
            let (d, _) = road.closest_point(pt);
            if d < min_center {
                min_center = d;
            }
            let edge = d - road.half_width_m;
            if edge < min_edge {
                min_edge = edge;
            }
        }
        (min_center, min_edge)
    }

    /// Evaluates moisture in `[0.0, 1.0]` for deterministic biome classification.
    #[inline]
    fn moisture_at(&self, x: f64, z: f64) -> f64 {
        let f = self.spec.biome.moisture_frequency_per_m;
        let m1 = grad_noise_2d(self.moisture_seed, x * f, z * f);
        let m2 = grad_noise_2d(splitmix64(self.moisture_seed ^ 0x517c_c1b7), x * f * 2.1, z * f * 2.1);
        let raw = 0.5 + 0.5 * (0.72 * m1 + 0.28 * m2);
        raw.clamp(0.0, 1.0)
    }

    /// Classifies the biome from elevation, slope, and horizontal position.
    #[inline]
    fn classify_biome(&self, x: f64, z: f64, elevation_m: f64, slope_rad: f64) -> BiomeKind {
        let sea = self.spec.sea_level_m;
        let b = &self.spec.biome;
        if elevation_m < sea {
            BiomeKind::Seabed
        } else if elevation_m < sea + b.beach_max_height_m && slope_rad <= b.beach_max_slope_rad {
            BiomeKind::Beach
        } else if elevation_m >= b.alpine_min_elevation_m || slope_rad >= b.rock_min_slope_rad {
            BiomeKind::AlpineRock
        } else if self.moisture_at(x, z) >= b.forest_moisture_threshold {
            BiomeKind::Forest
        } else {
            BiomeKind::Grassland
        }
    }

    /// Performs a full point query at world horizontal coordinates `(x, z)`.
    pub fn sample(&self, x: f64, z: f64) -> TerrainSample {
        let elevation_m = self.elevation_at(x, z);
        self.sample_with_elevation(x, z, elevation_m)
    }

    /// Completes a [`TerrainSample`] when `elevation_m = self.elevation_at(x, z)` is already known.
    pub(crate) fn sample_with_elevation(&self, x: f64, z: f64, elevation_m: f64) -> TerrainSample {
        let hx_p = self.elevation_at(x + NORMAL_EPS_M, z);
        let hx_m = self.elevation_at(x - NORMAL_EPS_M, z);
        let hz_p = self.elevation_at(x, z + NORMAL_EPS_M);
        let hz_m = self.elevation_at(x, z - NORMAL_EPS_M);

        let inv_2h = 0.5 / NORMAL_EPS_M;
        let dh_dx = (hx_p - hx_m) * inv_2h;
        let dh_dz = (hz_p - hz_m) * inv_2h;
        let inv_len = 1.0 / libm::sqrt(dh_dx * dh_dx + 1.0 + dh_dz * dh_dz);
        let normal = DVec3::new(-dh_dx * inv_len, inv_len, -dh_dz * inv_len);
        let slope_rad = libm::acos(normal.y.clamp(-1.0, 1.0));
        let water_depth_m = (self.spec.sea_level_m - elevation_m).max(0.0);
        let (distance_to_road_m, distance_to_road_edge_m) = self.road_distances_at(x, z);
        let biome = self.classify_biome(x, z, elevation_m, slope_rad);

        TerrainSample {
            elevation_m,
            normal,
            slope_rad,
            water_depth_m,
            distance_to_road_m,
            distance_to_road_edge_m,
            biome,
        }
    }

    /// Samples a regular `vertices_per_side × vertices_per_side` heightmap grid for `coord`.
    ///
    /// Uses a 1-vertex apron around the chunk so interior and boundary vertices compute central
    /// differences at exact shared coordinates, guaranteeing **bit-exact identical** elevations and
    /// normals on shared edges between adjacent same-LOD chunks.
    pub fn sample_chunk_grid(
        &self,
        coord: ChunkCoord,
        base_chunk_m: f64,
        vertices_per_side: usize,
    ) -> Result<ChunkHeightGrid, WorldError> {
        check_positive("base_chunk_m", base_chunk_m)?;
        if vertices_per_side < 2 {
            return Err(WorldError::InvalidParameter {
                field: "vertices_per_side",
                message: format!("must be >= 2, got {vertices_per_side}"),
            });
        }

        let n = vertices_per_side;
        let min = coord.min_world_xz(base_chunk_m);
        let max = coord.max_world_xz(base_chunk_m);
        let size = coord.size_m(base_chunk_m);
        let step = size / ((n - 1) as f64);

        // Compute exact axis coordinates for the (n + 2) apron so boundary indices match adjacent chunks bit-for-bit.
        let axis_coords = |lo: f64, hi: f64| -> Vec<f64> {
            let mut coords = Vec::with_capacity(n + 2);
            coords.push(lo - step);
            for i in 0..n {
                let v = if i == 0 {
                    lo
                } else if i == n - 1 {
                    hi
                } else if i == n - 2 {
                    hi - step
                } else {
                    lo + (i as f64) * step
                };
                coords.push(v);
            }
            coords.push(hi + step);
            coords
        };

        let xs = axis_coords(min.x, max.x);
        let zs = axis_coords(min.y, max.y);
        let apron_n = n + 2;
        let mut apron_h = vec![0.0_f64; apron_n * apron_n];

        for (az, &z) in zs.iter().enumerate() {
            let row = az * apron_n;
            for (ax, &x) in xs.iter().enumerate() {
                apron_h[row + ax] = self.elevation_at(x, z);
            }
        }

        let total = n * n;
        let mut elevations_m = Vec::with_capacity(total);
        let mut normals = Vec::with_capacity(total);
        let mut biomes = Vec::with_capacity(total);
        let mut min_elevation_m = f64::INFINITY;
        let mut max_elevation_m = f64::NEG_INFINITY;
        let inv_2step = 0.5 / step;

        for iz in 0..n {
            let az = iz + 1;
            let z = zs[az];
            for ix in 0..n {
                let ax = ix + 1;
                let x = xs[ax];
                let h = apron_h[az * apron_n + ax];
                let hx_p = apron_h[az * apron_n + (ax + 1)];
                let hx_m = apron_h[az * apron_n + (ax - 1)];
                let hz_p = apron_h[(az + 1) * apron_n + ax];
                let hz_m = apron_h[(az - 1) * apron_n + ax];

                let dh_dx = (hx_p - hx_m) * inv_2step;
                let dh_dz = (hz_p - hz_m) * inv_2step;
                let inv_len = 1.0 / libm::sqrt(dh_dx * dh_dx + 1.0 + dh_dz * dh_dz);
                let normal = DVec3::new(-dh_dx * inv_len, inv_len, -dh_dz * inv_len);
                let slope_rad = libm::acos(normal.y.clamp(-1.0, 1.0));
                let biome = self.classify_biome(x, z, h, slope_rad);

                if h < min_elevation_m {
                    min_elevation_m = h;
                }
                if h > max_elevation_m {
                    max_elevation_m = h;
                }
                elevations_m.push(h);
                normals.push(normal);
                biomes.push(biome);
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
                let (y, pinned) = match p.elevation_m {
                    Some(y) => (y, true),
                    None => {
                        let mut sampled = self.base_and_stamps_elevation(p.x, p.z);
                        if let Some(min_y) = road.min_elevation_m {
                            sampled = sampled.max(min_y);
                        }
                        (sampled, false)
                    }
                };
                (DVec2::new(p.x, p.z), y, pinned)
            })
            .collect();

        let mut vertices: Vec<(DVec2, f64, bool)> = match road.interpolation {
            RoadInterpolation::Polyline => resolved,
            RoadInterpolation::CatmullRom { subdivisions_per_segment } => {
                let n = resolved.len();
                let mut out = Vec::with_capacity((n - 1) * subdivisions_per_segment as usize + 1);
                for i in 0..(n - 1) {
                    let p1 = resolved[i];
                    let p2 = resolved[i + 1];
                    let p0 = if i == 0 { (p1.0 * 2.0 - p2.0, 2.0 * p1.1 - p2.1, p1.2) } else { resolved[i - 1] };
                    let p3 = if i + 2 >= n { (p2.0 * 2.0 - p1.0, 2.0 * p2.1 - p1.1, p2.2) } else { resolved[i + 2] };
                    let both_pinned = p1.2 && p2.2;
                    for s in 0..subdivisions_per_segment {
                        let u = f64::from(s) / f64::from(subdivisions_per_segment);
                        let (pos, y) =
                            centripetal_catmull_rom((p0.0, p0.1), (p1.0, p1.1), (p2.0, p2.1), (p3.0, p3.1), u);
                        let y_clamped = match road.min_elevation_m {
                            Some(min_y) if !both_pinned => y.max(min_y),
                            _ => y,
                        };
                        out.push((pos, y_clamped, s == 0 && p1.2 || both_pinned));
                    }
                }
                if let Some(last) = resolved.pop() {
                    out.push(last);
                }
                out
            }
        };

        // Smooth longitudinal elevation profile on unpinned vertices.
        if vertices.len() >= 3 && road.profile_smoothing_passes > 0 {
            let mut scratch = vec![0.0_f64; vertices.len()];
            for _ in 0..road.profile_smoothing_passes {
                for (i, v) in vertices.iter().enumerate() {
                    scratch[i] = v.1;
                }
                for i in 1..(vertices.len() - 1) {
                    if !vertices[i].2 {
                        let mut smoothed = 0.25 * scratch[i - 1] + 0.5 * scratch[i] + 0.25 * scratch[i + 1];
                        if let Some(min_y) = road.min_elevation_m {
                            smoothed = smoothed.max(min_y);
                        }
                        vertices[i].1 = smoothed;
                    }
                }
            }
        }

        let influence_radius_m = road.half_width_m + road.embankment_width_m;
        let mut min_x = f64::INFINITY;
        let mut min_z = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        let mut segments = Vec::with_capacity(vertices.len().saturating_sub(1));

        for win in vertices.windows(2) {
            let (a, y_a, _) = win[0];
            let (b, y_b, _) = win[1];
            min_x = min_x.min(a.x).min(b.x);
            min_z = min_z.min(a.y).min(b.y);
            max_x = max_x.max(a.x).max(b.x);
            max_z = max_z.max(a.y).max(b.y);
            let ab = b - a;
            let len_sq = ab.x * ab.x + ab.y * ab.y;
            let inv_len_sq = if len_sq > 1e-24 { 1.0 / len_sq } else { 0.0 };
            segments.push(RoadSegment { a, y_a, y_b, ab, inv_len_sq });
        }

        // Guard against unused import warning by referencing helper in debug consistency check if needed.
        let _ = point_to_segment_dist;

        CompiledRoad {
            half_width_m: road.half_width_m,
            embankment_width_m: road.embankment_width_m,
            influence_radius_m,
            aabb_min: DVec2::new(min_x - influence_radius_m, min_z - influence_radius_m),
            aabb_max: DVec2::new(max_x + influence_radius_m, max_z + influence_radius_m),
            segments,
        }
    }
}

/// Centripetal Catmull-Rom interpolation (`alpha = 0.5`, Barry & Goldman 1988) for `(xz, elevation)`.
///
/// Uses `libm::sqrt` (`dist^0.5`) so parameterization is strictly cross-platform bit-exact and free
/// of cusps or self-intersections.
fn centripetal_catmull_rom(
    p0: (DVec2, f64),
    p1: (DVec2, f64),
    p2: (DVec2, f64),
    p3: (DVec2, f64),
    u: f64,
) -> (DVec2, f64) {
    let knot_delta = |a: DVec2, b: DVec2| -> f64 {
        let d = b - a;
        let dist = libm::sqrt(d.x * d.x + d.y * d.y);
        libm::sqrt(dist).max(1e-6)
    };

    let t0 = 0.0;
    let t1 = t0 + knot_delta(p0.0, p1.0);
    let t2 = t1 + knot_delta(p1.0, p2.0);
    let t3 = t2 + knot_delta(p2.0, p3.0);
    let t = t1 + u.clamp(0.0, 1.0) * (t2 - t1);

    let lerp_pair = |a: (DVec2, f64), b: (DVec2, f64), ta: f64, tb: f64| -> (DVec2, f64) {
        let w = (t - ta) / (tb - ta);
        (a.0 + (b.0 - a.0) * w, a.1 + (b.1 - a.1) * w)
    };

    let a1 = lerp_pair(p0, p1, t0, t1);
    let a2 = lerp_pair(p1, p2, t1, t2);
    let a3 = lerp_pair(p2, p3, t2, t3);

    let b1 = lerp_pair(a1, a2, t0, t2);
    let b2 = lerp_pair(a2, a3, t1, t3);

    lerp_pair(b1, b2, t1, t2)
}
