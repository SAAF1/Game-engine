//! Error types and parameter validation helpers for `eng-aero`.

use eng_core::DVec3;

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

/// Checks that `value` is finite and within `[min, max]`. Fails on `NaN` or infinity.
pub(crate) fn check_range(ctx: &str, name: &str, value: f64, min: f64, max: f64) -> Result<(), AeroError> {
    if value >= min && value <= max {
        Ok(())
    } else {
        Err(AeroError::InvalidConfig(format!("{ctx}{name} must be in [{min}, {max}], got {value}")))
    }
}

/// Checks that `value` is strictly positive and finite (`value > 0.0 && value <= max`).
pub(crate) fn check_positive(ctx: &str, name: &str, value: f64, max: f64) -> Result<(), AeroError> {
    if value > 0.0 && value <= max {
        Ok(())
    } else {
        Err(AeroError::InvalidConfig(format!("{ctx}{name} must be in (0, {max}], got {value}")))
    }
}

/// Checks that all components of `v` are finite.
pub(crate) fn check_vec_finite(ctx: &str, name: &str, v: DVec3) -> Result<(), AeroError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
        Ok(())
    } else {
        Err(AeroError::InvalidConfig(format!("{ctx}{name} must have finite components, got {v:?}")))
    }
}

/// Checks that `v` is finite and has non-negligible length (`>= 1e-6`).
pub(crate) fn check_vec_nonzero(ctx: &str, name: &str, v: DVec3) -> Result<(), AeroError> {
    check_vec_finite(ctx, name, v)?;
    let len_sq = v.length_squared();
    if len_sq >= 1e-12 {
        Ok(())
    } else {
        Err(AeroError::InvalidConfig(format!("{ctx}{name} must be non-zero, got {v:?}")))
    }
}
