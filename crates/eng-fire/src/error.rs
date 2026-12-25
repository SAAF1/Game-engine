//! Error types and shared validation/RON helpers for `eng-fire`.

use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;

pub(crate) const MAX_STEP_DT_S: f64 = 3_600.0;
pub(crate) const MAX_SUBSTEPS: usize = 50_000;

/// Errors returned by configuration parsing, validation, graph construction, or stepping.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FireError {
    #[error("invalid fire configuration: {0}")]
    InvalidConfig(String),
    #[error("RON parse/serialization error: {0}")]
    ParseError(String),
    #[error("unknown combustion node id {0}")]
    UnknownNode(usize),
    #[error("unknown smoke emitter id {0}")]
    UnknownEmitter(u64),
    #[error("cannot create heat link from node {0} to itself")]
    SelfLink(usize),
    #[error("invalid simulation step or input: {0}")]
    InvalidStep(String),
}

pub(crate) fn check_range(name: &str, value: f64, low: f64, high: f64) -> Result<(), FireError> {
    if value.is_finite() && (low..=high).contains(&value) {
        Ok(())
    } else {
        Err(FireError::InvalidConfig(format!("{name} must be finite and in [{low}, {high}], got {value}")))
    }
}

pub(crate) fn check_ranges(checks: &[(&str, f64, f64, f64)]) -> Result<(), FireError> {
    for &(name, val, low, high) in checks {
        check_range(name, val, low, high)?;
    }
    Ok(())
}

pub(crate) fn check_gt(name: &str, value: f64, low: f64) -> Result<(), FireError> {
    if value.is_finite() && value > low {
        Ok(())
    } else {
        Err(FireError::InvalidConfig(format!("{name} must be finite and > {low}, got {value}")))
    }
}

pub(crate) fn check_vec3(name: &str, v: eng_core::DVec3) -> Result<(), FireError> {
    if v.is_finite() { Ok(()) } else { Err(FireError::InvalidConfig(format!("{name} must be finite, got {v}"))) }
}

pub(crate) fn parse_ron<T: DeserializeOwned>(
    text: &str,
    validate: impl FnOnce(&T) -> Result<(), FireError>,
) -> Result<T, FireError> {
    let value: T = ron::from_str(text).map_err(|e| FireError::ParseError(e.to_string()))?;
    validate(&value)?;
    Ok(value)
}

pub(crate) fn dump_ron<T: Serialize>(
    value: &T,
    validate: impl FnOnce(&T) -> Result<(), FireError>,
) -> Result<String, FireError> {
    validate(value)?;
    ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(|e| FireError::ParseError(e.to_string()))
}

pub(crate) fn validate_step(dt: f64, surface_y: f64, max_substep_dt: f64) -> Result<(usize, f64), FireError> {
    if !dt.is_finite() || dt <= 0.0 || dt > MAX_STEP_DT_S {
        return Err(FireError::InvalidStep(format!("dt must be finite and in (0, {MAX_STEP_DT_S}], got {dt}")));
    }
    if !surface_y.is_finite() {
        return Err(FireError::InvalidStep(format!("surface_y must be finite, got {surface_y}")));
    }
    let raw = libm::ceil(dt / max_substep_dt);
    if !raw.is_finite() || raw > MAX_SUBSTEPS as f64 {
        return Err(FireError::InvalidStep(format!("dt={dt} requires too many substeps (max {MAX_SUBSTEPS})")));
    }
    let substeps = (raw as usize).max(1);
    Ok((substeps, dt / substeps as f64))
}
