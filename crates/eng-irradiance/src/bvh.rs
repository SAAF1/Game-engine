//! Fast deterministic CPU Bounding Volume Hierarchy (BVH) for offline/load-time baking.
//!
//! Uses a binned Surface Area Heuristic (SAH) with deterministic median-split fallback and
//! Möller-Trumbore ray-triangle intersection, requiring zero external dependencies and zero
//! heap allocations during ray traversal.

use crate::error::{IrradianceError, validate_albedo, validate_vec3_finite};
use crate::math::{normalize_or, vec_len};
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Number of bins per axis for binned SAH splitting.
const SAH_BINS: usize = 12;
/// Maximum triangles stored directly in a BVH leaf node.
const MAX_LEAF_TRIS: usize = 4;
/// Fixed traversal stack capacity (sufficient for > 2^60 balanced primitives).
const STACK_CAPACITY: usize = 64;
/// Minimum determinant magnitude for Möller-Trumbore ray-triangle intersection.
const DET_EPSILON: f64 = 1e-12;
/// Small barycentric edge tolerance to avoid watertight hairline cracks on shared diagonals.
const BARY_EPSILON: f64 = 1e-11;

/// Axis-aligned bounding box in metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aabb {
    pub min: DVec3,
    pub max: DVec3,
}

impl Aabb {
    /// Empty sentinel bounding box ready to be expanded with points or boxes.
    pub const EMPTY: Self = Self { min: DVec3::splat(f64::INFINITY), max: DVec3::splat(f64::NEG_INFINITY) };

    /// Creates an AABB enclosing a single point.
    #[inline]
    pub const fn from_point(p: DVec3) -> Self {
        Self { min: p, max: p }
    }

    /// Returns the union of two AABBs.
    #[inline]
    pub fn union(self, other: Self) -> Self {
        Self { min: self.min.min(other.min), max: self.max.max(other.max) }
    }

    /// Expands this AABB to include `p`.
    #[inline]
    pub fn expand_point(&mut self, p: DVec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }

    /// Returns the half-surface area `dx*dy + dy*dz + dz*dx` (proportional to surface area).
    #[inline]
    pub fn half_surface_area(&self) -> f64 {
        let e = (self.max - self.min).max(DVec3::ZERO);
        e.x * e.y + e.y * e.z + e.z * e.x
    }

    /// Returns the index (`0 = X`, `1 = Y`, `2 = Z`) of the longest extent axis.
    #[inline]
    pub fn longest_axis(&self) -> usize {
        let e = self.max - self.min;
        if e.x >= e.y && e.x >= e.z {
            0
        } else if e.y >= e.z {
            1
        } else {
            2
        }
    }

    /// NaN-free slab intersection test returning the near hit distance `t_near` if the ray
    /// intersects this AABB within `[t_min, t_max]`.
    #[inline]
    pub fn intersect_ray(&self, origin: DVec3, dir: DVec3, t_min: f64, t_max: f64) -> Option<f64> {
        let mut near = t_min;
        let mut far = t_max;

        let axes = [
            (origin.x, dir.x, self.min.x, self.max.x),
            (origin.y, dir.y, self.min.y, self.max.y),
            (origin.z, dir.z, self.min.z, self.max.z),
        ];

        for (o, d, bmin, bmax) in axes {
            if d.abs() < 1e-30 {
                if o < bmin || o > bmax {
                    return None;
                }
            } else {
                let inv = 1.0 / d;
                let mut t0 = (bmin - o) * inv;
                let mut t1 = (bmax - o) * inv;
                if t0 > t1 {
                    core::mem::swap(&mut t0, &mut t1);
                }
                if t0 > near {
                    near = t0;
                }
                if t1 < far {
                    far = t1;
                }
                if near > far {
                    return None;
                }
            }
        }
        Some(near)
    }
}

/// A single diffuse triangle surface in the baking scene.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TriSurface {
    /// First vertex in metres (right-handed CCW winding defines front face).
    pub v0: DVec3,
    /// Second vertex in metres.
    pub v1: DVec3,
    /// Third vertex in metres.
    pub v2: DVec3,
    /// Linear RGB diffuse reflectance (albedo) in `[0.0, 1.0]^3`.
    pub albedo: DVec3,
    /// If `true`, rays hit both front and back faces and the hit normal is flipped to face the ray.
    pub double_sided: bool,
}

impl TriSurface {
    /// Creates a new triangle surface.
    #[inline]
    pub const fn new(v0: DVec3, v1: DVec3, v2: DVec3, albedo: DVec3, double_sided: bool) -> Self {
        Self { v0, v1, v2, albedo, double_sided }
    }

