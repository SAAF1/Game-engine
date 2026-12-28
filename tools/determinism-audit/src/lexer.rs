//! Minimal, lossless-span Rust tokenizer for static determinism analysis.
//!
//! Properly strips:
//! - Line comments (`//...`, `///...`, `//!...`)
//! - Arbitrarily nested block comments (`/* ... /* ... */ ... */`)
//! - String literals (`"..."`), byte strings (`b"..."`), C-strings (`c"..."`)
//! - Raw strings (`r"..."`, `r#"..."#`, `br#"..."#`, `cr#"..."#`)
//! - Character / byte literals (`'a'`, `'\''`, `b'x'`) without misparsing lifetimes (`'a`, `'static`)

/// Token kinds relevant to static determinism pattern matching.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Ident(String),
    Dot,
    ColonColon,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Pound,
    Bang,
    Semi,
    Comma,
    Other,
}

/// A lexed Rust token with 1-indexed `(line, col)` source position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub col: usize,
}

/// Tokenizes Rust source code into non-comment, non-literal tokens with exact 1-indexed line/column spans.
pub fn tokenize(src: &str) -> Vec<Token> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut tokens = Vec::new();

    let advance_byte = |pos: &mut usize, ln: &mut usize, cl: &mut usize| {
        if bytes[*pos] == b'\n' {
            *ln += 1;
            *cl = 1;
        } else {
            *cl += 1;
        }
        *pos += 1;
    };

    while i < len {
        let b = bytes[i];

        // Whitespace
        if b.is_ascii_whitespace() {
            advance_byte(&mut i, &mut line, &mut col);
            continue;
        }

        // Line comment: //...
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            while i < len && bytes[i] != b'\n' {
                advance_byte(&mut i, &mut line, &mut col);
            }
            continue;
        }

        // Nested block comment: /* ... */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            advance_byte(&mut i, &mut line, &mut col);
            advance_byte(&mut i, &mut line, &mut col);
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    depth += 1;
                    advance_byte(&mut i, &mut line, &mut col);
                    advance_byte(&mut i, &mut line, &mut col);
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    depth -= 1;
                    advance_byte(&mut i, &mut line, &mut col);
                    advance_byte(&mut i, &mut line, &mut col);
                } else {
                    advance_byte(&mut i, &mut line, &mut col);
                }
            }
            continue;
        }

        // Raw string literals: r"...", r#"..."#, br#"..."#, cr#"..."#
        if let Some((prefix_len, hashes)) = match_raw_string_start(bytes, i) {
            let start_line = line;
            let start_col = col;
            for _ in 0..prefix_len {
                advance_byte(&mut i, &mut line, &mut col);
            }
            skip_raw_string_body(bytes, &mut i, &mut line, &mut col, hashes);
            tokens.push(Token { kind: TokenKind::Other, line: start_line, col: start_col });
            continue;
        }

        // Byte / C string literal: b"...", c"..."
        if (b == b'b' || b == b'c') && i + 1 < len && bytes[i + 1] == b'"' {
            let start_line = line;
            let start_col = col;
            advance_byte(&mut i, &mut line, &mut col);
            skip_quoted_string(bytes, &mut i, &mut line, &mut col);
            tokens.push(Token { kind: TokenKind::Other, line: start_line, col: start_col });
            continue;
        }

        // Byte char literal: b'...'
        if b == b'b' && i + 1 < len && bytes[i + 1] == b'\'' {
            let start_line = line;
            let start_col = col;
            advance_byte(&mut i, &mut line, &mut col);
            if try_skip_char_literal(bytes, &mut i, &mut col) {
                tokens.push(Token { kind: TokenKind::Other, line: start_line, col: start_col });
                continue;
            }
        }

        // Normal string literal: "..."
        if b == b'"' {
            let start_line = line;
            let start_col = col;
            skip_quoted_string(bytes, &mut i, &mut line, &mut col);
            tokens.push(Token { kind: TokenKind::Other, line: start_line, col: start_col });
            continue;
        }

        // Char literal vs lifetime: 'x', '\'', '\u{...}' vs 'a / 'static
        if b == b'\'' {
            let start_line = line;
            let start_col = col;
            if try_skip_char_literal(bytes, &mut i, &mut col) {
                tokens.push(Token { kind: TokenKind::Other, line: start_line, col: start_col });
            } else {
                // Lifetime: skip leading `'` and following identifier bytes.
                advance_byte(&mut i, &mut line, &mut col);
                while i < len && is_ident_continue(bytes[i]) {
                    advance_byte(&mut i, &mut line, &mut col);
                }
                tokens.push(Token { kind: TokenKind::Other, line: start_line, col: start_col });
            }
            continue;
        }

        // Raw identifier: r#ident
        if b == b'r' && i + 2 < len && bytes[i + 1] == b'#' && is_ident_start(bytes[i + 2]) {
            let start_line = line;
            let start_col = col;
            advance_byte(&mut i, &mut line, &mut col);
            advance_byte(&mut i, &mut line, &mut col);
            let ident_start = i;
            while i < len && is_ident_continue(bytes[i]) {
                advance_byte(&mut i, &mut line, &mut col);
            }
            let ident = src[ident_start..i].to_string();
            tokens.push(Token { kind: TokenKind::Ident(ident), line: start_line, col: start_col });
            continue;
        }

        // Identifier or keyword
        if is_ident_start(b) {
            let start_line = line;
            let start_col = col;
            let ident_start = i;
            while i < len && is_ident_continue(bytes[i]) {
                advance_byte(&mut i, &mut line, &mut col);
            }
            let ident = src[ident_start..i].to_string();
            tokens.push(Token { kind: TokenKind::Ident(ident), line: start_line, col: start_col });
            continue;
        }

        // Numeric literal (consume whole number including scientific notation & type suffix so `.` in `1.0` doesn't split falsely)
        if b.is_ascii_digit() {
            let start_line = line;
            let start_col = col;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                advance_byte(&mut i, &mut line, &mut col);
            }
            // Decimal point only when followed by digit (NOT `1.sin()` or `1..2`!)
            if i + 1 < len && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
                advance_byte(&mut i, &mut line, &mut col);
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    if (bytes[i] == b'e' || bytes[i] == b'E')
                        && i + 1 < len
                        && (bytes[i + 1] == b'+' || bytes[i + 1] == b'-')
                    {
                        advance_byte(&mut i, &mut line, &mut col);
                    }
                    advance_byte(&mut i, &mut line, &mut col);
                }
            }
            tokens.push(Token { kind: TokenKind::Other, line: start_line, col: start_col });
            continue;
        }

        // Punctuation
        let start_line = line;
        let start_col = col;
        let kind = match b {
            b'.' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::Dot
            }
            b':' if i + 1 < len && bytes[i + 1] == b':' => {
                advance_byte(&mut i, &mut line, &mut col);
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::ColonColon
            }
            b'(' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::LParen
            }
            b')' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::RParen
            }
            b'{' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::LBrace
            }
            b'}' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::RBrace
            }
            b'[' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::LBracket
            }
            b']' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::RBracket
            }
            b'#' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::Pound
            }
            b'!' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::Bang
            }
            b';' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::Semi
            }
            b',' => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::Comma
            }
            _ => {
                advance_byte(&mut i, &mut line, &mut col);
                TokenKind::Other
            }
        };
        tokens.push(Token { kind, line: start_line, col: start_col });
    }

    tokens
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b >= 0x80
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

