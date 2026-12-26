//! Deterministic, chunk-boundary-safe biome & foliage scatter (Matérn Type II hard-core process).

use crate::error::{
    WorldError, check_all, check_finite, check_lod, check_non_negative, check_positive, check_ranges, invalid,
    parse_ron, to_ron_pretty,
};
use crate::origin::{ChunkCoord, MAX_LOD, WorldPos};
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
const MAX_SCATTER_CELLS: usize = 4_000_000;
const MAX_GRID_COORD: f64 = 1e15;

#[inline]
fn hash_to_unit_f64(h: u64) -> f64 {
    ((h >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
}

/// Validated, RON-serializable placement rule for one foliage, rock, or prop class.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScatterRule {
    pub id: String,
    pub seed_salt: u64,
    pub min_spacing_m: f64,
    pub density: f64,
    pub min_elevation_m: f64,
    pub max_elevation_m: f64,
    pub max_slope_rad: f64,
    pub allow_underwater: bool,
    pub min_shore_clearance_m: f64,
    pub road_clearance_m: f64,
    pub allowed_biomes: Vec<BiomeKind>,
    pub scale_min: f64,
    pub scale_max: f64,
    pub align_to_normal: f64,
}

impl ScatterRule {
    pub fn from_ron(ron_str: &str) -> Result<Self, WorldError> {
        parse_ron(ron_str, Self::validate)
    }
    pub fn to_ron(&self) -> Result<String, WorldError> {
        to_ron_pretty(self, Self::validate)
    }

    /// Validates all rule bounds and invariants.
    pub fn validate(&self) -> Result<(), WorldError> {
        if self.id.trim().is_empty() {
            return Err(invalid("scatter_rule.id", "must not be empty"));
        }
        check_ranges(&[
            ("scatter_rule.min_spacing_m", self.min_spacing_m, 0.05, 1e6),
            ("scatter_rule.density", self.density, 1e-6, 1.0),
            ("scatter_rule.max_slope_rad", self.max_slope_rad, 0.0, FRAC_PI_2),
            ("scatter_rule.align_to_normal", self.align_to_normal, 0.0, 1.0),
        ])?;
        check_all(
            &[
                ("scatter_rule.min_elevation_m", self.min_elevation_m),
                ("scatter_rule.max_elevation_m", self.max_elevation_m),
            ],
            check_finite,
        )?;
        if self.max_elevation_m < self.min_elevation_m {
            return Err(invalid(
                "scatter_rule.max_elevation_m",
                format!("{} < min_elevation_m {}", self.max_elevation_m, self.min_elevation_m),
            ));
        }
        check_all(
            &[
                ("scatter_rule.min_shore_clearance_m", self.min_shore_clearance_m),
                ("scatter_rule.road_clearance_m", self.road_clearance_m),
            ],
            check_non_negative,
        )?;
        if self.allowed_biomes.is_empty() {
            return Err(WorldError::TooFewElements { field: "scatter_rule.allowed_biomes", min_len: 1, actual: 0 });
        }
        check_all(
            &[("scatter_rule.scale_min", self.scale_min), ("scatter_rule.scale_max", self.scale_max)],
            check_positive,
        )?;
        if self.scale_max < self.scale_min {
            return Err(invalid(
                "scatter_rule.scale_max",
                format!("{} < scale_min {}", self.scale_max, self.scale_min),
            ));
        }
        Ok(())
    }
}

/// RON-serializable collection of [`ScatterRule`] entries for a world biome palette.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScatterConfig {
    pub rules: Vec<ScatterRule>,
}

