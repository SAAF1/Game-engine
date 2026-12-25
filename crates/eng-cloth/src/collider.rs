use crate::error::ClothError;
use crate::rope::DEFAULT_GRAVITY;
use crate::wind::WindField;
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Bit-exact Euclidean norm using `libm::sqrt`.
#[inline]
pub(crate) fn vec_len(v: DVec3) -> f64 {
    libm::sqrt(v.length_squared())
}

/// Bit-exact normalization using `libm::sqrt`, returning `fallback` for near-zero vectors.
#[inline]
pub(crate) fn norm_or(v: DVec3, fallback: DVec3) -> DVec3 {
    let l2 = v.length_squared();
    if l2 > 1e-24 { v * (1.0 / libm::sqrt(l2)) } else { fallback }
}

/// Shared distance constraint link used by cloth edges, rope segments, and rope bends.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Link {
    pub a: usize,
    pub b: usize,
    pub rest_length: f64,
    pub compliance: f64,
    pub breaking_load_n: Option<f64>,
    pub lambda: f64,
    pub tension_n: f64,
    pub broken: bool,
}

impl Link {
    pub fn new(a: usize, b: usize, rest_length: f64, compliance: f64, breaking_load_n: Option<f64>) -> Self {
        Self { a, b, rest_length, compliance, breaking_load_n, lambda: 0.0, tension_n: 0.0, broken: false }
    }

    #[inline]
    pub fn solve(&mut self, pos: &mut [DVec3], w: &[f64], inv_dt_sq: f64, only_compressive: bool) {
        let (w1, w2) = (w[self.a], w[self.b]);
        let (w_sum, diff) = (w1 + w2, pos[self.a] - pos[self.b]);
        let dist = vec_len(diff);
        if dist <= 1e-12 || (only_compressive && dist >= self.rest_length) {
            return;
        }
        let alpha_tilde = self.compliance * inv_dt_sq;
        if w_sum + alpha_tilde <= 1e-18 {
            return;
        }
        let d_lambda = (-(dist - self.rest_length) - alpha_tilde * self.lambda) / (w_sum + alpha_tilde);
        self.lambda += d_lambda;
        if w_sum > 0.0 {
            let corr = diff * (d_lambda / dist);
            pos[self.a] += corr * w1;
            pos[self.b] -= corr * w2;
        }
    }
}

/// Symmetric forward/backward Gauss-Seidel passes over active [`Link`] constraints.
pub(crate) fn solve_links(pos: &mut [DVec3], w: &[f64], links: &mut [Link], inv_dt_sq: f64, passes: usize) {
    links.iter_mut().for_each(|l| l.lambda = 0.0);
    let len = links.len();
    for pass in 0..passes {
        for idx in 0..len {
            let link = &mut links[if pass % 2 == 0 { idx } else { len - 1 - idx }];
            if !link.broken {
                link.solve(pos, w, inv_dt_sq, false);
            }
        }
    }
}

/// Updates link tensions from XPBD multipliers and invokes `on_break` for newly severed links.
pub(crate) fn update_link_tensions(
    links: &mut [Link],
    pos: &[DVec3],
    inv_dt_sq: f64,
    mut on_break: impl FnMut(usize, &Link, f64, DVec3),
) -> bool {
    let mut broke_any = false;
    for (idx, link) in links.iter_mut().enumerate() {
        if link.broken {
            link.tension_n = 0.0;
            continue;
        }
        link.tension_n = (-link.lambda * inv_dt_sq).max(0.0);
        if let Some(limit) = link.breaking_load_n
            && link.tension_n > limit
        {
            link.broken = true;
            broke_any = true;
            on_break(idx, link, link.tension_n, 0.5 * (pos[link.a] + pos[link.b]));
        }
    }
    broke_any
}

