//! Static cross-platform determinism and `libm` auditor for simulation crates.

#![forbid(unsafe_code)]

pub mod audit;
pub mod cfg_test;
pub mod lexer;
pub mod rules;
