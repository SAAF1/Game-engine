//! Validated RON configuration and machine-readable diagnostic types for `asset-budget`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;
use thiserror::Error;

/// Errors produced when parsing configs or scanning binary/RON assets.
#[derive(Debug, Error)]
pub enum BudgetError {
    #[error("I/O error on `{path}`: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("RON parse error in `{path}`: {message}")]
    RonParse { path: String, message: String },
    #[error("invalid budget configuration `{field}`: {reason}")]
    InvalidConfig { field: &'static str, reason: String },
    #[error("invalid GLB `{path}`: {reason}")]
    InvalidGlb { path: String, reason: String },
    #[error("invalid media header `{path}`: {reason}")]
    InvalidMedia { path: String, reason: String },
}

/// Quality tier identifiers matching `docs/MASTER_BLUEPRINT.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TierName {
    LowM1,
    MediumM1,
    HighRtx4070,
    UltraRtx4080,
}

impl TierName {
    pub fn parse_cli(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "low" | "lowm1" | "low-m1" | "m1" | "smooth" => Some(Self::LowM1),
            "medium" | "mediumm1" | "medium-m1" | "beautiful" => Some(Self::MediumM1),
            "high" | "highrtx4070" | "rtx4070" => Some(Self::HighRtx4070),
            "ultra" | "ultrartx4080" | "rtx4080" => Some(Self::UltraRtx4080),
            _ => None,
        }
    }
}

impl fmt::Display for TierName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LowM1 => write!(f, "LowM1"),
            Self::MediumM1 => write!(f, "MediumM1"),
            Self::HighRtx4070 => write!(f, "HighRtx4070"),
            Self::UltraRtx4080 => write!(f, "UltraRtx4080"),
        }
    }
}

/// Per-prop GLB triangle, draw-call, and embedded-texture ceilings (`TASK-props.md`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropBudget {
    pub lod0_max_tris: u64,
    pub lod1_max_tris: u64,
    pub lod2_max_tris: u64,
    pub max_draw_calls_per_lod: u64,
    pub forbid_embedded_textures: bool,
    pub require_three_lods: bool,
}

/// Global glTF / Bevy 0.20.1 hardware limits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlbLimits {
    pub max_skin_joints: u64,
    pub max_morph_targets: u64,
    pub forbid_embedded_textures_when_surface_linked: bool,
}

/// Texture & GPU VRAM budget rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextureBudget {
    pub max_single_texture_vram_bytes: u64,
    pub flag_uncompressed_min_dim: u32,
    pub require_mipmaps_min_dim: u32,
}

/// Per-scenario target ceilings for one hardware quality tier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierProfile {
    pub name: TierName,
    pub label: String,
    pub max_triangles: u64,
    pub max_draw_calls: u64,
    pub max_texture_vram_bytes: u64,
}

/// Committed folder byte cap.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderCap {
    pub path: String,
    pub max_bytes: u64,
}

/// Complete RON-validated asset & scenario budget policy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetConfig {
    pub default_tier: TierName,
    pub prop_budget: PropBudget,
    pub glb_limits: GlbLimits,
    pub texture_budget: TextureBudget,
    pub prop_path_prefixes: Vec<String>,
    pub tiers: Vec<TierProfile>,
    pub folder_caps: Vec<FolderCap>,
}

impl Default for BudgetConfig {
    fn default() -> Self {
        Self::from_ron(include_str!("../budget.ron")).expect("bundled budget.ron must be valid")
    }
}

