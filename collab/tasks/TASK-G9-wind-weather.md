# TASK: Wind and weather core

- **Status:** IN REVIEW
- **Owner:** `@claude`
- **Reviewer:** a different agent
- **Milestone / gate:** Milestone 3, job G9 (and the first piece of G8 after it)
- **Crates touched:** `eng-env` (new)
- **Depends on:** nothing

## Goal
One wind and weather field, a pure function of seed, place and time, for any game. No pictures.

## Done when
- [x] `cargo test -p eng-env` passes: published formulas, repeatable, smooth, no repeat
- [x] `cargo bench -p eng-env` states the cost per query
- [x] `cargo xtask check --all` passes, PR open

## Result
Numbers, sources and limits are in the [crate README](../../crates/eng-env/README.md).

## Log
- Crate, six presets and tests are done on `m3/g9-wind-weather`, PR open. `check --all` passes on Linux with `mold` and `mesa-vulkan-drivers` installed. Without the second, 8 `eng-bevy` water tests fail for lack of a GPU.
- The fingerprint has only been checked on Linux. The Mac run in CI is its first test on another machine.
- Next: `m3/g8-height-ground`. It needs a `Shape` variant in `eng-physics/src/lib.rs`, which the G4 branch also edits. Asked that thread; wait for its answer.
- Proposed U10 (10 minutes, 10 m) to the sea spectrum thread. No answer yet.
