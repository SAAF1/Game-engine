#![forbid(unsafe_code)]
//! Deterministic locomotion animation graph, distance-driven movement phase,
//! moving-frame foot-locking, and analytical 2-bone IK solver.
//!
//! Zero Bevy dependency and pure `libm` floating-point math for bit-exact replay.
//!
//! The `math`, `two_bone`, and `foot_lock` modules are copied and adapted from
//! `origin/gemini/hold-eng-ik` commit `84c5b29628f7efac1c30921011753b67bf3eba90`.

pub mod error;
pub mod foot_lock;
pub mod graph;
pub mod math;
pub mod movement;
pub mod pose;
pub mod two_bone;

pub use error::AnimError;
pub use foot_lock::{
    CharacterMotion, FootLockConfig, FootSolver, Gate6Metrics, GroundHit, LowerBodySolution, MovingFrame, SolvedFoot,
    Stance, align_foot_to_normal, required_pelvis_drop_for_leg,
};
pub use graph::{AnimConfig, AnimController, AnimState, AnimStepOutput, BodyInput, FIXED_DT, STATE_SCHEMA_VERSION};
pub use movement::{Movement, MovementDesc, MovementSet, PhaseDriver, StanceInterval};
pub use pose::{BodyPose, Joint, JointTransform, PoseJump, interpolate_poses, measure_pose_jump};
pub use two_bone::{DEFAULT_SOFT_LIMIT_RATIO, TwoBoneChain, TwoBoneSolution, soft_effective_reach, solve_two_bone_ik};