/// Shared particle kinematics, pin state, wetness, and collider projection for cloth and rope.
#[derive(Clone, Debug)]
pub(crate) struct ParticleState {
    pub positions: Vec<DVec3>,
    pub prev_positions: Vec<DVec3>,
    pub velocities: Vec<DVec3>,
    pub dry_masses: Vec<f64>,
    pub pinned: Vec<bool>,
    pub wetness: f64,
    pub gravity: DVec3,
    pub substeps: usize,
    pub last_aero_force_n: DVec3,
}

pub(crate) struct StepCtx {
    pub rho: f64,
    pub dt_sub: f64,
    pub inv_dt_sq: f64,
    pub mass_scale: f64,
    pub inv_masses: Vec<f64>,
    pub wind: Vec<DVec3>,
}

impl ParticleState {
    pub fn new(positions: Vec<DVec3>, dry_masses: Vec<f64>, substeps: usize) -> Self {
        let n = positions.len();
        Self {
            prev_positions: positions.clone(),
            positions,
            velocities: vec![DVec3::ZERO; n],
            dry_masses,
            pinned: vec![false; n],
            wetness: 0.0,
            gravity: DEFAULT_GRAVITY,
            substeps,
            last_aero_force_n: DVec3::ZERO,
        }
    }

    pub fn step_setup(
        &self,
        dt: f64,
        wind: &dyn WindField,
        max_abs: f64,
        elem_size: f64,
    ) -> Result<StepCtx, ClothError> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err(ClothError::InvalidStep("dt must be finite and > 0"));
        }
        let rho = wind.air_density();
        if !rho.is_finite() || rho < 0.0 {
            return Err(ClothError::InvalidStep("air density must be finite and >= 0"));
        }
        let dt_sub = dt / (self.substeps as f64);
        let mass_scale = 1.0 + self.wetness * max_abs;
        let inv_masses = (0..self.positions.len())
            .map(|i| if self.pinned[i] { 0.0 } else { 1.0 / (self.dry_masses[i] * mass_scale) })
            .collect();
        let wind = self.positions.iter().map(|&p| wind.wind_at(p, elem_size)).collect();
        Ok(StepCtx { rho, dt_sub, inv_dt_sq: 1.0 / (dt_sub * dt_sub), mass_scale, inv_masses, wind })
    }

    pub fn init_forces(&self, forces: &mut [DVec3], mass_scale: f64, ext: Option<&[DVec3]>) {
        for (i, force) in forces.iter_mut().enumerate() {
            *force = if self.pinned[i] {
                DVec3::ZERO
            } else {
                self.gravity * (self.dry_masses[i] * mass_scale) + ext.map_or(DVec3::ZERO, |e| e[i])
            };
        }
    }

    pub fn predict(&mut self, forces: &[DVec3], inv_masses: &[f64], dt_sub: f64) {
        for i in 0..self.positions.len() {
            self.prev_positions[i] = self.positions[i];
            if !self.pinned[i] {
                self.velocities[i] += forces[i] * (inv_masses[i] * dt_sub);
                self.positions[i] += self.velocities[i] * dt_sub;
            }
        }
    }

    pub fn finish_substep(&mut self, colliders: &[Collider], margin: f64, inv_dt_damp: f64) {
        for collider in colliders {
            for i in 0..self.positions.len() {
                if !self.pinned[i] {
                    collider.project_particle(&mut self.positions[i], self.prev_positions[i], margin);
                }
            }
        }
        for i in 0..self.positions.len() {
            self.velocities[i] =
                if self.pinned[i] { DVec3::ZERO } else { (self.positions[i] - self.prev_positions[i]) * inv_dt_damp };
        }
    }
}

