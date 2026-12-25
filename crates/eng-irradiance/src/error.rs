//! Error types and strict finite/range validators for `eng-irradiance`.

use glam::DVec3;
use thiserror::Error;

/// Errors produced when validating configs, building acceleration structures, baking, or loading RON data.
#[derive(Debug, Error)]
pub enum IrradianceError {
    /// A numeric parameter was `NaN` or infinite.
    #[error("field `{field}` must be finite, got {value}")]
    NonFinite { field: &'static str, value: f64 },

    /// A numeric parameter fell outside its allowed closed interval `[min, max]`.
    #[error("field `{field}` must be in [{min}, {max}], got {value}")]
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },

    /// A vector that must be non-zero (e.g. a surface normal or light direction) had near-zero length.
    #[error("field `{field}` must be a non-zero vector")]
    ZeroVector { field: &'static str },

    /// A probe grid had zero extent or invalid cell count along at least one axis.
    #[error("probe grid dimensions must all be >= 1, got {dims:?}")]
    InvalidGridDimensions { dims: [usize; 3] },

    /// A bounding box or grid extent had negative or non-finite components.
    #[error("invalid bounds: min={min:?}, max={max:?}")]
    InvalidBounds { min: [f64; 3], max: [f64; 3] },

    /// A probe grid sample buffer did not match `dims[0] * dims[1] * dims[2]`.
    #[error("probe grid sample count mismatch: expected {expected}, got {actual}")]
    SampleCountMismatch { expected: usize, actual: usize },

    /// A `SceneMesh` contained zero triangles when building a `Bvh`.
    #[error("scene mesh must contain at least one triangle")]
    EmptyMesh,

    /// A triangle in a `SceneMesh` was degenerate or had invalid attributes.
    #[error("invalid triangle at index {index}: {reason}")]
    InvalidTriangle { index: usize, reason: &'static str },

    /// Target `LitProbeGrid` dimensions did not match the source `ProbeGrid`.
    #[error("grid dimensions mismatch: expected {expected:?}, got {actual:?}")]
    GridDimensionMismatch { expected: [usize; 3], actual: [usize; 3] },

    /// Failed to parse a RON configuration or serialized probe grid.
    #[error("failed to parse RON: {0}")]
    RonParse(#[from] ron::error::SpannedError),

    /// Failed to serialize a configuration or probe grid to RON.
    #[error("failed to serialize RON: {0}")]
    RonSerialize(#[from] ron::Error),
}

/// Validates that `value` is finite (not `NaN`, not infinite).
pub(crate) fn validate_finite(field: &'static str, value: f64) -> Result<f64, IrradianceError> {
    if !value.is_finite() {
        return Err(IrradianceError::NonFinite { field, value });
    }
    Ok(value)
}

/// Validates that `value` is finite and lies within `[min, max]`.
pub(crate) fn validate_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<f64, IrradianceError> {
    validate_finite(field, value)?;
    if value < min || value > max {
        return Err(IrradianceError::OutOfRange { field, value, min, max });
    }
    Ok(value)
}

/// Validates that all three components of `v` are finite.
pub(crate) fn validate_vec3_finite(field: &'static str, v: DVec3) -> Result<DVec3, IrradianceError> {
    validate_finite(field, v.x)?;
    validate_finite(field, v.y)?;
    validate_finite(field, v.z)?;
    Ok(v)
}

/// Validates that all three RGB components are finite and non-negative (`>= 0.0`).
pub(crate) fn validate_rgb_non_negative(field: &'static str, rgb: DVec3) -> Result<DVec3, IrradianceError> {
    validate_vec3_finite(field, rgb)?;
    if rgb.x < 0.0 {
        return Err(IrradianceError::OutOfRange { field, value: rgb.x, min: 0.0, max: f64::INFINITY });
    }
    if rgb.y < 0.0 {
        return Err(IrradianceError::OutOfRange { field, value: rgb.y, min: 0.0, max: f64::INFINITY });
    }
    if rgb.z < 0.0 {
        return Err(IrradianceError::OutOfRange { field, value: rgb.z, min: 0.0, max: f64::INFINITY });
    }
    Ok(rgb)
}

/// Validates that all three albedo components are finite and in `[0.0, 1.0]`.
pub(crate) fn validate_albedo(field: &'static str, albedo: DVec3) -> Result<DVec3, IrradianceError> {
    validate_range(field, albedo.x, 0.0, 1.0)?;
    validate_range(field, albedo.y, 0.0, 1.0)?;
    validate_range(field, albedo.z, 0.0, 1.0)?;
    Ok(albedo)
}

/// Validates that `v` is finite and non-zero, returning a `libm`-normalized unit direction.
pub(crate) fn validate_unit_dir(field: &'static str, v: DVec3) -> Result<DVec3, IrradianceError> {
    validate_vec3_finite(field, v)?;
    let len_sq = v.length_squared();
    if len_sq <= 1e-24 {
        return Err(IrradianceError::ZeroVector { field });
    }
    let inv_len = 1.0 / libm::sqrt(len_sq);
    Ok(v * inv_len)
}