    /// Validates vertex finiteness, non-zero area, and albedo range `[0, 1]^3`.
    pub fn validate(&self, index: usize) -> Result<(), IrradianceError> {
        validate_vec3_finite("triangle.v0", self.v0)?;
        validate_vec3_finite("triangle.v1", self.v1)?;
        validate_vec3_finite("triangle.v2", self.v2)?;
        validate_albedo("triangle.albedo", self.albedo)?;

        let cross = (self.v1 - self.v0).cross(self.v2 - self.v0);
        if vec_len(cross) <= 1e-12 {
            return Err(IrradianceError::InvalidTriangle { index, reason: "degenerate zero-area triangle" });
        }
        Ok(())
    }

    /// Computes the bounding box of this triangle.
    #[inline]
    pub fn bounds(&self) -> Aabb {
        Aabb { min: self.v0.min(self.v1).min(self.v2), max: self.v0.max(self.v1).max(self.v2) }
    }

    /// Computes the triangle centroid `(v0 + v1 + v2) / 3`.
    #[inline]
    pub fn centroid(&self) -> DVec3 {
        (self.v0 + self.v1 + self.v2) * (1.0 / 3.0)
    }

    /// Computes the right-handed unit geometric normal `(v1 - v0) x (v2 - v0)`.
    #[inline]
    pub fn geometric_normal(&self) -> DVec3 {
        normalize_or((self.v1 - self.v0).cross(self.v2 - self.v0), DVec3::Y)
    }

    /// Möller-Trumbore ray-triangle intersection within `[t_min, t_max]`.
    #[inline]
    pub(crate) fn intersect_ray(
        &self,
        origin: DVec3,
        dir: DVec3,
        t_min: f64,
        t_max: f64,
        index: usize,
    ) -> Option<RayHit> {
        let e1 = self.v1 - self.v0;
        let e2 = self.v2 - self.v0;
        let pvec = dir.cross(e2);
        let det = e1.dot(pvec);

        if self.double_sided {
            if det.abs() <= DET_EPSILON {
                return None;
            }
        } else if det <= DET_EPSILON {
            return None;
        }

        let inv_det = 1.0 / det;
        let tvec = origin - self.v0;
        let u = tvec.dot(pvec) * inv_det;
        if !(-BARY_EPSILON..=1.0 + BARY_EPSILON).contains(&u) {
            return None;
        }

        let qvec = tvec.cross(e1);
        let v = dir.dot(qvec) * inv_det;
        if v < -BARY_EPSILON || (u + v) > 1.0 + BARY_EPSILON {
            return None;
        }

        let t = e2.dot(qvec) * inv_det;
        if t < t_min || t > t_max {
            return None;
        }

        let geom_n = self.geometric_normal();
        let normal = if self.double_sided && det < 0.0 { -geom_n } else { geom_n };
        Some(RayHit { t, position: origin + dir * t, normal, albedo: self.albedo, triangle_index: index })
    }
}

/// Collection of diffuse triangles forming static occlusion and bounce geometry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneMesh {
    pub triangles: Vec<TriSurface>,
}

impl SceneMesh {
    /// Creates an empty `SceneMesh`.
    pub fn new() -> Self {
        Self { triangles: Vec::new() }
    }

    /// Deserializes and validates a `SceneMesh` from RON text.
    pub fn from_ron(ron_str: &str) -> Result<Self, IrradianceError> {
        let mesh: Self = ron::from_str(ron_str)?;
        mesh.validate()?;
        Ok(mesh)
    }

    /// Serializes this `SceneMesh` to pretty RON text.
    pub fn to_ron(&self) -> Result<String, IrradianceError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    /// Validates all triangles in the mesh (requires at least one valid triangle).
    pub fn validate(&self) -> Result<(), IrradianceError> {
        if self.triangles.is_empty() {
            return Err(IrradianceError::EmptyMesh);
        }
        for (i, tri) in self.triangles.iter().enumerate() {
            tri.validate(i)?;
        }
        Ok(())
    }

    /// Appends a single triangle.
    pub fn push_triangle(&mut self, tri: TriSurface) {
        self.triangles.push(tri);
    }

    /// Appends a quad defined by four CCW vertices `(v0, v1, v2, v3)` split into two triangles.
    pub fn push_quad(&mut self, v0: DVec3, v1: DVec3, v2: DVec3, v3: DVec3, albedo: DVec3, double_sided: bool) {
        self.triangles.push(TriSurface::new(v0, v1, v2, albedo, double_sided));
        self.triangles.push(TriSurface::new(v0, v2, v3, albedo, double_sided));
    }

