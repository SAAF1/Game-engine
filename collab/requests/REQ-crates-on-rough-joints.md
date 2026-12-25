# REQ: Switch off Jolt's contact merging, so crates rest on real decks

- **Status:** OPEN. Needs a decision: patch or fork `oxijolt`
- **From:** Physics lane, task `m1/P3-crates-on-joints`. Found by the Assets lane
- **Engine revision:** branch `m1/P3-crates-on-joints`
- **Crate:** `eng-physics`, `oxijolt` 2.0.1

## Problem
About 1 to 2% of single crates never come to rest where a deck's flat parts meet at an angle of up to about 0.02 radians. They sit still for seconds, then jump to the other side at 50 to 160 mm/s.

**Cause.** Jolt merges the contacts of neighbouring parts into one when their directions are within 5 degrees, averages the direction and keeps four points. Those four change whenever the contact is worked out again, and the crate falls over to the new ones. Jolt has a switch for the merging (`PhysicsSettings::mUseManifoldReduction`, and one for each body). `oxijolt` doesn't pass on either.

**Proof.** The same tests with that switch off in a scratch copy of `oxijolt-sys`, one changed word. Random decks, 16 of them:

| | Now | Merging off |
|---|---|---|
| Single crates that never rest, tilts up to 0.01 rad | 71 of 4,320 | **0 of 4,320** |
| Touching stacks, same decks | 0 of 2,880 | 0 of 2,880 |
| Gate 6, moving crates, worst p99 (limit 10 mm) | 4.1 mm | 4.2 mm |
| Time per step, hull and ten crates | about the same | about the same |

Not tested with merging off: gates 7 and 8, other platforms, large scenes.

## Options
1. **Ask `oxijolt` for the setting**, or send them the change. Cleanest, but we wait for a release.
2. **Patch it here**: a fork with that one change, and a `[patch.crates-io]` line in the root `Cargo.toml`. ADR-002 allows for a fork. We then maintain it until option 1 lands.
3. **Live with it.** No Milestone 1 gate depends on it.

The Physics lane suggests 1, and 2 meanwhile if restless crates bother anyone on a real ship.

## Already tried without a cure
Restless single crates on the same kind of rough decks. Counts are only comparable within a row.

| Tried | Result |
|---|---|
| Looking less far ahead for contacts (`speculative_contact_distance`, 1 mm instead of 20) | 71 down to 1 of 4,320, but gate 6 for moving crates fails: 12.2 mm. With twice the steps it passes at 8.1 mm, twice as bad as now, at almost twice the cost |
| Slowing the crate's turning relative to the deck | At best 71 down to 23, and some stacks got worse |
| Discarding kept contacts every step | Worse: 71 up to 137 |
| Jolt's internal edge removal | 94 down to 38 of 5,400 |
| 40 velocity steps, 8 position steps, slop of 0.1 mm, sharper edges on crates or deck | Little or no change |
| Ignoring the sign of the depth when Jolt picks the four points (looked like the cause) | 71 down to 53, and stacks got worse |

## Reproduction
`cargo test -p eng-physics --test joints -- --ignored --nocapture`: 19 of 1,440 crates never rest.

## Done when
- [ ] `crates_rest_on_the_joints_of_a_rough_deck` passes and its `#[ignore]` is gone
- [ ] Gates 6 to 8 are as good as before

## Result
*(PR link)*
