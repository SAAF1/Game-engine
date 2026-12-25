//! Error types and strict finite/range validators for `eng-governor`.

use thiserror::Error;

/// Validation, configuration, serialization, and runtime errors returned by `eng-governor`.
#[derive(Debug, Error)]
pub enum GovernorError {
    #[error("field `{field}` must be finite, got {value}")]
    NonFinite { field: &'static str, value: f64 },
    #[error("field `{field}` must be in [{min}, {max}], got {value}")]
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },
    #[error("field `{field}` must be strictly positive (> 0.0), got {value}")]
    NonPositive { field: &'static str, value: f64 },
    #[error("field `{field}` must be in [{min}, {max}], got {value}")]
    OutOfRangeU32 { field: &'static str, value: u32, min: u32, max: u32 },
    #[error("field `{field}` must be in [{min}, {max}], got {value}")]
    OutOfRangeUsize { field: &'static str, value: usize, min: usize, max: usize },
    #[error("invalid threshold order: `{lower_field}` ({lower}) must not exceed `{upper_field}` ({upper})")]
    InvalidThresholdOrder { lower_field: &'static str, lower: f64, upper_field: &'static str, upper: f64 },
    #[error("field `mirror_scale` must be 0.0 (disabled) or in [0.25, 1.0], got {value}")]
    InvalidMirrorScale { value: f64 },
    #[error("`waves_physics_locked` must always be `true`; quality settings must never alter simulated waves")]
    WavePhysicsUnlocked,
    #[error("effect ladder must contain at least one rung")]
    EmptyLadder,
    #[error("duplicate rung id `{id}` in effect ladder")]
    DuplicateRungId { id: String },
    #[error("invalid ladder order at rung {rung_index}: {reason}")]
    InvalidLadderOrder { rung_index: usize, reason: String },
    #[error("invalid texture allocation `{name}`: {reason}")]
    InvalidTextureAllocation { name: String, reason: &'static str },
    #[error("RON parse error: {0}")]
    RonParse(#[from] ron::error::SpannedError),
    #[error("RON serialize error: {0}")]
    RonSerialize(#[from] ron::Error),
}

pub fn require_finite(field: &'static str, value: f64) -> Result<f64, GovernorError> {
    value.is_finite().then_some(value).ok_or(GovernorError::NonFinite { field, value })
}

pub fn require_range(field: &'static str, value: f64, min: f64, max: f64) -> Result<f64, GovernorError> {
    require_finite(field, value)?;
    (min..=max).contains(&value).then_some(value).ok_or(GovernorError::OutOfRange { field, value, min, max })
}

pub fn require_positive(field: &'static str, value: f64) -> Result<f64, GovernorError> {
    require_finite(field, value)?;
    (value > 0.0).then_some(value).ok_or(GovernorError::NonPositive { field, value })
}

pub fn require_non_negative(field: &'static str, value: f64) -> Result<f64, GovernorError> {
    require_range(field, value, 0.0, f64::MAX)
}

pub fn require_range_u32(field: &'static str, value: u32, min: u32, max: u32) -> Result<u32, GovernorError> {
    (min..=max).contains(&value).then_some(value).ok_or(GovernorError::OutOfRangeU32 { field, value, min, max })
}

pub fn require_range_usize(field: &'static str, value: usize, min: usize, max: usize) -> Result<usize, GovernorError> {
    (min..=max).contains(&value).then_some(value).ok_or(GovernorError::OutOfRangeUsize { field, value, min, max })
}

fn require_order(
    lf: &'static str,
    lower: f64,
    uf: &'static str,
    upper: f64,
    strict: bool,
) -> Result<(), GovernorError> {
    require_finite(lf, lower)?;
    require_finite(uf, upper)?;
    let ok = if strict { lower < upper } else { lower <= upper };
    ok.then_some(()).ok_or(GovernorError::InvalidThresholdOrder { lower_field: lf, lower, upper_field: uf, upper })
}

pub fn require_ordered(lf: &'static str, lower: f64, uf: &'static str, upper: f64) -> Result<(), GovernorError> {
    require_order(lf, lower, uf, upper, false)
}

pub fn require_strictly_ordered(
    lf: &'static str,
    lower: f64,
    uf: &'static str,
    upper: f64,
) -> Result<(), GovernorError> {
    require_order(lf, lower, uf, upper, true)
}
