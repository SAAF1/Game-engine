# TASK: Wind and weather core

- **Status:** DONE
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
- First review: fixed the rain grid, the strength of slow gusts across and up, Hanna's fade, sea drag in storms, wild files, sudden layers when `size` changes, weak patches halfway through a change, and endless cooling. The reviewer's eight deliberate breaks each fail a test other than the fingerprint now.
- The fingerprint passes on Linux and Windows in CI. The Mac run is still to come.
- Wind speed is U10, which the coordinator made the project's meaning.
- Merged in #27. Follow-ups from its review are on `m3/g9-followups`.
