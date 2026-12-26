#![forbid(unsafe_code)]

//! Engine-agnostic deterministic verifier, semantic diff, corruption-fuzz harness,
//! and stress-scenario pack generator for RON scenarios, sea states, skies,
//! command logs, and save-state manifests.

pub mod diff;
pub mod fuzz;
pub mod gen_pack;
pub mod verify;

use ron::value::{Number as RonNumber, Value as RonValue};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Diagnostic severity level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
    Error,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Warning => f.write_str("warning"),
            Self::Error => f.write_str("error"),
        }
    }
}

/// Structured diagnostic emitted by `verify`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub file: PathBuf,
    pub path: String,
    pub message: String,
}

impl Diagnostic {
    pub fn error(
        code: &'static str,
        file: impl Into<PathBuf>,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self { code, severity: Severity::Error, file: file.into(), path: path.into(), message: message.into() }
    }

    pub fn warning(
        code: &'static str,
        file: impl Into<PathBuf>,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self { code, severity: Severity::Warning, file: file.into(), path: path.into(), message: message.into() }
    }
}

/// Recognized file kinds for verification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Scenario,
    Sea,
    Sky,
    Recording,
    Save,
    GenericRon,
}

impl FileKind {
    pub fn from_path(path: &Path) -> Self {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.ends_with(".scenario.ron") {
            Self::Scenario
        } else if name.ends_with(".sea.ron") {
            Self::Sea
        } else if name.ends_with(".sky.ron") {
            Self::Sky
        } else if name.ends_with(".recording.ron") || name.ends_with(".commands.ron") {
            Self::Recording
        } else if name.ends_with(".save.ron") {
            Self::Save
        } else {
            Self::GenericRon
        }
    }
}

/// Computes a deterministic canonical SHA-256 hex digest of a parsed `ron::Value`.
///
/// Independent of comments, indentation, whitespace, and map key ordering; encodes
/// IEEE-754 float bits directly so identical semantic scenes always produce identical hashes.
pub fn canonical_ron_sha256(value: &RonValue) -> String {
    let mut hasher = Sha256::new();
    hash_ron_value(value, &mut hasher);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

fn hash_ron_value(value: &RonValue, h: &mut Sha256) {
    match value {
        RonValue::Bool(b) => {
            h.update([b'B', u8::from(*b)]);
        }
        RonValue::Char(c) => {
            h.update([b'C']);
            h.update((*c as u32).to_le_bytes());
        }
        RonValue::Number(n) => {
            h.update([b'N']);
            match n {
                RonNumber::I8(v) => h.update(i64::from(*v).to_le_bytes()),
                RonNumber::I16(v) => h.update(i64::from(*v).to_le_bytes()),
                RonNumber::I32(v) => h.update(i64::from(*v).to_le_bytes()),
                RonNumber::I64(v) => h.update(v.to_le_bytes()),
                RonNumber::U8(v) => h.update(u64::from(*v).to_le_bytes()),
                RonNumber::U16(v) => h.update(u64::from(*v).to_le_bytes()),
                RonNumber::U32(v) => h.update(u64::from(*v).to_le_bytes()),
                RonNumber::U64(v) => h.update(v.to_le_bytes()),
                RonNumber::F32(v) => {
                    let f = f64::from(v.get());
                    let bits = if f == 0.0 { 0.0f64.to_bits() } else { f.to_bits() };
                    h.update([b'F']);
                    h.update(bits.to_le_bytes());
                }
                RonNumber::F64(v) => {
                    let f = v.get();
                    let bits = if f == 0.0 { 0.0f64.to_bits() } else { f.to_bits() };
                    h.update([b'F']);
                    h.update(bits.to_le_bytes());
                }
                _ => {
                    h.update(format!("{n:?}").as_bytes());
                }
            }
        }
        RonValue::String(s) => {
            h.update([b'S']);
            h.update((s.len() as u64).to_le_bytes());
            h.update(s.as_bytes());
        }
        RonValue::Bytes(bytes) => {
            h.update([b'Y']);
            h.update((bytes.len() as u64).to_le_bytes());
            h.update(bytes);
        }
        RonValue::Unit => {
            h.update([b'U']);
        }
        RonValue::Option(None) => {
            h.update([b'O', 0]);
        }
        RonValue::Option(Some(inner)) => {
            h.update([b'O', 1]);
            hash_ron_value(inner, h);
        }
        RonValue::Seq(items) => {
            h.update([b'[']);
            h.update((items.len() as u64).to_le_bytes());
            for item in items {
                hash_ron_value(item, h);
            }
            h.update([b']']);
        }
        RonValue::Map(map) => {
            h.update([b'{']);
            let mut entries: Vec<(String, &RonValue, &RonValue)> =
                map.iter().map(|(k, v)| (canonical_key_sort_str(k), k, v)).collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            h.update((entries.len() as u64).to_le_bytes());
            for (_, k, v) in entries {
                hash_ron_value(k, h);
                hash_ron_value(v, h);
            }
            h.update([b'}']);
        }
    }
}

fn canonical_key_sort_str(k: &RonValue) -> String {
    match k {
        RonValue::String(s) => s.clone(),
        other => format!("{other:?}"),
    }
}

/// Recursively collects `.ron` files under `path` (or returns `[path]` if it is a file).
pub fn collect_ron_targets(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_file() {
            out.push(p.clone());
        } else if p.is_dir() {
            walk_ron(p, &mut out);
        }
    }
    out.sort();
    out
}

fn walk_ron(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut items: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    items.sort();
    for path in items {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if path.is_dir() {
            if matches!(name, ".git" | "target" | "node_modules" | "vendor" | "out") {
                continue;
            }
            walk_ron(&path, out);
        } else if path.is_file()
            && (name.ends_with(".scenario.ron")
                || name.ends_with(".sea.ron")
                || name.ends_with(".sky.ron")
                || name.ends_with(".recording.ron")
                || name.ends_with(".commands.ron")
                || name.ends_with(".save.ron"))
        {
            out.push(path);
        }
    }
}
