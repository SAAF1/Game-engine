# ADR-012: Carry a patched copy of `oxijolt`

- **Status:** Accepted by `@saaf1` on 2026-12-25. Asked "Do you approve all three: the physics library fix, our own sound mixer, and the one-pixel rule for distant water?", they answered "approved all three". Told afterwards what the cure for rocking really costs, they answered "Will I feel the performance dip otherwise do it". A third change, [for joints](#what-joints-need), approved by `@saaf1` on 2026-12-30, also the piece that was added while building, `check_shape_without_constraints`
- **Date:** 2026-12-25
- **Deciders:** `@saaf1`

## Summary
`oxijolt` hides three things that Jolt can do and we need: saving its state as bytes, leaving contacts unmerged, and some of what joints need. We keep a copy of the crate in this repo with about 360 added lines of Rust, comments included. With them a saved game goes on exactly as if it had never stopped, crates stop rocking on uneven decks, and things can hang together.

## Context
**Saving.** Gate 3 asks that 60 s without a break and 30 s + save + new process + 30 s end with the same fingerprint. `oxijolt` 2.0.1 is the newest version. Its saved state only goes back into the world object that made it and can't be turned into bytes. Bodies and speeds can be rebuilt without it. What can't is what resting contacts remember from the last step, sleep timers and what a character touched.

Measured with 16 to 20 loose crates and balls and 5 people, one of them on a ladder, saved after 30 s (`tests/saving.rs` of `eng-physics`, from G3):

| Furthest apart after loading | Ship, 1 s | Ship, 10 s | Ship, 30 s | Land, 1 s | Land, 10 s | Land, 30 s |
|---|---|---|---|---|---|---|
| Without the patch, loose things | 52 mm | 190 mm | 100 mm | under 0.01 mm | 0.8 mm | 49 mm |
| Without the patch, people | 26 mm | 17 mm | 88 mm | under 0.01 mm | 0.5 mm | 28 mm |
| With the patch, everything | 0 | 0 | 0 | 0 | 0 | 0 |

Saved at a slightly different moment, the ship's worst were 0.34 m for a crate and 0.68 m for a person. A few leaning crates that settle elsewhere make up most of it.

With the patch every number that can be read out has the same bits at the end, also in a new process.

**Rocking crates.** Single crates rock for ever where a deck's parts meet at an angle. One line cures nearly all of it. Numbers and cost are in [REQ-crates-on-rough-joints](../../collab/requests/REQ-crates-on-rough-joints.md).

## Decision
1. Put `oxijolt` 2.0.1 in `vendor/oxijolt` (5.5 MB, Rust only) with [this patch](../../vendor/oxijolt.patch), and use it by path. Cargo ignores `[patch.crates-io]` in anything but the top project, so games would have missed the patch. `oxijolt-sys`, which holds Jolt itself, stays as published, so nobody has to build Jolt. Windows is the exception since 2026-12-30: [its ready-made one is slow](../../vendor/README.md#windows-needs-two-settings).
2. `eng-physics` checks all of Jolt's bytes before Jolt reads them, because Jolt doesn't.
3. Change nothing else in the copy. `cargo xtask check` compares it with the published crate. Drop it once a release has all of them. Offering them to `oxijolt` is a public post in `@saaf1`'s name and needs its own yes.

**Licence:** MIT or Apache-2.0, so we may copy and change it. The published crate leaves out the licence texts, so we add them from its repository.

**Following new versions:** see [the steps](../../vendor/README.md). Also compare Jolt's `SaveState` functions with `Reader` in `exact.rs`, raise the version in `made_by`, run the tests. Old saves still load after that, but go on nearly the same instead of exactly.

## Alternatives considered
- **No patch.** Saves work and look right, but gate 3 fails.
- **Save all inputs and replay them.** Exact, but loading takes longer the longer someone has played.
- **Rebuild the running world at every save too.** Then the saved and the running world agree, but not with a run that wasn't saved. That goes round the gate.
- **Only some of the changes.** Possible, but joints can only be saved exactly with the first.

## Consequences
- **Good:** exact saves, and exact bug reports from any moment.
- **Costs:** 5.5 MB in the repo, and work at every update of `oxijolt`. Unmerged contacts cost physics time, see below.
- **Only where it helps:** the cure applies to bodies made of parts. Meshes and height maps are left as they were. Unmerged, 100 crates on a height map took 1.8 times as long with a point every metre, and 4.5 times with one every 0.25 m. Crates could still rock on uneven terrain, as before.
- **Way out:** `World::with_merged_contacts` leaves the cure off for a game with hundreds of loose things. Saves don't depend on it.
- **Risk:** exact only on the same kind of processor and the same version of Jolt. Elsewhere it falls back to nearly the same. Tested on Linux only.

## What the cure for rocking costs
Milliseconds per step with everything awake, release build, on a cloud machine. `@saaf1` first approved this with an estimate of 45% at most, which was too low.

**Condition:** nobody may feel it. The coordinator reads that as at most about 1 ms extra per step for a ship with 10 crates on `@saaf1`'s own M1. Here it is 0.14 ms; the M1 hasn't been measured yet. If it is more there, `World::with_merged_contacts` is the way out.

| Deck | Crates | Merged, as before | Not merged, now |
|---|---|---|---|
| The test ship, a 30 m brig, deck parts 0.5 to 2.5 m wide | 10 | 0.22 | 0.36 |
| Same | 100 | 2.0 | 3.2 |
| In one piece | 300, spread out | 4.0 | 3.9 |
| Parts 1 m wide | 300, spread out | 4.3 | 5.5 |
| Parts 0.5 m wide | 300, spread out | 4.3 | 7.1 |
| Parts 0.25 m wide | 300, spread out | 5.1 | 10.4 |
| Parts 0.25 m wide | 300, stacks of five | 3.7 | 4.4 |

## What joints need
Designed in [JOINTS.md](../specs/JOINTS.md#9-the-change-to-oxijolt). Only the last one changes how anything moves, and only for joints with a strength.

| Added | Without it |
|---|---|
| Jolt's own list of joints, in its order | Saves can't be exact: Jolt's results depend on that order, and it isn't the order in which they were made |
| Setting a body's group without waking its surroundings | One door taken off a wall wakes all 300 on it |
| Asking whether a new shape fits before the joints are taken off | A refused cut would already have changed something. *Added while building, about 25 lines, approved 2026-12-30* |
| Adding up how hard a joint is pulled in all four rounds of a step | Jolt only knows the last. A rope that stopped 500 kg showed 4,905 N instead of 137,000 N |
| In the same call: what such joints hold together wakes together. *Added while building, about 60 lines, approved by `@saaf1` 2026-12-30* | Jolt wakes a sleeping row by one joint a round. The rest hangs on nothing meanwhile, and sound joints read up to 2.3 times their load and broke |

**The price of the last one:** a step that adds up holds a lock, so making or dropping a world waits for it, in every thread. The first such step after a world was made runs alone, because joltc's list of worlds may grow in it. It must never happen inside a function that such a step calls, or both wait for ever. `eng-physics` has none that does.

## Revisit if
`oxijolt` releases all of them, or a new version of Jolt changes what it saves. Or the next speed test on the M1 shows more than the condition above allows.