impl ScatterConfig {
    /// Validated default archipelago biome palette (forest pines, grassland shrubs, rocks).
    pub fn archipelago_default() -> Self {
        use BiomeKind as B;
        let mk = |id: &str, salt, sp, dens, elev: (f64, f64), slope, clr: (f64, f64), biomes, sc: (f64, f64), align| {
            ScatterRule {
                id: id.to_owned(),
                seed_salt: salt,
                min_spacing_m: sp,
                density: dens,
                min_elevation_m: elev.0,
                max_elevation_m: elev.1,
                max_slope_rad: slope,
                allow_underwater: false,
                min_shore_clearance_m: clr.0,
                road_clearance_m: clr.1,
                allowed_biomes: biomes,
                scale_min: sc.0,
                scale_max: sc.1,
                align_to_normal: align,
            }
        };
        Self {
            rules: vec![
                mk("forest_pine", 0x101, 6.5, 0.92, (2.0, 150.0), 0.52, (1.5, 3.0), vec![B::Forest], (0.8, 1.35), 0.1),
                mk(
                    "meadow_shrub",
                    0x202,
                    4.5,
                    0.65,
                    (1.0, 130.0),
                    0.55,
                    (0.8, 2.0),
                    vec![B::Grassland, B::Forest],
                    (0.7, 1.25),
                    0.25,
                ),
                mk(
                    "coastal_boulder",
                    0x303,
                    9.0,
                    0.55,
                    (0.5, 350.0),
                    1.10,
                    (0.3, 2.5),
                    vec![B::Beach, B::AlpineRock],
                    (0.6, 1.8),
                    0.85,
                ),
            ],
        }
    }

    pub fn from_ron(ron_str: &str) -> Result<Self, WorldError> {
        parse_ron(ron_str, Self::validate)
    }
    pub fn to_ron(&self) -> Result<String, WorldError> {
        to_ron_pretty(self, Self::validate)
    }
    pub fn validate(&self) -> Result<(), WorldError> {
        self.rules.iter().try_for_each(ScatterRule::validate)
    }
}

/// A single placed foliage/rock/prop instance generated for a terrain chunk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScatterInstance {
    pub id: u64,
    pub rule_index: usize,
    pub position: WorldPos,
    pub normal: DVec3,
    pub yaw_rad: f64,
    pub scale: f64,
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

fn axis_cell_bounds(lo: f64, hi: f64, cell_size: f64, halo: i64) -> Result<(i64, i64, i64, i64, usize), WorldError> {
    let (a, b) = (lo / cell_size, hi / cell_size);
    if !a.is_finite() || !b.is_finite() || a.abs() > MAX_GRID_COORD || b.abs() > MAX_GRID_COORD {
        return Err(invalid("coord", "scatter grid coordinates out of supported range"));
    }
    let (gmin, gmax) = (libm::floor(a) as i64, libm::floor(b) as i64);
    let h0 = gmin.checked_sub(halo).ok_or_else(|| invalid("coord", "scatter index underflow"))?;
    let h1 = gmax.checked_add(halo).ok_or_else(|| invalid("coord", "scatter index overflow"))?;
    let span = usize::try_from(h1 - h0 + 1).map_err(|_| invalid("coord", "scatter span overflow"))?;
    Ok((gmin, gmax, h0, h1, span))
}

