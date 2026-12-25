//! Standalone surface noise trial for Milestone 2 Gate 3 (M1 speed).
//!
//! Compares the baseline 8-corner hash `rough_noise` in `crates/eng-bevy/src/surface/surface.wesl`
//! against a periodic `64^3` `R8Unorm` 3D texture noise (with and without octave fadeout skipping)
//! on a 20 m ship plank wall at `0.3 m`, `2 m`, and `20 m`.

pub mod gpu;
pub mod noise_tex;
pub mod scene;
pub mod shaders;
pub mod stats;
