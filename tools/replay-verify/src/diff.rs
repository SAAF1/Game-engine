//! Semantic structural diff for RON and JSON files, ignoring formatting/comments
//! and reporting path-level numeric deltas against a configurable tolerance.

use ron::value::{Number as RonNumber, Value as RonValue};
use serde::Serialize;
use serde_json::Value as JsonValue;
use std::collections::BTreeMap;
use std::path::Path;

/// Normalized representation shared by RON and JSON inputs for semantic diffing.
#[derive(Clone, Debug)]
pub enum Node {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Seq(Vec<Node>),
    Map(BTreeMap<String, Node>),
}

/// One semantic difference between two documents.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DiffEntry {
    pub path: String,
    pub kind: DiffKind,
    pub left: String,
    pub right: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abs_delta: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rel_delta: Option<f64>,
    pub within_tolerance: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffKind {
    Added,
    Removed,
    TypeMismatch,
    ValueChanged,
    NumericDelta,
    LengthMismatch,
}

/// Result of diffing two documents.
#[derive(Clone, Debug, Serialize)]
pub struct DiffReport {
    pub tolerance: f64,
    pub entries: Vec<DiffEntry>,
    pub passed: bool,
}

/// Loads and diffs two RON or JSON files.
pub fn diff_files(left: &Path, right: &Path, tolerance: f64) -> Result<DiffReport, String> {
    let ltext = std::fs::read_to_string(left).map_err(|e| format!("{}: {e}", left.display()))?;
    let rtext = std::fs::read_to_string(right).map_err(|e| format!("{}: {e}", right.display()))?;
    let lnode = parse_auto(left, &ltext)?;
    let rnode = parse_auto(right, &rtext)?;
    Ok(diff_nodes(&lnode, &rnode, tolerance))
}

/// Parses a file as JSON (if `.json`) or RON otherwise.
pub fn parse_auto(path: &Path, text: &str) -> Result<Node, String> {
    let is_json = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("json"));
    if is_json {
        let v: JsonValue = serde_json::from_str(text).map_err(|e| format!("{}: JSON parse error: {e}", path.display()))?;
        Ok(from_json(&v))
    } else {
        let v: RonValue = ron::from_str(text).map_err(|e| format!("{}: RON parse error: {}", path.display(), e.code))?;
        Ok(from_ron(&v))
    }
}

/// Semantic structural diff between two parsed nodes.
pub fn diff_nodes(left: &Node, right: &Node, tolerance: f64) -> DiffReport {
    let mut entries = Vec::new();
    walk_diff("$", left, right, tolerance, &mut entries);
    let passed = entries.iter().all(|e| e.within_tolerance);
    DiffReport { tolerance, entries, passed }
}

