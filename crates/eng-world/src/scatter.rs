//! Deterministic, chunk-boundary-safe biome & foliage scatter.
//!
//! Uses a world-space stratified jitter grid with a **Matérn Type II hard-core point process**
//! (Matérn 1960/1986; Chiu, Stoyan, Kendall & Mecke 2013, §5.4) on cells of width
//! `cell_size = min_spacing_m / sqrt(2)` with an exact 2-cell halo. This guarantees:
//! 1. **Global Poisson minimum-spacing invariant:** no two surviving instances of a rule are ever
//!    closer than `min_spacing_m`, even when they lie on opposite sides of a chunk boundary.
//! 2. **Exact chunk-order independence:** any chunk can be generated on any thread in any order and
//!    produces the exact same bit-for-bit instances as generating the entire world at once.
//! 3. **Strict habitat & corridor exclusion:** zero trees underwater, zero trees on roadbeds or
//!    shoulders (`distance_to_road_m >= road.half_width_m + rule.road_clearance_m`), and exact
//!    elevation, slope, and biome filtering.

use crate::error::{WorldError, check_finite, check_non_negative, check_positive, check_range};
use crate::origin::{ChunkCoord, WorldPos};
use crate::terrain::{BiomeKind, TerrainField, hash2, splitmix64};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};

const SALT_POS_X: u64 = 0x243f_6a88_85a3_08d3;
const SALT_POS_Z: u64 = 0x1319_8a2e_0370_7344;
const SALT_DENSITY: u64 = 0xa409_3822_299f_31d0;
const SALT_PRIORITY: u64 = 0x082e_fa98_ec4e_6c89;
const SALT_ATTR: u64 = 0x4528_21e6_38d0_1377;
const SALT_ID: u64 = 0xbe54_66cf_34e9_0c6c;

/// Converts a 64-bit hash into a uniform `f64` in `[0.0, 1.0)` using the top 53 bits.
#[inline]
fn hash_to_unit_f64(h: u64) -> f64 {
    ((h >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
}

/// Validated, RON-serializable placement rule for one foliage, rock, or prop class.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScatterRule {
    /// Human-readable asset/archetype identifier (e.g. `"coastal_pine"`, `"granite_boulder"`).
    pub id: String,
    /// Per-rule seed salt so different asset classes scatter independently.
    pub seed_salt: u64,
    /// Strict minimum horizontal Euclidean spacing between instances of this rule, in metres (`> 0`).
    pub min_spacing_m: f64,
    /// Probability in `(0.0, 1.0]` that a grid cell spawns a candidate before thinning & filtering.
    pub density: f64,
    /// Minimum allowed terrain elevation in metres.
    pub min_elevation_m: f64,
    /// Maximum allowed terrain elevation in metres (`>= min_elevation_m`).
    pub max_elevation_m: f64,
    /// Maximum allowed surface slope in radians (`[0, pi/2]`).
    pub max_slope_rad: f64,
    /// If `false`, instances never spawn underwater (`water_depth_m == 0.0`).
    pub allow_underwater: bool,
    /// Minimum extra elevation above `sea_level_m` when `allow_underwater == false`, in metres (`>= 0`).
    pub min_shore_clearance_m: f64,
    /// Extra clearance in metres beyond each road's `half_width_m` (`>= 0`).
    pub road_clearance_m: f64,
    /// Biomes in which this rule is allowed to spawn (non-empty).
    pub allowed_biomes: Vec<BiomeKind>,
    /// Minimum uniform instance scale (`> 0`).
    pub scale_min: f64,
    /// Maximum uniform instance scale (`>= scale_min`).
    pub scale_max: f64,
    /// Surface-normal alignment in `[0.0, 1.0]` (`0.0` = strictly upright `+Y`, `1.0` = terrain normal).
    pub align_to_normal: f64,
}

impl ScatterRule {
    /// Parses and validates a single [`ScatterRule`] from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, WorldError> {
        let rule: Self = ron::from_str(ron_str)?;
        rule.validate()?;
        Ok(rule)
    }

    /// Serializes this rule to pretty RON text.
    pub fn to_ron(&self) -> Result<String, WorldError> {
        self.validate()?;
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates all rule bounds and invariants.
    pub fn validate(&self) -> Result<(), WorldError> {
        if self.id.trim().is_empty() {
            return Err(WorldError::InvalidParameter {
                field: "scatter_rule.id",
                message: "must not be empty".to_owned(),
            });
        }
        check_positive("scatter_rule.min_spacing_m", self.min_spacing_m)?;
        check_range("scatter_rule.density", self.density, 1e-6, 1.0)?;
        check_finite("scatter_rule.min_elevation_m", self.min_elevation_m)?;
        check_finite("scatter_rule.max_elevation_m", self.max_elevation_m)?;
        if self.max_elevation_m < self.min_elevation_m {
            return Err(WorldError::InvalidParameter {
                field: "scatter_rule.max_elevation_m",
                message: format!("must be >= min_elevation_m ({} < {})", self.max_elevation_m, self.min_elevation_m),
            });
        }
        check_range("scatter_rule.max_slope_rad", self.max_slope_rad, 0.0, FRAC_PI_2)?;
        check_non_negative("scatter_rule.min_shore_clearance_m", self.min_shore_clearance_m)?;
        check_non_negative("scatter_rule.road_clearance_m", self.road_clearance_m)?;
        if self.allowed_biomes.is_empty() {
            return Err(WorldError::TooFewElements { field: "scatter_rule.allowed_biomes", min_len: 1, actual: 0 });
        }
        check_positive("scatter_rule.scale_min", self.scale_min)?;
        check_positive("scatter_rule.scale_max", self.scale_max)?;
        if self.scale_max < self.scale_min {
            return Err(WorldError::InvalidParameter {
                field: "scatter_rule.scale_max",
                message: format!("must be >= scale_min ({} < {})", self.scale_max, self.scale_min),
            });
        }
        check_range("scatter_rule.align_to_normal", self.align_to_normal, 0.0, 1.0)?;
        Ok(())
    }
}

/// RON-serializable collection of [`ScatterRule`] entries for a world biome palette.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScatterConfig {
    /// Ordered list of scatter rules.
    pub rules: Vec<ScatterRule>,
}

