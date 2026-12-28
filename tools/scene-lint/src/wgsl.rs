//! Comment- and string-aware WGSL/WESL static safety linter.
//!
//! Catches recurring GPU/Metal/SPIR-V pitfalls before shaders reach CI or devices:
//! - `wgsl/reversed-smoothstep`: constant `edge0 >= edge1` (Metal/SPIR-V UB)
//! - `wgsl/unguarded-normalize`: `normalize(...)` on zero-prone expressions (diff, cross, projection)
//! - `wgsl/unguarded-clip-div-w`: perspective divide by `.w` without a zero/near-plane guard
//! - `wgsl/shift-overflow`: constant bit-shift `>= 32` or unbounded dynamic shift amount

use crate::{Finding, LintReport, collect_files, display_rel};
use std::path::Path;

pub const RULE_REVERSED_SMOOTHSTEP: &str = "wgsl/reversed-smoothstep";
pub const RULE_UNGUARDED_NORMALIZE: &str = "wgsl/unguarded-normalize";
pub const RULE_UNGUARDED_CLIP_DIV_W: &str = "wgsl/unguarded-clip-div-w";
pub const RULE_SHIFT_OVERFLOW: &str = "wgsl/shift-overflow";

/// Scans all `.wesl` and `.wgsl` files under `root`.
pub fn lint_shaders_in_dir(root: &Path) -> LintReport {
    let mut files = Vec::new();
    collect_files(root, &mut files);
    let mut report = LintReport::default();
    for path in files {
        let ext = path.extension().and_then(|e| e.to_str());
        if !matches!(ext, Some("wesl" | "wgsl")) {
            continue;
        }
        report.files_checked += 1;
        let rel = display_rel(root, &path);
        match std::fs::read_to_string(&path) {
            Ok(src) => report.findings.extend(lint_shader_source(&rel, &src)),
            Err(err) => {
                report.findings.push(Finding::error("wgsl/read-error", rel, 1, format!("failed to read shader: {err}")))
            }
        }
    }
    report
}

/// Lints a single WGSL/WESL source string.
pub fn lint_shader_source(file: &Path, source: &str) -> Vec<Finding> {
    let cleaned = strip_comments_and_strings(source);
    let lines: Vec<&str> = cleaned.lines().collect();
    let tokens = tokenize(&cleaned);

    let mut findings = Vec::new();
    check_reversed_smoothstep(file, &tokens, &mut findings);
    check_unguarded_normalize(file, &tokens, &lines, &mut findings);
    check_unguarded_clip_div_w(file, &tokens, &lines, &mut findings);
    check_shift_overflow(file, &tokens, &lines, &mut findings);
    findings
}

