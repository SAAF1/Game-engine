# Hard review: sound and controls in the window

**Verdict: build after these changes.** The idea holds and the pieces exist. Six "done when" lines let a broken build pass or fail a good one, and four places leave the builder to guess at the design.

(m) = measured here, (r) = read in the code, (c) = calculated, (g) = guessed. Paths are in the engine repo. No speakers, no Mac, no Bevy build: nothing about the real window was tried.

## Blocking faults

1. **Step 1 has no door for the keys, and the file list is wrong.** (r)
   `SimApi::step` takes no input (`eng-sim/src/lib.rs:719-738`). `Player.sim` and `Playing` are private (`eng-bevy/src/play.rs:20-21, 347`). "Play again" calls `S::load`, which knows no mapping, person or recording (`play.rs:371-387`). `SimApi` also has no `physics()`, `characters()` or `ahead()`, so `Steered` can't wrap just any simulation. The plan says `Ruled` records under rules, but not how commands reach it; `GAME-RULES.md` step 2 doesn't say either.
   *Change:* the window and `Steered` share one handle (`Arc<Mutex<Held>>`). `Steered` implements `SimApi` and drives something with one small trait: `command(&[Command])`, `ahead`, `physics`, `characters`. `Sim` has it now, `Ruled` gets it in its step 2. Whoever holds the `Sim` records, never both. "Play again" is off while playing.

2. **A lost key press passes step 1's check.** (m)
   I planted "a tap in a picture that needs no step is forgotten". My script of 14 inputs passed at 20, 60 and 144 pictures. At 144 pictures 54% of all tap times fall in such a picture. The replay check caught none of 6 planted faults: a recording repeats a wrong command faithfully.
   *Change:* taps and mouse moves are tried at 50 moments spread over two steps, so that pictures with 0, 1 and 3 steps are all hit. The replay check stays, but counts only as proof of recording.

3. **"The commands written down first" can't be one table.** (m)
   The same tap lands in step 11 at 144 pictures and in 12 at 60. The same mouse path ends at yaw -1.158 at 20 pictures and -1.1580000000000006 at 60 and 144.
   *Change:* one table per speed, with a tolerance of 1e-9 rad for looking.

4. **"Without focus, all keys are up" isn't free.** (r)
   Bevy lets go of the keyboard only (`bevy_input-0.20.1/src/keyboard.rs:199-203`). Mouse buttons and the gamepad stay as they were (`button_input.rs:67`). A cannon would go on firing.
   *Change:* the collector clears everything itself on losing focus: keys, mouse buttons, sticks, waiting taps and mouse moves. The check holds a key, a mouse button and a stick.

5. **The default mapping can't work as described.** (m)
   A person has one device: a second binding for player 0 is refused ("invalid or duplicate binding", `eng-input/src/mapping.rs`, `validate`). With a gamepad for player 1 and only one person playing, the run stops: "player 1 can't give a command for step 0".
   *Change:* say it: the first person has keyboard and mouse, the second the gamepad. With `--pad` the first has the gamepad. Bindings without a person are left out before sampling.

6. **The eyes in step 2 can't be drawn from what exists.** (r, c)
   `Frame` holds the feet, not the height (it changes when crouching) nor `ahead` (`eng-sim/src/lib.rs`, `Frame`). `Runner::ahead` is that of the newest step, while the picture shows up to one step earlier. On a floor turning at 0.5 rad/s that is up to 0.48 degrees off, jumping 60 times a second. The check "within 1 mm" measures place, not direction, so it passes.
   *Change:* `Steered` keeps place, height and `ahead` of the last 33 steps (filming goes back 32, `capture.rs` RUN_UP) and blends between two. Check the direction too: at 144 pictures, within 0.01 degrees of the drawn floor.

