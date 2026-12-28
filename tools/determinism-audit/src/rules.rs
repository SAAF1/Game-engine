//! Determinism violation rules and token-pattern detectors for cross-CPU bit-exact simulation.

use crate::cfg_test::strip_cfg_test;
use crate::lexer::{Token, TokenKind, tokenize};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Category of cross-platform determinism hazard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Category {
    /// OS `libm`-backed `std` float methods/functions (`sin`, `cos`, `exp`, `ln`, `powf`, etc.).
    StdTranscendental,
    /// `glam` trig/quaternion/matrix operations that dispatch to OS `std` unless `glam/libm` is enabled.
    GlamStdTrig,
    /// Workspace or crate `Cargo.toml` declares `glam` without the `"libm"` feature.
    GlamMissingLibmFeature,
    /// Hash-randomized collections (`HashMap`, `HashSet`, `RandomState`) whose iteration order varies per run/CPU.
    NonDeterministicCollection,
    /// Wall-clock timers, OS entropy, or unordered parallel reductions (`Instant::now`, `SystemTime::now`, `thread_rng`, `rayon`).
    WallClockOrEntropy,
    /// Hardware fused multiply-add (`mul_add`), which rounds differently across FMA vs non-FMA targets.
    HardwareFma,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StdTranscendental => "std-transcendental",
            Self::GlamStdTrig => "glam-std-trig",
            Self::GlamMissingLibmFeature => "glam-missing-libm",
            Self::NonDeterministicCollection => "nondet-collection",
            Self::WallClockOrEntropy => "wall-clock-or-entropy",
            Self::HardwareFma => "hardware-fma",
        }
    }
}

/// Severity of a determinism finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    /// Directly causes bit drift across x86_64 vs ARM64 or across runs.
    Error,
    /// Context-dependent hazard (e.g., wall-clock telemetry or FMA rounding sensitivity).
    Warning,
}

/// One detected determinism finding at a concrete `file:line:col`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub crate_name: String,
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub category: Category,
    pub severity: Severity,
    pub symbol: String,
    pub snippet: String,
    pub remediation: String,
}

/// `std` float transcendental methods whose rounding/ULP behavior differs between glibc, musl, macOS libSystem, and MSVC.
pub const STD_TRANSCENDENTAL_METHODS: &[&str] = &[
    "sin", "cos", "tan", "sin_cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh",
    "exp", "exp2", "exp_m1", "ln", "ln_1p", "log", "log2", "log10", "powf", "cbrt", "hypot",
];

/// `glam` methods / associated constructors that call `std` trig unless `glam`'s `"libm"` feature is enabled.
pub const GLAM_TRIG_CALLS: &[&str] = &[
    "angle_between",
    "angle_to",
    "from_rotation_arc",
    "from_rotation_arc_2d",
    "from_rotation_arc_colinear",
    "from_axis_angle",
    "from_euler",
    "from_scaled_axis",
    "from_rotation_x",
    "from_rotation_y",
    "from_rotation_z",
    "from_angle",
    "slerp",
    "to_axis_angle",
    "to_euler",
    "to_scaled_axis",
    "rotate_towards",
];

/// Hash-randomized collection/hasher types whose iteration order depends on per-process random seeds.
pub const NONDET_COLLECTION_TYPES: &[&str] = &["HashMap", "HashSet", "RandomState"];

/// Unordered parallel iterator methods from `rayon`.
pub const RAYON_METHODS: &[&str] = &["par_iter", "par_iter_mut", "into_par_iter", "par_chunks", "par_chunks_mut"];

/// Options controlling a single Rust source scan.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScanOptions {
    /// When `true`, `glam` is verified to have the `"libm"` feature enabled, so `GlamStdTrig` is suppressed.
    pub glam_libm_enabled: bool,
}