impl ScatterConfig {
    /// Returns a validated default archipelago biome palette (forest pines, grassland shrubs, rocks).
    pub fn archipelago_default() -> Self {
        Self {
            rules: vec![
                ScatterRule {
                    id: "forest_pine".to_owned(),
                    seed_salt: 0x101,
                    min_spacing_m: 6.5,
                    density: 0.92,
                    min_elevation_m: 2.0,
                    max_elevation_m: 150.0,
                    max_slope_rad: 0.52,
                    allow_underwater: false,
                    min_shore_clearance_m: 1.5,
                    road_clearance_m: 3.0,
                    allowed_biomes: vec![BiomeKind::Forest],
                    scale_min: 0.8,
                    scale_max: 1.35,
                    align_to_normal: 0.1,
                },
                ScatterRule {
                    id: "meadow_shrub".to_owned(),
                    seed_salt: 0x202,
                    min_spacing_m: 4.5,
                    density: 0.65,
                    min_elevation_m: 1.0,
                    max_elevation_m: 130.0,
                    max_slope_rad: 0.55,
                    allow_underwater: false,
                    min_shore_clearance_m: 0.8,
                    road_clearance_m: 2.0,
                    allowed_biomes: vec![BiomeKind::Grassland, BiomeKind::Forest],
                    scale_min: 0.7,
                    scale_max: 1.25,
                    align_to_normal: 0.25,
                },
                ScatterRule {
                    id: "coastal_boulder".to_owned(),
                    seed_salt: 0x303,
                    min_spacing_m: 9.0,
                    density: 0.55,
                    min_elevation_m: 0.5,
                    max_elevation_m: 350.0,
                    max_slope_rad: 1.10,
                    allow_underwater: false,
                    min_shore_clearance_m: 0.3,
                    road_clearance_m: 2.5,
                    allowed_biomes: vec![BiomeKind::Beach, BiomeKind::AlpineRock],
                    scale_min: 0.6,
                    scale_max: 1.8,
                    align_to_normal: 0.85,
                },
            ],
        }
    }

