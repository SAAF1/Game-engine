//! Deterministic CPU Bounding Volume Hierarchy (BVH) with median-axis splitting and
//! Möller-Trumbore ray-triangle intersection (zero heap allocations during traversal).

use crate::error::{IrradianceError, validate_albedo, validate_vec3_finite};
use crate::math::{normalize_or, vec_len};
use glam::DVec3;
use serde::{Deserialize, Serialize};

const MAX_LEAF_TRIS: usize = 4;
const STACK_CAP: usize = 64;
const DET_EPSILON: f64 = 1e-24;
const BARY_EPSILON: f64 = 1e-11;

/// Axis-aligned bounding box in metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aabb {
    pub min: DVec3,
    pub max: DVec3,
}

impl Aabb {
    pub const EMPTY: Self = Self { min: DVec3::splat(f64::INFINITY), max: DVec3::splat(f64::NEG_INFINITY) };

    #[inline]
    pub fn union(self, other: Self) -> Self {
        Self { min: self.min.min(other.min), max: self.max.max(other.max) }
    }

    #[inline]
    pub fn expand_point(&mut self, p: DVec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }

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

    #[inline]
    pub fn intersect_ray(&self, origin: DVec3, dir: DVec3, t_min: f64, t_max: f64) -> Option<f64> {
        let (mut near, mut far) = (t_min, t_max);
        for axis in 0..3 {
            let (o, d, bmin, bmax) = (origin[axis], dir[axis], self.min[axis], self.max[axis]);
            if d.abs() < 1e-30 {
                if o < bmin || o > bmax {
                    return None;
                }
            } else {
                let inv = 1.0 / d;
                let (t0, t1) = ((bmin - o) * inv, (bmax - o) * inv);
                near = near.max(t0.min(t1));
                far = far.min(t0.max(t1));
                if near > far {
                    return None;
                }
            }
        }
        Some(near)
    }
}

/// Single diffuse triangle surface in the baking scene.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TriSurface {
    pub v0: DVec3,
    pub v1: DVec3,
    pub v2: DVec3,
    pub albedo: DVec3,
    pub double_sided: bool,
}

impl TriSurface {
    #[inline]
    pub const fn new(v0: DVec3, v1: DVec3, v2: DVec3, albedo: DVec3, double_sided: bool) -> Self {
        Self { v0, v1, v2, albedo, double_sided }
    }

    pub fn validate(&self, index: usize) -> Result<(), IrradianceError> {
        for (name, v) in [("triangle.v0", self.v0), ("triangle.v1", self.v1), ("triangle.v2", self.v2)] {
            validate_vec3_finite(name, v)?;
        }
        validate_albedo("triangle.albedo", self.albedo)?;
        if vec_len((self.v1 - self.v0).cross(self.v2 - self.v0)) <= 1e-12 {
            return Err(IrradianceError::InvalidTriangle { index, reason: "degenerate zero-area triangle" });
        }
        Ok(())
    }

    #[inline]
    pub fn bounds(&self) -> Aabb {
        Aabb { min: self.v0.min(self.v1).min(self.v2), max: self.v0.max(self.v1).max(self.v2) }
    }

    #[inline]
    pub fn centroid(&self) -> DVec3 {
        (self.v0 + self.v1 + self.v2) * (1.0 / 3.0)
    }

    #[inline]
    pub fn geometric_normal(&self) -> DVec3 {
        normalize_or((self.v1 - self.v0).cross(self.v2 - self.v0), DVec3::Y)
    }

    #[inline]
    pub(crate) fn intersect_ray(
        &self,
        origin: DVec3,
        dir: DVec3,
        t_min: f64,
        t_max: f64,
        index: usize,
    ) -> Option<RayHit> {
        let (e1, e2) = (self.v1 - self.v0, self.v2 - self.v0);
        let pvec = dir.cross(e2);
        let det = e1.dot(pvec);
        if (self.double_sided && det.abs() <= DET_EPSILON) || (!self.double_sided && det <= DET_EPSILON) {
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
        if !(t_min..=t_max).contains(&t) {
            return None;
        }
        let n = self.geometric_normal();
        let normal = if self.double_sided && det < 0.0 { -n } else { n };
        Some(RayHit { t, position: origin + dir * t, normal, albedo: self.albedo, triangle_index: index })
    }
}

/// Collection of diffuse triangles forming static occlusion and bounce geometry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneMesh {
    pub triangles: Vec<TriSurface>,
}

