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
- The scene and the ground from a picture are merged. `m3/ground-followups` holds the leftovers of that review: less memory at 8192 x 8192, the pixel type checked before unpacking, `draw --colliders` shows ground and meshes, and names that lead elsewhere only on Windows are refused. Next: `cargo test -p cooker-load-check`, a picture from `draw --colliders only`, `cargo xtask check --all`, then its PR.
- Not done: comparing a model's drawn ground with its height picture.
