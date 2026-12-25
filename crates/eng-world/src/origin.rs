//! Double-precision floating-origin coordinate system and hierarchical chunk coordinates.
//!
//! All coordinates use SI metres (`m`) in a right-handed Y-up frame (`+Y` up, `-Z` north, `+X` east).
//! Simulation state lives in `f64` [`WorldPos`] across a certified `±1,000 km` playable domain
//! (`2,000 km × 2,000 km`). Renderers use a per-camera [`FloatingOrigin`] to map nearby world positions
//! into `f32` [`LocalPos`] within `[-rebase_threshold_m, +rebase_threshold_m]`, keeping GPU vertex
//! precision below `0.06 mm` (`f32` ULP at `512 m` is `6.1e-5 m`) even 500 km from world `(0, 0, 0)`.

use crate::error::{WorldError, check_finite, check_positive};
use glam::{DVec2, DVec3, Vec3};
use serde::{Deserialize, Serialize};

/// Certified half-extent of the playable world in metres (`±1,000 km`, i.e., `2,000 km` across).
pub const MAX_WORLD_EXTENT_M: f64 = 1_000_000.0;

/// Default floating-origin rebase threshold in metres (`512 m` keeps `f32` ULP `<= 6.1e-5 m`).
pub const DEFAULT_REBASE_THRESHOLD_M: f64 = 512.0;

/// Hard upper bound on chunk LOD level so `1u64 << lod` never overflows.
pub const MAX_LOD: u8 = 16;

/// Double-precision world-space position in metres (`+Y` up, `-Z` north, `+X` east).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldPos(pub DVec3);

impl WorldPos {
    /// World origin `(0, 0, 0)`.
    pub const ZERO: Self = Self(DVec3::ZERO);

    /// Creates a world-space position from metre coordinates.
    #[inline]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self(DVec3::new(x, y, z))
    }

    /// Returns the horizontal `(x, z)` projection in metres.
    #[inline]
    pub const fn xz(self) -> DVec2 {
        DVec2::new(self.0.x, self.0.z)
    }

    /// Returns the underlying `DVec3`.
    #[inline]
    pub const fn as_dvec3(self) -> DVec3 {
        self.0
    }

    /// True if all components are finite (`!NaN && !inf`).
    #[inline]
    pub fn is_finite(self) -> bool {
        self.0.x.is_finite() && self.0.y.is_finite() && self.0.z.is_finite()
    }

    /// Deterministic Euclidean 3D distance to `other` in metres.
    #[inline]
    pub fn distance_to(self, other: Self) -> f64 {
        let d = self.0 - other.0;
        libm::sqrt(d.x * d.x + d.y * d.y + d.z * d.z)
    }

    /// Deterministic horizontal XZ distance to `other` in metres.
    #[inline]
    pub fn distance_xz(self, other: Self) -> f64 {
        let dx = self.0.x - other.0.x;
        let dz = self.0.z - other.0.z;
        libm::sqrt(dx * dx + dz * dz)
    }
}

impl From<DVec3> for WorldPos {
    #[inline]
    fn from(v: DVec3) -> Self {
        Self(v)
    }
}

/// Single-precision render-space position relative to a [`FloatingOrigin`], in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LocalPos(pub Vec3);

impl LocalPos {
    /// Local origin `(0, 0, 0)`.
    pub const ZERO: Self = Self(Vec3::ZERO);

    /// Creates a local-space position from `f32` metre coordinates.
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self(Vec3::new(x, y, z))
    }

    /// Returns the underlying `Vec3`.
    #[inline]
    pub const fn as_vec3(self) -> Vec3 {
        self.0
    }

    /// Maximum absolute component `max(|x|, |y|, |z|)`.
    #[inline]
    pub fn max_abs_component(self) -> f32 {
        self.0.x.abs().max(self.0.y.abs()).max(self.0.z.abs())
    }
}

impl From<Vec3> for LocalPos {
    #[inline]
    fn from(v: Vec3) -> Self {
        Self(v)
    }
}

/// Event emitted when [`FloatingOrigin::update`] shifts the render origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RebaseEvent {
    /// Previous world-space origin before the shift.
    pub old_origin: WorldPos,
    /// New world-space origin after the shift.
    pub new_origin: WorldPos,
    /// Shift vector `new_origin - old_origin` in world metres. Render-space objects subtract this.
    pub delta: DVec3,
    /// Monotonic count of rebases performed by this [`FloatingOrigin`].
    pub rebase_count: u64,
}

/// Camera-centered double-precision origin with hysteresis rebasing.
///
/// Each renderer/camera owns its own [`FloatingOrigin`] instance (no global singleton), preserving
/// multi-camera and multiplayer compatibility.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloatingOrigin {
    origin: WorldPos,
    rebase_threshold_m: f64,
    rebase_count: u64,
}

