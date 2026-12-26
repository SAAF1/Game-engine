//! Strips `#[cfg(test)]` items and `#![cfg(test)]` files from a token stream so unit-test-only
//! code does not trigger false positives when auditing production simulation paths.

use crate::lexer::{Token, TokenKind};

/// Returns all tokens outside `#[cfg(test)]` / `#![cfg(test)]` blocks.
pub fn strip_cfg_test(tokens: &[Token]) -> Vec<Token> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0usize;
    let n = tokens.len();

    while i < n {
        // Check for inner attribute `#![cfg(...)]` (whole file is test-only).
        if tokens[i].kind == TokenKind::Pound
            && i + 2 < n
            && tokens[i + 1].kind == TokenKind::Bang
            && tokens[i + 2].kind == TokenKind::LBracket
            && let Some(end_bracket) = find_matching_bracket(tokens, i + 2)
        {
            if attr_is_cfg_test(&tokens[i + 3..end_bracket]) {
                return Vec::new();
            }
            out.extend_from_slice(&tokens[i..=end_bracket]);
            i = end_bracket + 1;
            continue;
        }

        // Check for outer attribute `#[cfg(test)]` (or `#[cfg(all(test, ...))]`).
        if tokens[i].kind == TokenKind::Pound
            && i + 1 < n
            && tokens[i + 1].kind == TokenKind::LBracket
            && let Some(end_bracket) = find_matching_bracket(tokens, i + 1)
            && attr_is_cfg_test(&tokens[i + 2..end_bracket])
        {
            i = skip_annotated_item(tokens, end_bracket + 1);
            continue;
        }

        out.push(tokens[i].clone());
        i += 1;
    }

    out
}

/// Checks whether the tokens inside `#[ ... ]` represent a `cfg(...)` predicate requiring `test`
/// (e.g., `cfg(test)`, `cfg(all(test, feature = "..."))`), while NOT treating `cfg(not(test))` as test-only.
fn attr_is_cfg_test(inner: &[Token]) -> bool {
    if inner.len() < 4 {
        return false;
    }
    let TokenKind::Ident(ref name) = inner[0].kind else {
        return false;
    };
    if name != "cfg" || inner[1].kind != TokenKind::LParen {
        return false;
    }
    let Some(close) = find_matching_paren(inner, 1) else {
        return false;
    };
    contains_positive_test(&inner[2..close])
}

/// Returns true if a cfg predicate slice contains `test` as a required condition (not under `not(...)` or `any(...)`).
fn contains_positive_test(pred: &[Token]) -> bool {
    let mut i = 0usize;
    while i < pred.len() {
        if let TokenKind::Ident(ref id) = pred[i].kind {
            if id == "test" {
                return true;
            }
            if (id == "not" || id == "any")
                && i + 1 < pred.len()
                && pred[i + 1].kind == TokenKind::LParen
                && let Some(close) = find_matching_paren(pred, i + 1)
            {
                i = close + 1;
                continue;
            }
            if id == "all"
                && i + 1 < pred.len()
                && pred[i + 1].kind == TokenKind::LParen
                && let Some(close) = find_matching_paren(pred, i + 1)
            {
                if contains_positive_test(&pred[i + 2..close]) {
                    return true;
                }
                i = close + 1;
                continue;
            }
        }
        i += 1;
    }
    false
}

/// Skips any additional stacked outer attributes (`#[...]`) and then skips the following Rust item
/// (ending at either its balanced `{ ... }` body or a terminating `;`).
fn skip_annotated_item(tokens: &[Token], mut i: usize) -> usize {
    let n = tokens.len();

    // Skip stacked outer attributes like `#[cfg(test)] #[allow(dead_code)] mod tests { ... }`
    while i + 1 < n && tokens[i].kind == TokenKind::Pound && tokens[i + 1].kind == TokenKind::LBracket {
        if let Some(end_bracket) = find_matching_bracket(tokens, i + 1) {
            i = end_bracket + 1;
        } else {
            return n;
        }
    }

    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    while i < n {
        match tokens[i].kind {
            TokenKind::LParen => paren_depth += 1,
            TokenKind::RParen => paren_depth = paren_depth.saturating_sub(1),
            TokenKind::LBracket => bracket_depth += 1,
            TokenKind::RBracket => bracket_depth = bracket_depth.saturating_sub(1),
            TokenKind::LBrace if paren_depth == 0 && bracket_depth == 0 => {
                // Skip balanced `{ ... }` block.
                let mut depth = 1usize;
                i += 1;
                while i < n && depth > 0 {
                    match tokens[i].kind {
                        TokenKind::LBrace => depth += 1,
                        TokenKind::RBrace => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                // Trailing semicolon (e.g., `const X: Foo = Foo { ... };` or `static ...;`)
                if i < n && tokens[i].kind == TokenKind::Semi {
                    i += 1;
                }
                return i;
            }
            TokenKind::Semi if paren_depth == 0 && bracket_depth == 0 => {
                return i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    n
}

fn find_matching_bracket(tokens: &[Token], open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(open_idx) {
        match tok.kind {
            TokenKind::LBracket => depth += 1,
            TokenKind::RBracket => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn find_matching_paren(tokens: &[Token], open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(open_idx) {
        match tok.kind {
            TokenKind::LParen => depth += 1,
            TokenKind::RParen => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}
