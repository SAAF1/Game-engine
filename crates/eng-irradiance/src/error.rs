//! Error types and strict finite/range validators for `eng-irradiance`.

use glam::DVec3;
use thiserror::Error;

/// Errors produced when validating configs, building acceleration structures, baking, or loading RON data.
#[derive(Debug, Error)]
pub enum IrradianceError {
    #[error("field `{field}` must be finite, got {value}")]
    NonFinite { field: &'static str, value: f64 },
    #[error("field `{field}` must be in [{min}, {max}], got {value}")]
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },
    #[error("field `{field}` must be a non-zero vector")]
    ZeroVector { field: &'static str },
    #[error("probe grid dimensions must all be >= 1, got {dims:?}")]
    InvalidGridDimensions { dims: [usize; 3] },
    #[error("invalid bounds: min={min:?}, max={max:?}")]
    InvalidBounds { min: [f64; 3], max: [f64; 3] },
    #[error("probe grid sample count mismatch: expected {expected}, got {actual}")]
    SampleCountMismatch { expected: usize, actual: usize },
    #[error("scene mesh must contain at least one triangle")]
    EmptyMesh,
    #[error("invalid triangle at index {index}: {reason}")]
    InvalidTriangle { index: usize, reason: &'static str },
    #[error("grid dimensions mismatch: expected {expected:?}, got {actual:?}")]
    GridDimensionMismatch { expected: [usize; 3], actual: [usize; 3] },
    #[error("failed to parse RON: {0}")]
    RonParse(#[from] ron::error::SpannedError),
    #[error("failed to serialize RON: {0}")]
    RonSerialize(#[from] ron::Error),
}

pub(crate) fn validate_finite(field: &'static str, value: f64) -> Result<f64, IrradianceError> {
    if value.is_finite() { Ok(value) } else { Err(IrradianceError::NonFinite { field, value }) }
}

pub(crate) fn validate_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<f64, IrradianceError> {
    validate_finite(field, value)?;
    if (min..=max).contains(&value) { Ok(value) } else { Err(IrradianceError::OutOfRange { field, value, min, max }) }
}

pub(crate) fn validate_vec3_finite(field: &'static str, v: DVec3) -> Result<DVec3, IrradianceError> {
    validate_finite(field, v.x)?;
    validate_finite(field, v.y)?;
    validate_finite(field, v.z)?;
    Ok(v)
}

pub(crate) fn validate_rgb_non_negative(field: &'static str, rgb: DVec3) -> Result<DVec3, IrradianceError> {
    for c in [rgb.x, rgb.y, rgb.z] {
        validate_range(field, c, 0.0, f64::INFINITY)?;
    }
    Ok(rgb)
}

pub(crate) fn validate_albedo(field: &'static str, albedo: DVec3) -> Result<DVec3, IrradianceError> {
    for c in [albedo.x, albedo.y, albedo.z] {
        validate_range(field, c, 0.0, 1.0)?;
    }
    Ok(albedo)
}

pub(crate) fn validate_unit_dir(field: &'static str, v: DVec3) -> Result<DVec3, IrradianceError> {
    validate_vec3_finite(field, v)?;
    let len_sq = v.length_squared();
    if len_sq <= 1e-24 {
        return Err(IrradianceError::ZeroVector { field });
    }
    Ok(v * (1.0 / libm::sqrt(len_sq)))
}