/// Generates deterministic, chunk-boundary-safe scatter instances for `coord` across `rules`.
pub fn generate_chunk_scatter(
    terrain: &TerrainField,
    coord: ChunkCoord,
    base_chunk_m: f64,
    rules: &[ScatterRule],
) -> Result<Vec<ScatterInstance>, WorldError> {
    check_positive("base_chunk_m", base_chunk_m)?;
    check_lod(coord.lod, MAX_LOD)?;
    rules.iter().try_for_each(ScatterRule::validate)?;

    let (min, max) = (coord.min_world_xz(base_chunk_m), coord.max_world_xz(base_chunk_m));
    if !min.is_finite() || !max.is_finite() {
        return Err(invalid("coord", "chunk bounds overflowed finite f64 range"));
    }
    let (sea_level, world_seed) = (terrain.spec().sea_level_m, terrain.spec().seed);
    let mut instances = Vec::new();

    for (rule_index, rule) in rules.iter().enumerate() {
        let cell_size = rule.min_spacing_m * FRAC_1_SQRT_2;
        let min_spacing_sq = rule.min_spacing_m * rule.min_spacing_m;
        let rule_seed = splitmix64(world_seed ^ splitmix64(rule.seed_salt));

        // 1-cell rounding margin + 2-cell Matérn halo = 3-cell halo for exact seam ownership.
        let (gx_min, gx_max, hx0, hx1, width) = axis_cell_bounds(min.x, max.x, cell_size, 3)?;
        let (gz_min, gz_max, hz0, hz1, height) = axis_cell_bounds(min.y, max.y, cell_size, 3)?;
        let total_cells = width.checked_mul(height).ok_or_else(|| invalid("coord", "scatter grid overflow"))?;
        if total_cells > MAX_SCATTER_CELLS {
            return Err(invalid("min_spacing_m", format!("scatter grid {width}x{height} exceeds {MAX_SCATTER_CELLS}")));
        }

        let mut candidates: Vec<Option<Candidate>> = vec![None; total_cells];
        for gz in hz0..=hz1 {
            let row = ((gz - hz0) as usize) * width;
            for gx in hx0..=hx1 {
                if hash_to_unit_f64(hash2(rule_seed ^ SALT_DENSITY, gx, gz)) >= rule.density {
                    continue;
                }
                let x = (gx as f64 + hash_to_unit_f64(hash2(rule_seed ^ SALT_POS_X, gx, gz))) * cell_size;
                let z = (gz as f64 + hash_to_unit_f64(hash2(rule_seed ^ SALT_POS_Z, gx, gz))) * cell_size;
                let elev = terrain.elevation_at(x, z);
                if (!rule.allow_underwater && elev < sea_level + rule.min_shore_clearance_m)
                    || elev < rule.min_elevation_m
                    || elev > rule.max_elevation_m
                {
                    continue;
                }
                let s = terrain.sample_with_elevation(x, z, elev);
                if s.slope_rad > rule.max_slope_rad
                    || s.distance_to_road_edge_m < rule.road_clearance_m
                    || !rule.allowed_biomes.contains(&s.biome)
                {
                    continue;
                }
                candidates[row + ((gx - hx0) as usize)] = Some(Candidate {
                    gx,
                    gz,
                    x,
                    z,
                    elevation_m: s.elevation_m,
                    normal: s.normal,
                    biome: s.biome,
                    priority: hash2(rule_seed ^ SALT_PRIORITY, gx, gz),
                });
            }
        }

        for gz in (gz_min - 1)..=(gz_max + 1) {
            let iz = (gz - hz0) as usize;
            for gx in (gx_min - 1)..=(gx_max + 1) {
                let ix = (gx - hx0) as usize;
                let Some(c) = candidates[iz * width + ix] else { continue };
                if c.x < min.x || c.x >= max.x || c.z < min.y || c.z >= max.y {
                    continue;
                }
                let mut dominated = false;
                'nb: for dz in -2..=2_isize {
                    let nrow = ((iz as isize + dz) as usize) * width;
                    for dx in -2..=2_isize {
                        if (dx != 0 || dz != 0)
                            && let Some(o) = candidates[nrow + ((ix as isize + dx) as usize)]
                            && (o.priority, o.gx, o.gz) > (c.priority, c.gx, c.gz)
                            && (o.x - c.x).powi(2) + (o.z - c.z).powi(2) < min_spacing_sq
                        {
                            dominated = true;
                            break 'nb;
                        }
                    }
                }
                if !dominated {
                    let h = hash2(rule_seed ^ SALT_ATTR, gx, gz);
                    instances.push(ScatterInstance {
                        id: hash2(rule_seed ^ SALT_ID, gx, gz),
                        rule_index,
                        position: WorldPos::new(c.x, c.elevation_m, c.z),
                        normal: blend_up_normal(c.normal, rule.align_to_normal),
                        yaw_rad: hash_to_unit_f64(splitmix64(h ^ 0x1)) * TAU,
                        scale: rule.scale_min
                            + hash_to_unit_f64(splitmix64(h ^ 0x2)) * (rule.scale_max - rule.scale_min),
                        biome: c.biome,
                    });
                }
            }
        }
    }

    instances.sort_by(|a, b| a.rule_index.cmp(&b.rule_index).then_with(|| a.id.cmp(&b.id)));
    Ok(instances)
}

#[inline]
fn blend_up_normal(n: DVec3, align: f64) -> DVec3 {
    let (bx, by, bz) = (n.x * align, (1.0 - align) + n.y * align, n.z * align);
    let len = libm::hypot(libm::hypot(bx, by), bz);
    if !len.is_finite() || len == 0.0 { DVec3::Y } else { DVec3::new(bx / len, by / len, bz / len) }
}
