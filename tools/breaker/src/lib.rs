//! `breaker`: deterministic adversarial scene generator, invariant checker, automatic delta-minimizer,
//! and open-fault diagnostic suite for `eng-physics`, `eng-ocean`, `eng-env`, and `eng-sim`.

pub mod checks;
pub mod repro;
pub mod rng;
pub mod runner;
pub mod scenes;
pub mod shrink;
