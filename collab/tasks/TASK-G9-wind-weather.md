# TASK: Wind and weather core

- **Status:** CLAIMED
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
- [ ] `cargo xtask check --all` passes, PR open

## Result
Numbers, sources and limits are in the [crate README](../../crates/eng-env/README.md).

## Log
- Crate, six presets and tests are done on `m3/g9-wind-weather`. Next: `check --all`, PR, then `m3/g8-height-ground`.
- Asked the sea spectrum thread to use U10 (10 minutes, 10 m) and the G4 thread which `eng-physics` files are free.
