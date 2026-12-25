//! Error types and parameter validation helpers for `eng-aero`.

use eng_core::{DVec3, Motion, Pose};

/// Errors produced when loading, validating, or solving aerodynamic and hydrodynamic models.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AeroError {
    #[error("invalid aerodynamic configuration: {0}")]
    InvalidConfig(String),
    #[error("RON parse error: {0}")]
    RonParse(String),
    #[error("solver failed to converge: {0}")]
    ConvergenceFailed(String),
}

pub(crate) fn check_range(ctx: &str, name: &str, value: f64, min: f64, max: f64) -> Result<(), AeroError> {
    if value >= min && value <= max {
        Ok(())
    } else {
        Err(AeroError::InvalidConfig(format!("{ctx}{name} must be in [{min}, {max}], got {value}")))
    }
}

pub(crate) fn check_positive(ctx: &str, name: &str, value: f64, max: f64) -> Result<(), AeroError> {
    if value > 0.0 && value <= max {
        Ok(())
    } else {
        Err(AeroError::InvalidConfig(format!("{ctx}{name} must be in (0, {max}], got {value}")))
    }
}

pub(crate) fn check_vec_finite(ctx: &str, name: &str, v: DVec3) -> Result<(), AeroError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
        Ok(())
    } else {
        Err(AeroError::InvalidConfig(format!("{ctx}{name} must have finite components, got {v:?}")))
    }
}

pub(crate) fn check_vec_nonzero(ctx: &str, name: &str, v: DVec3) -> Result<(), AeroError> {
    check_vec_finite(ctx, name, v)?;
    if v.length_squared() >= 1e-12 {
        Ok(())
    } else {
        Err(AeroError::InvalidConfig(format!("{ctx}{name} must be non-zero, got {v:?}")))
    }
}

pub(crate) fn check_pose_motion(pose: Pose, motion: Motion) -> Result<(), AeroError> {
    check_vec_finite("pose: ", "position", pose.position)?;
    let q = pose.rotation;
    if !(q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite())
        || libm::fabs(q.length_squared() - 1.0) > 1e-3
    {
        return Err(AeroError::InvalidConfig(format!("pose: rotation must be a finite unit quaternion, got {q:?}")));
    }
    check_vec_finite("motion: ", "linear", motion.linear)?;
    check_vec_finite("motion: ", "angular", motion.angular)
}