7. **Step 3's time is wrong as soon as the listener moves, and its last check can't fail.** (m)
   171.5 m away, time fixed when the bang happens: always 30 steps. Right would be 36 for someone falling at 60 m/s, 42 flying away at 100 m/s, 23 flying towards it. Asking in each step "has the sound reached the listener yet?" gave 36, 42 and 23, with the same amount of code.
   "Neither clip": the limiter never lets anything above 0.95 through. 1,000 of the heaviest hits at 5 m measured 0.950, with or without a list. And a list that drops the newcomer instead of the quietest passed too: same length, same count (744), but 10 dB quieter.
   *Change:* ask in each step. If the listener moved faster than sound (a camera cut), forget what would have passed: otherwise 87 sounds start in one step. Check that the loudest bangs survive.

8. **Step 4's checks pass if `Hearing` follows nothing.** (m)
   `Foley` hears unknown things by itself. A crate that nobody declared landed in the same step, only 0.8 dB quieter and as "thud" instead of metal. And nobody can check "nothing is remembered": `Foley` has no way to ask (`eng-audio/src/foley.rs:37-55`).
   *Change:* the added crate is metal, and the check is on the material of the event. Add `Hearing::remembers() -> usize`. Also: a thing that gets another body keeps its material, and after more than 16 steps without listening everything is read again (`Since::All`).

9. **"At least 20 dB quieter behind a wall" fails on a good build.** (m)

   | What falls | Quieter |
   |---|---|
   | wood on grass | 14.7 dB |
   | wood on stone | 16.8 to 17.4 dB |
   | stone on stone | 18.2 to 19.9 dB |
   | metal on stone | 24.1 to 26.1 dB |

   *Change:* metal on stone at least 20 dB, wood on grass at least 12 dB.
   The far crate needs numbers as well: at 171.5 m a 20 kg crate is at -65 dB, below a wind of 4 m/s (-56 dB). Use 200 kg or more (-46 dB) in still air.

## How it will sound
Measured from recordings (`wav/`), with land's sounds.

- **Good:** no clicks in any case (the finder does find a planted one). Nothing clips. 20 crates lying in stacks for 10 s: not one sound. Neighbouring hits share a sample by chance only (26% with 4 versions), and pitch varies too.
- **Everything heavy sounds the same.** Loudness stops at 1,000 Ns (`player.rs:208`), pitch never follows size. At 171.5 m, 200 kg and 1,000 kg are both -46.3 dB. A 20 t block is no louder than 1 t (-12.9 against -11.1 dB). A mast will sound like a crate.
- **Sliding, rolling and creaking are silent.** A 50 kg crate slid 16 m over stone at first 12 m/s: no event at all. Joints make none either (r).
- **Footsteps are a metronome:** on a stair 30 steps apart, 23 of 29 times exactly. Never more than one sound at a time, no cloth, no breath.
- **Light things vanish:** 1 kg from 2 m, heard at 5 m: -59 dB. Most of land lies at -43 dB.
- **Fast flight drowns all:** from 31 m/s on, wind is at -9.5 dB, as loud as 200 falling stones at 8 m.
- **Nobody hit by a crate makes a sound** (r).

*Cheap and worth it, about 60 lines (g), in step 3:* pitch falls with the size of the falling thing, and the loudness limit goes from 1,000 to 100,000 Ns with a gentler slope above 1,000. Check: 20 t is lower and louder than 1 t.

**A machine can judge:** clicks, clipping, silence at rest, time, side (left or right), louder/quieter, pitch by size, repeats, number dropped.
**Only a person can:** whether wood sounds like wood, whether a wall falling is a crash or a rattle, whether steps get on one's nerves, the balance of wind and hits. The plan should say: one video with sound goes to `@saaf1` after step 5, and nobody claims it "sounds good" before.

## Cost (m, one step has 16.7 ms)

| Hits a second | Mean | Worst | Dropped |
|---|---|---|---|
| 0 | 0.26 ms | 0.47 ms | 0 |
| 100 | 1.15 ms | 1.45 ms | 0 |
| 1,000 | 1.74 ms | 2.17 ms | 156 of 10,000 |

With 200 crates to look through for walls, mixing included. It levels off because only 32 sounds play. `Foley` adds 0.05 ms (100 crates) to 0.11 ms (200 stones). The list costs 0.006 ms.

## Keys (m)
"A key acts in the next step" holds for a good collector, if "next" means the next one after the picture that sees the key.

