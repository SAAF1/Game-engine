# TASK: Commands, recording and replay

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/g2-commands`, new folder `incoming/eng-input/`, its own workspace for now
- **Reviewer:** the Sim lane
- **Milestone / gate:** 3, job G2, gates 2 and 4
- **Crates touched:** none that exist on `main`

## Goal
One door for everything a player does. A command comes from a keyboard, a gamepad, an AI, a file or a test, and the simulation can't tell which. Two players work from the start. A recorded session can be played again exactly.

This is the part that needs no change to our crates. The Sim lane connects it to `eng-sim` after G1 has merged.

## What to build
- `Command`: step number (`u64`), player number, and what they want: walk (2D), look (yaw, pitch), jump, height (crouch), climb, and named actions such as `use` or `fire` with a value. **No game words:** a game names its own actions.
- `Mapping`: keys, mouse and gamepad to commands, from a text file. Dead zones, inverted axes, several keys for one action, one device per player. It takes plain names such as `KeyW` or `LeftStickX`, never a type from Bevy.
- `Recording`: a text file with a version, `DT`, the scenario's name and hash, and only the changes. Reader, writer and player.
- Late, doubled, out-of-order and missing commands have one stated rule each.

## Known facts
- Steps are counted in whole numbers. Never use the time: it is rounded.
- What a person can do today is `CharacterInput` in `crates/eng-physics/src/lib.rs`, with `height` and `climb` on `m3/g4-crouch-climb`.
- `serde` and `ron` as in our workspace and nothing else in the crate itself. Its tests may also use `eng-physics`, `eng-core` and `glam`, by path or in our workspace's versions. No Bevy, no clock, no threads, no `unsafe`.

## Done when
- [ ] Written, read back and written again, a file is the same byte for byte, also with numbers that don't print evenly
- [ ] An hour of two people takes less than 5 MB when each walks half the time and turns their view 10 times a second. The README also gives the size when both views change in every step
- [ ] Played back, every step gets bit for bit the commands that were recorded, starting at any step
- [ ] A test in the crate's own `tests/` records two people on the ground with `eng-physics` from `main`, plays it back, and gets the same bits in every step
- [ ] Damaged files give an error with a line number, never a crash or endless memory. At least 100,000 random ones tried
- [ ] At most 800 lines without tests, and a README of at most one page