fn walk_diff(path: &str, left: &Node, right: &Node, tol: f64, out: &mut Vec<DiffEntry>) {
    match (left, right) {
        (Node::Null, Node::Null) => {}
        (Node::Bool(a), Node::Bool(b)) => {
            if a != b {
                out.push(DiffEntry {
                    path: path.to_string(),
                    kind: DiffKind::ValueChanged,
                    left: a.to_string(),
                    right: b.to_string(),
                    abs_delta: None,
                    rel_delta: None,
                    within_tolerance: false,
                });
            }
        }
        (Node::Str(a), Node::Str(b)) => {
            if a != b {
                out.push(DiffEntry {
                    path: path.to_string(),
                    kind: DiffKind::ValueChanged,
                    left: a.clone(),
                    right: b.clone(),
                    abs_delta: None,
                    rel_delta: None,
                    within_tolerance: false,
                });
            }
        }
        (Node::Num(a), Node::Num(b)) => {
            if a.to_bits() == b.to_bits() || (*a == 0.0 && *b == 0.0) {
                return;
            }
            let (abs_d, rel_d, ok) = if a.is_finite() && b.is_finite() {
                let d = (a - b).abs();
                let denom = a.abs().max(b.abs());
                let rel = if denom > 0.0 { d / denom } else { 0.0 };
                (Some(d), Some(rel), d <= tol)
            } else {
                (None, None, false)
            };
            if !ok || abs_d.is_some_and(|d| d > 0.0) {
                out.push(DiffEntry {
                    path: path.to_string(),
                    kind: DiffKind::NumericDelta,
                    left: format!("{a}"),
                    right: format!("{b}"),
                    abs_delta: abs_d,
                    rel_delta: rel_d,
                    within_tolerance: ok,
                });
            }
        }
        (Node::Seq(a), Node::Seq(b)) => {
            if a.len() != b.len() {
                out.push(DiffEntry {
                    path: path.to_string(),
                    kind: DiffKind::LengthMismatch,
                    left: format!("len={}", a.len()),
                    right: format!("len={}", b.len()),
                    abs_delta: None,
                    rel_delta: None,
                    within_tolerance: false,
                });
            }
            for i in 0..a.len().min(b.len()) {
                walk_diff(&format!("{path}[{i}]"), &a[i], &b[i], tol, out);
            }
        }
        (Node::Map(a), Node::Map(b)) => {
            for (k, lv) in a {
                let child = format!("{path}.{k}");
                match b.get(k) {
                    Some(rv) => walk_diff(&child, lv, rv, tol, out),
                    None => out.push(DiffEntry {
                        path: child,
                        kind: DiffKind::Removed,
                        left: summarize(lv),
                        right: "<missing>".into(),
                        abs_delta: None,
                        rel_delta: None,
                        within_tolerance: false,
                    }),
                }
            }
            for (k, rv) in b {
                if !a.contains_key(k) {
                    out.push(DiffEntry {
                        path: format!("{path}.{k}"),
                        kind: DiffKind::Added,
                        left: "<missing>".into(),
                        right: summarize(rv),
                        abs_delta: None,
                        rel_delta: None,
                        within_tolerance: false,
                    });
                }
            }
        }
        _ => out.push(DiffEntry {
            path: path.to_string(),
            kind: DiffKind::TypeMismatch,
            left: summarize(left),
            right: summarize(right),
            abs_delta: None,
            rel_delta: None,
            within_tolerance: false,
        }),
    }
}

fn summarize(n: &Node) -> String {
    match n {
        Node::Null => "null".into(),
        Node::Bool(b) => b.to_string(),
        Node::Num(x) => format!("{x}"),
        Node::Str(s) => format!("{s:?}"),
        Node::Seq(s) => format!("[len={}]", s.len()),
        Node::Map(m) => format!("{{keys={}}}", m.len()),
    }
}

fn from_json(v: &JsonValue) -> Node {
    match v {
        JsonValue::Null => Node::Null,
        JsonValue::Bool(b) => Node::Bool(*b),
        JsonValue::Number(n) => Node::Num(n.as_f64().unwrap_or(f64::NAN)),
        JsonValue::String(s) => Node::Str(s.clone()),
        JsonValue::Array(arr) => Node::Seq(arr.iter().map(from_json).collect()),
        JsonValue::Object(obj) => Node::Map(obj.iter().map(|(k, v)| (k.clone(), from_json(v))).collect()),
    }
}

fn from_ron(v: &RonValue) -> Node {
    match v {
        RonValue::Unit | RonValue::Option(None) => Node::Null,
        RonValue::Option(Some(inner)) => from_ron(inner),
        RonValue::Bool(b) => Node::Bool(*b),
        RonValue::Char(c) => Node::Str(c.to_string()),
        RonValue::String(s) => Node::Str(s.clone()),
        RonValue::Bytes(b) => Node::Seq(b.iter().map(|&x| Node::Num(f64::from(x))).collect()),
        RonValue::Number(n) => Node::Num(match n {
            RonNumber::I8(x) => f64::from(*x),
            RonNumber::I16(x) => f64::from(*x),
            RonNumber::I32(x) => f64::from(*x),
            RonNumber::I64(x) => *x as f64,
            RonNumber::U8(x) => f64::from(*x),
            RonNumber::U16(x) => f64::from(*x),
            RonNumber::U32(x) => f64::from(*x),
            RonNumber::U64(x) => *x as f64,
            RonNumber::F32(x) => f64::from(x.get()),
            RonNumber::F64(x) => x.get(),
            _ => f64::NAN,
        }),
        RonValue::Seq(seq) => Node::Seq(seq.iter().map(from_ron).collect()),
        RonValue::Map(map) => Node::Map(
            map.iter()
                .map(|(k, val)| {
                    let ks = match k {
                        RonValue::String(s) => s.clone(),
                        other => format!("{other:?}"),
                    };
                    (ks, from_ron(val))
                })
                .collect(),
        ),
    }
}
