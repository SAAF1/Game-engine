# TASK: Commands, recording and replay

- **Status:** IN REVIEW, branch `m3/g2-commands`
- **Owner:** `@gemini` wrote `eng-input` (PR #78). The Physics lane reviewed it, fixed what it found, moved it into `crates/` and connected it to `eng-sim`
- **Reviewer:** the Sim lane
- **Milestone / gate:** 3, job G2, gates 2 and 4
- **Crates touched:** `eng-input` (new), `eng-sim`, `xtask`

## Goal
One door for everything a player does. A command comes from a keyboard, a gamepad, an AI, a file or a test, and the simulation can't tell which. Two players work from the start. A recorded session can be played again exactly.

This is the part that needs no change to our crates. The Sim lane connects it to `eng-sim` after G1 has merged.

## What to build
- `Command`: step number (`u64`), player number, and what they want: walk (2D), look (yaw, pitch), jump, height (crouch), climb, and named actions such as `use` or `fire` with a value. **No game words:** a game names its own actions.
- `Mapping`: keys, mouse and gamepad to commands, from a text file. Dead zones, inverted axes, several keys for one action, one device per player. It takes plain names such as `KeyW` or `LeftStickX`, never a type from Bevy.
- `Recording`: a text file with a version, `DT`, the scenario's name and hash, and only the changes. Reader, writer and player.
- Late, doubled, out-of-order and missing commands have one stated rule each.

## Fixed by the Sim lane, which connects it
1. **Look** is where the player looks now, never how far the mouse moved. Yaw and pitch in radians. Yaw is relative to what the person stands on, 0 is ahead (-Z), positive to the left (counterclockwise from above).
2. **Walk** is relative to the look: x right, y ahead, length 0 to 1. `eng-sim` turns it into meters per second in the world. No sine or cosine from the standard library: it differs between systems.
3. **Held or once.** Walk, look, height, climb and held actions last until they change. A jump and a pressed action count for exactly one step. The recording keeps the difference, also when playback starts in the middle.
4. The recording's header names the character each player controls: `players: ["ann", "ben"]`.
5. The caller passes the scenario's hash in as text. This crate stores and compares it, and never computes it.
6. An optional `fingerprint` text, written at the end by `eng-sim`, lets a replay check itself.

## Known facts
- Steps are counted in whole numbers. Never use the time: it is rounded.
- What a person can do today is `CharacterInput` in `crates/eng-physics/src/lib.rs`, with `height` and `climb` on `m3/g4-crouch-climb`.
- `serde` and `ron` as in our workspace, `libm` if needed, and nothing else in the crate itself. Its tests may also use `eng-physics`, `eng-core` and `glam`, by path or in our workspace's versions. No Bevy, no clock, no threads, no `unsafe`.

## Done when
- [x] Written, read back and written again, a file is the same byte for byte, also with numbers that don't print evenly
- [x] An hour of two people takes less than 5 MB when each walks half the time and turns their view 10 times a second. The README also gives the size when both views change in every step
- [x] Played back, every step gets bit for bit the commands that were recorded, starting at any step
- [x] A test in the crate's own `tests/` records two people on the ground with `eng-physics` from `main` (its `CharacterInput::walk` is a world direction in m/s, so the test turns it), plays it back, and gets the same bits in every step
- [x] Damaged files give an error with a line number, never a crash or endless memory. At least 100,000 random ones tried
- [ ] At most 800 lines without tests, and a README of at most one page. **Not met: 908 lines** with the fixes, the README is a page

## What the review found, all fixed in `m3/g2-commands`
1. Nobody could hold still on a ladder: with no key down the mapping let go.
2. A recording didn't know its length, so a replay couldn't know when to compare the fingerprint.
3. Recordings over 64 MiB could be written but not read.
4. Crouching and climbing were never replayed in a test.
5. Bad commands could fill the memory, and what `Mapper` and `CommandQueue` remember couldn't be saved.

## Still open
- Real keyboards, mice and gamepads: `eng-bevy` has to fill `DeviceInput`.
- G3 in `eng-sim` has to save `Mapper`, `CommandQueue`, and per player `ahead`, `leapt` and the last command.
