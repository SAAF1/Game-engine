//! Error types for fire combustion and smoke simulation.

use thiserror::Error;

/// Errors returned by configuration parsing, validation, graph construction, or stepping.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FireError {
    /// A configuration or material parameter is NaN, infinite, or outside its physical bounds.
    #[error("invalid fire configuration: {0}")]
    InvalidConfig(String),

    /// RON parsing or serialization failed.
    #[error("RON parse/serialization error: {0}")]
    ParseError(String),

    /// Referenced a node index that does not exist in the combustion graph.
    #[error("unknown combustion node id {0}")]
    UnknownNode(usize),

    /// Referenced an emitter id that does not exist in the smoke solver.
    #[error("unknown smoke emitter id {0}")]
    UnknownEmitter(u64),

    /// Attempted to connect a combustion node to itself.
    #[error("cannot create heat link from node {0} to itself")]
    SelfLink(usize),

    /// Invalid runtime argument to a simulation step or action (e.g. non-positive `dt`, NaN heat/water).
    #[error("invalid simulation step or input: {0}")]
    InvalidStep(String),
}

/// Validates that `value` is finite and lies in `[low, high]`.
pub(crate) fn check_range(name: &str, value: f64, low: f64, high: f64) -> Result<(), FireError> {
    if value.is_finite() && value >= low && value <= high {
        Ok(())
    } else {
        Err(FireError::InvalidConfig(format!("{name} must be finite and in [{low}, {high}], got {value}")))
    }
}

/// Validates that `value` is finite and strictly greater than `low`.
pub(crate) fn check_gt(name: &str, value: f64, low: f64) -> Result<(), FireError> {
    if value.is_finite() && value > low {
        Ok(())
    } else {
        Err(FireError::InvalidConfig(format!("{name} must be finite and > {low}, got {value}")))
    }
}

/// Validates that a 3D vector has all finite components.
pub(crate) fn check_vec3(name: &str, v: eng_core::DVec3) -> Result<(), FireError> {
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
        Ok(())
    } else {
        Err(FireError::InvalidConfig(format!("{name} must have finite components, got {v}")))
    }
}