impl FloatingOrigin {
    /// Creates a new floating origin centered at `initial_origin` with the given `rebase_threshold_m`.
    ///
    /// Typical values are `256.0` to `1024.0` metres (default `512.0` m guarantees `f32` precision
    /// better than `0.061 mm` at the threshold boundary).
    pub fn new(initial_origin: WorldPos, rebase_threshold_m: f64) -> Result<Self, WorldError> {
        check_finite("initial_origin.x", initial_origin.0.x)?;
        check_finite("initial_origin.y", initial_origin.0.y)?;
        check_finite("initial_origin.z", initial_origin.0.z)?;
        check_positive("rebase_threshold_m", rebase_threshold_m)?;
        Ok(Self { origin: initial_origin, rebase_threshold_m, rebase_count: 0 })
    }

    /// Returns the current world-space origin.
    #[inline]
    pub const fn origin(&self) -> WorldPos {
        self.origin
    }

    /// Returns the distance threshold (metres) that triggers a rebase.
    #[inline]
    pub const fn rebase_threshold_m(&self) -> f64 {
        self.rebase_threshold_m
    }

    /// Returns how many times this origin has rebased.
    #[inline]
    pub const fn rebase_count(&self) -> u64 {
        self.rebase_count
    }

    /// Updates the floating origin for `viewer`.
    ///
    /// Rebases only when the Euclidean distance `|viewer - origin| >= rebase_threshold_m`.
    /// Upon rebasing, `origin` snaps to `viewer`, resetting the viewer's local offset to `(0, 0, 0)`
    /// and providing a full `rebase_threshold_m` of hysteresis against jiggle or oscillation.
    /// Non-finite viewer positions are ignored.
    pub fn update(&mut self, viewer: WorldPos) -> Option<RebaseEvent> {
        if !viewer.is_finite() {
            return None;
        }
        let dist = self.origin.distance_to(viewer);
        if dist >= self.rebase_threshold_m {
            let old_origin = self.origin;
            let new_origin = viewer;
            let delta = new_origin.0 - old_origin.0;
            self.origin = new_origin;
            self.rebase_count = self.rebase_count.saturating_add(1);
            Some(RebaseEvent { old_origin, new_origin, delta, rebase_count: self.rebase_count })
        } else {
            None
        }
    }

    /// Forces an immediate rebase to `new_origin` regardless of distance threshold.
    pub fn force_rebase(&mut self, new_origin: WorldPos) -> Result<RebaseEvent, WorldError> {
        check_finite("new_origin.x", new_origin.0.x)?;
        check_finite("new_origin.y", new_origin.0.y)?;
        check_finite("new_origin.z", new_origin.0.z)?;
        let old_origin = self.origin;
        let delta = new_origin.0 - old_origin.0;
        self.origin = new_origin;
        self.rebase_count = self.rebase_count.saturating_add(1);
        Ok(RebaseEvent { old_origin, new_origin, delta, rebase_count: self.rebase_count })
    }

    /// Converts a world position to double-precision local offset relative to the current origin.
    #[inline]
    pub fn world_to_local_dvec3(&self, world: WorldPos) -> DVec3 {
        world.0 - self.origin.0
    }

    /// Converts a world position to single-precision [`LocalPos`] for GPU rendering.
    #[inline]
    pub fn world_to_local(&self, world: WorldPos) -> LocalPos {
        let d = world.0 - self.origin.0;
        LocalPos(Vec3::new(d.x as f32, d.y as f32, d.z as f32))
    }

    /// Converts a single-precision [`LocalPos`] back to double-precision [`WorldPos`].
    #[inline]
    pub fn local_to_world(&self, local: LocalPos) -> WorldPos {
        WorldPos(self.origin.0 + DVec3::new(f64::from(local.0.x), f64::from(local.0.y), f64::from(local.0.z)))
    }
}

impl Default for FloatingOrigin {
    fn default() -> Self {
        Self { origin: WorldPos::ZERO, rebase_threshold_m: DEFAULT_REBASE_THRESHOLD_M, rebase_count: 0 }
    }
}

/// Hierarchical quadtree chunk coordinate in world XZ space.
///
/// Chunk `(lod, x, z)` covers the half-open horizontal square
/// `[x * S, (x + 1) * S) × [z * S, (z + 1) * S)` where `S = base_chunk_m * 2^lod`.
/// Derived [`Ord`] orders deterministically by `(lod, x, z)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ChunkCoord {
    /// Level of detail (`0` is highest detail / smallest cell; coarser levels double in edge length).
    pub lod: u8,
    /// East-west grid index (`+X` is east).
    pub x: i64,
    /// North-south grid index (`-Z` is north, `+Z` is south).
    pub z: i64,
}

