//! Error types and finite/range validators for `eng-optics`.

use glam::DVec3;
use thiserror::Error;

/// Errors returned by configuration parsing, validation, and physics solvers.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum OpticsError {
    /// A numeric parameter was NaN or infinite.
    #[error("non-finite value for {field}: {value}")]
    NonFinite { field: &'static str, value: f64 },

    /// A numeric parameter was outside its physically valid closed interval.
    #[error("out-of-range value for {field}: {value} (expected [{min}, {max}])")]
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },

    /// A numeric parameter was required to be strictly positive.
    #[error("value for {field} must be strictly positive, got {value}")]
    NotPositive { field: &'static str, value: f64 },

    /// A configuration invariant across multiple fields was violated.
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),

    /// A RON document could not be parsed.
    #[error("RON parse error: {0}")]
    ParseRon(String),
}

/// Validates that `value` is neither NaN nor infinite.
pub(crate) fn check_finite(field: &'static str, value: f64) -> Result<(), OpticsError> {
    if value.is_finite() { Ok(()) } else { Err(OpticsError::NonFinite { field, value }) }
}

/// Validates that `value` is finite and lies within `[min, max]`.
pub(crate) fn check_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<(), OpticsError> {
    check_finite(field, value)?;
    if value >= min && value <= max { Ok(()) } else { Err(OpticsError::OutOfRange { field, value, min, max }) }
}

/// Validates that `value` is finite and strictly greater than zero.
pub(crate) fn check_positive(field: &'static str, value: f64) -> Result<(), OpticsError> {
    check_finite(field, value)?;
    if value > 0.0 { Ok(()) } else { Err(OpticsError::NotPositive { field, value }) }
}

/// Validates that all three components of `v` are finite.
pub(crate) fn check_vec3_finite(field: &'static str, v: DVec3) -> Result<(), OpticsError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
        Ok(())
    } else {
        let bad = if !v.x.is_finite() {
            v.x
        } else if !v.y.is_finite() {
            v.y
        } else {
            v.z
        };
        Err(OpticsError::NonFinite { field, value: bad })
    }
}

/// Validates that all three RGB components lie in `[0.0, 1.0]`.
pub(crate) fn check_rgb_unit(field: &'static str, rgb: DVec3) -> Result<(), OpticsError> {
    check_range(field, rgb.x, 0.0, 1.0)?;
    check_range(field, rgb.y, 0.0, 1.0)?;
    check_range(field, rgb.z, 0.0, 1.0)?;
    Ok(())
}
