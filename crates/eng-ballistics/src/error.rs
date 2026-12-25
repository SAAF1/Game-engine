//! Error types and strict numerical validation helpers for `eng-ballistics`.

use glam::DVec3;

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

/// Ensures `value` is finite (not NaN or ±infinity).
pub fn require_finite(field: &str, value: f64) -> Result<f64, BallisticsError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(BallisticsError::InvalidParameter { field: field.to_owned(), value, reason: "must be finite".to_owned() })
    }
}

/// Ensures `value` is strictly positive and finite (`value > 0.0`).
pub fn require_positive(field: &str, value: f64) -> Result<f64, BallisticsError> {
    if value > 0.0 && value.is_finite() {
        Ok(value)
    } else {
        Err(BallisticsError::InvalidParameter {
            field: field.to_owned(),
            value,
            reason: "must be finite and > 0".to_owned(),
        })
    }
}

/// Ensures `value` is non-negative and finite (`value >= 0.0`).
pub fn require_non_negative(field: &str, value: f64) -> Result<f64, BallisticsError> {
    if value >= 0.0 && value.is_finite() {
        Ok(value)
    } else {
        Err(BallisticsError::InvalidParameter {
            field: field.to_owned(),
            value,
            reason: "must be finite and >= 0".to_owned(),
        })
    }
}

/// Ensures `value` lies within `[min, max]` inclusive (NaN fails automatically).
pub fn require_range(field: &str, value: f64, min: f64, max: f64) -> Result<f64, BallisticsError> {
    if value >= min && value <= max && value.is_finite() {
        Ok(value)
    } else {
        Err(BallisticsError::InvalidParameter {
            field: field.to_owned(),
            value,
            reason: format!("must lie in [{min}, {max}]"),
        })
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

/// Validates and normalizes a non-zero 3D normal vector using deterministic `libm::sqrt`.
pub fn require_unit_normal(field: &str, v: DVec3) -> Result<DVec3, BallisticsError> {
    require_finite_vec3(field, v)?;
    let len_sq = v.x * v.x + v.y * v.y + v.z * v.z;
    if len_sq <= 1e-24 {
        return Err(BallisticsError::InvalidConfig(format!("normal vector `{field}` must be non-zero, got {v:?}")));
    }
    let inv_len = 1.0 / libm::sqrt(len_sq);
    Ok(DVec3::new(v.x * inv_len, v.y * inv_len, v.z * inv_len))
}
