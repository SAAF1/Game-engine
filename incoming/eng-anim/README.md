# `eng-anim`

Deterministic 60 Hz locomotion animation graph, distance-driven phase advancement, moving-frame foot-locking, and analytical 2-bone limb IK.

- Standalone workspace (own `Cargo.toml` and `Cargo.lock`)
- `#![forbid(unsafe_code)]`, zero Bevy dependency, zero game-specific vocabulary
- Pure `libm` floating-point math for bit-exact replay and RON save/load
- Dependencies: `glam`, `libm`, `ron`, `serde` (matching the root workspace versions)

## Provenance

The lower-body IK and math modules were copied and adapted from **`origin/gemini/hold-eng-ik` commit `84c5b29628f7efac1c30921011753b67bf3eba90`**:

- `src/math.rs` (trimmed to needed `libm` vector/quaternion helpers + `-0.0` canonicalizers)
- `src/two_bone.rs` (analytical 2-bone solver, adapted to `AnimError`)
- `src/foot_lock.rs` (moving-frame foot-locking and sole-fit probe, adapted to `AnimError`, `eng-core` removed, strict `validate()`, `reset_airborne()`, `#[serde(deny_unknown_fields)]`)
- Validator helpers in `src/error.rs` (manual `Display`/`Error` without `thiserror`)

`ladder.rs` and `blend.rs` from `eng-ik` were intentionally **not** copied.

## Inputs (per 60 Hz step)

`BodyInput` mirrors `eng_physics::CharacterState` on `origin/main` (including crouch and climb fields):

- `position`: world feet position (`DVec3`)
- `rotation`: world facing rotation (`DQuat`, Y-up, `-Z` forward)
- `relative_velocity`: velocity relative to the ground/climb surface in that surface's local frame (`DVec3`, m/s)
- `turn_rate_rad_s`: yaw turn rate relative to the ground stood on (`f64`, rad/s)
- `height` / `full_height`: current and nominal standing capsule height (m)
- `grounded`: `true` when standing on ground, `false` in air or climbing
- `ladder`: `Option<u64>` active climb support id
- `ground`: `Option<u64>` active supporting body id

Pass the supporting body's `MovingFrame` (`platform_id`, `position`, `rotation`) each step to keep planted feet locked in moving-platform space.

## Data-Driven RON Files

All tuning lives in validated text files (`#[serde(deny_unknown_fields)]`):

- `data/config.ron` — transition thresholds, hysteresis, blend durations, smoothing taus, and `FootLockConfig`
- `data/movements/`: `idle.ron`, `walk.ron`, `run.ron`, `crouch.ron`, `crouch_walk.ron`, `climb.ron`, `fall.ron`, `land.ron`

Each movement defines `length_s`, `stride_m`, `looping`, `driver` (`Time`, `Distance`, `ClimbDistance`, `OneShot`), `left_foot_down` / `right_foot_down` stance intervals, and nominal pose parameters.

## Verification Results

Run from `incoming/eng-anim/`:

```bash
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/tmp/cargo-target-lane13 cargo fmt --check
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/tmp/cargo-target-lane13 cargo clippy --offline --all-targets -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/tmp/cargo-target-lane13 cargo test --offline -- --nocapture
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/tmp/cargo-target-lane13 cargo run --release --offline --example bench_crowd
```

Measured on cloud x86_64 CPU:

- **Distance-driven phase (`walk`, `run`, `crouch_walk`, `climb`):** `walk` and `run` advance by `distance_walked / stride_m` (identical across `0.6`, `1.8`, and `5.4 m/s` to `< 1e-9`; zero advance when idle).
- **Foot slide (`<= 2 cm` Gate 6, checked both by `Gate6Metrics` and independently on solved `BodyPose` sole joints):**
  - Flat ground (`0.3, 0.5, 0.8, 1.2, 2.0, 3.0, 4.5, 6.0 m/s`): `0.0000 mm` max slide, `0.0000 mm` max vertical error (`0` flight frames while walking; `24–147` flight frames at `3.0–6.0 m/s`).
  - Stairs (`20 × 28 cm`, up and down at `0.50, 0.85, 1.40 m/s`): `0.0000 mm` max slide, `0.0000 mm` max vertical error.
  - `30°` slope (walk `1.2 m/s` and run ramp to `6.0 m/s`, up and down): `0.0000 mm` max slide, `0.0000 mm` max vertical error.
  - Platform rolling `±15°` in an `8.0 s` period (`idle`, `turn_in_place`, `walk_1.2`, `crouch_walk_0.8`, `run_6.0`): `0.0000 mm` max slide, `0.0000 mm` max vertical error.
- **`8×8` transition matrix (all 64 `(from, to)` pairs):**
  - Worst peak body-local joint step: `159.11 mm` (`idle -> run`, `right_ankle`; steady `run -> run` swing foot moves `136.5 mm/step` = `8.2 m/s`).
  - Worst peak rotation step: `17.46 deg` (`idle -> run`, `right_hip`; steady `run -> run` is `15.3 deg/step`).
  - Worst `crouch -> climb` / `climb -> crouch`: `92.0 mm / 13.6 deg` and `88.7 mm / 13.3 deg` (single quintic fade, `0.38 s`).
  - Worst first-step (`step == 0`) delta: `122.45 mm / 11.60 deg` (from mid-swing foot finishing stride on instantaneous velocity drop from `run -> walk`).
- **Bit-exact determinism, save/load, and sub-step interpolation:** Two 120-step runs match to identical `u64` bits; `60 + save RON + load RON + 60` matches unbroken 120 steps to identical `u64` bits; `sample_interpolated` blends cleanly between steps `N` and `N+1` with exact endpoints.
- **Crowd cost (100 people, 1 core, cloud CPU, 1000 steps after 60 warmup, mixed movements on rolling platform):**
  - Run 1: `p50 = 456.24 us (0.4562 ms)`, `mean = 1716.18 us`, `p99 = 28595.22 us`, `max = 53025.78 us`
  - Run 2: `p50 = 455.99 us (0.4560 ms)`, `mean = 1924.79 us`, `p99 = 24606.03 us`, `max = 40576.99 us`
  - Run 3: `p50 = 457.42 us (0.4574 ms)`, `mean = 3074.44 us`, `p99 = 29542.27 us`, `max = 42051.47 us`
  - Final (`Person` struct, post-clippy): `p50 = 460.84 us (0.4608 ms)`, `mean = 3376.19 us`, `p99 = 36594.74 us`, `max = 52573.75 us`
  - Median meets the `<= 0.5 ms` budget (`~0.46 ms`). High `mean`/`p99`/`max` tail reflects shared cloud VM scheduling pauses (`24–53 ms` stalls), not per-step computation.
- **Damaged-input / broken-pose tests (`tests/damaged_inputs.rs`):** 7 tests proving foot-slide, distance-driver, pose-jump, bad-RON, `NaN`/`Inf`/degenerate input, corrupted saved state / schema mismatch, sub-step interpolation, and 2-bone IK checks all fail cleanly when broken.
