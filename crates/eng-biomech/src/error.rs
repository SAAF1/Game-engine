//! Error types and validation helpers for `eng-biomech`.

use crate::skeleton::BoneId;
use thiserror::Error;

/// Errors produced when parsing, validating, or configuring biomechanical models.
#[derive(Debug, Error)]
pub enum BiomechError {
    #[error("non-finite parameter `{field}`")]
    NonFinite { field: &'static str },
    #[error("invalid parameter `{field}`: {reason}")]
    InvalidParameter { field: &'static str, reason: String },
    #[error("segment mass sum {sum:.6} kg does not match total body mass {expected:.6} kg")]
    MassSumMismatch { sum: f64, expected: f64 },
    #[error("missing required segment `{0:?}`")]
    MissingSegment(BoneId),
    #[error("invalid joint limit on {bone:?}.{axis}: min={min:.4} rad, max={max:.4} rad")]
    InvalidJointLimit { bone: BoneId, axis: &'static str, min: f64, max: f64 },
    #[error("invalid skeleton hierarchy: {0}")]
    InvalidHierarchy(String),
    #[error("RON parse error: {0}")]
    RonParse(#[from] ron::error::SpannedError),
    #[error("RON serialize error: {0}")]
    RonSerialize(#[from] ron::Error),
}

pub(crate) fn check_finite(field: &'static str, v: f64) -> Result<(), BiomechError> {
    v.is_finite().then_some(()).ok_or(BiomechError::NonFinite { field })
}
pub(crate) fn check_vec3_finite(field: &'static str, v: glam::DVec3) -> Result<(), BiomechError> {
    (v.x.is_finite() && v.y.is_finite() && v.z.is_finite()).then_some(()).ok_or(BiomechError::NonFinite { field })
}
pub(crate) fn check_positive(field: &'static str, v: f64) -> Result<(), BiomechError> {
    check_finite(field, v)?;
    (v > 0.0)
        .then_some(())
        .ok_or_else(|| BiomechError::InvalidParameter { field, reason: format!("must be > 0, got {v}") })
}
pub(crate) fn check_non_negative(field: &'static str, v: f64) -> Result<(), BiomechError> {
    check_finite(field, v)?;
    (v >= 0.0)
        .then_some(())
        .ok_or_else(|| BiomechError::InvalidParameter { field, reason: format!("must be >= 0, got {v}") })
}
pub(crate) fn check_range(field: &'static str, v: f64, min: f64, max: f64) -> Result<(), BiomechError> {
    check_finite(field, v)?;
    (v >= min && v <= max)
        .then_some(())
        .ok_or_else(|| BiomechError::InvalidParameter { field, reason: format!("must be in [{min}, {max}], got {v}") })
}
