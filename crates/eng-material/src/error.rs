use thiserror::Error;

/// Errors returned when validating material profiles, structural geometry, or impacts.
#[derive(Debug, Error)]
pub enum MaterialError {
    #[error("invalid material property `{field}`: {reason}")]
    InvalidProperty { field: &'static str, reason: &'static str },
    #[error("invalid structural geometry: {0}")]
    InvalidGeometry(&'static str),
    #[error("invalid impact parameter: {0}")]
    InvalidImpact(&'static str),
    #[error("invalid RON config: {0}")]
    ParseRon(#[from] ron::error::SpannedError),
}
