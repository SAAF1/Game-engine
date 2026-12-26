//! Error types and shared validation / RON helpers for `eng-world`.

use glam::DVec3;
use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;

/// Errors produced when parsing, serializing, or validating `eng-world` configurations.
#[derive(Debug, Error)]
pub enum WorldError {
    #[error("failed to parse RON config: {0}")]
    RonParse(#[from] ron::error::SpannedError),
    #[error("failed to serialize RON config: {0}")]
    RonSerialize(#[from] ron::Error),
    #[error("parameter `{field}` must be finite")]
    NonFinite { field: &'static str },
    #[error("parameter `{field}` = {value} is out of valid range [{min}, {max}]")]
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },
    #[error("collection `{field}` requires at least {min_len} element(s), found {actual}")]
    TooFewElements { field: &'static str, min_len: usize, actual: usize },
    #[error("LOD {lod} exceeds maximum supported LOD {max_lod}")]
    InvalidLod { lod: u8, max_lod: u8 },
    #[error("invalid `{field}`: {message}")]
    InvalidParameter { field: &'static str, message: String },
}

pub(crate) fn invalid(field: &'static str, message: impl Into<String>) -> WorldError {
    WorldError::InvalidParameter { field, message: message.into() }
}

pub(crate) fn check_finite(field: &'static str, value: f64) -> Result<(), WorldError> {
    if value.is_finite() { Ok(()) } else { Err(WorldError::NonFinite { field }) }
}

pub(crate) fn check_vec3_finite(fields: [&'static str; 3], v: DVec3) -> Result<(), WorldError> {
    check_finite(fields[0], v.x)?;
    check_finite(fields[1], v.y)?;
    check_finite(fields[2], v.z)
}

pub(crate) fn check_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<(), WorldError> {
    check_finite(field, value)?;
    if value >= min && value <= max { Ok(()) } else { Err(WorldError::OutOfRange { field, value, min, max }) }
}

pub(crate) fn check_positive(field: &'static str, value: f64) -> Result<(), WorldError> {
    check_finite(field, value)?;
    if value > 0.0 { Ok(()) } else { Err(invalid(field, format!("must be > 0.0, got {value}"))) }
}

pub(crate) fn check_non_negative(field: &'static str, value: f64) -> Result<(), WorldError> {
    check_finite(field, value)?;
    if value >= 0.0 { Ok(()) } else { Err(invalid(field, format!("must be >= 0.0, got {value}"))) }
}

pub(crate) fn check_all(
    items: &[(&'static str, f64)],
    f: fn(&'static str, f64) -> Result<(), WorldError>,
) -> Result<(), WorldError> {
    for &(field, val) in items {
        f(field, val)?;
    }
    Ok(())
}

pub(crate) fn check_ranges(items: &[(&'static str, f64, f64, f64)]) -> Result<(), WorldError> {
    for &(field, val, min, max) in items {
        check_range(field, val, min, max)?;
    }
    Ok(())
}

pub(crate) fn check_lod(lod: u8, max_lod: u8) -> Result<(), WorldError> {
    if lod <= max_lod { Ok(()) } else { Err(WorldError::InvalidLod { lod, max_lod }) }
}

pub(crate) fn parse_ron<T: DeserializeOwned>(
    ron_str: &str,
    validate: fn(&T) -> Result<(), WorldError>,
) -> Result<T, WorldError> {
    let value: T = ron::from_str(ron_str)?;
    validate(&value)?;
    Ok(value)
}

pub(crate) fn to_ron_pretty<T: Serialize>(
    value: &T,
    validate: fn(&T) -> Result<(), WorldError>,
) -> Result<String, WorldError> {
    validate(value)?;
    Ok(ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())?)
}
