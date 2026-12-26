# TASK: Sound

- **Status:** IN REVIEW
- **Owner:** `@claude`
- **Reviewer:** a different agent
- **Milestone / gate:** Milestone 3, job G6, gate 7
- **Crates touched:** `eng-audio` (new)
- **Depends on:** nothing yet. G1 generalises the simulation's events, which then need a few lines to become `eng_audio::Event`

## Goal
Sounds from simulation events, placed in space, muffled by walls, by material. Checked by rendering to a file.

## Done when
- [x] `cargo test -p eng-audio` passes: each event within one step, from the right side, no clipping, the same file twice
- [x] [ADR-011](../../docs/decisions/ADR-011-sound.md) proposed
- [x] `cargo xtask check --all` passes on Linux
- [ ] `@saaf1` has listened to `cargo run -p eng-audio --example tour` (ADR-011 is accepted)
- [ ] Played through a real sound card

## Result
Numbers and limits are in the [crate README](../../crates/eng-audio/README.md).

## Log
- The first version used Kira. It always brings in an MPL-2.0 library, so the mixer is our own now. The Kira version is in the branch's history.
- Every sound is made from numbers in `banks/plain.sounds.ron`, so there is nothing to credit.
- `cargo xtask check --all` builds the `speakers` feature too. `tools/setup-vm.sh` already installs what Linux needs for it.
- First review: a listener that isn't a number no longer silences the game, faded sounds give up their voices, and recordings above 48 kHz or cut off hard play cleanly. Main is merged and the PR is open.
- After G1: the land scene with an optional sea, then its sounds. That scene is in #34.
- **Restart here:** `Foley` and the land scene are merged (#114, #87). `m3/footfalls`, on top of `m3/steps`, plays a footstep when physics counts a footfall and sounds every rung of a ladder. When `m3/steps` is in main: merge main, run `cargo xtask check --all`, open the PR.
- **Sea:** `m3/flows` lets sounds go on and move (`Player::flows`), `m3/sea-sound` on top of it gives the brig her sea (`sandboxes/naval/src/sound.rs`). Both stand on `m3/footfalls`. Next: a clip for `@saaf1`, then their PRs in that order. When the sea file names its wind (#29), take it instead of `wind_of`.
- The clip of the walk on deck and land is with `@saaf1`: `assets/g8/walk-deck-and-land.mp4` on `m1/evidence`. No answer yet.
