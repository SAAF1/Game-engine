use thiserror::Error;

/// Errors returned when validating materials, meshes, or simulation inputs.
#[derive(Debug, Error)]
pub enum ClothError {
    #[error("invalid material parameter `{field}`: {reason}")]
    InvalidMaterial { field: &'static str, reason: &'static str },
    #[error("invalid geometry: {0}")]
    InvalidGeometry(&'static str),
    #[error("invalid step parameter: {0}")]
    InvalidStep(&'static str),
    #[error("invalid RON config: {0}")]
    ParseRon(#[from] ron::error::SpannedError),
}