    /// Parses and validates a [`ScatterConfig`] from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, WorldError> {
        let cfg: Self = ron::from_str(ron_str)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serializes this configuration to pretty RON text.
    pub fn to_ron(&self) -> Result<String, WorldError> {
        self.validate()?;
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates every contained [`ScatterRule`].
    pub fn validate(&self) -> Result<(), WorldError> {
        for rule in &self.rules {
            rule.validate()?;
        }
        Ok(())
    }
}

/// A single placed foliage/rock/prop instance generated for a terrain chunk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScatterInstance {
    /// World-unique deterministic instance identifier (stable across reloads and chunk order).
    pub id: u64,
    /// Index into the `rules` slice passed to [`generate_chunk_scatter`].
    pub rule_index: usize,
    /// Exact world-space ground position `(x, elevation_m, z)` in metres.
    pub position: WorldPos,
    /// Unit up/orientation vector blended between `+Y` and terrain surface normal.
    pub normal: DVec3,
    /// Deterministic heading angle around `+Y` in radians (`[0, 2*pi)`).
    pub yaw_rad: f64,
    /// Deterministic uniform scale factor in `[scale_min, scale_max]`.
    pub scale: f64,
    /// Biome at the instance's ground sample.
    pub biome: BiomeKind,
}

#[derive(Clone, Copy, Debug)]
struct Candidate {
    gx: i64,
    gz: i64,
    x: f64,
    z: f64,
    elevation_m: f64,
    normal: DVec3,
    biome: BiomeKind,
    priority: u64,
}