| Pictures a second | Acts after, mean / worst | Seen after, mean / worst |
|---|---|---|
| 20 | 26 / 49 ms | 26 / 49 ms |
| 60 | 8 / 16 ms | 25 / 33 ms |
| 144 | 7 / 20 ms | 9 / 20 ms |

The recording ended with the same bits every time, also with uneven pictures and two devices.

## Planted faults: does the plan notice?

| Fault | Noticed? |
|---|---|
| Mouse counted in each step of a picture | only at 20 pictures |
| Short tap lost | only if the script has one |
| Mouse button stuck after focus is lost | only if the script has one |
| Keys one step late | yes |
| Two people swapped | yes |
| Tap lost in a picture without a step | **no** |
| Sound at 300 instead of 343 m/s | yes (34 steps) |
| Newcomer dropped instead of the quietest | **no** |
| `Hearing` follows nothing | **no** |
| Left and right swapped | **no**, nothing asks (r) |

## Four other games
- **Siege:** walls fall, 42 of 439 hits dropped, fine. All stones sound equally big. Explosions need a loud event of their own; the bank has "blast" but nothing sends it.
- **Town with cars:** stuck. `Runner::obey` ignores actions, and orders know only a course (`Steer`) and a share of force (`Drive`). Someone at a wheel would also walk. Needs game rules to read "steer" and "gas", and machines to take them. The mapping can already carry both as named axes, and `Mapper::rebind` can change keys on getting in. Nothing here must be rebuilt.
- **Hero seen from behind:** the camera waits, rightly. Let ears and eyes be two places from the start: ears stay at the head.
- **Flying:** fault 7, and the wind.

**Lasting sounds are left out: acceptable, no rebuild,** if step 4 leaves room. `Player` already moves every playing sound in each step. Missing are a sample without end, a changing pitch and a caller that says where it is now, about 250 lines (g). So `Hearing::step` takes one struct, not a row of values, and this becomes the next plan: without it there are no engines, sails, water, wheels or sliding.

## Too much? Too little?
No tenth-sized version gives 80%. But the order can be better: `@saaf1` rarely runs builds and gets videos. **Sound in videos** (4, then the video half of 5) is worth most and touches the least. Speakers in the window can come last. Nothing else is overbuilt.

## Clashes
- `view.rs`, `capture.rs`, `lib.rs`, `Cargo.toml` of `eng-bevy` and `video.rs` in steps 2 and 5: others change them in the same round. One owner at a time.
- By the time this is built, material files exist (it comes after breaking). Then step 4's own material text file is work for the bin. Ask that plan for a sound name per material.
- `PEOPLE.md` wants footprints and footsteps from one counter. `Foley` has its own. Say who changes it.
- Rule 6 is right (r): `physics`, `characters`, `bodies`, `ahead` and `record` are public. The rules plan does change `players.rs`.

