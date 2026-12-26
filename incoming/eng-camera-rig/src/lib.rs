//! Pure-Rust, zero-Bevy, `libm`-only deterministic `f64` gameplay and cinematic camera rig.
//!
//! Features:
//! - Floating-origin `f64` coordinates (tested at 100+ km with zero precision loss)
//! - Six camera modes (`OverShoulder`, `DeckHorizonLock`, `Orbit`, `Spyglass`, `FlightChase`, `SplineRail`)
//! - Smooth $C^2$ quintic mode transitions
//! - Exact closed-form analytical spring-damper inertia (unconditionally stable, sub-step invariant)
//! - Pluggable obstacle whisker / boom-arm clamping (`CameraObstacleQuery`)
//! - Deterministic trauma-based shake and impulse recoil with RON save/restore

#![forbid(unsafe_code)]

mod error;
mod math;
mod mode;
mod obstacle;
mod rig;
mod shake;
mod spline;
mod spring;

pub use error::{CameraError, MAX_RON_BYTES, MAX_RON_DEPTH};
pub use math::{Pose, Quat, Vec3, smootherstep_c2, wrap_angle_rad};
pub use mode::{
    CameraMode, CameraPresetBank, CameraRigConfig, DeckHorizonConfig, FlightChaseConfig, OrbitConfig,
    OverShoulderConfig, SplineRailConfig, SpyglassConfig,
};
pub use obstacle::{BoomArmConfig, BoomArmState, CameraObstacleQuery, NoObstacles, ObstacleHit};
pub use rig::{CameraOutput, CameraRig, RenderPose, TargetState};
pub use shake::{ShakeConfig, ShakeOffset, ShakeState, smooth_noise_1d};
pub use spline::{RailWrap, SplineKey, SplineRail, SplineSample};
pub use spring::{ScalarSpring, SpringCoeffs, SpringParams, Vec3Spring};
