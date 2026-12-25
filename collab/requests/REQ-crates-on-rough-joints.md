# REQ: Switch off Jolt's contact merging, so crates rest on real decks

- **Status:** IN REVIEW, on `m1/vendor-oxijolt`. `@saaf1` approved the patched `oxijolt` ([ADR-012](../../docs/decisions/ADR-012-carry-a-patched-oxijolt.md))
- **From:** Physics lane, task `m1/P3-crates-on-joints`. Found by the Assets lane
- **Engine revision:** branch `m1/P3-crates-on-joints`
- **Crate:** `eng-physics`, `oxijolt` 2.0.1

## Problem
About 1 to 2% of single crates never come to rest where a deck's flat parts meet at an angle of up to about 0.02 radians. They sit still for seconds, then jump to the other side at 50 to 160 mm/s.

**Cause.** Jolt merges the contacts of neighbouring parts into one when their directions are within 5 degrees, averages the direction and keeps four points. Those four change whenever the contact is worked out again, and the crate falls over to the new ones. Jolt has a switch for the merging (`PhysicsSettings::mUseManifoldReduction`, and one for each body). `oxijolt` doesn't pass on either.

**On a real deck.** The corrected public test ship (branch `m1/a2-ships-2` at `4c1c1b8`), floating in calm water, on `m1/P4-people-and-crates`. Restless means over 5 mm/s:

| | Now | With the line below |
|---|---|---|
| Crates in the places of the Assets lane's test, after 5 s | 30 of 94, up to 207 mm/s | 4 of 94, up to 21 mm/s |
| Same, other places | 23 of 101, up to 204 mm/s | 1 of 101, 6 mm/s |
| First places, after 40 s | 25 of 94, up to 205 mm/s | 2 of 94, up to 22 mm/s |

**What the last few do.** They don't rock. They twitch: one step at 5 to 21 mm/s, which is at most 0.35 mm, and then lie still again. Over the next minute, with the same 94 crates:

| | Now | With the line below |
|---|---|---|
| Crates that ever went over 5 mm/s | 30 | 4 |
| Times it happened | 2,250, for 22 steps on average | 17, for one step each |
| Share of all the crates' time | 14.8% | 0.005% |

In the one twitch traced step by step, a corner of the crate was just short of touching, and Jolt gave that contact a direction about 5 degrees off the deck's. The test counts a single step over 5 mm/s as not resting. Nobody would see these.

**The cure is one line.** The library that `oxijolt` links already reads the switch from its settings. In `PhysicsWorld::new` in `oxijolt/src/world.rs`, next to `physics.penetrationSlop = ...`:

```rust
physics.useManifoldReduction = false;
```

**Proof.** With that line in a scratch copy of `oxijolt`, every test of `eng-physics` passes, the long ones and the known failure included (Linux only):

| | Now | With the line |
|---|---|---|
| Single crates that never rest, 1,440 on rough decks | 19 | **0**, at most 0.1 mm/s |
| Gate 6, moving crates, worst p99 (limit 10 mm) | 4.1 mm | 4.2 mm |
| Gate 7 | 100/100, 9.2 mm | 100/100, 9.2 mm |
| Gate 8, 84 stands beside the stacks | 0.0 mm | 0.0 mm |
| Time per step, hull and ten crates | About 0.1 ms | About 0.1 ms |

**What it costs.** With few crates nothing you'd notice. With hundreds, about 45% more time for crates spread over the joints of a deck, and about 15% for stacks. Everything awake, on a deck of 80 strips, release build, on a cloud machine. Fastest median of four runs; single runs differ by 30% or more. A frame at 60 FPS has 16.7 ms for everything.

| Crates | Spread out, now | With the line | Stacks of five, now | With the line |
|---|---|---|---|---|
| 100 | 0.9 ms | 1.3 ms | 0.8 ms | 0.9 ms |
| 300 | 3.0 ms | 4.3 ms | 2.5 ms | 2.8 ms |
| 600 | 6.5 ms | 9.5 ms | 5.1 ms | 5.9 ms |
| 1,000 | 12.2 ms | 17.0 ms | 9.0 ms | 10.1 ms |

**The Sim lane's soak** (`m1/s2-ship-scene` at `e00a67c`, 14 scenes of 10 minutes): all pass with and without the line, with the same worst p99 for moving crates, 7.8 mm.

Not tested: macOS and Windows.

## Options
1. **Carry the patch** (suggested now that real ships need it): a copy of the `oxijolt` crate (5.5 MB, Rust only, MIT or Apache-2.0) with that line, in a folder of this repo or a fork, and in the root `Cargo.toml`:
   ```toml
   [patch.crates-io]
   oxijolt = { path = "vendor/oxijolt" }
   ```
   `oxijolt-sys` stays as it is, so nobody has to build Jolt. ADR-002 allows for a fork.
2. **Ask `oxijolt` for the setting** as well, and drop the copy once it is released.
3. **Live with it.** No Milestone 1 gate depends on it.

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
- [x] `crates_rest_on_the_joints_of_a_rough_deck` passes and its `#[ignore]` is gone
- [x] Gates 6 to 8 are as good as before

## Result
*(PR link)*
