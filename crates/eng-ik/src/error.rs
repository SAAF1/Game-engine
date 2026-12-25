//! Error types and parameter validators for `eng-ik`.

use glam::{DQuat, DVec3};
use thiserror::Error;

/// Errors returned by `eng-ik` configuration parsing, validation, and solvers.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum IkError {
    #[error("field `{field}` must be finite, got {value}")]
    NonFinite { field: &'static str, value: f64 },
    #[error("vector field `{field}` contains non-finite components")]
    NonFiniteVec { field: &'static str },
    #[error("quaternion field `{field}` contains non-finite components")]
    NonFiniteQuat { field: &'static str },
    #[error("field `{field}` = {value} outside [{min}, {max}]")]
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },
    #[error("field `{field}` must be > 0, got {value}")]
    MustBePositive { field: &'static str, value: f64 },
    #[error("field `{field}` must be >= 0, got {value}")]
    MustBeNonNegative { field: &'static str, value: f64 },
    #[error("vector field `{field}` is degenerate")]
    DegenerateVector { field: &'static str },
    #[error("quaternion field `{field}` is degenerate")]
    DegenerateQuat { field: &'static str },
    #[error("degenerate 2-bone chain lengths: upper={upper_len}, lower={lower_len}")]
    DegenerateChain { upper_len: f64, lower_len: f64 },
    #[error("ladder requires at least 2 rungs, got {count}")]
    TooFewRungs { count: usize },
    #[error("pose clip or clip list cannot be empty")]
    EmptyPose,
    #[error("joint count mismatch: expected {expected}, got {got}")]
    JointCountMismatch { expected: usize, got: usize },
    #[error("blend weights are invalid (sum={sum})")]
    InvalidWeights { sum: f64 },
    #[error("RON parse error: {0}")]
    RonParse(String),
}

pub(crate) fn check_finite(field: &'static str, value: f64) -> Result<(), IkError> {
    if value.is_finite() { Ok(()) } else { Err(IkError::NonFinite { field, value }) }
}

pub(crate) fn check_positive(field: &'static str, value: f64) -> Result<(), IkError> {
    check_finite(field, value)?;
    if value > 0.0 { Ok(()) } else { Err(IkError::MustBePositive { field, value }) }
}

pub(crate) fn check_non_negative(field: &'static str, value: f64) -> Result<(), IkError> {
    check_finite(field, value)?;
    if value >= 0.0 { Ok(()) } else { Err(IkError::MustBeNonNegative { field, value }) }
}

pub(crate) fn check_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<(), IkError> {
    check_finite(field, value)?;
    if value >= min && value <= max { Ok(()) } else { Err(IkError::OutOfRange { field, value, min, max }) }
}

pub(crate) fn check_vec3_finite(field: &'static str, v: DVec3) -> Result<(), IkError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() { Ok(()) } else { Err(IkError::NonFiniteVec { field }) }
}

pub(crate) fn check_vec3_nonzero(field: &'static str, v: DVec3) -> Result<(), IkError> {
    check_vec3_finite(field, v)?;
    if v.length_squared() > 1e-24 { Ok(()) } else { Err(IkError::DegenerateVector { field }) }
}

pub(crate) fn check_quat_valid(field: &'static str, q: DQuat) -> Result<(), IkError> {
    if !(q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite()) {
        return Err(IkError::NonFiniteQuat { field });
    }
    if q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w > 1e-24 { Ok(()) } else { Err(IkError::DegenerateQuat { field }) }
}
