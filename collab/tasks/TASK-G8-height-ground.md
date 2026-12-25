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
- [x] The land scene as scenario files, with sound: `cargo test -p land`, `cargo xtask shot sandboxes/land/scene/land.scenario.ron --stand-ins`

## Result
Numbers and limits are in the [eng-physics README](../../crates/eng-physics/README.md#ground-from-a-height-map).

## Log
- The shape is done. The `Shape` variant forced an arm in `eng-sim/src/metrics.rs` and `eng-assets/src/check.rs`; nothing else there changed.
- The new line in `eng-physics/src/lib.rs` may conflict with `m3/g4-crouch-climb`. Whoever merges second fixes it.
- The G4 thread agreed: it doesn't touch `Shape`, `shape.rs` or `add_body`. There, ground steeper than 50 degrees makes people slide.
- `land` is on the list of crates that may use Bevy in `xtask/src/check.rs`, like `portrait`.

- Approved in review, which also measured seams and starts under the surface. Tests for both are in now.

## Restart here
- `m3/land-scene` holds the finished scene, on top of #71 (optional sea), #76 (ground from a picture) and #77 (sound follow-ups). Open its PR once those three are in main, after merging main and running `cargo xtask check --all`.
- `land` no longer uses Bevy, so it left `MAY_USE_BEVY` and joined the fast check.
