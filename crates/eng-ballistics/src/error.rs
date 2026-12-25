//! Error types and strict numerical validation helpers for `eng-ballistics`.

use glam::DVec3;
use serde::{Serialize, de::DeserializeOwned};

use crate::math::vec_len;

/// Errors returned by configuration parsing, validation, simulation, and fire-control solvers.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BallisticsError {
    /// A numeric parameter is NaN, infinite, or outside its physical domain.
    #[error("invalid parameter `{field}` = {value}: {reason}")]
    InvalidParameter { field: String, value: f64, reason: String },

    /// A structural or geometric configuration invariant was violated.
    #[error("invalid ballistics configuration: {0}")]
    InvalidConfig(String),

    /// Failed to parse a RON configuration document.
    #[error("failed to parse RON configuration: {0}")]
    RonParse(String),

    /// A numerical solver (such as fire-control elevation search) could not find a solution.
    #[error("ballistic solver failed: {0}")]
    SolverFailed(String),
}

fn param_err(field: &str, value: f64, reason: impl Into<String>) -> BallisticsError {
    BallisticsError::InvalidParameter { field: field.to_owned(), value, reason: reason.into() }
}

/// Ensures `value` is finite (not NaN or ±infinity).
pub fn require_finite(field: &str, value: f64) -> Result<f64, BallisticsError> {
    if value.is_finite() { Ok(value) } else { Err(param_err(field, value, "must be finite")) }
}

/// Ensures `value` is strictly positive and finite (`value > 0.0`).
pub fn require_positive(field: &str, value: f64) -> Result<f64, BallisticsError> {
    if value > 0.0 && value.is_finite() { Ok(value) } else { Err(param_err(field, value, "must be finite and > 0")) }
}

/// Ensures `value` is non-negative and finite (`value >= 0.0`).
pub fn require_non_negative(field: &str, value: f64) -> Result<f64, BallisticsError> {
    if value >= 0.0 && value.is_finite() { Ok(value) } else { Err(param_err(field, value, "must be finite and >= 0")) }
}

/// Ensures `value` lies within `[min, max]` inclusive (NaN fails automatically).
pub fn require_range(field: &str, value: f64, min: f64, max: f64) -> Result<f64, BallisticsError> {
    if value >= min && value <= max && value.is_finite() {
        Ok(value)
    } else {
        Err(param_err(field, value, format!("must lie in [{min}, {max}]")))
    }
}

/// Ensures all three components of `v` are finite.
pub fn require_finite_vec3(field: &str, v: DVec3) -> Result<DVec3, BallisticsError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
        Ok(v)
    } else {
        Err(BallisticsError::InvalidConfig(format!("vector `{field}` contains non-finite component: {v:?}")))
    }
}

/// Validates and normalizes a non-zero 3D normal vector using overflow-safe deterministic `libm::sqrt`.
pub fn require_unit_normal(field: &str, v: DVec3) -> Result<DVec3, BallisticsError> {
    require_finite_vec3(field, v)?;
    let len = vec_len(v);
    if !len.is_finite() || len <= 1e-12 {
        return Err(BallisticsError::InvalidConfig(format!("normal vector `{field}` must be non-zero, got {v:?}")));
    }
    Ok(DVec3::new(v.x / len, v.y / len, v.z / len))
}

pub(crate) fn parse_ron_validated<T: DeserializeOwned>(
    text: &str,
    validate: impl FnOnce(&T) -> Result<(), BallisticsError>,
) -> Result<T, BallisticsError> {
    let v: T = ron::from_str(text).map_err(|e| BallisticsError::RonParse(e.to_string()))?;
    validate(&v)?;
    Ok(v)
}

pub(crate) fn to_ron_validated<T: Serialize>(
    value: &T,
    validate: impl FnOnce(&T) -> Result<(), BallisticsError>,
) -> Result<String, BallisticsError> {
    validate(value)?;
    ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(|e| BallisticsError::RonParse(e.to_string()))
}
