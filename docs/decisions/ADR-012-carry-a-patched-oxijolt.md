# ADR-012: Carry a patched copy of `oxijolt`

- **Status:** Proposed
- **Date:** 2026-12-25
- **Deciders:** `@saaf1`

## Summary
`oxijolt` hides two things that Jolt can do and we need: saving its state as bytes, and leaving contacts unmerged. We would keep a copy of the crate in this repo with 35 added lines. With them a saved game goes on exactly as if it had never stopped, and crates stop rocking on uneven decks.

## Context
**Saving.** Gate 3 asks that 60 s without a break and 30 s + save + new process + 30 s end with the same fingerprint. `oxijolt` 2.0.1 is the newest version. Its saved state only goes back into the world object that made it and can't be turned into bytes. Bodies and speeds can be rebuilt without it. What can't is what resting contacts remember from the last step, sleep timers and what a character touched.

Measured with 16 to 20 loose crates and balls and 5 people, one of them on a ladder, saved after 30 s ([test](../../crates/eng-physics/tests/saving.rs)):

| Furthest apart after loading | Ship, 1 s | Ship, 10 s | Ship, 30 s | Land, 1 s | Land, 10 s | Land, 30 s |
|---|---|---|---|---|---|---|
| Without the patch, loose things | 52 mm | 190 mm | 100 mm | under 0.01 mm | 0.8 mm | 49 mm |
| Without the patch, people | 26 mm | 17 mm | 88 mm | under 0.01 mm | 0.5 mm | 28 mm |
| With the patch, everything | 0 | 0 | 0 | 0 | 0 | 0 |

Saved at a slightly different moment, the ship's worst were 0.34 m for a crate and 0.68 m for a person. A few leaning crates that settle elsewhere make up most of it.

With the patch every number that can be read out has the same bits at the end, also in a new process.

**Rocking crates.** Single crates rock for ever where a deck's parts meet at an angle. One line cures nearly all of it. Numbers and cost are in [REQ-crates-on-rough-joints](../../collab/requests/REQ-crates-on-rough-joints.md).

## Decision
1. Put `oxijolt` 2.0.1 in `vendor/oxijolt` (5.5 MB, Rust only) with [this patch](./adr-012/oxijolt.patch), and point `[patch.crates-io]` at it. `oxijolt-sys`, which holds Jolt itself, stays as published, so nobody has to build Jolt.
2. Replace `crates/eng-physics/src/exact.rs` with [this version](./adr-012/exact.rs.txt). It checks all of Jolt's bytes before Jolt reads them, because Jolt doesn't.
3. Change nothing else in the copy. Offer both changes to `oxijolt`, and drop the copy once a release has them.

**Licence:** MIT or Apache-2.0, so we may copy and change it. The published crate leaves out the licence texts, so we add them from its repository.

**Following new versions:** copy the new release, apply the patch, compare Jolt's `SaveState` functions with `Reader` in `exact.rs`, raise the version in `made_by`, run the tests. Old saves still load after that, but go on nearly the same instead of exactly.

## Alternatives considered
- **No patch.** Saves work and look right, but gate 3 fails.
- **Save all inputs and replay them.** Exact, but loading takes longer the longer someone has played.
- **Rebuild the running world at every save too.** Then the saved and the running world agree, but not with a run that wasn't saved. That goes round the gate.
- **Only one of the two changes.** Possible. They don't depend on each other.

## Consequences
- **Good:** exact saves, and exact bug reports from any moment.
- **Costs:** 5.5 MB in the repo, and work at every update of `oxijolt`. Unmerged contacts cost up to 45% more physics time with hundreds of crates.
- **Risk:** exact only on the same kind of processor and the same version of Jolt. Elsewhere it falls back to nearly the same. Tested on Linux only.

## Revisit if
`oxijolt` releases both, or a new version of Jolt changes what it saves.
