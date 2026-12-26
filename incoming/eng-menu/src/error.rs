//! Structured errors, non-fatal fallback warnings, and guarded RON parsing.

use std::fmt;

use serde::{Serialize, de::DeserializeOwned};

/// Upper bound on accepted RON document size (512 KiB) to prevent resource exhaustion.
pub const MAX_RON_BYTES: usize = 512 * 1024;

/// Maximum RON nesting depth passed to `ron::Options` so adversarial inputs cannot overflow the stack.
pub const MAX_RON_DEPTH: usize = 24;

/// Error returned when loading or validating strict menu definitions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuError {
    pub line: Option<usize>,
    pub message: String,
}

impl MenuError {
    pub fn new(message: impl Into<String>) -> Self {
        Self { line: None, message: message.into() }
    }

    pub fn at_line(line: usize, message: impl Into<String>) -> Self {
        Self { line: Some(line.max(1)), message: message.into() }
    }
}

impl fmt::Display for MenuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line { write!(f, "line {line}: {}", self.message) } else { f.write_str(&self.message) }
    }
}

impl std::error::Error for MenuError {}

/// Machine-readable category for a non-fatal fallback warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarningKind {
    SyntaxFallback,
    VersionMismatch,
    UnknownKey,
    MissingKey,
    InvalidType,
    OutOfRange,
    InvalidChoice,
    InvalidBinding,
    MissingLocaleKey,
}

/// Non-fatal diagnostic emitted when damaged or unknown data falls back cleanly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuWarning {
    pub kind: WarningKind,
    pub key: Option<String>,
    pub message: String,
}

impl MenuWarning {
    pub fn new(kind: WarningKind, key: Option<String>, message: impl Into<String>) -> Self {
        Self { kind, key, message: message.into() }
    }
}

impl fmt::Display for MenuWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.key {
            Some(k) => write!(f, "[{:?}] {k}: {}", self.kind, self.message),
            None => write!(f, "[{:?}] {}", self.kind, self.message),
        }
    }
}

/// Parses a RON document with strict size and recursion bounds.
pub(crate) fn parse_ron_strict<T: DeserializeOwned>(text: &str) -> Result<T, MenuError> {
    if text.len() > MAX_RON_BYTES {
        return Err(MenuError::at_line(1, format!("RON input exceeds maximum size of {MAX_RON_BYTES} bytes")));
    }
    let max_line = text.lines().count().max(1);
    ron::Options::default()
        .with_recursion_limit(MAX_RON_DEPTH)
        .from_str(text)
        .map_err(|err| MenuError::at_line(err.span.start.line.clamp(1, max_line), err.code.to_string()))
}

/// Parses a RON document into an untyped `ron::Value` with size and recursion bounds.
pub(crate) fn parse_ron_value(text: &str) -> Result<ron::Value, MenuError> {
    parse_ron_strict::<ron::Value>(text)
}

/// Serializes any value to deterministic pretty RON text.
pub(crate) fn to_ron_pretty<T: Serialize>(value: &T) -> Result<String, MenuError> {
    let config = ron::ser::PrettyConfig::new().depth_limit(MAX_RON_DEPTH).struct_names(false);
    ron::ser::to_string_pretty(value, config).map_err(|err| MenuError::new(format!("RON serialization failed: {err}")))
}
