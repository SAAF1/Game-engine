# ADR-011: Our own small sound mixer, with cpal for the sound card

- **Status:** Accepted by `@saaf1` on 2026-12-25, as passed on by the coordinator. Asked "Do you approve all three: the physics library fix, our own sound mixer, and the one-pixel rule for distant water?", they answered "approved all three"
- **Date:** 2026-12-25
- **Deciders:** `@saaf1`

## Plain-English Summary
We add up the sounds ourselves, in about 200 lines, and use a free library only to hand the result to the sound card. That lets a computer without a sound card write the sound to a file and check it, which Bevy's own audio can't do.

## Context
Gate 7 of [Milestone 3](../specs/SPEC-M3-any-game.md) measures sound from a rendered file: every event within one step, from the right side, without clipping. Our cloud machines have no sound card. We also want sounds muffled by walls, a limit on how many play at once, and nothing that depends on Bevy ([ADR-001](./ADR-001-bevy-and-portable-sim-crates.md)).

## Decision
- `eng-audio` decides what is heard and mixes it: place, muffling, limit, wind and rain. It doesn't use Bevy.
- `cpal` (Apache-2.0) opens the sound card on Mac, Windows and Linux, behind the feature `speakers`. It is the library under Bevy's own audio, in the same version.
- `hound` (Apache-2.0) reads and writes WAV files.

## Alternatives Considered

| | Bevy 0.20.1 audio | Kira 0.12.6 | Own mixer |
|---|---|---|---|
| Upkeep | With Bevy | Active, last release October 2026 | Ours, about 200 lines |
| License | MIT or Apache-2.0 | Itself MIT or Apache-2.0, but always needs `triple_buffer`, which is MPL-2.0 | Apache-2.0 for `cpal` and `hound` |
| Mac, Windows, Linux | Yes | Yes | Yes, through `cpal` |
| Sound to a file without a card | No, it only opens the default sound card | Yes, tried | Yes, tried |
| Muffled by walls | Not built in | Yes, but its filter takes 3 ms to react, so sharp sounds came through | Yes |
| One step with 32 voices, wind and rain | Not measured | 0.58 ms, partly our own filters | 0.27 ms |
| Long music, OGG and MP3 | OGG and others | Yes | Not yet |

- **Bevy's audio** fails gate 7 as it is, and ties sound to Bevy.
- **Kira** worked in a first version of `eng-audio`, and all tests passed with a muffling filter of our own. MPL-2.0 allows use in a closed game, but asks us to pass on the source of that one library. It is not the kind of license we agreed to add without asking.

## Trade-offs & Consequences
- **Wins:** the same mixer plays and records, the result never depends on the computer's speed, and no new license terms.
- **Costs / Risks:** we look after the mixer. Long music and compressed files need more work or a library. Playing through a real sound card compiles but hasn't been heard yet, because no machine here has one.

## When to Revisit
We need streamed music, echo from rooms, or headphone sound with a sense of height, and building it would take more than 2 jobs. Kira is the first candidate if `@saaf1` is fine with MPL-2.0.