/// Generates all deterministic, chunk-boundary-safe scatter instances for `coord` across `rules`.
///
/// Only instances strictly inside the chunk's half-open bounds `[min_x, max_x) × [min_z, max_z)`
/// are emitted, guaranteeing zero duplicates and zero minimum-spacing violations across adjacent
/// chunk seams. Output is deterministically sorted by `(rule_index, id)`.
pub fn generate_chunk_scatter(
    terrain: &TerrainField,
    coord: ChunkCoord,
    base_chunk_m: f64,
    rules: &[ScatterRule],
) -> Result<Vec<ScatterInstance>, WorldError> {
    check_positive("base_chunk_m", base_chunk_m)?;
    for rule in rules {
        rule.validate()?;
    }

    let min = coord.min_world_xz(base_chunk_m);
    let max = coord.max_world_xz(base_chunk_m);
    let sea_level = terrain.spec().sea_level_m;
    let world_seed = terrain.spec().seed;
    let mut instances = Vec::new();

    for (rule_index, rule) in rules.iter().enumerate() {
        let cell_size = rule.min_spacing_m * FRAC_1_SQRT_2;
        let min_spacing_sq = rule.min_spacing_m * rule.min_spacing_m;
        let rule_seed = splitmix64(world_seed ^ splitmix64(rule.seed_salt));

        let gx_min = libm::floor(min.x / cell_size) as i64;
        let gx_max = libm::floor(max.x / cell_size) as i64;
        let gz_min = libm::floor(min.y / cell_size) as i64;
        let gz_max = libm::floor(max.y / cell_size) as i64;

        // Since cell_size = min_spacing / sqrt(2), any neighbor at |dx| >= 3 or |dz| >= 3 is at
        // distance > 2 * cell_size = sqrt(2) * min_spacing > min_spacing. Thus a 2-cell halo is
        // 100% exhaustive for exact global Matérn Type II thinning across chunk boundaries.
        const HALO: i64 = 2;
        let hx0 = gx_min - HALO;
        let hx1 = gx_max + HALO;
        let hz0 = gz_min - HALO;
        let hz1 = gz_max + HALO;
        let width = (hx1 - hx0 + 1) as usize;
        let height = (hz1 - hz0 + 1) as usize;

        let mut candidates: Vec<Option<Candidate>> = vec![None; width * height];

        for gz in hz0..=hz1 {
            let row = ((gz - hz0) as usize) * width;
            for gx in hx0..=hx1 {
                let d_roll = hash_to_unit_f64(hash2(rule_seed ^ SALT_DENSITY, gx, gz));
                if d_roll >= rule.density {
                    continue;
                }
                let jx = hash_to_unit_f64(hash2(rule_seed ^ SALT_POS_X, gx, gz));
                let jz = hash_to_unit_f64(hash2(rule_seed ^ SALT_POS_Z, gx, gz));
                let x = (gx as f64 + jx) * cell_size;
                let z = (gz as f64 + jz) * cell_size;

                // Cheap 1-tap elevation pre-filter before paying for 5-tap surface normals.
                let elev = terrain.elevation_at(x, z);
                if !rule.allow_underwater && (elev < sea_level || elev < sea_level + rule.min_shore_clearance_m) {
                    continue;
                }
                if elev < rule.min_elevation_m || elev > rule.max_elevation_m {
                    continue;
                }

                let sample = terrain.sample_with_elevation(x, z, elev);
                if sample.slope_rad > rule.max_slope_rad {
                    continue;
                }
                if sample.distance_to_road_edge_m < rule.road_clearance_m {
                    continue;
                }
                if !rule.allowed_biomes.contains(&sample.biome) {
                    continue;
                }

                let priority = hash2(rule_seed ^ SALT_PRIORITY, gx, gz);
                candidates[row + ((gx - hx0) as usize)] = Some(Candidate {
                    gx,
                    gz,
                    x,
                    z,
                    elevation_m: sample.elevation_m,
                    normal: sample.normal,
                    biome: sample.biome,
                    priority,
                });
            }
        }

        // Exact Matérn Type II thinning: keep candidate iff no higher-priority valid candidate lies within min_spacing_m.
        for gz in gz_min..=gz_max {
            let iz = (gz - hz0) as usize;
            for gx in gx_min..=gx_max {
                let ix = (gx - hx0) as usize;
                let idx = iz * width + ix;
                let Some(cand) = candidates[idx] else { continue };

                // Half-open chunk ownership [min_x, max_x) x [min_z, max_z) prevents seam duplicates.
                if cand.x < min.x || cand.x >= max.x || cand.z < min.y || cand.z >= max.y {
                    continue;
                }

                let mut dominated = false;
                'neighbors: for dz in -2..=2_isize {
                    let nz = (iz as isize + dz) as usize;
                    let nrow = nz * width;
                    for dx in -2..=2_isize {
                        if dx == 0 && dz == 0 {
                            continue;
                        }
                        let nx = (ix as isize + dx) as usize;
                        if let Some(other) = candidates[nrow + nx]
                            && higher_priority(other, cand)
                        {
                            let rx = other.x - cand.x;
                            let rz = other.z - cand.z;
                            if rx * rx + rz * rz < min_spacing_sq {
                                dominated = true;
                                break 'neighbors;
                            }
                        }
                    }
                }

                if !dominated {
                    let id = hash2(rule_seed ^ SALT_ID, gx, gz);
                    let h_attr = hash2(rule_seed ^ SALT_ATTR, gx, gz);
                    let yaw_rad = hash_to_unit_f64(splitmix64(h_attr ^ 0x1)) * TAU;
                    let scale_t = hash_to_unit_f64(splitmix64(h_attr ^ 0x2));
                    let scale = rule.scale_min + scale_t * (rule.scale_max - rule.scale_min);
                    let normal = blend_up_normal(cand.normal, rule.align_to_normal);

                    instances.push(ScatterInstance {
                        id,
                        rule_index,
                        position: WorldPos::new(cand.x, cand.elevation_m, cand.z),
                        normal,
                        yaw_rad,
                        scale,
                        biome: cand.biome,
                    });
                }
            }
        }
    }

    instances.sort_by(|a, b| a.rule_index.cmp(&b.rule_index).then_with(|| a.id.cmp(&b.id)));
    Ok(instances)
}

#[inline]
fn higher_priority(a: Candidate, b: Candidate) -> bool {
    (a.priority, a.gx, a.gz) > (b.priority, b.gx, b.gz)
}

#[inline]
fn blend_up_normal(terrain_normal: DVec3, align: f64) -> DVec3 {
    let bx = terrain_normal.x * align;
    let by = (1.0 - align) + terrain_normal.y * align;
    let bz = terrain_normal.z * align;
    let inv_len = 1.0 / libm::sqrt(bx * bx + by * by + bz * bz);
    DVec3::new(bx * inv_len, by * inv_len, bz * inv_len)
}