/// Strips `//` line comments, nested `/* ... */` block comments, and `"..."` strings
/// while preserving `\n` characters so 1-based line numbers remain exact.
fn strip_comments_and_strings(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut block_depth = 0usize;
    let mut in_line_comment = false;
    let mut in_string = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_line_comment {
            if b == b'\n' {
                in_line_comment = false;
                out.push('\n');
            } else {
                out.push(' ');
            }
            i += 1;
            continue;
        }
        if block_depth > 0 {
            if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                block_depth += 1;
                out.push_str("  ");
                i += 2;
            } else if b == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                block_depth -= 1;
                out.push_str("  ");
                i += 2;
            } else {
                out.push(if b == b'\n' { '\n' } else { ' ' });
                i += 1;
            }
            continue;
        }
        if in_string {
            if b == b'\\' && i + 1 < bytes.len() {
                out.push(' ');
                out.push(if bytes[i + 1] == b'\n' { '\n' } else { ' ' });
                i += 2;
            } else if b == b'"' {
                in_string = false;
                out.push(' ');
                i += 1;
            } else {
                out.push(if b == b'\n' { '\n' } else { ' ' });
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            in_line_comment = true;
            out.push_str("  ");
            i += 2;
        } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            block_depth = 1;
            out.push_str("  ");
            i += 2;
        } else if b == b'"' {
            in_string = true;
            out.push(' ');
            i += 1;
        } else {
            // Preserve UTF-8 characters faithfully.
            let ch = src[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum TokKind {
    Ident,
    Number,
    Punct,
}

#[derive(Clone, Debug)]
struct Token<'a> {
    kind: TokKind,
    text: &'a str,
    line: usize,
}

fn tokenize(src: &str) -> Vec<Token<'_>> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    let mut line = 1usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Identifiers
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(Token { kind: TokKind::Ident, text: &src[start..i], line });
            continue;
        }
        // Numeric literals (hex, int, float with optional exponent and type suffix)
        if b.is_ascii_digit() || (b == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit()) {
            let start = i;
            if b == b'0' && i + 1 < bytes.len() && matches!(bytes[i + 1], b'x' | b'X') {
                i += 2;
                while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                    i += 1;
                }
            } else {
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'.' {
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                if i < bytes.len() && matches!(bytes[i], b'e' | b'E') {
                    i += 1;
                    if i < bytes.len() && matches!(bytes[i], b'+' | b'-') {
                        i += 1;
                    }
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            if i < bytes.len() && matches!(bytes[i], b'u' | b'i' | b'f' | b'h') {
                i += 1;
            }
            tokens.push(Token { kind: TokKind::Number, text: &src[start..i], line });
            continue;
        }
        // Multi-char punctuation
        if i + 1 < bytes.len() {
            let two = &src[i..i + 2];
            if matches!(two, "<<" | ">>" | "<=" | ">=" | "==" | "!=" | "&&" | "||" | "->" | "+=" | "-=" | "*=" | "/=") {
                tokens.push(Token { kind: TokKind::Punct, text: two, line });
                i += 2;
                continue;
            }
        }
        let ch = src[i..].chars().next().unwrap_or(' ');
        tokens.push(Token { kind: TokKind::Punct, text: &src[i..i + ch.len_utf8()], line });
        i += ch.len_utf8();
    }
    tokens
}

