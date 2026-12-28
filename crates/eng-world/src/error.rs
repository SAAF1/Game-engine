//! Error types for `eng-world` configuration, parsing, and validation.

use thiserror::Error;

/// Errors produced when parsing, serializing, or validating `eng-world` configurations.
#[derive(Debug, Error)]
pub enum WorldError {
    /// Failed to parse a RON configuration file.
    #[error("failed to parse RON config: {0}")]
    RonParse(#[from] ron::error::SpannedError),

    /// Failed to serialize a configuration to RON.
    #[error("failed to serialize RON config: {0}")]
    RonSerialize(#[from] ron::Error),

    /// A floating-point parameter was NaN or infinite.
    #[error("parameter `{field}` must be finite")]
    NonFinite { field: &'static str },

    /// A numeric parameter fell outside its valid bounds.
    #[error("parameter `{field}` = {value} is out of valid range [{min}, {max}]")]
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },

    /// A required collection was empty or had too few elements.
    #[error("collection `{field}` requires at least {min_len} element(s), found {actual}")]
    TooFewElements { field: &'static str, min_len: usize, actual: usize },

    /// An LOD index exceeded the configured or hard-coded maximum.
    #[error("LOD {lod} exceeds maximum supported LOD {max_lod}")]
    InvalidLod { lod: u8, max_lod: u8 },

    /// A general invariant violation between related configuration fields.
    #[error("invalid `{field}`: {message}")]
    InvalidParameter { field: &'static str, message: String },
}

pub(crate) fn check_finite(field: &'static str, value: f64) -> Result<(), WorldError> {
    if value.is_finite() { Ok(()) } else { Err(WorldError::NonFinite { field }) }
}

pub(crate) fn check_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<(), WorldError> {
    check_finite(field, value)?;
    if value >= min && value <= max { Ok(()) } else { Err(WorldError::OutOfRange { field, value, min, max }) }
}

pub(crate) fn check_positive(field: &'static str, value: f64) -> Result<(), WorldError> {
    check_finite(field, value)?;
    if value > 0.0 {
        Ok(())
    } else {
        Err(WorldError::InvalidParameter { field, message: format!("must be > 0.0, got {value}") })
    }
}

pub(crate) fn check_non_negative(field: &'static str, value: f64) -> Result<(), WorldError> {
    check_finite(field, value)?;
    if value >= 0.0 {
        Ok(())
    } else {
        Err(WorldError::InvalidParameter { field, message: format!("must be >= 0.0, got {value}") })
    }
}
