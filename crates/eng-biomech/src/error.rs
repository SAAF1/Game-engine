//! Error types and validation helpers for `eng-biomech`.

use crate::skeleton::BoneId;
use thiserror::Error;

/// Errors produced when parsing, validating, or configuring biomechanical models.
#[derive(Debug, Error)]
pub enum BiomechError {
    /// A numeric parameter was `NaN` or infinite.
    #[error("non-finite parameter `{field}`")]
    NonFinite { field: &'static str },

    /// A parameter fell outside its physically valid domain.
    #[error("invalid parameter `{field}`: {reason}")]
    InvalidParameter { field: &'static str, reason: String },

    /// Segment masses did not sum to the declared body mass within tolerance.
    #[error("segment mass sum {sum:.6} kg does not match total body mass {expected:.6} kg")]
    MassSumMismatch { sum: f64, expected: f64 },

    /// A required anatomical bone was missing from a serialized specification.
    #[error("missing required segment `{0:?}`")]
    MissingSegment(BoneId),

    /// A joint angle limit had `min > max` or exceeded full-circle bounds.
    #[error("invalid joint limit on {bone:?}.{axis}: min={min:.4} rad, max={max:.4} rad")]
    InvalidJointLimit { bone: BoneId, axis: &'static str, min: f64, max: f64 },

    /// Invalid parent/child bone hierarchy.
    #[error("invalid skeleton hierarchy: {0}")]
    InvalidHierarchy(String),

    /// RON deserialization error.
    #[error("RON parse error: {0}")]
    RonParse(#[from] ron::error::SpannedError),

    /// RON serialization error.
    #[error("RON serialize error: {0}")]
    RonSerialize(#[from] ron::Error),
}

pub(crate) fn check_finite(field: &'static str, value: f64) -> Result<(), BiomechError> {
    if value.is_finite() { Ok(()) } else { Err(BiomechError::NonFinite { field }) }
}

pub(crate) fn check_vec3_finite(field: &'static str, v: glam::DVec3) -> Result<(), BiomechError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() { Ok(()) } else { Err(BiomechError::NonFinite { field }) }
}

pub(crate) fn check_positive(field: &'static str, value: f64) -> Result<(), BiomechError> {
    check_finite(field, value)?;
    if value > 0.0 {
        Ok(())
    } else {
        Err(BiomechError::InvalidParameter { field, reason: format!("must be > 0, got {value}") })
    }
}

pub(crate) fn check_non_negative(field: &'static str, value: f64) -> Result<(), BiomechError> {
    check_finite(field, value)?;
    if value >= 0.0 {
        Ok(())
    } else {
        Err(BiomechError::InvalidParameter { field, reason: format!("must be >= 0, got {value}") })
    }
}

pub(crate) fn check_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<(), BiomechError> {
    check_finite(field, value)?;
    if value >= min && value <= max {
        Ok(())
    } else {
        Err(BiomechError::InvalidParameter { field, reason: format!("must be in [{min}, {max}], got {value}") })
    }
}
