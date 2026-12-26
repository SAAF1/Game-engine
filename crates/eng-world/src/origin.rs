//! Double-precision floating-origin coordinate system and hierarchical chunk coordinates.

use crate::error::{WorldError, check_positive, check_vec3_finite};
use glam::{DVec2, DVec3, Vec3};
use serde::{Deserialize, Serialize};

/// Certified half-extent of the playable world in metres (`±1,000 km`).
pub const MAX_WORLD_EXTENT_M: f64 = 1_000_000.0;
/// Default floating-origin rebase threshold in metres (`512 m` keeps `f32` ULP `<= 6.1e-5 m`).
pub const DEFAULT_REBASE_THRESHOLD_M: f64 = 512.0;
/// Hard upper bound on chunk LOD level so `1u64 << lod` never overflows.
pub const MAX_LOD: u8 = 16;

/// Double-precision world-space position in metres (`+Y` up, `-Z` north, `+X` east).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldPos(pub DVec3);

impl WorldPos {
    pub const ZERO: Self = Self(DVec3::ZERO);

    #[inline]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self(DVec3::new(x, y, z))
    }
    #[inline]
    pub const fn xz(self) -> DVec2 {
        DVec2::new(self.0.x, self.0.z)
    }
    #[inline]
    pub const fn as_dvec3(self) -> DVec3 {
        self.0
    }
    #[inline]
    pub fn is_finite(self) -> bool {
        self.0.is_finite()
    }
    #[inline]
    pub fn distance_to(self, other: Self) -> f64 {
        let d = self.0 - other.0;
        libm::hypot(libm::hypot(d.x, d.y), d.z)
    }
    #[inline]
    pub fn distance_xz(self, other: Self) -> f64 {
        libm::hypot(self.0.x - other.0.x, self.0.z - other.0.z)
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
    pub const ZERO: Self = Self(Vec3::ZERO);

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self(Vec3::new(x, y, z))
    }
    #[inline]
    pub const fn as_vec3(self) -> Vec3 {
        self.0
    }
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

/// Event emitted when [`FloatingOrigin`] shifts the render origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RebaseEvent {
    pub old_origin: WorldPos,
    pub new_origin: WorldPos,
    pub delta: DVec3,
    pub rebase_count: u64,
}

/// Per-camera double-precision origin with hysteresis rebasing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloatingOrigin {
    origin: WorldPos,
    rebase_threshold_m: f64,
    rebase_count: u64,
}

impl FloatingOrigin {
    pub fn new(initial_origin: WorldPos, rebase_threshold_m: f64) -> Result<Self, WorldError> {
        check_vec3_finite(["initial_origin.x", "initial_origin.y", "initial_origin.z"], initial_origin.0)?;
        check_positive("rebase_threshold_m", rebase_threshold_m)?;
        Ok(Self { origin: initial_origin, rebase_threshold_m, rebase_count: 0 })
    }

    #[inline]
    pub const fn origin(&self) -> WorldPos {
        self.origin
    }
    #[inline]
    pub const fn rebase_threshold_m(&self) -> f64 {
        self.rebase_threshold_m
    }
    #[inline]
    pub const fn rebase_count(&self) -> u64 {
        self.rebase_count
    }

    /// Rebases to `viewer` when `|viewer - origin| >= rebase_threshold_m` and the shift is finite.
    pub fn update(&mut self, viewer: WorldPos) -> Option<RebaseEvent> {
        if !viewer.is_finite() {
            return None;
        }
        let delta = viewer.0 - self.origin.0;
        if !delta.is_finite() || self.origin.distance_to(viewer) < self.rebase_threshold_m {
            return None;
        }
        let old_origin = self.origin;
        self.origin = viewer;
        self.rebase_count = self.rebase_count.saturating_add(1);
        Some(RebaseEvent { old_origin, new_origin: viewer, delta, rebase_count: self.rebase_count })
    }

