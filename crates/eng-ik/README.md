# eng-ik

Bevy-free, bit-exact deterministic procedural 2-bone limb IK, moving-frame foot-locking, procedural ladder placement, and motion-driven locomotion pose blending.

Implements the pure mathematical core for **Job G5 (Animation)** and **Gate 6 (Feet)** of [`docs/specs/SPEC-M3-any-game.md`](../../docs/specs/SPEC-M3-any-game.md) without any Bevy or renderer dependency, and with zero game-specific vocabulary in any public API (Gate 1).

## Units & Axes

- **SI units throughout:** metres (`m`), seconds (`s`), radians (`rad`).
- **Coordinate system:** right-handed Y-up (`+Y` up, `-Z` forward/north, `+X` right).
- **Precision & determinism:** double precision (`f64`, `glam::DVec3`, `glam::DQuat`) with all transcendentals and quaternion operations routed through pure-Rust `libm` (`libm::sin`, `libm::cos`, `libm::acos`, `libm::atan2`, `libm::sqrt`, `libm::exp`) for bit-exact repeatability across Linux x86_64 and Apple Silicon.
- **Text-only validated configs:** `TwoBoneChain`, `FootLockConfig`, `LadderSpec`, `LocomotionConfig`, and `PoseClip` all derive `Serialize, Deserialize` and provide `from_ron(&str)` + `validate() -> Result<(), IkError>`.

## Public API

| Need | Use |
|---|---|
| Analytical 3D 2-bone limb IK with $C^1$ soft-extension anti-pop damping | `TwoBoneChain`, `TwoBoneSolution`, `solve_two_bone_ik`, `soft_effective_reach` |
| Supporting platform coordinate transform (`eng_core::Pose` compatible) | `MovingFrame`, `GroundHit`, `CharacterMotion` |
| Moving-frame foot-locking, swing clearance arcs, ankle slope alignment, pelvis drop & Gate 6 audit | `FootLockConfig`, `FootSolver`, `FootState`, `LowerBodyInput`, `LowerBodySolution`, `Gate6Metrics` |
| Procedural `50 deg ..= 90 deg` ladder climbing (static or rolling platform) | `LadderSpec`, `ClimbPhase`, `ClimberRig`, `LadderTargets`, `solve_ladder_ik` |
| Motion-driven locomotion state weights (`idle`, `walk`, `run`, `crouch`, `climb`, `airborne`) | `LocomotionConfig`, `LocomotionInput`, `LocomotionWeights`, `LocomotionBlender` |
| Shortest-path SLERP/NLERP skeletal pose blending & upper-body additive masking | `JointTransform`, `PoseClip`, `blend_poses`, `blend_poses_into`, `apply_additive_layer`, `apply_additive_layer_into` |

## Demo & Benchmark

```bash
CARGO_TARGET_DIR=/tmp/cargo-target-eng-ik cargo run --release -p eng-ik --example demo
```

## Textbook & M3 Gate 6 Verification

All 17 unit and integration tests in `src/lib.rs` run in ~10 ms (`cargo test -p eng-ik`):

