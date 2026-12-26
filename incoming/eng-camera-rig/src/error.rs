//! Structured validation and parsing errors for `eng-camera-rig`.

use std::fmt;

use serde::{Serialize, de::DeserializeOwned};

/// Maximum accepted RON document size (512 KiB).
pub const MAX_RON_BYTES: usize = 512 * 1024;
/// Maximum RON recursion depth so hostile inputs cannot overflow the stack.
pub const MAX_RON_DEPTH: usize = 24;

/// Error returned when a camera config, preset, spline, or step input is invalid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CameraError {
    NonFinite { field: String },
    OutOfRange { field: String, detail: String },
    NotUnitQuaternion { field: String },
    InvalidSpline { detail: String },
    InvalidRon { line: Option<usize>, message: String },
    UnknownPreset { name: String },
}

impl CameraError {
    pub fn non_finite(field: impl Into<String>) -> Self {
        Self::NonFinite { field: field.into() }
    }

    pub fn out_of_range(field: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::OutOfRange { field: field.into(), detail: detail.into() }
    }

    pub fn not_unit_quat(field: impl Into<String>) -> Self {
        Self::NotUnitQuaternion { field: field.into() }
    }

    pub fn invalid_spline(detail: impl Into<String>) -> Self {
        Self::InvalidSpline { detail: detail.into() }
    }
}

impl fmt::Display for CameraError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { field } => write!(f, "`{field}` must be finite"),
            Self::OutOfRange { field, detail } => write!(f, "`{field}` out of range: {detail}"),
            Self::NotUnitQuaternion { field } => write!(f, "`{field}` must be a finite unit quaternion"),
            Self::InvalidSpline { detail } => write!(f, "invalid spline rail: {detail}"),
            Self::InvalidRon { line: Some(line), message } => write!(f, "RON error at line {line}: {message}"),
            Self::InvalidRon { line: None, message } => write!(f, "RON error: {message}"),
            Self::UnknownPreset { name } => write!(f, "unknown camera preset `{name}`"),
        }
    }
}

impl std::error::Error for CameraError {}

pub(crate) fn parse_ron<T: DeserializeOwned>(text: &str) -> Result<T, CameraError> {
    if text.len() > MAX_RON_BYTES {
        return Err(CameraError::InvalidRon {
            line: Some(1),
            message: format!("input exceeds maximum of {MAX_RON_BYTES} bytes"),
        });
    }
    let max_line = text.lines().count().max(1);
    ron::Options::default().with_recursion_limit(MAX_RON_DEPTH).from_str(text).map_err(|err| CameraError::InvalidRon {
        line: Some(err.span.start.line.clamp(1, max_line)),
        message: err.code.to_string(),
    })
}

pub(crate) fn to_ron_pretty<T: Serialize>(value: &T) -> Result<String, CameraError> {
    let cfg = ron::ser::PrettyConfig::new().depth_limit(MAX_RON_DEPTH).struct_names(false);
    ron::ser::to_string_pretty(value, cfg)
        .map_err(|err| CameraError::InvalidRon { line: None, message: err.to_string() })
}