    /// Forces an immediate rebase to `new_origin` regardless of distance threshold.
    pub fn force_rebase(&mut self, new_origin: WorldPos) -> Result<RebaseEvent, WorldError> {
        check_vec3_finite(["new_origin.x", "new_origin.y", "new_origin.z"], new_origin.0)?;
        let old_origin = self.origin;
        let delta = new_origin.0 - old_origin.0;
        check_vec3_finite(["delta.x", "delta.y", "delta.z"], delta)?;
        self.origin = new_origin;
        self.rebase_count = self.rebase_count.saturating_add(1);
        Ok(RebaseEvent { old_origin, new_origin, delta, rebase_count: self.rebase_count })
    }

    #[inline]
    pub fn world_to_local_dvec3(&self, world: WorldPos) -> DVec3 {
        world.0 - self.origin.0
    }
    #[inline]
    pub fn world_to_local(&self, world: WorldPos) -> LocalPos {
        let d = world.0 - self.origin.0;
        LocalPos(Vec3::new(d.x as f32, d.y as f32, d.z as f32))
    }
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

/// Hierarchical quadtree chunk coordinate covering `[x*S, (x+1)*S) × [z*S, (z+1)*S)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ChunkCoord {
    pub lod: u8,
    pub x: i64,
    pub z: i64,
}

/// Edge length in metres of a chunk at `lod`: `base_chunk_m * 2^min(lod, MAX_LOD)`.
#[inline]
pub fn chunk_size(base_chunk_m: f64, lod: u8) -> f64 {
    base_chunk_m * ((1u64 << lod.min(MAX_LOD)) as f64)
}

impl ChunkCoord {
    #[inline]
    pub const fn new(lod: u8, x: i64, z: i64) -> Self {
        Self { lod, x, z }
    }
    #[inline]
    pub fn from_world(pos: WorldPos, base_chunk_m: f64, lod: u8) -> Self {
        Self::from_xz(pos.0.x, pos.0.z, base_chunk_m, lod)
    }
    #[inline]
    pub fn from_xz(x: f64, z: f64, base_chunk_m: f64, lod: u8) -> Self {
        let size = chunk_size(base_chunk_m, lod);
        Self { lod, x: libm::floor(x / size) as i64, z: libm::floor(z / size) as i64 }
    }
    #[inline]
    pub fn size_m(self, base_chunk_m: f64) -> f64 {
        chunk_size(base_chunk_m, self.lod)
    }
    #[inline]
    pub fn min_world_xz(self, base_chunk_m: f64) -> DVec2 {
        let s = self.size_m(base_chunk_m);
        DVec2::new(self.x as f64 * s, self.z as f64 * s)
    }
    #[inline]
    pub fn max_world_xz(self, base_chunk_m: f64) -> DVec2 {
        let s = self.size_m(base_chunk_m);
        DVec2::new((self.x as f64 + 1.0) * s, (self.z as f64 + 1.0) * s)
    }
    #[inline]
    pub fn center_world_xz(self, base_chunk_m: f64) -> DVec2 {
        let s = self.size_m(base_chunk_m);
        DVec2::new((self.x as f64 + 0.5) * s, (self.z as f64 + 0.5) * s)
    }
    #[inline]
    pub const fn parent(self) -> Option<Self> {
        if self.lod >= MAX_LOD {
            None
        } else {
            Some(Self { lod: self.lod + 1, x: self.x.div_euclid(2), z: self.z.div_euclid(2) })
        }
    }
    #[inline]
    pub const fn children(self) -> Option<[Self; 4]> {
        if self.lod == 0 {
            return None;
        }
        let (Some(cx), Some(cz)) = (self.x.checked_mul(2), self.z.checked_mul(2)) else { return None };
        let (Some(cx1), Some(cz1)) = (cx.checked_add(1), cz.checked_add(1)) else { return None };
        let l = self.lod - 1;
        Some([Self::new(l, cx, cz), Self::new(l, cx1, cz), Self::new(l, cx, cz1), Self::new(l, cx1, cz1)])
    }
    #[inline]
    pub const fn is_descendant_of(self, ancestor: Self) -> bool {
        if ancestor.lod <= self.lod {
            return false;
        }
        let shift = (ancestor.lod - self.lod) as u32;
        shift < 64 && (self.x >> shift) == ancestor.x && (self.z >> shift) == ancestor.z
    }
    /// Four same-LOD cardinal neighbors ordered `[north (-Z), south (+Z), east (+X), west (-X)]`.
    #[inline]
    pub const fn neighbors_4(self) -> [Self; 4] {
        [
            Self::new(self.lod, self.x, self.z.saturating_sub(1)),
            Self::new(self.lod, self.x, self.z.saturating_add(1)),
            Self::new(self.lod, self.x.saturating_add(1), self.z),
            Self::new(self.lod, self.x.saturating_sub(1), self.z),
        ]
    }
    #[inline]
    pub fn contains_xz(self, x: f64, z: f64, base_chunk_m: f64) -> bool {
        let (min, max) = (self.min_world_xz(base_chunk_m), self.max_world_xz(base_chunk_m));
        x >= min.x && x < max.x && z >= min.y && z < max.y
    }
    #[inline]
    pub fn distance_to_point_xz(self, pt: DVec2, base_chunk_m: f64) -> f64 {
        if !pt.is_finite() || !base_chunk_m.is_finite() || base_chunk_m <= 0.0 {
            return f64::NAN;
        }
        point_to_aabb_dist(pt, self.min_world_xz(base_chunk_m), self.max_world_xz(base_chunk_m))
    }