impl SceneMesh {
    pub fn new() -> Self {
        Self { triangles: Vec::new() }
    }

    pub fn from_ron(ron_str: &str) -> Result<Self, IrradianceError> {
        let mesh: Self = ron::from_str(ron_str)?;
        mesh.validate()?;
        Ok(mesh)
    }

    pub fn to_ron(&self) -> Result<String, IrradianceError> {
        Ok(ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)
    }

    pub fn validate(&self) -> Result<(), IrradianceError> {
        if self.triangles.is_empty() {
            return Err(IrradianceError::EmptyMesh);
        }
        self.triangles.iter().enumerate().try_for_each(|(i, t)| t.validate(i))
    }

    pub fn push_triangle(&mut self, tri: TriSurface) {
        self.triangles.push(tri);
    }

    pub fn push_quad(&mut self, v0: DVec3, v1: DVec3, v2: DVec3, v3: DVec3, albedo: DVec3, double_sided: bool) {
        self.triangles.push(TriSurface::new(v0, v1, v2, albedo, double_sided));
        self.triangles.push(TriSurface::new(v0, v2, v3, albedo, double_sided));
    }

    pub fn push_box(&mut self, min: DVec3, max: DVec3, albedo: DVec3, double_sided: bool) {
        let c = [
            DVec3::new(min.x, min.y, min.z),
            DVec3::new(max.x, min.y, min.z),
            DVec3::new(min.x, max.y, min.z),
            DVec3::new(max.x, max.y, min.z),
            DVec3::new(min.x, min.y, max.z),
            DVec3::new(max.x, min.y, max.z),
            DVec3::new(min.x, max.y, max.z),
            DVec3::new(max.x, max.y, max.z),
        ];
        for [a, b, d, e] in [[6, 7, 3, 2], [0, 1, 5, 4], [5, 1, 3, 7], [0, 4, 6, 2], [4, 5, 7, 6], [1, 0, 2, 3]] {
            self.push_quad(c[a], c[b], c[d], c[e], albedo, double_sided);
        }
    }

    /// Reference O(N) brute-force ray intersection for testing and verification.
    pub fn intersect_brute_force(&self, origin: DVec3, dir: DVec3, t_min: f64, t_max: f64) -> Option<RayHit> {
        let (mut best, mut best_t) = (None::<RayHit>, t_max);
        for (idx, tri) in self.triangles.iter().enumerate() {
            if let Some(hit) = tri.intersect_ray(origin, dir, t_min, best_t, idx)
                && is_closer(&hit, &best)
            {
                best_t = hit.t;
                best = Some(hit);
            }
        }
        best
    }
}

/// Closest ray-triangle intersection result returned by [`Bvh::intersect`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub t: f64,
    pub position: DVec3,
    pub normal: DVec3,
    pub albedo: DVec3,
    pub triangle_index: usize,
}

#[inline]
fn is_closer(hit: &RayHit, prev: &Option<RayHit>) -> bool {
    prev.is_none_or(|p| hit.t < p.t || (hit.t == p.t && hit.triangle_index < p.triangle_index))
}

#[derive(Clone, Copy, Debug)]
struct BvhNode {
    bounds: Aabb,
    first_or_right: u32,
    count: u32,
}

#[derive(Clone, Copy, Debug)]
struct StoredTri {
    tri: TriSurface,
    original_index: usize,
}

/// Deterministic CPU Bounding Volume Hierarchy built over a [`SceneMesh`].
#[derive(Clone, Debug)]
pub struct Bvh {
    nodes: Vec<BvhNode>,
    tris: Vec<StoredTri>,
}

impl Bvh {
    pub fn build(mesh: &SceneMesh) -> Result<Self, IrradianceError> {
        mesh.validate()?;
        let mut prims: Vec<(usize, Aabb, DVec3)> =
            mesh.triangles.iter().enumerate().map(|(i, t)| (i, t.bounds(), t.centroid())).collect();
        let (mut nodes, mut tris) = (Vec::with_capacity(prims.len() * 2), Vec::with_capacity(prims.len()));
        build_recursive(&mut prims, &mesh.triangles, &mut nodes, &mut tris);
        Ok(Self { nodes, tris })
    }

