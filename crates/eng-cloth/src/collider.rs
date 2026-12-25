use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Analytical collision primitive used to prevent cloth and rope penetration against
/// masts, spars, yards, character limbs, walls, decks, and ground surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Collider {
    /// Infinite half-space `{ x : (x - point) . normal >= 0 }`.
    Plane { point: DVec3, normal: DVec3, friction: f64 },
    /// Solid sphere.
    Sphere { center: DVec3, radius: f64, friction: f64 },
    /// Solid capsule (hemisphere-capped segment from `a` to `b`). Ideal for masts, spars, and limbs.
    Capsule { a: DVec3, b: DVec3, radius: f64, friction: f64 },
    /// Flat-ended solid cylinder from `a` to `b`.
    Cylinder { a: DVec3, b: DVec3, radius: f64, friction: f64 },
}

/// Result of querying a point against a [`Collider`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// Signed distance from the collider surface (negative means inside).
    pub signed_distance: f64,
    /// Outward unit surface normal at the closest surface point.
    pub normal: DVec3,
    /// Closest point on the collider's surface.
    pub surface_point: DVec3,
    /// Coulomb surface friction coefficient `[0, 1]`.
    pub friction: f64,
}

impl Collider {
    /// Computes signed distance and outward normal from a world point to this collider.
    pub fn query(&self, p: DVec3) -> Contact {
        match *self {
            Self::Plane { point, normal, friction } => {
                let n = normal.normalize_or(DVec3::Y);
                let signed_distance = (p - point).dot(n);
                Contact { signed_distance, normal: n, surface_point: p - n * signed_distance, friction }
            }
            Self::Sphere { center, radius, friction } => {
                let d = p - center;
                let dist = d.length();
                let n = if dist > 1e-12 { d / dist } else { DVec3::Y };
                Contact { signed_distance: dist - radius, normal: n, surface_point: center + n * radius, friction }
            }
            Self::Capsule { a, b, radius, friction } => {
                let ab = b - a;
                let len_sq = ab.length_squared();
                let t = if len_sq > 1e-18 { ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0) } else { 0.0 };
                let axis_pt = a + ab * t;
                let d = p - axis_pt;
                let dist = d.length();
                let n = if dist > 1e-12 { d / dist } else { fallback_perp(ab) };
                Contact { signed_distance: dist - radius, normal: n, surface_point: axis_pt + n * radius, friction }
            }
            Self::Cylinder { a, b, radius, friction } => {
                let ab = b - a;
                let len = ab.length();
                if len <= 1e-12 {
                    return Self::Sphere { center: a, radius, friction }.query(p);
                }
                let axis = ab / len;
                let rel = p - a;
                let h = rel.dot(axis);
                let radial = rel - axis * h;
                let r = radial.length();
                let r_dir = if r > 1e-12 { radial / r } else { fallback_perp(axis) };

                // Signed distance in axial (z) and radial (r) coordinates.
                let half_h = 0.5 * len;
                let z = h - half_h;
                let dz = libm::fabs(z) - half_h;
                let dr = r - radius;

                if dr <= 0.0 && dz <= 0.0 {
                    // Inside cylinder: push out along nearest face (side vs cap).
                    if dr > dz {
                        let surface_point = a + axis * h + r_dir * radius;
                        Contact { signed_distance: dr, normal: r_dir, surface_point, friction }
                    } else {
                        let sign = if z >= 0.0 { 1.0 } else { -1.0 };
                        let n = axis * sign;
                        let cap_h = if z >= 0.0 { len } else { 0.0 };
                        let surface_point = a + axis * cap_h + r_dir * r;
                        Contact { signed_distance: dz, normal: n, surface_point, friction }
                    }
                } else {
                    let clamped_h = h.clamp(0.0, len);
                    let clamped_r = r.min(radius);
                    let surface_point = a + axis * clamped_h + r_dir * clamped_r;
                    let delta = p - surface_point;
                    let dist = delta.length();
                    let n = if dist > 1e-12 { delta / dist } else { r_dir };
                    Contact { signed_distance: dist, normal: n, surface_point, friction }
                }
            }
        }
    }

    /// Projects a particle `pos` out of this collider (respecting `thickness_m`) and applies
    /// position-level Coulomb friction relative to `prev_pos`. Returns `true` if a contact occurred.
    pub fn project_particle(&self, pos: &mut DVec3, prev_pos: DVec3, thickness_m: f64) -> bool {
        let contact = self.query(*pos);
        let penetration = thickness_m - contact.signed_distance;
        if penetration <= 0.0 {
            return false;
        }
        *pos += contact.normal * penetration;

        // Tangential friction: clamp tangential displacement relative to penetration normal impulse.
        let disp = *pos - prev_pos;
        let tangential = disp - contact.normal * disp.dot(contact.normal);
        let tan_len = tangential.length();
        if tan_len > 1e-12 && contact.friction > 0.0 {
            let max_friction_corr = contact.friction * penetration;
            let scale = (max_friction_corr / tan_len).min(1.0);
            *pos -= tangential * scale;
        }
        true
    }
}

fn fallback_perp(axis: DVec3) -> DVec3 {
    let u = axis.normalize_or(DVec3::Y);
    let candidate = if libm::fabs(u.y) < 0.9 { DVec3::Y } else { DVec3::X };
    u.cross(candidate).normalize_or(DVec3::X)
}