impl BudgetConfig {
    pub fn from_ron(text: &str) -> Result<Self, BudgetError> {
        let cfg: Self = ron::from_str(text).map_err(|e| BudgetError::RonParse {
            path: "<budget.ron>".to_owned(),
            message: e.to_string(),
        })?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_file(path: &std::path::Path) -> Result<Self, BudgetError> {
        let text = std::fs::read_to_string(path).map_err(|source| BudgetError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let cfg: Self = ron::from_str(&text).map_err(|e| BudgetError::RonParse {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), BudgetError> {
        let pb = &self.prop_budget;
        if pb.lod0_max_tris == 0 || pb.lod1_max_tris == 0 || pb.lod2_max_tris == 0 {
            return Err(BudgetError::InvalidConfig {
                field: "prop_budget",
                reason: "LOD triangle ceilings must be > 0".to_owned(),
            });
        }
        if !(pb.lod0_max_tris >= pb.lod1_max_tris && pb.lod1_max_tris >= pb.lod2_max_tris) {
            return Err(BudgetError::InvalidConfig {
                field: "prop_budget",
                reason: "LOD ceilings must satisfy lod0 >= lod1 >= lod2".to_owned(),
            });
        }
        if pb.max_draw_calls_per_lod == 0 {
            return Err(BudgetError::InvalidConfig {
                field: "prop_budget.max_draw_calls_per_lod",
                reason: "must be > 0".to_owned(),
            });
        }
        if self.glb_limits.max_skin_joints == 0 || self.glb_limits.max_morph_targets == 0 {
            return Err(BudgetError::InvalidConfig {
                field: "glb_limits",
                reason: "skin joint and morph target caps must be > 0".to_owned(),
            });
        }
        if self.texture_budget.max_single_texture_vram_bytes == 0 {
            return Err(BudgetError::InvalidConfig {
                field: "texture_budget.max_single_texture_vram_bytes",
                reason: "must be > 0".to_owned(),
            });
        }
        if self.tiers.is_empty() {
            return Err(BudgetError::InvalidConfig {
                field: "tiers",
                reason: "at least one quality tier is required".to_owned(),
            });
        }
        let mut seen = BTreeSet::new();
        for t in &self.tiers {
            if !seen.insert(t.name) {
                return Err(BudgetError::InvalidConfig {
                    field: "tiers",
                    reason: format!("duplicate tier `{}`", t.name),
                });
            }
            if t.max_triangles == 0 || t.max_draw_calls == 0 || t.max_texture_vram_bytes == 0 {
                return Err(BudgetError::InvalidConfig {
                    field: "tiers",
                    reason: format!("tier `{}` limits must all be > 0", t.name),
                });
            }
        }
        if !seen.contains(&self.default_tier) {
            return Err(BudgetError::InvalidConfig {
                field: "default_tier",
                reason: format!("default_tier `{}` not listed in `tiers`", self.default_tier),
            });
        }
        for cap in &self.folder_caps {
            if cap.path.trim().is_empty() || cap.max_bytes == 0 {
                return Err(BudgetError::InvalidConfig {
                    field: "folder_caps",
                    reason: format!("invalid folder cap entry `{}`", cap.path),
                });
            }
        }
        Ok(())
    }

    pub fn tier(&self, name: TierName) -> Option<&TierProfile> {
        self.tiers.iter().find(|t| t.name == name)
    }

    pub fn is_prop_path(&self, rel_posix: &str) -> bool {
        self.prop_path_prefixes.iter().any(|pref| {
            let p = pref.trim_end_matches('/');
            rel_posix == p || rel_posix.starts_with(&format!("{p}/")) || rel_posix.starts_with(&format!("{p}-"))
        })
    }
}

/// Stable machine-readable diagnostic codes emitted on budget violations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DiagnosticCode {
    PropMissingLods,
    PropLod0TrisExceeded,
    PropLod1TrisExceeded,
    PropLod2TrisExceeded,
    PropDrawCallsExceeded,
    PropEmbeddedTexture,
    GlbSurfaceEmbeddedTexture,
    GlbSkinJointsExceeded,
    GlbMorphTargetsExceeded,
    GlbParseError,
    TexMissingMipmaps,
    TexUncompressedOversize,
    TexVramExceeded,
    MediaParseError,
    ScenarioMissingModel,
    ScenarioTrisExceeded,
    ScenarioDrawsExceeded,
    ScenarioVramExceeded,
    FolderSizeExceeded,
}

impl fmt::Display for DiagnosticCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

/// A single actionable budget violation found during an audit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Violation {
    pub code: DiagnosticCode,
    pub subject: String,
    pub actual: u64,
    pub limit: u64,
    pub message: String,
}