/// Returns the edge length in metres of a chunk at `lod`: `base_chunk_m * 2^lod`.
///
/// # Panics
/// Panics in debug builds if `lod > MAX_LOD`. Clamps shift to [`MAX_LOD`] in release builds.
#[inline]
pub fn chunk_size(base_chunk_m: f64, lod: u8) -> f64 {
    debug_assert!(lod <= MAX_LOD, "LOD {lod} exceeds MAX_LOD ({MAX_LOD})");
    let clamped = lod.min(MAX_LOD);
    base_chunk_m * ((1u64 << clamped) as f64)
}

impl ChunkCoord {
    /// Creates a new chunk coordinate.
    #[inline]
    pub const fn new(lod: u8, x: i64, z: i64) -> Self {
        Self { lod, x, z }
    }

    /// Returns the chunk containing world-space position `pos` at the specified `lod`.
    #[inline]
    pub fn from_world(pos: WorldPos, base_chunk_m: f64, lod: u8) -> Self {
        Self::from_xz(pos.0.x, pos.0.z, base_chunk_m, lod)
    }

    /// Returns the chunk containing horizontal world coordinates `(x, z)` at `lod`.
    #[inline]
    pub fn from_xz(x: f64, z: f64, base_chunk_m: f64, lod: u8) -> Self {
        let size = chunk_size(base_chunk_m, lod);
        Self { lod, x: libm::floor(x / size) as i64, z: libm::floor(z / size) as i64 }
    }

    /// Edge length of this chunk in metres.
    #[inline]
    pub fn size_m(self, base_chunk_m: f64) -> f64 {
        chunk_size(base_chunk_m, self.lod)
    }

    /// Minimum `(min_x, min_z)` corner of this chunk in world metres (inclusive).
    #[inline]
    pub fn min_world_xz(self, base_chunk_m: f64) -> DVec2 {
        let s = self.size_m(base_chunk_m);
        DVec2::new(self.x as f64 * s, self.z as f64 * s)
    }

    /// Maximum `(max_x, max_z)` corner of this chunk in world metres (exclusive).
    #[inline]
    pub fn max_world_xz(self, base_chunk_m: f64) -> DVec2 {
        let s = self.size_m(base_chunk_m);
        DVec2::new((self.x + 1) as f64 * s, (self.z + 1) as f64 * s)
    }

    /// Center `(center_x, center_z)` of this chunk in world metres.
    #[inline]
    pub fn center_world_xz(self, base_chunk_m: f64) -> DVec2 {
        let s = self.size_m(base_chunk_m);
        DVec2::new((self.x as f64 + 0.5) * s, (self.z as f64 + 0.5) * s)
    }

    /// Returns the parent chunk at `lod + 1`, or `None` if already at [`MAX_LOD`].
    #[inline]
    pub const fn parent(self) -> Option<Self> {
        if self.lod >= MAX_LOD {
            None
        } else {
            Some(Self { lod: self.lod + 1, x: self.x.div_euclid(2), z: self.z.div_euclid(2) })
        }
    }

    /// Returns the four child chunks at `lod - 1`, or `None` if `lod == 0`.
    #[inline]
    pub const fn children(self) -> Option<[Self; 4]> {
        if self.lod == 0 {
            None
        } else {
            let child_lod = self.lod - 1;
            let cx = self.x * 2;
            let cz = self.z * 2;
            Some([
                Self { lod: child_lod, x: cx, z: cz },
                Self { lod: child_lod, x: cx + 1, z: cz },
                Self { lod: child_lod, x: cx, z: cz + 1 },
                Self { lod: child_lod, x: cx + 1, z: cz + 1 },
            ])
        }
    }

    /// Returns true if `self` is strictly inside `ancestor` (`ancestor.lod > self.lod`).
    #[inline]
    pub const fn is_descendant_of(self, ancestor: Self) -> bool {
        if ancestor.lod <= self.lod {
            return false;
        }
        let shift = (ancestor.lod - self.lod) as u32;
        if shift >= 64 {
            return false;
        }
        (self.x >> shift) == ancestor.x && (self.z >> shift) == ancestor.z
    }

    /// Returns the four same-LOD cardinal neighbors ordered `[north (-Z), south (+Z), east (+X), west (-X)]`.
    #[inline]
    pub const fn neighbors_4(self) -> [Self; 4] {
        [
            Self { lod: self.lod, x: self.x, z: self.z - 1 },
            Self { lod: self.lod, x: self.x, z: self.z + 1 },
            Self { lod: self.lod, x: self.x + 1, z: self.z },
            Self { lod: self.lod, x: self.x - 1, z: self.z },
        ]
    }

