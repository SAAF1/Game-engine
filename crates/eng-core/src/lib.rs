//! Shared math types, units and constants. No logic lives here.

pub use glam::{DMat3, DQuat, DVec2, DVec3, Vec3, Vec4};
use serde::{Deserialize, Serialize};

/// Fixed simulation step, seconds.
pub const DT: f64 = 1.0 / 60.0;
pub const GRAVITY: f64 = 9.81;
pub const WATER_DENSITY: f64 = 1025.0;

/// World-space position and rotation. Metres, +Y up, right-handed, forward is -Z.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub position: DVec3,
    pub rotation: DQuat,
}

/// World-space velocities: m/s, rad/s. `linear` is measured at the centre of mass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Motion {
    pub linear: DVec3,
    pub angular: DVec3,
}

/// A force in newtons applied at a world-space point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForceAt {
    pub force: DVec3,
    pub point: DVec3,
}

impl Pose {
    pub const IDENTITY: Self = Self { position: DVec3::ZERO, rotation: DQuat::IDENTITY };

    /// Moves a point from this pose's own space into world space.
    #[inline]
    pub fn point_to_world(&self, local: DVec3) -> DVec3 {
        self.position + self.rotation * local
    }

    /// Moves a world-space point into this pose's own space.
    #[inline]
    pub fn point_to_local(&self, world: DVec3) -> DVec3 {
        self.rotation.inverse() * (world - self.position)
    }
}

impl Default for Pose {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Motion {
    /// Velocity of the point at `world`, for a body whose centre of mass is at `center`.
    #[inline]
    pub fn at(&self, world: DVec3, center: DVec3) -> DVec3 {
        self.linear + self.angular.cross(world - center)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pose_round_trip() {
        let pose = Pose { position: DVec3::new(1e5, 2.0, -3.0), rotation: DQuat::from_rotation_y(0.7) };
        let p = DVec3::new(4.0, 5.0, 6.0);
        assert!((pose.point_to_local(pose.point_to_world(p)) - p).length() < 1e-9);
    }

    #[test]
    fn spinning_body_moves_its_rim() {
        let m = Motion { linear: DVec3::X, angular: DVec3::Y };
        assert_eq!(m.at(DVec3::X, DVec3::ZERO), DVec3::new(1.0, 0.0, -1.0));
    }
}
