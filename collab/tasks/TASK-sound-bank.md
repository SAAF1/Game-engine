# TASK: Sounds that sound like the thing

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/sound-bank`, new folder `tools/sound-bank/`, its own workspace
- **Reviewer:** the sound lane
- **Milestone / gate:** 3, G6
- **Crates touched:** none. It uses `eng-audio` from `main` by path

## Goal
A better `*.sounds.ron` for ship and land. The one we have was tuned by numbers, and nobody has listened to it.

## Known facts
- Dependencies: besides `eng-audio`, only `serde` and `ron` as in our workspace.
- Read `crates/eng-audio/README.md` and `banks/plain.sounds.ron`. Sounds are recipes: tones that fade (`modes`) and noise in a band (`noise`). No downloaded files.
- Tones of struck things follow from size and material: look up the ratios for bars, plates and bells instead of guessing, and name the source.

## Makes
1. `ship.sounds.ron`: steps on wood, wet wood and stone; rope creak, block squeak, canvas flap, hull creak, wave slap, cannon near and far, splash, bell.
2. `land.sounds.ron`: steps on grass, gravel, earth and stone; door, latch, ladder rung, crate dragged.
3. A small tool that compares a sound with a description in numbers: how fast it fades, its strongest tones, brightness, and how much two variants differ.
4. What the recipes can't do, as a request in `collab/requests/`. Known already: sounds that go on while they move, echo, delay with distance.

## Done when
- [ ] `Bank::load` accepts both files, and every sound plays through `Player::record` without clipping
- [ ] Four variants of each step differ audibly and measurably, and none sticks out in loudness by more than 3 dB
- [ ] A tour of at most 60 s for each bank as WAV, at most 6 MB together, with a list of what is heard when. `@saaf1` or a listening model can then judge it
- [ ] The table of numbers for each sound, with its source
