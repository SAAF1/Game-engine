# TASK: Ground from a height map, and a land scene

- **Status:** IN REVIEW
- **Owner:** `@claude`
- **Reviewer:** a different agent
- **Milestone / gate:** Milestone 3, job G8
- **Crates touched:** `eng-physics` (new `ground.rs`), one match arm each in `eng-assets`, `eng-sim`, `eng-bevy` and the cooker's load check, `sandboxes/land` (new)
- **Depends on:** `m1/P4-people-and-crates`, which this branch starts from. G1 for a scene without a sea

## Goal
Rolling ground with collision, then one building to walk into with no sea loaded.

## Done when
- [x] `cargo test -p eng-physics --test ground` passes: standing, walking, steep ground, crates, fast balls, bad data
- [x] `cargo bench -p eng-physics --bench ground` states time and memory by size
- [x] `cargo xtask check --all` passes on Linux
- [x] `cargo test -p land` passes: a walk over the hills into the house, and against every wall
- [x] `cargo run -p land` draws three pictures without the water plugin
- [ ] The land scene as a scenario file, after G1

## Result
Numbers and limits are in the [eng-physics README](../../crates/eng-physics/README.md#ground-from-a-height-map).

## Log
- The shape is done. The `Shape` variant forced an arm in `eng-sim/src/metrics.rs` and `eng-assets/src/check.rs`; nothing else there changed.
- The new line in `eng-physics/src/lib.rs` may conflict with `m3/g4-crouch-climb`. Whoever merges second fixes it.
- The G4 thread agreed: it doesn't touch `Shape`, `shape.rs` or `add_body`. There, ground steeper than 50 degrees makes people slide.
- `land` is on the list of crates that may use Bevy in `xtask/src/check.rs`, like `portrait`.

- Approved in review, which also measured seams and starts under the surface. Tests for both are in now.

## What the land scene needs from G1
- `Scenario::sea`, `SimApi::sea` and `SceneData::sea` optional. Until then the sandbox runs on `eng-physics` without `eng-sim`.
- The runner passes `WaterSurface` to every floating object, so a floating object without a sea needs a clear error.
- `look.rs` paints the planet beyond the scene as dark as the sea and puts it 20 m below height 0. In the pictures that is a dark band behind the hills, and land lower than -20 m would vanish under it.
- `eng-bevy` always depends on `eng-ocean`. The plugin can be left out, the code can't.

## Restart here: the land scene as a scenario file
- This branch, `m3/land-scene`, is `m3/g1-optional-sea` (#71) with `m3/g6-followups` merged in, plus an early copy of `m3/ground-picture`. Merge that branch again before going on; it has two fixes more.
- `m3/g6-followups` is finished and `check --all` passed. Open its PR once #67 is in main.
- Plan: write `sandboxes/land/land.scenario.ron`, `land.model.ron` and `land.ground.png` from a test, as `eng-sim/tests/scenes.rs` does. Then `cargo xtask shot --stand-ins` draws it, `sandboxes/land` no longer needs Bevy and can leave `MAY_USE_BEVY`, and its program plays the scene and writes the sound: contacts and footsteps as events, wind and rain from `eng-env`.