/// Generates shared public particle-body accessors and mutators for `ClothBody` and `RopeBody`.
macro_rules! impl_particle_body {
    ($film_mm:expr, $margin:expr) => {
        pub fn set_gravity(&mut self, gravity: DVec3) {
            if gravity.is_finite() {
                self.state.gravity = gravity;
            }
        }
        pub fn set_substeps(&mut self, substeps: usize) -> Result<(), ClothError> {
            if substeps == 0 {
                return Err(ClothError::InvalidStep("substeps must be >= 1"));
            }
            self.state.substeps = substeps;
            Ok(())
        }
        pub fn set_pin(&mut self, index: usize, world_pos: DVec3) {
            if index < self.state.positions.len() && world_pos.is_finite() {
                self.state.pinned[index] = true;
                self.state.positions[index] = world_pos;
                self.state.prev_positions[index] = world_pos;
                self.state.velocities[index] = DVec3::ZERO;
            }
        }
        pub fn unpin(&mut self, index: usize) {
            if index < self.state.positions.len() {
                self.state.pinned[index] = false;
            }
        }
        pub fn set_wetness(&mut self, wetness: f64) {
            if wetness.is_finite() {
                self.state.wetness = wetness.clamp(0.0, 1.0);
            }
        }
        pub fn update_wetness(&mut self, rain_mm_h: f64, drying_mm_h: f64, spray_mm_h: f64, dt_s: f64) {
            if [rain_mm_h, drying_mm_h, spray_mm_h, dt_s].iter().all(|v| v.is_finite()) && dt_s > 0.0 {
                let net_mm = (rain_mm_h.max(0.0) + spray_mm_h.max(0.0) - drying_mm_h.max(0.0)) * (dt_s / 3600.0);
                self.state.wetness = (self.state.wetness + net_mm / $film_mm).clamp(0.0, 1.0);
            }
        }
        pub fn wetness(&self) -> f64 {
            self.state.wetness
        }
        pub fn positions(&self) -> &[DVec3] {
            &self.state.positions
        }
        pub fn velocities(&self) -> &[DVec3] {
            &self.state.velocities
        }
        pub fn total_mass_kg(&self) -> f64 {
            self.state.dry_masses.iter().sum::<f64>() * (1.0 + self.state.wetness * self.material.max_water_absorption)
        }
        pub fn last_aero_force_n(&self) -> DVec3 {
            self.state.last_aero_force_n
        }
        pub fn min_collider_clearance(&self, colliders: &[Collider]) -> f64 {
            let margin = $margin(&self.material);
            self.state
                .positions
                .iter()
                .enumerate()
                .filter(|&(i, _)| !self.state.pinned[i])
                .flat_map(|(_, &p)| colliders.iter().map(move |c| c.query(p).signed_distance - margin))
                .fold(f64::INFINITY, f64::min)
        }
    };
}
pub(crate) use impl_particle_body;

/// Analytical collision primitive preventing cloth/rope penetration against masts, spars, decks, and limbs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Collider {
    Plane { point: DVec3, normal: DVec3, friction: f64 },
    Sphere { center: DVec3, radius: f64, friction: f64 },
    Capsule { a: DVec3, b: DVec3, radius: f64, friction: f64 },
    Cylinder { a: DVec3, b: DVec3, radius: f64, friction: f64 },
}

/// Signed-distance query result on a [`Collider`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub signed_distance: f64,
    pub normal: DVec3,
    pub surface_point: DVec3,
    pub friction: f64,
}

