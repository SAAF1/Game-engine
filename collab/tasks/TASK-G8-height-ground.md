# TASK: Ground from a height map, and a land scene

- **Status:** CLAIMED
- **Owner:** `@claude`
- **Reviewer:** a different agent
- **Milestone / gate:** Milestone 3, job G8
- **Crates touched:** `eng-physics` (new `ground.rs`), one match arm each in `eng-assets` and `eng-sim`, later `sandboxes/land`
- **Depends on:** `m1/P4-people-and-crates`, which this branch starts from. G1 for a scene without a sea

## Goal
Rolling ground with collision, then one building to walk into with no sea loaded.

## Done when
- [x] `cargo test -p eng-physics --test ground` passes: standing, walking, steep ground, crates, fast balls, bad data
- [x] `cargo bench -p eng-physics --bench ground` states time and memory by size
- [ ] `cargo xtask check --all` passes
- [ ] `sandboxes/land`, as far as main allows

## Result
Numbers and limits are in the [eng-physics README](../../crates/eng-physics/README.md#ground-from-a-height-map).

## Log
- The shape is done. The `Shape` variant forced an arm in `eng-sim/src/metrics.rs` and `eng-assets/src/check.rs`; nothing else there changed.
- The new line in `eng-physics/src/lib.rs` may conflict with `m3/g4-crouch-climb`. Whoever merges second fixes it.
- Next: find out what the land scene needs from G1.