/// Scans a single Rust source file (stripping comments, string literals, and `#[cfg(test)]` items).
pub fn scan_rust_source(crate_name: &str, file_path: &str, src: &str, options: ScanOptions) -> Vec<Finding> {
    let raw_tokens = tokenize(src);
    let tokens = strip_cfg_test(&raw_tokens);
    let lines: Vec<&str> = src.lines().collect();

    let mut findings = Vec::new();
    let mut seen: BTreeSet<(usize, Category, String)> = BTreeSet::new();

    let mut record = |tok: &Token, category: Category, severity: Severity, symbol: String, remediation: String| {
        if seen.insert((tok.line, category, symbol.clone())) {
            let snippet = lines.get(tok.line.saturating_sub(1)).map_or("", |l| l.trim()).to_string();
            findings.push(Finding {
                crate_name: crate_name.to_string(),
                file: file_path.to_string(),
                line: tok.line,
                col: tok.col,
                category,
                severity,
                symbol,
                snippet,
                remediation,
            });
        }
    };

    let n = tokens.len();
    for i in 0..n {
        let TokenKind::Ident(ref name) = tokens[i].kind else {
            continue;
        };
        let prev = i.checked_sub(1).map(|idx| &tokens[idx].kind);
        let prev2 = i.checked_sub(2).map(|idx| &tokens[idx].kind);
        let next = tokens.get(i + 1).map(|t| &t.kind);
        let next2 = tokens.get(i + 2).map(|t| &t.kind);

        // Skip function declarations (`fn sin(...)`, `fn slerp(...)`).
        if matches!(prev, Some(TokenKind::Ident(kw)) if kw == "fn") {
            continue;
        }

        // 1. OS-libm `std` float transcendental methods (`.sin(`, `f64::sin(`, `f32::sin(`).
        if STD_TRANSCENDENTAL_METHODS.contains(&name.as_str()) && matches!(next, Some(TokenKind::LParen)) {
            if matches!(prev, Some(TokenKind::Dot)) {
                let rem = libm_remediation(name);
                record(&tokens[i], Category::StdTranscendental, Severity::Error, format!(".{name}()"), rem);
                continue;
            }
            if matches!(prev, Some(TokenKind::ColonColon))
                && matches!(prev2, Some(TokenKind::Ident(ty)) if ty == "f64" || ty == "f32")
            {
                let rem = libm_remediation(name);
                let ty = match prev2 {
                    Some(TokenKind::Ident(t)) => t.as_str(),
                    _ => "f64",
                };
                record(&tokens[i], Category::StdTranscendental, Severity::Error, format!("{ty}::{name}()"), rem);
                continue;
            }
        }

        // 2. `glam` methods/constructors calling `std` trig when `glam/libm` is disabled.
        if !options.glam_libm_enabled
            && GLAM_TRIG_CALLS.contains(&name.as_str())
            && matches!(next, Some(TokenKind::LParen))
        {
            let is_method = matches!(prev, Some(TokenKind::Dot));
            let is_non_libm_path = matches!(prev, Some(TokenKind::ColonColon))
                && !matches!(prev2, Some(TokenKind::Ident(ns)) if ns == "libm");
            if is_method || is_non_libm_path {
                let prefix = if is_method { "." } else { "::" };
                record(
                    &tokens[i],
                    Category::GlamStdTrig,
                    Severity::Error,
                    format!("{prefix}{name}()"),
                    "Enable `glam` feature `\"libm\"` in root Cargo.toml (or replace with pure `libm::*` math)".into(),
                );
                continue;
            }
        }

        // 3. Hardware FMA (`x.mul_add(a, b)` or `f64::mul_add(...)` / `f32::mul_add(...)`).
        if name == "mul_add" && matches!(next, Some(TokenKind::LParen)) {
            let is_method = matches!(prev, Some(TokenKind::Dot));
            let is_float_path = matches!(prev, Some(TokenKind::ColonColon))
                && matches!(prev2, Some(TokenKind::Ident(ty)) if ty == "f64" || ty == "f32");
            if is_method || is_float_path {
                record(
                    &tokens[i],
                    Category::HardwareFma,
                    Severity::Error,
                    if is_method { ".mul_add()".into() } else { "mul_add()".into() },
                    "Replace hardware `mul_add` with explicit `a * b + c` or software `libm::fma(a, b, c)`".into(),
                );
                continue;
            }
        }

        // 4. Non-deterministic hash collections (`HashMap`, `HashSet`, `RandomState`).
        if NONDET_COLLECTION_TYPES.contains(&name.as_str()) && !matches!(prev, Some(TokenKind::Dot)) {
            let replacement = match name.as_str() {
                "HashMap" => "BTreeMap",
                "HashSet" => "BTreeSet",
                _ => "a deterministic ordered map/set (BTreeMap/BTreeSet) or fixed-seed hasher",
            };
            record(
                &tokens[i],
                Category::NonDeterministicCollection,
                Severity::Error,
                name.clone(),
                format!("Replace `{name}` with `{replacement}` so iteration order is deterministic across runs/CPUs"),
            );
            continue;
        }

        // 5. Wall-clock timers, OS entropy, and unordered `rayon` parallel reductions.
        if (name == "Instant" || name == "SystemTime")
            && matches!(next, Some(TokenKind::ColonColon))
            && matches!(next2, Some(TokenKind::Ident(m)) if m == "now")
        {
            record(
                &tokens[i],
                Category::WallClockOrEntropy,
                Severity::Warning,
                format!("{name}::now"),
                "Remove wall-clock time from simulation logic (use simulation step counter / `DT`); isolate telemetry outside deterministic steps".into(),
            );
            continue;
        }
        if name == "UNIX_EPOCH" || name == "OsRng" || name == "getrandom" {
            record(
                &tokens[i],
                Category::WallClockOrEntropy,
                Severity::Error,
                name.clone(),
                "Replace OS clock/entropy with a deterministic seeded PRNG".into(),
            );
            continue;
        }
        if name == "thread_rng" && matches!(next, Some(TokenKind::LParen)) {
            record(
                &tokens[i],
                Category::WallClockOrEntropy,
                Severity::Error,
                "thread_rng()".into(),
                "Replace `thread_rng()` with an explicit fixed-seed deterministic PRNG".into(),
            );
            continue;
        }
        if name == "rayon" && matches!(next, Some(TokenKind::ColonColon)) {
            record(
                &tokens[i],
                Category::WallClockOrEntropy,
                Severity::Error,
                "rayon::".into(),
                "Avoid unordered `rayon` parallel reductions in deterministic simulation paths".into(),
            );
            continue;
        }
        if RAYON_METHODS.contains(&name.as_str())
            && matches!(prev, Some(TokenKind::Dot))
            && matches!(next, Some(TokenKind::LParen))
        {
            record(
                &tokens[i],
                Category::WallClockOrEntropy,
                Severity::Error,
                format!(".{name}()"),
                "Replace unordered parallel iteration with deterministic sequential or sorted reduction".into(),
            );
            continue;
        }
    }

    findings
}

