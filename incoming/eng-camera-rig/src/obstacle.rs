//! Pluggable obstacle whisker / boom-arm collision clamping with instant pull-in and smooth spring recovery.

use serde::{Deserialize, Serialize};

use crate::error::CameraError;
use crate::math::Vec3;
use crate::spring::{ScalarSpring, SpringParams};

/// Closest collision along a sphere-cast segment from camera pivot (`0.0`) to desired camera (`1.0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObstacleHit {
    /// Hit fraction along `[0.0, 1.0]`.
    pub fraction: f64,
    /// World-space surface normal at the contact point.
    pub normal: Vec3,
}

/// Pluggable obstacle query callback decoupling `eng-camera-rig` from any physics engine.
pub trait CameraObstacleQuery {
    /// Sweeps a probe sphere of radius `probe_radius` (metres) from `pivot` toward `desired`.
    /// Returns the closest hit in `[0.0, 1.0]`, or `None` if unobstructed.
    fn sphere_cast(&self, pivot: Vec3, desired: Vec3, probe_radius: f64) -> Option<ObstacleHit>;
}

/// Zero-cost obstacle query that reports no obstacles.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoObstacles;

impl CameraObstacleQuery for NoObstacles {
    #[inline]
    fn sphere_cast(&self, _pivot: Vec3, _desired: Vec3, _probe_radius: f64) -> Option<ObstacleHit> {
        None
    }
}

/// Configuration for boom-arm obstacle clamping and smooth recovery.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoomArmConfig {
    /// Minimum allowed distance from pivot to camera, metres.
    pub min_distance: f64,
    /// Maximum allowed distance from pivot to camera, metres.
    pub max_distance: f64,
    /// Sphere-cast probe radius in metres (e.g. `0.15 m`).
    pub probe_radius: f64,
    /// Extra standoff pulled inward from an obstacle hit point, metres.
    pub wall_padding: f64,
    /// Lateral/vertical whisker spread at the camera end in metres (`0.0` disables extra whiskers).
    pub whisker_spread: f64,
    /// Analytical spring governing smooth extension back out once an obstacle clears.
    pub recovery_spring: SpringParams,
}

impl Default for BoomArmConfig {
    fn default() -> Self {
        Self {
            min_distance: 0.35,
            max_distance: 15.0,
            probe_radius: 0.15,
            wall_padding: 0.10,
            whisker_spread: 0.25,
            recovery_spring: SpringParams::critically_damped(8.0),
        }
    }
}

impl BoomArmConfig {
    pub fn validate(&self, field: &str) -> Result<(), CameraError> {
        for (name, val) in [
            ("min_distance", self.min_distance),
            ("max_distance", self.max_distance),
            ("probe_radius", self.probe_radius),
            ("wall_padding", self.wall_padding),
            ("whisker_spread", self.whisker_spread),
        ] {
            if !val.is_finite() {
                return Err(CameraError::non_finite(format!("{field}.{name}")));
            }
        }
        if self.min_distance < 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.min_distance"), "must be >= 0"));
        }
        if self.max_distance < self.min_distance {
            return Err(CameraError::out_of_range(
                format!("{field}.max_distance"),
                "must be >= min_distance",
            ));
        }
        if self.probe_radius < 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.probe_radius"), "must be >= 0"));
        }
        if self.wall_padding < 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.wall_padding"), "must be >= 0"));
        }
        if self.whisker_spread < 0.0 {
            return Err(CameraError::out_of_range(format!("{field}.whisker_spread"), "must be >= 0"));
        }
        self.recovery_spring.validate(&format!("{field}.recovery_spring"))?;
        Ok(())
    }
}

/// Stateful boom-arm length with instant pull-in and smooth spring extension.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoomArmState {
    pub spring: ScalarSpring,
    pub obstructed: bool,
}

impl BoomArmState {
    pub const fn new(initial_distance: f64) -> Self {
        Self { spring: ScalarSpring::new(initial_distance), obstructed: false }
    }

    pub fn snap(&mut self, distance: f64) {
        self.spring.snap(distance);
        self.obstructed = false;
    }

    /// Evaluates center + whisker obstacle casts from `pivot` toward `desired_pos`.
    /// Pulls inward immediately on hit; extends back out smoothly using `cfg.recovery_spring`.
    pub fn resolve(
        &mut self,
        pivot: Vec3,
        desired_pos: Vec3,
        right: Vec3,
        up: Vec3,
        cfg: &BoomArmConfig,
        obstacles: &dyn CameraObstacleQuery,
        dt: f64,
    ) -> Vec3 {
        let delta = desired_pos - pivot;
        let desired_dist = delta.length().clamp(cfg.min_distance, cfg.max_distance);
        let Some(dir) = delta.try_normalize() else {
            self.obstructed = false;
            return desired_pos;
        };

        let clamped_desired = pivot + dir * desired_dist;
        let mut closest_frac = 1.0_f64;
        let mut hit_any = false;

        let mut test_cast = |end: Vec3| {
            if let Some(hit) = obstacles.sphere_cast(pivot, end, cfg.probe_radius)
                && hit.fraction.is_finite()
                && hit.fraction >= 0.0
                && hit.fraction <= 1.0
                && hit.fraction < closest_frac
            {
                closest_frac = hit.fraction;
                hit_any = true;
            }
        };

        // Primary center ray
        test_cast(clamped_desired);

        // Optional side + top whiskers to prevent mast/corner clipping
        if cfg.whisker_spread > 0.0 {
            let spread = cfg.whisker_spread.min(desired_dist * 0.35);
            test_cast(clamped_desired + right * spread);
            test_cast(clamped_desired - right * spread);
            test_cast(clamped_desired + up * (spread * 0.5));
        }

        let allowed_dist = if hit_any {
            (desired_dist * closest_frac - cfg.wall_padding).clamp(cfg.min_distance, desired_dist)
        } else {
            desired_dist
        };

        self.obstructed = hit_any && allowed_dist < desired_dist - 1e-6;

        let current_dist = if allowed_dist < self.spring.value {
            // Instant inward clamp: never penetrate a wall or mast.
            self.spring.snap(allowed_dist);
            allowed_dist
        } else {
            // Smooth analytical recovery outward.
            self.spring.step(allowed_dist, cfg.recovery_spring, dt).clamp(cfg.min_distance, allowed_dist)
        };

        pivot + dir * current_dist
    }
}