    /// Exact Euclidean distance in XZ between closed segment `[a, b]` and this chunk's AABB.
    pub fn distance_to_segment_xz(self, a: DVec2, b: DVec2, base_chunk_m: f64) -> f64 {
        if !a.is_finite() || !b.is_finite() || !base_chunk_m.is_finite() || base_chunk_m <= 0.0 {
            return f64::NAN;
        }
        let (min, max) = (self.min_world_xz(base_chunk_m), self.max_world_xz(base_chunk_m));
        let ab = b - a;
        let len = libm::hypot(ab.x, ab.y);
        if len <= 1e-12 {
            return point_to_aabb_dist(a, min, max);
        }
        if segment_intersects_aabb(a, ab, min, max) {
            return 0.0;
        }
        let dir = ab / len;
        let corners = [min, DVec2::new(max.x, min.y), DVec2::new(min.x, max.y), max];
        corners.into_iter().fold(point_to_aabb_dist(a, min, max).min(point_to_aabb_dist(b, min, max)), |best, c| {
            let proj = ((c.x - a.x) * dir.x + (c.y - a.y) * dir.y).clamp(0.0, len);
            best.min(libm::hypot(c.x - (a.x + proj * dir.x), c.y - (a.y + proj * dir.y)))
        })
    }
}

#[inline]
fn point_to_aabb_dist(pt: DVec2, min: DVec2, max: DVec2) -> f64 {
    libm::hypot((min.x - pt.x).max(0.0).max(pt.x - max.x), (min.y - pt.y).max(0.0).max(pt.y - max.y))
}

#[inline]
fn segment_intersects_aabb(a: DVec2, dir: DVec2, min: DVec2, max: DVec2) -> bool {
    let (mut t_min, mut t_max) = (0.0_f64, 1.0_f64);
    for (origin, d, lo, hi) in [(a.x, dir.x, min.x, max.x), (a.y, dir.y, min.y, max.y)] {
        if d == 0.0 {
            if origin < lo || origin > hi {
                return false;
            }
        } else {
            let (mut t1, mut t2) = ((lo - origin) / d, (hi - origin) / d);
            if !t1.is_finite() || !t2.is_finite() {
                return false;
            }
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