/// Finds the matching `)` for an opening `(` at `open_idx`.
fn find_matching_paren(tokens: &[Token<'_>], open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(open_idx) {
        if tok.text == "(" {
            depth += 1;
        } else if tok.text == ")" {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

/// Splits a slice of tokens inside `(...)` on top-level commas.
fn split_top_level_args<'a>(inner: &'a [Token<'a>]) -> Vec<&'a [Token<'a>]> {
    let mut args = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, tok) in inner.iter().enumerate() {
        match tok.text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            "," if depth == 0 => {
                args.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < inner.len() {
        args.push(&inner[start..]);
    }
    args
}

/// Evaluates a constant scalar expression (literals, parens, unary `+/-`, binary `+ - * /`).
fn eval_const_expr(tokens: &[Token<'_>]) -> Option<f64> {
    let mut pos = 0usize;
    let value = parse_add_sub(tokens, &mut pos)?;
    if pos == tokens.len() && value.is_finite() { Some(value) } else { None }
}

fn parse_add_sub(tokens: &[Token<'_>], pos: &mut usize) -> Option<f64> {
    let mut lhs = parse_mul_div(tokens, pos)?;
    while *pos < tokens.len() {
        match tokens[*pos].text {
            "+" => {
                *pos += 1;
                lhs += parse_mul_div(tokens, pos)?;
            }
            "-" => {
                *pos += 1;
                lhs -= parse_mul_div(tokens, pos)?;
            }
            _ => break,
        }
    }
    Some(lhs)
}

fn parse_mul_div(tokens: &[Token<'_>], pos: &mut usize) -> Option<f64> {
    let mut lhs = parse_unary(tokens, pos)?;
    while *pos < tokens.len() {
        match tokens[*pos].text {
            "*" => {
                *pos += 1;
                lhs *= parse_unary(tokens, pos)?;
            }
            "/" => {
                *pos += 1;
                let rhs = parse_unary(tokens, pos)?;
                if rhs == 0.0 {
                    return None;
                }
                lhs /= rhs;
            }
            _ => break,
        }
    }
    Some(lhs)
}

fn parse_unary(tokens: &[Token<'_>], pos: &mut usize) -> Option<f64> {
    if *pos >= tokens.len() {
        return None;
    }
    match tokens[*pos].text {
        "+" => {
            *pos += 1;
            parse_unary(tokens, pos)
        }
        "-" => {
            *pos += 1;
            Some(-parse_unary(tokens, pos)?)
        }
        "(" => {
            *pos += 1;
            let val = parse_add_sub(tokens, pos)?;
            if tokens.get(*pos)?.text != ")" {
                return None;
            }
            *pos += 1;
            Some(val)
        }
        _ => parse_number_literal(tokens, pos),
    }
}

fn parse_number_literal(tokens: &[Token<'_>], pos: &mut usize) -> Option<f64> {
    let tok = tokens.get(*pos)?;
    if tok.kind != TokKind::Number {
        return None;
    }
    *pos += 1;
    let raw = tok.text.trim_end_matches(['f', 'u', 'i', 'h']);
    if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok().map(|v| v as f64)
    } else {
        raw.parse::<f64>().ok()
    }
}

fn check_reversed_smoothstep(file: &Path, tokens: &[Token<'_>], out: &mut Vec<Finding>) {
    for i in 0..tokens.len() {
        if tokens[i].kind != TokKind::Ident || tokens[i].text != "smoothstep" {
            continue;
        }
        if tokens.get(i + 1).map(|t| t.text) != Some("(") {
            continue;
        }
        let Some(close) = find_matching_paren(tokens, i + 1) else { continue };
        let args = split_top_level_args(&tokens[i + 2..close]);
        if args.len() != 3 {
            continue;
        }
        if let (Some(edge0), Some(edge1)) = (eval_const_expr(args[0]), eval_const_expr(args[1]))
            && edge0 >= edge1
        {
            out.push(Finding::error(
                RULE_REVERSED_SMOOTHSTEP,
                file,
                tokens[i].line,
                format!(
                    "smoothstep({edge0}, {edge1}, ...) has edge0 >= edge1, which is undefined behavior in WGSL/Metal/SPIR-V; use 1.0 - smoothstep({edge1}, {edge0}, ...)"
                ),
            ));
        }
    }
}

fn check_unguarded_normalize(file: &Path, tokens: &[Token<'_>], lines: &[&str], out: &mut Vec<Finding>) {
    for i in 0..tokens.len() {
        if tokens[i].kind != TokKind::Ident || tokens[i].text != "normalize" {
            continue;
        }
        if tokens.get(i + 1).map(|t| t.text) != Some("(") {
            continue;
        }
        let Some(close) = find_matching_paren(tokens, i + 1) else { continue };
        let inner = &tokens[i + 2..close];
        if inner.is_empty() {
            continue;
        }
        if normalize_arg_is_guaranteed_nonzero(inner) || has_nearby_length_guard(lines, tokens[i].line) {
            continue;
        }
        let has_cross = inner.iter().any(|t| t.kind == TokKind::Ident && t.text == "cross");
        let has_dot = inner.iter().any(|t| t.kind == TokKind::Ident && t.text == "dot");
        let has_top_sub = has_top_level_binary_op(inner, "-");
        let has_top_add_two_vecs = is_sum_of_unbiased_vectors(inner);

        if has_cross || (has_top_sub && has_dot) || has_top_sub || has_top_add_two_vecs {
            let reason = if has_cross {
                "cross product can be zero for parallel vectors"
            } else if has_top_sub && has_dot {
                "projection difference can be zero when vectors are collinear"
            } else if has_top_sub {
                "vector difference can be zero when endpoints coincide"
            } else {
                "sum of vectors can cancel to zero when opposing"
            };
            out.push(Finding::warning(
                RULE_UNGUARDED_NORMALIZE,
                file,
                tokens[i].line,
                format!("unguarded normalize(...): {reason} (produces NaN)"),
            ));
        }
    }
}

fn normalize_arg_is_guaranteed_nonzero(inner: &[Token<'_>]) -> bool {
    // Explicit epsilon or safe-length fallback inside the argument (e.g. `+ vec2(1e-6)` or `select(...)`).
    if inner.iter().any(|t| {
        (t.kind == TokKind::Number && (t.text.contains("e-") || t.text.contains("E-")))
            || (t.kind == TokKind::Ident && matches!(t.text, "select" | "max"))
    }) {
        return true;
    }
    // `vec2/3/4(...)` constructor where at least one top-level component is a non-zero constant literal
    // (e.g. `normalize(vec3(-slope.x, 1.0, -slope.y))`).
    if matches!(inner.first().map(|t| t.text), Some("vec2" | "vec3" | "vec4"))
        && inner.get(1).map(|t| t.text) == Some("(")
        && let Some(close) = find_matching_paren(inner, 1)
        && close + 1 == inner.len()
    {
        let comps = split_top_level_args(&inner[2..close]);
        if comps.iter().any(|c| eval_const_expr(c).is_some_and(|v| v != 0.0)) {
            return true;
        }
    }
    // Adding a non-zero constant vector literal directly: `a + vec3(0.0, 0.5, 0.0)`
    for (idx, tok) in inner.iter().enumerate() {
        if matches!(tok.text, "vec2" | "vec3" | "vec4")
            && inner.get(idx + 1).map(|t| t.text) == Some("(")
            && let Some(close) = find_matching_paren(inner, idx + 1)
        {
            let comps = split_top_level_args(&inner[idx + 2..close]);
            if comps.iter().all(|c| eval_const_expr(c).is_some())
                && comps.iter().any(|c| eval_const_expr(c).is_some_and(|v| v != 0.0))
            {
                return true;
            }
        }
    }
    false
}

fn has_nearby_length_guard(lines: &[&str], line_1based: usize) -> bool {
    let idx = line_1based.saturating_sub(1);
    let start = idx.saturating_sub(2);
    let end = (idx + 1).min(lines.len());
    for l in &lines[start..end] {
        if (l.contains("length(") || l.contains("dot("))
            && (l.contains('>') || l.contains('<') || l.contains("max(") || l.contains("select("))
        {
            return true;
        }
    }
    false
}

fn has_top_level_binary_op(tokens: &[Token<'_>], op: &str) -> bool {
    let mut depth = 0usize;
    for (i, tok) in tokens.iter().enumerate() {
        match tok.text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            t if depth == 0 && t == op && i > 0 => {
                // Exclude unary `-` after an operator or open paren.
                let prev = &tokens[i - 1];
                if prev.kind != TokKind::Punct || matches!(prev.text, ")" | "]") {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Detects `normalize(a + b)` where both sides are vector expressions without constant bias
/// (e.g. `normalize(p.world_normal + round)`).
fn is_sum_of_unbiased_vectors(inner: &[Token<'_>]) -> bool {
    if !has_top_level_binary_op(inner, "+") {
        return false;
    }
    // Must contain at least two identifiers (e.g. two vector terms that can oppose each other).
    let ident_count = inner.iter().filter(|t| t.kind == TokKind::Ident).count();
    ident_count >= 2
}

fn check_unguarded_clip_div_w(file: &Path, tokens: &[Token<'_>], lines: &[&str], out: &mut Vec<Finding>) {
    for i in 1..tokens.len() {
        if tokens[i].text != "/" {
            continue;
        }
        // Check RHS: `<ident>.w`
        let Some(rhs_ident) = tokens.get(i + 1).filter(|t| t.kind == TokKind::Ident) else { continue };
        if tokens.get(i + 2).map(|t| t.text) != Some(".") || tokens.get(i + 3).map(|t| t.text) != Some("w") {
            continue;
        }
        // Check LHS: `<same_ident>.<swizzle>` (e.g. `clip.z / clip.w`, `now.xy / now.w`, `place.xyz / place.w`)
        let lhs_matches = i >= 3
            && tokens[i - 2].text == "."
            && tokens[i - 3].kind == TokKind::Ident
            && tokens[i - 3].text == rhs_ident.text
            && matches!(tokens[i - 1].text, "x" | "y" | "z" | "xy" | "xyz");
        if !lhs_matches {
            continue;
        }
        // Check if guarded on the same or preceding 2 lines (e.g., `clip.w > 0.0`, `abs(clip.w) >`).
        let guard_needle = format!("{}.w", rhs_ident.text);
        let idx = tokens[i].line.saturating_sub(1);
        let start = idx.saturating_sub(2);
        let end = (idx + 1).min(lines.len());
        let guarded = lines[start..end].iter().any(|l| {
            l.contains(&guard_needle)
                && (l.contains("> 0")
                    || l.contains(">= ")
                    || l.contains("!= 0")
                    || l.contains("abs(")
                    || l.contains("max("))
        });
        if !guarded {
            out.push(Finding::warning(
                RULE_UNGUARDED_CLIP_DIV_W,
                file,
                tokens[i].line,
                format!(
                    "unguarded perspective divide `{}.{} / {}.w` without checking `abs({}.w) > eps` or `{}.w > 0.0`",
                    rhs_ident.text,
                    tokens[i - 1].text,
                    rhs_ident.text,
                    rhs_ident.text,
                    rhs_ident.text
                ),
            ));
        }
    }
}

fn check_shift_overflow(file: &Path, tokens: &[Token<'_>], lines: &[&str], out: &mut Vec<Finding>) {
    for i in 0..tokens.len() {
        if !matches!(tokens[i].text, "<<" | ">>") {
            continue;
        }
        let rhs = collect_shift_rhs(tokens, i + 1);
        if rhs.is_empty() {
            continue;
        }
        if let Some(val) = eval_const_expr(rhs) {
            if !(0.0..32.0).contains(&val) {
                out.push(Finding::error(
                    RULE_SHIFT_OVERFLOW,
                    file,
                    tokens[i].line,
                    format!("bit shift `{}` by constant {val} exceeds 32-bit WGSL width (0..32)", tokens[i].text),
                ));
            }
            continue;
        }
        // Dynamic shift amount: allow clearly bounded idioms (`countOneBits`, `min`, `clamp`, `& 31`, `% 32`,
        // or a loop index bounded by `< N` with `N <= 32` in the enclosing `for` header).
        let bounded = rhs.iter().any(|t| {
            (t.kind == TokKind::Ident && matches!(t.text, "min" | "clamp" | "countOneBits"))
                || (t.text == "&" || t.text == "%")
        }) || (rhs.len() == 1
            && rhs[0].kind == TokKind::Ident
            && has_small_for_loop_bound(lines, tokens[i].line, rhs[0].text));
        if !bounded {
            out.push(Finding::warning(
                RULE_SHIFT_OVERFLOW,
                file,
                tokens[i].line,
                format!(
                    "unbounded dynamic bit shift `{}`: WGSL shift counts >= 32 wrap or overflow; clamp with `& 31u` or `min(..., 31u)`",
                    tokens[i].text
                ),
            ));
        }
    }
}

fn has_small_for_loop_bound(lines: &[&str], line_1based: usize, var: &str) -> bool {
    let idx = line_1based.saturating_sub(1);
    let start = idx.saturating_sub(4);
    for l in &lines[start..=idx.min(lines.len().saturating_sub(1))] {
        if !l.contains("for") {
            continue;
        }
        let toks = tokenize(l);
        for w in toks.windows(3) {
            if w[0].kind == TokKind::Ident
                && w[0].text == var
                && matches!(w[1].text, "<" | "<=")
                && let Some(bound) = eval_const_expr(&w[2..3])
            {
                let max_val = if w[1].text == "<" { bound - 1.0 } else { bound };
                if (0.0..32.0).contains(&max_val) {
                    return true;
                }
            }
        }
    }
    false
}

fn collect_shift_rhs<'a>(tokens: &'a [Token<'a>], start: usize) -> &'a [Token<'a>] {
    let mut depth = 0usize;
    let mut end = start;
    while end < tokens.len() {
        let t = tokens[end].text;
        match t {
            "(" | "[" => depth += 1,
            ")" | "]" => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            ";" | "," | "}" | "{" | "&" | "|" | "^" | "&&" | "||" | "==" | "!=" | "<" | ">" | "<=" | ">=" | "="
            | "+=" | "-=" | "*=" | "/="
                if depth == 0 =>
            {
                break;
            }
            _ => {}
        }
        end += 1;
    }
    &tokens[start..end]
}