    /// Appends an axis-aligned solid box `[min, max]` with outward-facing triangles.
    pub fn push_box(&mut self, min: DVec3, max: DVec3, albedo: DVec3, double_sided: bool) {
        let p000 = DVec3::new(min.x, min.y, min.z);
        let p100 = DVec3::new(max.x, min.y, min.z);
        let p010 = DVec3::new(min.x, max.y, min.z);
        let p110 = DVec3::new(max.x, max.y, min.z);
        let p001 = DVec3::new(min.x, min.y, max.z);
        let p101 = DVec3::new(max.x, min.y, max.z);
        let p011 = DVec3::new(min.x, max.y, max.z);
        let p111 = DVec3::new(max.x, max.y, max.z);

        // +Y (top), -Y (bottom)
        self.push_quad(p011, p111, p110, p010, albedo, double_sided);
        self.push_quad(p000, p100, p101, p001, albedo, double_sided);
        // +X (east), -X (west)
        self.push_quad(p101, p100, p110, p111, albedo, double_sided);
        self.push_quad(p000, p001, p011, p010, albedo, double_sided);
        // +Z (south), -Z (north)
        self.push_quad(p001, p101, p111, p011, albedo, double_sided);
        self.push_quad(p100, p000, p010, p110, albedo, double_sided);
    }

    /// Reference O(N) brute-force ray intersection for testing and verification.
    pub fn intersect_brute_force(&self, origin: DVec3, dir: DVec3, t_min: f64, t_max: f64) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;
        let mut best_t = t_max;
        for (idx, tri) in self.triangles.iter().enumerate() {
            if let Some(hit) = tri.intersect_ray(origin, dir, t_min, best_t, idx) {
                let is_better = match best {
                    None => true,
                    Some(prev) => hit.t < prev.t || (hit.t == prev.t && hit.triangle_index < prev.triangle_index),
                };
                if is_better {
                    best_t = hit.t;
                    best = Some(hit);
                }
            }
        }
        best
    }
}

/// Closest ray-triangle intersection result returned by [`Bvh::intersect`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    /// Ray parameter `t` along `origin + dir * t` (in metres if `dir` is unit length).
    pub t: f64,
    /// World-space intersection point in metres.
    pub position: DVec3,
    /// Unit surface normal oriented facing the incoming ray (for double-sided surfaces) or
    /// geometric front normal (for single-sided surfaces).
    pub normal: DVec3,
    /// Linear RGB diffuse albedo of the hit surface in `[0, 1]^3`.
    pub albedo: DVec3,
    /// Original index into [`SceneMesh::triangles`].
    pub triangle_index: usize,
}

#[derive(Clone, Copy, Debug)]
struct BvhNode {
    bounds: Aabb,
    /// For internal nodes: index of right child (left child is always `node_idx + 1`).
    /// For leaves: starting index into `Bvh::tris`.
    first_or_right: u32,
    /// `0` for internal node; `> 0` is the triangle count for a leaf node.
    count: u32,
}

#[derive(Clone, Copy, Debug)]
struct StoredTri {
    tri: TriSurface,
    original_index: usize,
}

#[derive(Clone, Copy, Debug)]
struct BuildPrim {
    original_index: usize,
    bounds: Aabb,
    centroid: DVec3,
}

#[derive(Clone, Copy, Debug)]
struct SahBin {
    bounds: Aabb,
    count: usize,
}

impl Default for SahBin {
    fn default() -> Self {
        Self { bounds: Aabb::EMPTY, count: 0 }
    }
}

/// Deterministic CPU Bounding Volume Hierarchy built over a [`SceneMesh`].
#[derive(Clone, Debug)]
pub struct Bvh {
    nodes: Vec<BvhNode>,
    tris: Vec<StoredTri>,
}

impl Bvh {
    /// Builds a deterministic binned-SAH BVH from a validated [`SceneMesh`].
    pub fn build(mesh: &SceneMesh) -> Result<Self, IrradianceError> {
        mesh.validate()?;

        let mut prims: Vec<BuildPrim> = mesh
            .triangles
            .iter()
            .enumerate()
            .map(|(i, tri)| BuildPrim { original_index: i, bounds: tri.bounds(), centroid: tri.centroid() })
            .collect();

        let mut nodes = Vec::with_capacity(prims.len() * 2);
        let mut tris = Vec::with_capacity(prims.len());

        build_recursive(&mut prims, &mesh.triangles, &mut nodes, &mut tris);

        Ok(Self { nodes, tris })
    }