    /// Returns true if horizontal point `(x, z)` lies within `[min_x, max_x) × [min_z, max_z)`.
    #[inline]
    pub fn contains_xz(self, x: f64, z: f64, base_chunk_m: f64) -> bool {
        let min = self.min_world_xz(base_chunk_m);
        let max = self.max_world_xz(base_chunk_m);
        x >= min.x && x < max.x && z >= min.y && z < max.y
    }

    /// Exact Euclidean distance in XZ from `pt` to this chunk's AABB (`0.0` if inside).
    #[inline]
    pub fn distance_to_point_xz(self, pt: DVec2, base_chunk_m: f64) -> f64 {
        let min = self.min_world_xz(base_chunk_m);
        let max = self.max_world_xz(base_chunk_m);
        let dx = if pt.x < min.x {
            min.x - pt.x
        } else if pt.x > max.x {
            pt.x - max.x
        } else {
            0.0
        };
        let dz = if pt.y < min.y {
            min.y - pt.y
        } else if pt.y > max.y {
            pt.y - max.y
        } else {
            0.0
        };
        libm::sqrt(dx * dx + dz * dz)
    }

    /// Exact Euclidean distance in XZ between line segment `[a, b]` and this chunk's AABB.
    pub fn distance_to_segment_xz(self, a: DVec2, b: DVec2, base_chunk_m: f64) -> f64 {
        let min = self.min_world_xz(base_chunk_m);
        let max = self.max_world_xz(base_chunk_m);
        let ab = b - a;
        let len_sq = ab.x * ab.x + ab.y * ab.y;
        if len_sq <= 1e-24 {
            return libm::sqrt(point_to_aabb_dist_sq(a, min, max));
        }
        if segment_intersects_aabb(a, ab, min, max) {
            return 0.0;
        }
        let inv_len_sq = 1.0 / len_sq;
        let mut best_sq = point_to_aabb_dist_sq(a, min, max).min(point_to_aabb_dist_sq(b, min, max));

        let corners =
            [DVec2::new(min.x, min.y), DVec2::new(max.x, min.y), DVec2::new(min.x, max.y), DVec2::new(max.x, max.y)];
        for c in corners {
            let d_sq = point_to_segment_dist_sq(c, a, ab, inv_len_sq);
            if d_sq < best_sq {
                best_sq = d_sq;
            }
        }
        libm::sqrt(best_sq)
    }
}

#[inline]
fn point_to_aabb_dist_sq(pt: DVec2, min: DVec2, max: DVec2) -> f64 {
    let dx = if pt.x < min.x {
        min.x - pt.x
    } else if pt.x > max.x {
        pt.x - max.x
    } else {
        0.0
    };
    let dz = if pt.y < min.y {
        min.y - pt.y
    } else if pt.y > max.y {
        pt.y - max.y
    } else {
        0.0
    };
    dx * dx + dz * dz
}

/// Exact 2D slab intersection test between closed segment `[a, a + dir]` and closed box `[min, max]`.
#[inline]
fn segment_intersects_aabb(a: DVec2, dir: DVec2, min: DVec2, max: DVec2) -> bool {
    let mut t_min = 0.0_f64;
    let mut t_max = 1.0_f64;

    for (origin, d, lo, hi) in [(a.x, dir.x, min.x, max.x), (a.y, dir.y, min.y, max.y)] {
        if d == 0.0 {
            if origin < lo || origin > hi {
                return false;
            }
        } else {
            let inv = 1.0 / d;
            let mut t1 = (lo - origin) * inv;
            let mut t2 = (hi - origin) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return false;
            }
        }
    }
    true
}

/// Exact 2D squared Euclidean distance from point `p` to segment `[a, a + ab]`.
#[inline]
fn point_to_segment_dist_sq(p: DVec2, a: DVec2, ab: DVec2, inv_len_sq: f64) -> f64 {
    let t = (((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) * inv_len_sq).clamp(0.0, 1.0);
    let dx = p.x - (a.x + t * ab.x);
    let dy = p.y - (a.y + t * ab.y);
    dx * dx + dy * dy
}

/// Exact 2D Euclidean distance from point `p` to segment `[a, b]`.
#[inline]
pub(crate) fn point_to_segment_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let len_sq = ab.x * ab.x + ab.y * ab.y;
    if len_sq <= 1e-24 {
        let d = p - a;
        return libm::sqrt(d.x * d.x + d.y * d.y);
    }
    libm::sqrt(point_to_segment_dist_sq(p, a, ab, 1.0 / len_sq))
}
