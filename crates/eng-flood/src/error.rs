//! Error types and finite/range validation helpers for `eng-flood`.

use eng_core::{DVec3, Pose};
use thiserror::Error;

/// Errors returned when validating configs, mutating hull state, or stepping the flood solver.
#[derive(Debug, Error)]
pub enum FloodError {
    #[error("RON parse error: {0}")]
    Ron(#[from] ron::error::SpannedError),
    #[error("RON serialize error: {0}")]
    RonSerialize(#[from] ron::Error),
    #[error("non-finite value for `{field}`: {value}")]
    NonFinite { field: String, value: f64 },
    #[error("value out of range for `{field}`: got {value}, expected {expected}")]
    OutOfRange { field: String, value: f64, expected: &'static str },
    #[error("invalid geometry for `{field}`: {reason}")]
    InvalidGeometry { field: String, reason: String },
    #[error("invalid compartment index {index} (compartment count: {count})")]
    InvalidCompartment { index: usize, count: usize },
    #[error("bulkhead opening `{name}` connects compartment {index} to itself")]
    SelfConnection { name: String, index: usize },
    #[error("unknown breach id {0}")]
    UnknownBreach(u64),
    #[error("unknown opening index {index} (opening count: {count})")]
    InvalidOpening { index: usize, count: usize },
    #[error("unknown pump index {index} (pump count: {count})")]
    InvalidPump { index: usize, count: usize },
    #[error("volume slice length {got} does not match compartment count {expected}")]
    VolumeCountMismatch { got: usize, expected: usize },
}

pub(crate) fn check_finite(field: impl Into<String>, value: f64) -> Result<(), FloodError> {
    if value.is_finite() { Ok(()) } else { Err(FloodError::NonFinite { field: field.into(), value }) }
}

pub(crate) fn check_vec3_finite(field: &str, v: DVec3) -> Result<(), FloodError> {
    check_finite(format!("{field}.x"), v.x)?;
    check_finite(format!("{field}.y"), v.y)?;
    check_finite(format!("{field}.z"), v.z)
}

pub(crate) fn check_pose(pose: Pose) -> Result<(), FloodError> {
    check_vec3_finite("pose.position", pose.position)?;
    let q = pose.rotation;
    for (axis, v) in [("x", q.x), ("y", q.y), ("z", q.z), ("w", q.w)] {
        check_finite(format!("pose.rotation.{axis}"), v)?;
    }
    let len_sq = q.length_squared();
    if libm::fabs(len_sq - 1.0) > 1e-3 {
        return Err(FloodError::OutOfRange {
            field: "pose.rotation.length_squared".into(),
            value: len_sq,
            expected: "unit quaternion (~1.0)",
        });
    }
    Ok(())
}

pub(crate) fn check_positive(field: impl Into<String>, value: f64) -> Result<(), FloodError> {
    let field = field.into();
    check_finite(&field, value)?;
    if value > 0.0 { Ok(()) } else { Err(FloodError::OutOfRange { field, value, expected: "> 0" }) }
}

pub(crate) fn check_non_negative(field: impl Into<String>, value: f64) -> Result<(), FloodError> {
    let field = field.into();
    check_finite(&field, value)?;
    if value >= 0.0 { Ok(()) } else { Err(FloodError::OutOfRange { field, value, expected: ">= 0" }) }
}

pub(crate) fn check_unit_open_closed(field: impl Into<String>, value: f64) -> Result<(), FloodError> {
    let field = field.into();
    check_finite(&field, value)?;
    if value > 0.0 && value <= 1.0 {
        Ok(())
    } else {
        Err(FloodError::OutOfRange { field, value, expected: "in (0, 1]" })
    }
}

pub(crate) fn check_unit_closed(field: impl Into<String>, value: f64) -> Result<(), FloodError> {
    let field = field.into();
    check_finite(&field, value)?;
    if (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(FloodError::OutOfRange { field, value, expected: "in [0, 1]" })
    }
}
