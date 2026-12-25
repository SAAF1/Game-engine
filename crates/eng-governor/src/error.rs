//! Error types and strict finite/range validators for `eng-governor`.

use thiserror::Error;

/// Validation, configuration, serialization, and runtime errors returned by `eng-governor`.
#[derive(Debug, Error)]
pub enum GovernorError {
    /// A floating-point parameter was NaN or infinite.
    #[error("field `{field}` must be finite, got {value}")]
    NonFinite { field: &'static str, value: f64 },

    /// A floating-point parameter fell outside its valid closed interval `[min, max]`.
    #[error("field `{field}` must be in [{min}, {max}], got {value}")]
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },

    /// A floating-point parameter was required to be strictly positive (`> 0.0`).
    #[error("field `{field}` must be strictly positive (> 0.0), got {value}")]
    NonPositive { field: &'static str, value: f64 },

    /// A `u32` parameter fell outside `[min, max]`.
    #[error("field `{field}` must be in [{min}, {max}], got {value}")]
    OutOfRangeU32 { field: &'static str, value: u32, min: u32, max: u32 },

    /// A `usize` parameter fell outside `[min, max]`.
    #[error("field `{field}` must be in [{min}, {max}], got {value}")]
    OutOfRangeUsize { field: &'static str, value: usize, min: usize, max: usize },

    /// Two ordered thresholds violated `lower <= upper` (or `lower < upper`).
    #[error("invalid threshold order: `{lower_field}` ({lower}) must not exceed `{upper_field}` ({upper})")]
    InvalidThresholdOrder { lower_field: &'static str, lower: f64, upper_field: &'static str, upper: f64 },

    /// A mirror resolution scale fell into the invalid `(0.0, 0.25)` gap.
    #[error("field `mirror_scale` must be 0.0 (disabled) or in [0.25, 1.0], got {value}")]
    InvalidMirrorScale { value: f64 },

    /// Attempted to unlock wave physics/geometry, violating the invariant that waves never degrade.
    #[error("`waves_physics_locked` must always be `true`; quality settings must never alter simulated waves")]
    WavePhysicsUnlocked,

    /// An effect ladder contained zero rungs.
    #[error("effect ladder must contain at least one rung")]
    EmptyLadder,

    /// Two rungs in an effect ladder shared the same identifier.
    #[error("duplicate rung id `{id}` in effect ladder")]
    DuplicateRungId { id: String },

    /// A ladder rung violated priority-tier ordering, monotonic degradation, or baseline invariants.
    #[error("invalid ladder order at rung {rung_index}: {reason}")]
    InvalidLadderOrder { rung_index: usize, reason: String },

    /// A texture budget allocation request was invalid (empty name, non-positive size, or overflow).
    #[error("invalid texture allocation `{name}`: {reason}")]
    InvalidTextureAllocation { name: String, reason: &'static str },

    /// Failed to parse RON configuration text.
    #[error("RON parse error: {0}")]
    RonParse(#[from] ron::error::SpannedError),

    /// Failed to serialize configuration to RON text.
    #[error("RON serialize error: {0}")]
    RonSerialize(#[from] ron::Error),
}

/// Verifies that `value` is finite (neither NaN nor ±∞).
pub fn require_finite(field: &'static str, value: f64) -> Result<f64, GovernorError> {
    if value.is_finite() { Ok(value) } else { Err(GovernorError::NonFinite { field, value }) }
}

/// Verifies that `value` is finite and lies in the closed interval `[min, max]`.
pub fn require_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<f64, GovernorError> {
    require_finite(field, value)?;
    if value >= min && value <= max { Ok(value) } else { Err(GovernorError::OutOfRange { field, value, min, max }) }
}

/// Verifies that `value` is finite and strictly greater than `0.0`.
pub fn require_positive(field: &'static str, value: f64) -> Result<f64, GovernorError> {
    require_finite(field, value)?;
    if value > 0.0 { Ok(value) } else { Err(GovernorError::NonPositive { field, value }) }
}

/// Verifies that `value` is finite and `>= 0.0`.
pub fn require_non_negative(field: &'static str, value: f64) -> Result<f64, GovernorError> {
    require_finite(field, value)?;
    if value >= 0.0 { Ok(value) } else { Err(GovernorError::OutOfRange { field, value, min: 0.0, max: f64::MAX }) }
}

/// Verifies that `value` lies in `[min, max]`.
pub fn require_range_u32(field: &'static str, value: u32, min: u32, max: u32) -> Result<u32, GovernorError> {
    if value >= min && value <= max { Ok(value) } else { Err(GovernorError::OutOfRangeU32 { field, value, min, max }) }
}

/// Verifies that `value` lies in `[min, max]`.
pub fn require_range_usize(field: &'static str, value: usize, min: usize, max: usize) -> Result<usize, GovernorError> {
    if value >= min && value <= max {
        Ok(value)
    } else {
        Err(GovernorError::OutOfRangeUsize { field, value, min, max })
    }
}

/// Verifies that `lower <= upper` (both finite).
pub fn require_ordered(
    lower_field: &'static str,
    lower: f64,
    upper_field: &'static str,
    upper: f64,
) -> Result<(), GovernorError> {
    require_finite(lower_field, lower)?;
    require_finite(upper_field, upper)?;
    if lower <= upper {
        Ok(())
    } else {
        Err(GovernorError::InvalidThresholdOrder { lower_field, lower, upper_field, upper })
    }
}

/// Verifies that `lower < upper` (both finite).
pub fn require_strictly_ordered(
    lower_field: &'static str,
    lower: f64,
    upper_field: &'static str,
    upper: f64,
) -> Result<(), GovernorError> {
    require_finite(lower_field, lower)?;
    require_finite(upper_field, upper)?;
    if lower < upper {
        Ok(())
    } else {
        Err(GovernorError::InvalidThresholdOrder { lower_field, lower, upper_field, upper })
    }
}