    /// Returns the world-space root bounding box of the BVH.
    #[inline]
    pub fn bounds(&self) -> Aabb {
        self.nodes[0].bounds
    }

    /// Returns the total number of BVH nodes (internal + leaf).
    #[inline]
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Returns the number of triangles indexed by this BVH.
    #[inline]
    pub fn triangle_count(&self) -> usize {
        self.tris.len()
    }

    /// Finds the closest intersection along ray `origin + t * dir` for `t in [t_min, t_max]`.
    pub fn intersect(&self, origin: DVec3, dir: DVec3, t_min: f64, t_max: f64) -> Option<RayHit> {
        if self.nodes.is_empty() || t_min > t_max {
            return None;
        }
        self.nodes[0].bounds.intersect_ray(origin, dir, t_min, t_max)?;

        let mut stack = [0usize; STACK_CAPACITY];
        let mut stack_len = 1usize;
        stack[0] = 0;

        let mut best: Option<RayHit> = None;
        let mut best_t = t_max;

        while stack_len > 0 {
            stack_len -= 1;
            let node_idx = stack[stack_len];
            let node = self.nodes[node_idx];

            if node.count > 0 {
                let start = node.first_or_right as usize;
                let end = start + node.count as usize;
                for stored in &self.tris[start..end] {
                    if let Some(hit) = stored.tri.intersect_ray(origin, dir, t_min, best_t, stored.original_index) {
                        let is_better = match best {
                            None => true,
                            Some(prev) => {
                                hit.t < prev.t || (hit.t == prev.t && hit.triangle_index < prev.triangle_index)
                            }
                        };
                        if is_better {
                            best_t = hit.t;
                            best = Some(hit);
                        }
                    }
                }
            } else {
                let left_idx = node_idx + 1;
                let right_idx = node.first_or_right as usize;

                let hit_left = self.nodes[left_idx].bounds.intersect_ray(origin, dir, t_min, best_t);
                let hit_right = self.nodes[right_idx].bounds.intersect_ray(origin, dir, t_min, best_t);

                match (hit_left, hit_right) {
                    (Some(tl), Some(tr)) => {
                        // Push farther child first so nearer child is popped first.
                        if tl <= tr {
                            if stack_len + 2 <= STACK_CAPACITY {
                                stack[stack_len] = right_idx;
                                stack[stack_len + 1] = left_idx;
                                stack_len += 2;
                            }
                        } else if stack_len + 2 <= STACK_CAPACITY {
                            stack[stack_len] = left_idx;
                            stack[stack_len + 1] = right_idx;
                            stack_len += 2;
                        }
                    }
                    (Some(_), None) => {
                        if stack_len < STACK_CAPACITY {
                            stack[stack_len] = left_idx;
                            stack_len += 1;
                        }
                    }
                    (None, Some(_)) => {
                        if stack_len < STACK_CAPACITY {
                            stack[stack_len] = right_idx;
                            stack_len += 1;
                        }
                    }
                    (None, None) => {}
                }
            }
        }

        best
    }

    /// Fast occlusion query returning `true` as soon as any triangle intersects `origin + t * dir`
    /// within `[t_min, t_max]`.
    pub fn any_hit(&self, origin: DVec3, dir: DVec3, t_min: f64, t_max: f64) -> bool {
        if self.nodes.is_empty() || t_min > t_max {
            return false;
        }
        if self.nodes[0].bounds.intersect_ray(origin, dir, t_min, t_max).is_none() {
            return false;
        }

        let mut stack = [0usize; STACK_CAPACITY];
        let mut stack_len = 1usize;
        stack[0] = 0;

        while stack_len > 0 {
            stack_len -= 1;
            let node_idx = stack[stack_len];
            let node = self.nodes[node_idx];

            if node.count > 0 {
                let start = node.first_or_right as usize;
                let end = start + node.count as usize;
                for stored in &self.tris[start..end] {
                    if stored.tri.intersect_ray(origin, dir, t_min, t_max, stored.original_index).is_some() {
                        return true;
                    }
                }
            } else {
                let left_idx = node_idx + 1;
                let right_idx = node.first_or_right as usize;

                if self.nodes[left_idx].bounds.intersect_ray(origin, dir, t_min, t_max).is_some()
                    && stack_len < STACK_CAPACITY
                {
                    stack[stack_len] = left_idx;
                    stack_len += 1;
                }
                if self.nodes[right_idx].bounds.intersect_ray(origin, dir, t_min, t_max).is_some()
                    && stack_len < STACK_CAPACITY
                {
                    stack[stack_len] = right_idx;
                    stack_len += 1;
                }
            }
        }

        false
    }
}