    #[inline]
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    #[inline]
    pub fn triangle_count(&self) -> usize {
        self.tris.len()
    }

    pub fn intersect(&self, origin: DVec3, dir: DVec3, t_min: f64, t_max: f64) -> Option<RayHit> {
        if self.nodes.is_empty() || t_min > t_max {
            return None;
        }
        self.nodes[0].bounds.intersect_ray(origin, dir, t_min, t_max)?;
        let (mut stack, mut sp, mut best, mut best_t) = ([0usize; STACK_CAP], 1usize, None::<RayHit>, t_max);
        while sp > 0 {
            sp -= 1;
            let idx = stack[sp];
            let node = self.nodes[idx];
            if node.count > 0 {
                let s0 = node.first_or_right as usize;
                for s in &self.tris[s0..s0 + node.count as usize] {
                    if let Some(hit) = s.tri.intersect_ray(origin, dir, t_min, best_t, s.original_index)
                        && is_closer(&hit, &best)
                    {
                        best_t = hit.t;
                        best = Some(hit);
                    }
                }
            } else {
                let (l, r) = (idx + 1, node.first_or_right as usize);
                match (
                    self.nodes[l].bounds.intersect_ray(origin, dir, t_min, best_t),
                    self.nodes[r].bounds.intersect_ray(origin, dir, t_min, best_t),
                ) {
                    (Some(tl), Some(tr)) if sp + 2 <= STACK_CAP => {
                        (stack[sp], stack[sp + 1]) = if tl <= tr { (r, l) } else { (l, r) };
                        sp += 2;
                    }
                    (Some(_), None) if sp < STACK_CAP => {
                        stack[sp] = l;
                        sp += 1;
                    }
                    (None, Some(_)) if sp < STACK_CAP => {
                        stack[sp] = r;
                        sp += 1;
                    }
                    _ => {}
                }
            }
        }
        best
    }

    pub fn any_hit(&self, origin: DVec3, dir: DVec3, t_min: f64, t_max: f64) -> bool {
        if self.nodes.is_empty()
            || t_min > t_max
            || self.nodes[0].bounds.intersect_ray(origin, dir, t_min, t_max).is_none()
        {
            return false;
        }
        let (mut stack, mut sp) = ([0usize; STACK_CAP], 1usize);
        while sp > 0 {
            sp -= 1;
            let idx = stack[sp];
            let node = self.nodes[idx];
            if node.count > 0 {
                let s0 = node.first_or_right as usize;
                if self.tris[s0..s0 + node.count as usize]
                    .iter()
                    .any(|s| s.tri.intersect_ray(origin, dir, t_min, t_max, s.original_index).is_some())
                {
                    return true;
                }
            } else {
                for c in [idx + 1, node.first_or_right as usize] {
                    if self.nodes[c].bounds.intersect_ray(origin, dir, t_min, t_max).is_some() && sp < STACK_CAP {
                        stack[sp] = c;
                        sp += 1;
                    }
                }
            }
        }
        false
    }
}

fn build_recursive(
    prims: &mut [(usize, Aabb, DVec3)],
    src: &[TriSurface],
    nodes: &mut Vec<BvhNode>,
    out: &mut Vec<StoredTri>,
) -> usize {
    let node_idx = nodes.len();
    let (mut bounds, mut cbounds) = (Aabb::EMPTY, Aabb::EMPTY);
    for &(_, b, c) in prims.iter() {
        bounds = bounds.union(b);
        cbounds.expand_point(c);
    }
    if prims.len() <= MAX_LEAF_TRIS {
        let first = out.len() as u32;
        for &(orig, _, _) in prims.iter() {
            out.push(StoredTri { tri: src[orig], original_index: orig });
        }
        nodes.push(BvhNode { bounds, first_or_right: first, count: prims.len() as u32 });
        return node_idx;
    }
    let axis = cbounds.longest_axis();
    prims.sort_by(|a, b| a.2[axis].total_cmp(&b.2[axis]).then(a.0.cmp(&b.0)));
    let mid = prims.len() / 2;
    nodes.push(BvhNode { bounds, first_or_right: 0, count: 0 });
    let (left, right) = prims.split_at_mut(mid);
    build_recursive(left, src, nodes, out);
    nodes[node_idx].first_or_right = build_recursive(right, src, nodes, out) as u32;
    node_idx
}
