//! Error types and finite/range validators for `eng-optics`.

use glam::DVec3;
use serde::de::DeserializeOwned;
use thiserror::Error;

/// Errors returned by configuration parsing, validation, and physics solvers.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum OpticsError {
    #[error("non-finite value for {field}: {value}")]
    NonFinite { field: &'static str, value: f64 },
    #[error("out-of-range value for {field}: {value} (expected [{min}, {max}])")]
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },
    #[error("value for {field} must be strictly positive, got {value}")]
    NotPositive { field: &'static str, value: f64 },
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
    #[error("RON parse error: {0}")]
    ParseRon(String),
}

pub(crate) fn parse_ron<T: DeserializeOwned>(text: &str) -> Result<T, OpticsError> {
    ron::from_str(text).map_err(|e| OpticsError::ParseRon(e.to_string()))
}

pub(crate) fn check_finite(field: &'static str, value: f64) -> Result<(), OpticsError> {
    if value.is_finite() { Ok(()) } else { Err(OpticsError::NonFinite { field, value }) }
}

pub(crate) fn check_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<(), OpticsError> {
    check_finite(field, value)?;
    if value >= min && value <= max { Ok(()) } else { Err(OpticsError::OutOfRange { field, value, min, max }) }
}

pub(crate) fn check_positive(field: &'static str, value: f64) -> Result<(), OpticsError> {
    check_finite(field, value)?;
    if value > 0.0 { Ok(()) } else { Err(OpticsError::NotPositive { field, value }) }
}

pub(crate) fn check_vec3_range(field: &'static str, v: DVec3, min: f64, max: f64) -> Result<(), OpticsError> {
    for c in v.to_array() {
        check_range(field, c, min, max)?;
    }
    Ok(())
}

pub(crate) fn check_vec3_finite(field: &'static str, v: DVec3) -> Result<(), OpticsError> {
    for c in v.to_array() {
        check_finite(field, c)?;
    }
    Ok(())
}