## Smaller faults
- When is a recording saved? On closing, on "simulation failed", every 10 s? A crash is when one wants it. Without a fingerprint `xtask sim --replay` refuses it (`xtask/src/sim/mod.rs:138`).
- Looking with a stick moves once per step, so at 144 pictures it stutters. Show the mouse at once as "last look plus what waits".
- Ears at a camera: is its speed wind? A flying camera would roar, a cut would be a storm. Say no.
- Ears are at 0.94 of the height in land. Use the same for the eyes.
- If the sound card goes away, don't fall back on `Player::record`: it grows by 384 kB a second.
- Wrong names in the material file must stay errors (land's test `wrong_names_are_found_while_loading`), only things left out get the ordinary sound.
- A film that starts late needs its sound cut to match.
- In a window at 20 pictures, three steps of sound start together, up to 50 ms off. Only videos are exact.
- Land has tests that a hit is heard within one step: they need the travel time.

## What holds (r)
`--in-line` exists (`view.rs:208-212`). A thread works up to 6 steps ahead (`ahead.rs:21`). Gamepads need nothing new: gilrs comes with Bevy's `3d` feature already. Speakers use cpal behind `eng-audio/speakers`, and `xtask check --all` builds it. Licences (MIT or Apache-2.0) fit ADR-011. Sizes look right, but step 1 is nearer 450 lines and step 5 nearer 400 (g).

## Not checked
Real keys, focus or gamepad in a Bevy window. Real speakers and their delay. The Mac. A turning floor with a person on it (only calculated). A creaking joint (no such sound exists). The ffmpeg part. Whether anything sounds good.

## Proposed text for the steps

### 1. Keys become commands
- **Build:** a wrapper `Steered` round a simulation with commands (`Sim` now, a game with rules later). The window puts keys, mouse and sticks into a shared handle. Before each step `Steered` takes them out, makes commands and gives them on. Whoever holds the `Sim` records. A tap waits until a step has seen it. A mouse move counts once. Losing focus lets go of keys, mouse buttons and sticks, and forgets what waits.
- Default mapping as a text file: first person keyboard and mouse, second the gamepad. With `--pad` the first has the gamepad. Bindings without a person are left out.
- **Files:** `crates/eng-bevy`: new `src/controls.rs`, `play.rs` ("play again" is off), `Cargo.toml`, `lib.rs`.
- **Size:** about 450 lines.
- **Done when,** without a window:
  - for 20, 60 and 144 pictures and for uneven ones, commands match one table each, written first by someone else. Looking within 1e-9 rad.
  - a tap of 2 ms and a mouse move, at 50 moments spread over two steps, each count exactly once.
  - a key, a mouse button and a stick held while focus goes are up in the next step.
  - two devices move two people. The recording ends with the same bits in plain `Sim`.

### 2. Walk through a scenario
- As before, and: `Steered` keeps place, height and `ahead` of the last 33 steps, and pictures blend between two. The recording is saved on closing, on failure and every 10 s.
- **Files:** also `crates/eng-bevy/src/play.rs`.
- **Done when:** at 144 pictures, eyes within 1 mm and 0.01 degrees of the drawn person and floor, also crouched and on a turning floor. A replay ends with its fingerprint, and one cut off by a crash still plays. Another agent sees the walk in a film, no body in the way.

### 3. Far sounds come later, big things sound big
- **Build:** a sound starts in the first step in which it has travelled as far as the listener is away by then. After a jump of the listener, what would have passed is forgotten. The list has a limit: the quietest at the listener goes and is counted. Pitch falls with the falling thing's size, and loudness grows on, more gently, up to 100,000 Ns.
- **Files:** `crates/eng-audio/src/player.rs`, `foley.rs`, `lib.rs`, tests there and in `sandboxes/land`.
- **Size:** about 220 lines.
- **Done when:** a bang 171.5 m away is heard after 30 steps, after 42 by someone flying away at 100 m/s, after 23 by someone coming, each give or take one. A camera cut starts no more than three. Of 1,000 bangs of rising strength the loudest 32 are heard. A 20 t block sounds lower and louder than 1 t.

### 4. Hearing moves into the engine
- As before, and: `step` takes one struct, so that lasting sounds can be added. If material files exist by then, they say the sound and there is no second file.
- **Done when:** land's sound file has the same bytes before and after. A metal crate added in play sounds as metal, also after it got another body. Of a thousand crates that came and went, `remembers()` gives the number from before. A wrong material name is an error.

### 5a. Sound in videos
- **Build:** `--sounds <folder>` for `cargo xtask video`. The ears are the person's or at the camera, whose own speed makes no wind.
- **Done when:** in still air, crates of 200 kg fall 10 m and 171.5 m away, each as late as its distance says, give or take two steps. One on the left is louder on the left. Behind a wall, metal on stone is at least 20 dB quieter and wood on grass at least 12 dB. The simulation ends the same with and without sound. `@saaf1` gets one video.

### 5b. Sound in the window
- **Build:** the same for `eng-view`, speakers as a build feature. Without a card, or if it goes away, one line says so and nothing is kept in memory.
- **Done when:** the simulation ends the same without a card and when it goes away in the middle (a made-up output that fails).

**Next plan after this:** lasting sounds (engine, sail, water, wheel, sliding).
