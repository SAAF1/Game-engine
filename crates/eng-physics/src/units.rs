//! The only place that knows how Jolt's units and types differ from ours.

use crate::*;

/// Kilograms per Jolt mass unit. `oxijolt` refuses more than 1,000,000 units, and a ship of the
/// line weighs 3,500,000 kg. Lengths and times are not scaled, so forces, impulses and character
/// strength scale the same way as mass, and velocities and accelerations not at all.
pub const KG_PER_UNIT: f64 = 10.0;

pub fn mass_in(kg: f64) -> f32 {
    (kg / KG_PER_UNIT) as f32
}

/// For newtons and newton-seconds.
pub fn force_in(v: DVec3) -> oxijolt::Vec3 {
    vec_in(v / KG_PER_UNIT)
}

pub fn mass_out(units: f32) -> f64 {
    f64::from(units) * KG_PER_UNIT
}

pub fn vec_in(v: DVec3) -> oxijolt::Vec3 {
    v.as_vec3().into()
}

pub fn vec_out(v: oxijolt::Vec3) -> DVec3 {
    Vec3::from(v).as_dvec3()
}

pub fn point_in(p: DVec3) -> oxijolt::RVec3 {
    p.into()
}

pub fn point_out(p: oxijolt::RVec3) -> DVec3 {
    p.into()
}

/// Accepts rotations that are slightly off unit length, as text files and long products are.
pub fn rotation_in(q: DQuat) -> Result<oxijolt::Quat, PhysicsError> {
    if !q.is_finite() || (q.length() - 1.0).abs() > 1e-3 {
        return Err(PhysicsError::Invalid(format!("rotation {q} is not a unit quaternion")));
    }
    let q = q.normalize();
    Ok(oxijolt::Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32))
}

pub fn rotation_out(q: oxijolt::Quat) -> DQuat {
    DQuat::from_xyzw(q.x.into(), q.y.into(), q.z.into(), q.w.into()).normalize()
}

pub fn pose(body: &oxijolt::BodyRef<'_>) -> Pose {
    Pose { position: point_out(body.position()), rotation: rotation_out(body.rotation()) }
}

pub fn motion(body: &oxijolt::BodyRef<'_>) -> Motion {
    Motion { linear: vec_out(body.linear_velocity()), angular: vec_out(body.angular_velocity()) }
}

pub fn invalid(error: impl std::fmt::Display) -> PhysicsError {
    PhysicsError::Invalid(error.to_string())
}