/// Checks a `Cargo.toml` text for a `glam` dependency declaration missing the `"libm"` feature.
/// Returns `(glam_declared, glam_has_libm, optional_finding)`.
pub fn check_cargo_toml_glam_libm(crate_name: &str, file_path: &str, toml_text: &str) -> (bool, bool, Option<Finding>) {
    let mut declared = false;
    let mut has_libm = false;
    let mut missing_line: Option<(usize, String)> = None;

    for (idx, raw_line) in toml_text.lines().enumerate() {
        let code = raw_line.split('#').next().unwrap_or("").trim();
        if code.is_empty() {
            continue;
        }
        let is_glam_key = code.starts_with("glam ") || code.starts_with("glam=") || code.starts_with("glam.");
        if !is_glam_key {
            continue;
        }
        // Crate inheriting `glam.workspace = true` or `glam = { workspace = true }` delegates features to root Cargo.toml.
        if code.contains("workspace = true") || code.contains("workspace=true") {
            if code.contains("\"libm\"") || code.contains("'libm'") {
                declared = true;
                has_libm = true;
            }
            continue;
        }
        declared = true;
        if code.contains("\"libm\"") || code.contains("'libm'") {
            has_libm = true;
        } else if missing_line.is_none() {
            missing_line = Some((idx + 1, raw_line.trim().to_string()));
        }
    }

    let finding = if declared && !has_libm {
        missing_line.map(|(line, snippet)| Finding {
            crate_name: crate_name.to_string(),
            file: file_path.to_string(),
            line,
            col: 1,
            category: Category::GlamMissingLibmFeature,
            severity: Severity::Error,
            symbol: "glam (missing `libm` feature)".into(),
            snippet,
            remediation: "Add `\"libm\"` to `glam` features (e.g. `glam = { version = \"0.33\", features = [\"f64\", \"libm\", \"serde\"] }`)".into(),
        })
    } else {
        None
    };

    (declared, has_libm, finding)
}

fn libm_remediation(method: &str) -> String {
    let libm_fn = match method {
        "sin_cos" => "libm::sincos(x)",
        "ln" => "libm::log(x)",
        "ln_1p" => "libm::log1p(x)",
        "exp_m1" => "libm::expm1(x)",
        "powf" => "libm::pow(x, y)",
        "log" => "libm::log(x) / libm::log(base)",
        "atan2" => "libm::atan2(y, x)",
        "hypot" => "libm::hypot(x, y)",
        other => return format!("Replace `.{other}()` with `libm::{other}(x)` (or `libm::{other}f` for `f32`)"),
    };
    format!("Replace `.{method}()` with `{libm_fn}` for bit-exact cross-CPU results")
}