impl Collider {
    /// Computes exact Euclidean signed distance and outward unit normal from `p`.
    pub fn query(&self, p: DVec3) -> Contact {
        match *self {
            Self::Plane { point, normal, friction } => {
                let n = norm_or(normal, DVec3::Y);
                let sd = (p - point).dot(n);
                Contact { signed_distance: sd, normal: n, surface_point: p - n * sd, friction }
            }
            Self::Sphere { center, radius, friction } => sphere_contact(p, center, radius, friction, DVec3::Y),
            Self::Capsule { a, b, radius, friction } => {
                let ab = b - a;
                let l2 = ab.length_squared();
                let t = if l2 > 1e-18 { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
                sphere_contact(p, a + ab * t, radius, friction, fallback_perp(ab))
            }
            Self::Cylinder { a, b, radius, friction } => {
                let len = vec_len(b - a);
                if len <= 1e-12 {
                    return sphere_contact(p, a, radius, friction, DVec3::Y);
                }
                let axis = (b - a) / len;
                let rel = p - a;
                let h = rel.dot(axis);
                let radial = rel - axis * h;
                let r = vec_len(radial);
                let r_dir = if r > 1e-12 { radial / r } else { fallback_perp(axis) };
                let (dr, z) = (r - radius, h - 0.5 * len);
                let dz = libm::fabs(z) - 0.5 * len;
                let (sd, normal, surface_point) = if dr <= 0.0 && dz <= 0.0 {
                    if dr > dz {
                        (dr, r_dir, a + axis * h + r_dir * radius)
                    } else if z >= 0.0 {
                        (dz, axis, a + axis * len + r_dir * r)
                    } else {
                        (dz, -axis, a + r_dir * r)
                    }
                } else {
                    let sp = a + axis * h.clamp(0.0, len) + r_dir * r.min(radius);
                    let dist = vec_len(p - sp);
                    (dist, if dist > 1e-12 { (p - sp) / dist } else { r_dir }, sp)
                };
                Contact { signed_distance: sd, normal, surface_point, friction }
            }
        }
    }

    /// Swept segment `[p0, p1]` first entry hit against the inflated (`radius + margin`) collider.
    fn swept_entry(&self, p0: DVec3, p1: DVec3, margin: f64) -> Option<(f64, DVec3)> {
        let d = p1 - p0;
        if d.length_squared() <= 1e-24 {
            return None;
        }
        match *self {
            Self::Plane { .. } => None,
            Self::Sphere { center, radius, .. } => swept_sphere(p0, d, center, radius + margin),
            Self::Capsule { a, b, radius, .. } => swept_cyl(p0, d, a, b, radius + margin, margin, false),
            Self::Cylinder { a, b, radius, .. } => swept_cyl(p0, d, a, b, radius + margin, margin, true),
        }
    }

    /// Projects `pos` out of this collider with swept anti-tunneling CCD and Coulomb friction.
    pub fn project_particle(&self, pos: &mut DVec3, prev_pos: DVec3, thickness_m: f64) -> bool {
        let prev_sd = self.query(prev_pos).signed_distance;
        let step_d = *pos - prev_pos;
        if prev_sd > thickness_m && (prev_sd - thickness_m) * (prev_sd - thickness_m) > step_d.length_squared() {
            return false;
        }
        let mut hit_any = false;
        let mu = match *self {
            Self::Plane { friction, .. }
            | Self::Sphere { friction, .. }
            | Self::Capsule { friction, .. }
            | Self::Cylinder { friction, .. } => friction,
        };
        if prev_sd >= thickness_m - 1e-5
            && let Some((t_hit, hit_n)) = self.swept_entry(prev_pos, *pos, thickness_m)
        {
            let post = self.query(*pos);
            let (deep, axis) = match *self {
                Self::Plane { .. } => (false, DVec3::ZERO),
                Self::Sphere { radius, .. } => {
                    ((thickness_m - post.signed_distance) > 0.25 * (radius + thickness_m), DVec3::ZERO)
                }
                Self::Capsule { a, b, radius, .. } | Self::Cylinder { a, b, radius, .. } => {
                    ((thickness_m - post.signed_distance) > 0.25 * (radius + thickness_m), norm_or(b - a, DVec3::ZERO))
                }
            };
            if post.signed_distance >= thickness_m || post.normal.dot(hit_n) <= 0.5 || deep {
                let hit_p = prev_pos + (*pos - prev_pos) * t_hit;
                let rem = *pos - hit_p;
                let axial = axis * rem.dot(axis);
                // Keep only zero-curvature axial slide so large normal impulse cannot slingshot off thin masts.
                let slide = axial - hit_n * axial.dot(hit_n);
                *pos = hit_p + damp_friction(slide, (-rem.dot(hit_n)).max(0.0), mu);
                hit_any = true;
            }
        }

        let contact = self.query(*pos);
        let pen = thickness_m - contact.signed_distance;
        if pen > 0.0 {
            *pos += contact.normal * pen;
            let disp = *pos - prev_pos;
            let tan = disp - contact.normal * disp.dot(contact.normal);
            *pos -= tan - damp_friction(tan, pen, mu);
            hit_any = true;
        }
        hit_any
    }
}

#[inline]
fn sphere_contact(p: DVec3, center: DVec3, radius: f64, friction: f64, fallback_n: DVec3) -> Contact {
    let d = p - center;
    let dist = vec_len(d);
    let n = if dist > 1e-12 { d / dist } else { fallback_n };
    Contact { signed_distance: dist - radius, normal: n, surface_point: center + n * radius, friction }
}

#[inline]
fn damp_friction(tan: DVec3, pen: f64, mu: f64) -> DVec3 {
    let len = vec_len(tan);
    if len > 1e-12 && mu > 0.0 { tan * (1.0 - (mu * pen / len).min(1.0)) } else { tan }
}

fn quad_entry(a: f64, b: f64, c: f64) -> Option<f64> {
    if b >= 0.0 || a <= 1e-24 {
        return None;
    }
    let disc = b * b - a * c.max(0.0);
    (disc >= 0.0).then(|| (-b - libm::sqrt(disc)) / a).filter(|t| (0.0..=1.0).contains(t))
}

fn swept_sphere(p0: DVec3, d: DVec3, center: DVec3, r: f64) -> Option<(f64, DVec3)> {
    let m = p0 - center;
    let t = quad_entry(d.length_squared(), m.dot(d), m.length_squared() - r * r)?;
    Some((t, norm_or(m + d * t, DVec3::Y)))
}

fn swept_cyl(p0: DVec3, d: DVec3, a: DVec3, b: DVec3, r: f64, margin: f64, flat_caps: bool) -> Option<(f64, DVec3)> {
    let len = vec_len(b - a);
    if len <= 1e-12 {
        return swept_sphere(p0, d, a, r);
    }
    let axis = (b - a) / len;
    let rel = p0 - a;
    let (h0, dh) = (rel.dot(axis), d.dot(axis));
    let (r0, rd) = (rel - axis * h0, d - axis * dh);
    let mut best = quad_entry(rd.length_squared(), r0.dot(rd), r0.length_squared() - r * r)
        .filter(|&t| (0.0..=len).contains(&(h0 + t * dh)))
        .map(|t| (t, norm_or(r0 + rd * t, fallback_perp(axis))));
    let mut pick = |cand: Option<(f64, DVec3)>| {
        if let Some(hit) = cand
            && best.is_none_or(|b0| hit.0 < b0.0)
        {
            best = Some(hit);
        }
    };
    if flat_caps {
        for (cap_h, sign) in [(-margin, -1.0), (len + margin, 1.0)] {
            let (s0, sd) = ((h0 - cap_h) * sign, dh * sign);
            if s0 >= -1e-5 && sd < -1e-18 {
                let t = (-s0.max(0.0)) / sd;
                let hp = p0 + d * t - a;
                if (0.0..=1.0).contains(&t) && (hp - axis * hp.dot(axis)).length_squared() <= r * r {
                    pick(Some((t, axis * sign)));
                }
            }
        }
    } else {
        pick(swept_sphere(p0, d, a, r));
        pick(swept_sphere(p0, d, b, r));
    }
    best
}

fn fallback_perp(axis: DVec3) -> DVec3 {
    let u = norm_or(axis, DVec3::Y);
    norm_or(u.cross(if libm::fabs(u.y) < 0.9 { DVec3::Y } else { DVec3::X }), DVec3::X)
}