fn build_recursive(
    prims: &mut [BuildPrim],
    source_tris: &[TriSurface],
    nodes: &mut Vec<BvhNode>,
    out_tris: &mut Vec<StoredTri>,
) -> usize {
    let node_idx = nodes.len();

    let mut bounds = Aabb::EMPTY;
    let mut centroid_bounds = Aabb::EMPTY;
    for p in prims.iter() {
        bounds = bounds.union(p.bounds);
        centroid_bounds.expand_point(p.centroid);
    }

    if prims.len() <= MAX_LEAF_TRIS {
        let first = out_tris.len() as u32;
        for p in prims.iter() {
            out_tris.push(StoredTri { tri: source_tris[p.original_index], original_index: p.original_index });
        }
        nodes.push(BvhNode { bounds, first_or_right: first, count: prims.len() as u32 });
        return node_idx;
    }

    // Try binned SAH across X, Y, Z axes.
    let parent_area = bounds.half_surface_area();
    let mut best_cost = f64::INFINITY;
    let mut best_axis = None;
    let mut best_split_pos = 0.0;

    if parent_area > 1e-18 {
        for axis in 0..3 {
            let cmin = axis_val(centroid_bounds.min, axis);
            let cmax = axis_val(centroid_bounds.max, axis);
            let extent = cmax - cmin;
            if extent <= 1e-12 {
                continue;
            }

            let mut bins = [SahBin::default(); SAH_BINS];
            let scale = (SAH_BINS as f64) / extent;
            for p in prims.iter() {
                let raw = ((axis_val(p.centroid, axis) - cmin) * scale) as isize;
                let b = raw.clamp(0, (SAH_BINS - 1) as isize) as usize;
                bins[b].count += 1;
                bins[b].bounds = bins[b].bounds.union(p.bounds);
            }

            let mut left_area = [0.0; SAH_BINS - 1];
            let mut left_count = [0usize; SAH_BINS - 1];
            let mut running_box = Aabb::EMPTY;
            let mut running_count = 0usize;
            for i in 0..(SAH_BINS - 1) {
                running_count += bins[i].count;
                running_box = running_box.union(bins[i].bounds);
                left_count[i] = running_count;
                left_area[i] = running_box.half_surface_area();
            }

            running_box = Aabb::EMPTY;
            running_count = 0;
            for i in (0..(SAH_BINS - 1)).rev() {
                running_count += bins[i + 1].count;
                running_box = running_box.union(bins[i + 1].bounds);
                if left_count[i] == 0 || running_count == 0 {
                    continue;
                }
                let cost =
                    (left_count[i] as f64) * left_area[i] + (running_count as f64) * running_box.half_surface_area();
                if cost < best_cost {
                    best_cost = cost;
                    best_axis = Some(axis);
                    best_split_pos = cmin + ((i + 1) as f64) * (extent / (SAH_BINS as f64));
                }
            }
        }
    }

    let mid = if let Some(axis) = best_axis {
        // Partition deterministically preserving order of left/right elements.
        let mut split_idx = 0usize;
        for i in 0..prims.len() {
            if axis_val(prims[i].centroid, axis) < best_split_pos {
                prims.swap(i, split_idx);
                split_idx += 1;
            }
        }
        if split_idx == 0 || split_idx == prims.len() {
            median_split(prims, centroid_bounds.longest_axis())
        } else {
            split_idx
        }
    } else {
        median_split(prims, centroid_bounds.longest_axis())
    };

    // Reserve internal node slot.
    nodes.push(BvhNode { bounds, first_or_right: 0, count: 0 });
    let (left_prims, right_prims) = prims.split_at_mut(mid);
    let _left_idx = build_recursive(left_prims, source_tris, nodes, out_tris);
    let right_idx = build_recursive(right_prims, source_tris, nodes, out_tris);
    nodes[node_idx].first_or_right = right_idx as u32;

    node_idx
}

fn median_split(prims: &mut [BuildPrim], axis: usize) -> usize {
    prims.sort_by(|a, b| {
        let va = axis_val(a.centroid, axis);
        let vb = axis_val(b.centroid, axis);
        va.total_cmp(&vb).then_with(|| a.original_index.cmp(&b.original_index))
    });
    prims.len() / 2
}

#[inline]
fn axis_val(v: DVec3, axis: usize) -> f64 {
    match axis {
        0 => v.x,
        1 => v.y,
        _ => v.z,
    }
}