| Check | Textbook / Gate Requirement | Measured Result |
|---|---|---|
| 2-bone analytical IK (100 3D targets) | Law of cosines, bone length preservation, reach error `< 1e-9 m` | Bone length error `< 1e-12 m`, reach error `< 1e-9 m`, bend angle error `< 1e-11 rad` |
| Soft-extension anti-pop damping | $C^1$ continuity at `soft_limit_ratio = 0.985`, strictly `< L1 + L2`, never snaps to `0.0` | Left/right derivative match at `d_soft` to `< 1e-3`, smooth finite bend even at `10,000 m` target |
| **Gate 6 — Flat ground** (6 s walk) | Planted slide `<= 20 mm`, vertical sink/float `<= 20 mm` | `slide = 0.0000 mm`, `vert = 0.0000 mm`, `pelvis_drop = 0.0 mm` |
| **Gate 6 — Stairs** (`20 cm x 28 cm`, up & down, 600 steps) | Slide `<= 20 mm`, sink/float `<= 20 mm`, pelvis drops on split-step | `slide = 0.0000 mm`, `vert = 0.0000 mm` (independent stair truth `0.0000 mm`), `pelvis_drop = -169.7 mm` |
| **Gate 6 — 30 deg Slope** (up, down, across, 540 steps) | Slide/float `<= 20 mm`, ankle aligned to 30 deg normal, clamped on 90 deg riser | `slide = 0.0000 mm`, `vert = 0.0000 mm` (independent plane truth `0.0000 mm`), `pelvis_drop = -133.6 mm`, ankle pitch/roll within `0.01 rad` |
| **Gate 6 — +/-15 deg Rolling & Translating Deck** (600 steps, walk + stand) | Slide `<= 20 mm`, sink/float `<= 20 mm` | `slide = 0.0000 mm`, `vert = 0.0000 mm` (independent deck plane truth `0.0000 mm`), `pelvis_drop = -52.3 mm` |
| **Gate 5/6 — Ladder** (`50 deg ..= 90 deg` on `+/-15 deg` rolling platform) | All 4 limbs grip exact rungs (`< 1 mm`), outward knee/elbow clearance | `max_limb_err = 0.000000 mm`, `min_outward_clearance = 105.2 mm`, `>= 2` limbs gripping at every instant |
| Locomotion blender (6 states) | `sum(weights) == 1.0` (`< 1e-12`), zero abrupt jumps | `|sum - 1.0| < 1e-12` on every step, smooth critically-damped convergence `> 0.99` |
| Pose blending + upper-body additive mask | Shortest-path double-cover SLERP/NLERP, masked lower body unchanged | Angular error `< 1e-12 rad`, masked joints exact to `< 1e-14 rad` |
| Bit-exact determinism | Identical IEEE-754 `f64::to_bits()` across repeated runs | 1,200 bit-pattern checkpoints matched `100%` |

## Cost

Measured with `cargo run --release -p eng-ik --example demo` on one cloud x86_64 core, simulating **50 simultaneous full-body characters** (40 moving-deck walkers with 2-bone leg IK, pelvis drop, and foot-locking + 10 rolling-ladder 4-limb climbers, all running 6-state locomotion smoothing, 24-joint multi-clip pose blending, and masked upper-body additive layering using the zero-allocation `_into` API):

- **50 characters per 60 Hz step:** `336.28 us` (`0.3363 ms`, **2.018%** of a `16.67 ms` frame budget)
- **Per character:** `6.73 us`
- **600 steps (10 s) total wall time:** `201.766 ms`

## Honest Limits

- **Two-bone limbs only:** solves exact 2-bone chains (hip-knee-ankle, shoulder-elbow-wrist). Multi-segment spine curvature, clavicle auto-lift, and toe-roll/heel-peel sub-joints are not modeled here and should be layered in `eng-bevy/src/animation/` or an upper-body biomechanics pass.
- **Point-contact foot sole:** ground adaptation samples a single probe point + normal per foot (`GroundHit`). Foot-sole overhang on narrow stair edges is prevented via look-ahead probe placement (`probe_points_world`), not multi-point convex foot casting; callers using `eng-physics` can pass a foot-radius sphere/box cast result as `GroundHit`.
- **Single supporting platform per step:** `FootSolver::step` takes one active `MovingFrame` per step. Bridging two *independently moving* platforms simultaneously (left foot on platform A, right foot on platform B) is not yet modeled; stepping from one platform to another re-anchors cleanly on transition.
- **No collision avoidance on swing trajectories:** swing clearance (`step_clearance_m + 0.5 * |dy|`) clears standard stair risers and slopes cleanly, but does not raycast-reroute the swinging knee or shin around overhanging obstacles.
- **Procedural gait phase:** `FootSolver` currently triggers steps from drift/yaw thresholds rather than authoring-time animation foot-lock curves. Adding an optional animation-curve lock hint is straightforward and called out in [`DESIGN.md`](./DESIGN.md).
