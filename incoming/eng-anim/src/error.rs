//! Error types and parameter validators for `eng-anim`.
//!
//! Validator conventions adapted from `eng-ik` in `origin/gemini/hold-eng-ik`
//! commit `84c5b29628f7efac1c30921011753b67bf3eba90` (without `thiserror`).

use glam::{DQuat, DVec3};
use std::error::Error;
use std::fmt;

/// Errors returned by `eng-anim` configuration parsing, validation, state load, and stepping.
#[derive(Debug, Clone, PartialEq)]
pub enum AnimError {
    NonFinite { field: &'static str, value: f64 },
    NonFiniteVec { field: &'static str },
    NonFiniteQuat { field: &'static str },
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },
    MustBePositive { field: &'static str, value: f64 },
    MustBeNonNegative { field: &'static str, value: f64 },
    DegenerateVector { field: &'static str },
    DegenerateQuat { field: &'static str },
    DegenerateChain { upper_len: f64, lower_len: f64 },
    InvalidStanceInterval { movement: &'static str, foot: &'static str, start: f64, end: f64, reason: &'static str },
    InvalidMovementConfig { movement: &'static str, reason: &'static str },
    MovementSetMismatch { reason: String },
    InvalidWeights { sum: f64 },
    UnsupportedStateVersion { expected: u32, found: u32 },
    RonParse(String),
    RonEncode(String),
    Io { path: String, reason: String },
}

impl fmt::Display for AnimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { field, value } => write!(f, "field `{field}` must be finite, got {value}"),
            Self::NonFiniteVec { field } => write!(f, "vector field `{field}` contains non-finite components"),
            Self::NonFiniteQuat { field } => write!(f, "quaternion field `{field}` contains non-finite components"),
            Self::OutOfRange { field, value, min, max } => {
                write!(f, "field `{field}` = {value} outside [{min}, {max}]")
            }
            Self::MustBePositive { field, value } => write!(f, "field `{field}` must be > 0, got {value}"),
            Self::MustBeNonNegative { field, value } => write!(f, "field `{field}` must be >= 0, got {value}"),
            Self::DegenerateVector { field } => write!(f, "vector field `{field}` is degenerate"),
            Self::DegenerateQuat { field } => write!(f, "quaternion field `{field}` is degenerate"),
            Self::DegenerateChain { upper_len, lower_len } => {
                write!(f, "degenerate 2-bone chain lengths: upper={upper_len}, lower={lower_len}")
            }
            Self::InvalidStanceInterval { movement, foot, start, end, reason } => {
                write!(f, "movement `{movement}` {foot} stance interval [{start}, {end}] invalid: {reason}")
            }
            Self::InvalidMovementConfig { movement, reason } => {
                write!(f, "movement `{movement}` invalid: {reason}")
            }
            Self::MovementSetMismatch { reason } => write!(f, "movement set invalid: {reason}"),
            Self::InvalidWeights { sum } => write!(f, "blend weights are invalid (sum={sum})"),
            Self::UnsupportedStateVersion { expected, found } => {
                write!(f, "unsupported saved state version {found} (expected {expected})")
            }
            Self::RonParse(msg) => write!(f, "RON parse error: {msg}"),
            Self::RonEncode(msg) => write!(f, "RON encode error: {msg}"),
            Self::Io { path, reason } => write!(f, "failed to read `{path}`: {reason}"),
        }
    }
}

impl Error for AnimError {}

pub(crate) fn check_finite(field: &'static str, value: f64) -> Result<(), AnimError> {
    if value.is_finite() { Ok(()) } else { Err(AnimError::NonFinite { field, value }) }
}

pub(crate) fn check_positive(field: &'static str, value: f64) -> Result<(), AnimError> {
    check_finite(field, value)?;
    if value > 0.0 { Ok(()) } else { Err(AnimError::MustBePositive { field, value }) }
}

pub(crate) fn check_non_negative(field: &'static str, value: f64) -> Result<(), AnimError> {
    check_finite(field, value)?;
    if value >= 0.0 { Ok(()) } else { Err(AnimError::MustBeNonNegative { field, value }) }
}

pub(crate) fn check_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<(), AnimError> {
    check_finite(field, value)?;
    if value >= min && value <= max { Ok(()) } else { Err(AnimError::OutOfRange { field, value, min, max }) }
}

pub(crate) fn check_vec3_finite(field: &'static str, v: DVec3) -> Result<(), AnimError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() { Ok(()) } else { Err(AnimError::NonFiniteVec { field }) }
}

pub(crate) fn check_vec3_nonzero(field: &'static str, v: DVec3) -> Result<(), AnimError> {
    check_vec3_finite(field, v)?;
    if v.length_squared() > 1e-24 { Ok(()) } else { Err(AnimError::DegenerateVector { field }) }
}

pub(crate) fn check_quat_valid(field: &'static str, q: DQuat) -> Result<(), AnimError> {
    if !(q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite()) {
        return Err(AnimError::NonFiniteQuat { field });
    }
    if q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w > 1e-24 {
        Ok(())
    } else {
        Err(AnimError::DegenerateQuat { field })
    }
}
