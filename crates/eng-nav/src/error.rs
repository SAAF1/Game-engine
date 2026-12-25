//! Error types for navigation mesh validation, configuration, pathfinding, and crowd simulation.

use thiserror::Error;

/// Errors produced by `eng-nav` validation, serialization, and world management.
#[derive(Debug, Error)]
pub enum NavError {
    #[error("failed to parse RON: {0}")]
    RonParse(#[from] ron::error::SpannedError),

    #[error("failed to serialize RON: {0}")]
    RonSerialize(#[from] ron::Error),

    #[error("invalid configuration field `{field}`: {reason}")]
    InvalidConfig { field: String, reason: String },

    #[error("polygon {poly} vertex {vertex} contains non-finite coordinates")]
    NonFiniteVertex { poly: usize, vertex: usize },

    #[error("polygon {poly} is degenerate: {reason}")]
    DegeneratePolygon { poly: usize, reason: String },

    #[error("polygon {poly} is not strictly convex at vertex {vertex}")]
    NonConvexPolygon { poly: usize, vertex: usize },

    #[error("polygon {poly} edge {edge} has invalid neighbor {neighbor}: {reason}")]
    InvalidNeighbor { poly: usize, edge: usize, neighbor: usize, reason: String },

    #[error("off-mesh link {link} is invalid: {reason}")]
    InvalidOffMeshLink { link: usize, reason: String },

    #[error("dynamic bridge {bridge} is invalid: {reason}")]
    InvalidDynamicBridge { bridge: u64, reason: String },

    #[error("duplicate navigation frame id {0}")]
    DuplicateFrameId(u64),

    #[error("unknown navigation frame id {0}")]
    UnknownFrame(u64),

    #[error("duplicate agent id {0}")]
    DuplicateAgentId(u64),

    #[error("unknown agent id {0}")]
    UnknownAgent(u64),
}

impl NavError {
    pub(crate) fn invalid_config(field: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::InvalidConfig { field: field.into(), reason: reason.into() }
    }
}