/// Checks if `bytes[i..]` starts a raw string (`r"`, `r#"`, `br#"`, `cr#"`).
/// Returns `(prefix_bytes_including_opening_quote, hash_count)`.
fn match_raw_string_start(bytes: &[u8], i: usize) -> Option<(usize, usize)> {
    let len = bytes.len();
    let r_pos = match bytes[i] {
        b'r' => i,
        b'b' | b'c' if i + 1 < len && bytes[i + 1] == b'r' => i + 1,
        _ => return None,
    };
    let mut k = r_pos + 1;
    let mut hashes = 0usize;
    while k < len && bytes[k] == b'#' {
        hashes += 1;
        k += 1;
    }
    if k < len && bytes[k] == b'"' { Some((k - i + 1, hashes)) } else { None }
}

fn skip_raw_string_body(bytes: &[u8], i: &mut usize, line: &mut usize, col: &mut usize, hashes: usize) {
    let len = bytes.len();
    while *i < len {
        let b = bytes[*i];
        if b == b'\n' {
            *line += 1;
            *col = 1;
        } else {
            *col += 1;
        }
        *i += 1;
        if b == b'"' {
            let mut matched = 0usize;
            while matched < hashes && *i + matched < len && bytes[*i + matched] == b'#' {
                matched += 1;
            }
            if matched == hashes {
                for _ in 0..hashes {
                    *col += 1;
                    *i += 1;
                }
                return;
            }
        }
    }
}

fn skip_quoted_string(bytes: &[u8], i: &mut usize, line: &mut usize, col: &mut usize) {
    let len = bytes.len();
    // Skip opening `"`
    *i += 1;
    *col += 1;
    while *i < len {
        let b = bytes[*i];
        if b == b'\\' && *i + 1 < len {
            *i += 1;
            *col += 1;
            if bytes[*i] == b'\n' {
                *line += 1;
                *col = 1;
            } else {
                *col += 1;
            }
            *i += 1;
            continue;
        }
        if b == b'\n' {
            *line += 1;
            *col = 1;
        } else {
            *col += 1;
        }
        *i += 1;
        if b == b'"' {
            return;
        }
    }
}

/// Attempts to parse a Rust char literal starting at `bytes[*i] == b'\''`.
/// Returns `true` and advances past closing `'` if it is a char literal; returns `false` without
/// advancing if it is a lifetime (`'a`, `'static`, etc.).
fn try_skip_char_literal(bytes: &[u8], i: &mut usize, col: &mut usize) -> bool {
    let len = bytes.len();
    let start = *i;
    if start + 2 >= len {
        return false;
    }
    if bytes[start + 1] == b'\\' {
        // Escaped char literal: '\n', '\'', '\x7f', '\u{1234}'
        let mut k = start + 2;
        if k < len {
            k += 1;
        }
        while k < len && bytes[k] != b'\'' && bytes[k] != b'\n' && k - start < 16 {
            k += 1;
        }
        if k < len && bytes[k] == b'\'' {
            *col += k + 1 - start;
            *i = k + 1;
            return true;
        }
        return false;
    }
    // Single-character literal (possibly multi-byte UTF-8 scalar): check next scalar followed by `'`.
    let rest = &bytes[start + 1..];
    let ch_len = utf8_char_len(rest[0]);
    if start + 1 + ch_len < len && bytes[start + 1 + ch_len] == b'\'' && bytes[start + 1] != b'\n' {
        let total = 2 + ch_len;
        *col += total;
        *i = start + total;
        return true;
    }
    false
}

fn utf8_char_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first & 0xE0 == 0xC0 {
        2
    } else if first & 0xF0 == 0xE0 {
        3
    } else {
        4
    }
}
