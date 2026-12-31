# Build plan: sound and controls in the window

- **Status:** Approved by `@saaf1` on 2026-12-30 on condition that it survives a hard review. **Review passed the same day,** after three rounds by agents who didn't write it ([the first](../research/sound-and-controls-review/README.md) found nine faults). Ready to build. Nothing built. From the [breaking plan](./BREAKING-PLAN.md#beside-them-sound-and-controls-in-the-window).
- **Built for:** agents without a Mac, a person or ears.

## The idea
`eng-input` turns keys into commands. `eng-audio` turns contacts into sound. The window uses neither. This plan joins them: someone walks through a scenario and sees and hears what a person there does.

`sandboxes/land` already writes footsteps, falls and wind to a sound file, without a window. That code moves into the engine.

## Rules
1. **One door.** Keys become commands, and commands are recorded.
2. **Never one player.** Each has a device, a command and a view. This window shows one of them.
3. **Sound only listens.** It changes nothing.
4. **Free until used.** Without `--play` or `--sounds` all stays as it is.
5. **Playing and sound run in line** (`--in-line` exists). Otherwise a thread works up to 6 steps ahead: keys would act late, and sound would come 0.1 s too early.
6. **No shared file:** no step changes anything in `eng-sim`. In `eng-bevy` others work on `view.rs`, `capture.rs`, `lib.rs` and `Cargo.toml` too: one owner at a time.
7. **Nobody says "it sounds good".** A machine can judge clicks, silence at rest, time, side, louder or lower. `@saaf1` judges the rest, by one video with sound.

## The steps
One pull request each. **3, 4 and 5a come first:** videos with sound reach `@saaf1`, a window rarely does. 1 and 2 can go beside them. 5b comes last.

### 1. Keys become commands
- **Build:** `Steered`, which always drives a `Ruled` from [a place for a game's rules](./GAME-RULES.md), with `NoRules` for a plain scenario, which may be short. So `eng-bevy` depends on `eng-rules`, and **steps 1 and 2 of that plan come first.** The window puts keys, mouse and sticks into a handle they share. Before each step `Steered` takes them out, makes commands and hands them on. **`Ruled` alone records.**
- A tap waits until a step has seen it. A mouse move counts once, whether a picture needs no step or three. When the window loses focus, keys, mouse buttons and sticks are let go, and what waits is forgotten. Bevy does that for the keyboard only.
- Looking follows the mouse at once in the picture: the last look plus what still waits.
- A default mapping as a text file: the first person has keyboard and mouse, the second the gamepad. With `--pad` the first has the gamepad. Bindings without a person are left out.
- **Files:** `crates/eng-bevy`: new `src/controls.rs`, `src/play.rs` ("play again" is off while someone plays), `Cargo.toml`, `src/lib.rs`.
- **Size:** about 450 lines.
- **Done when,** without a window:
  - for 20, 60 and 144 pictures a second and for uneven ones, the commands match **one table each,** written first by someone else. Looking within 1e-9 rad.
  - a tap of 2 ms and a mouse move, at 50 moments spread over two steps, each count exactly once
  - a key, a mouse button and a stick that are held while focus goes are up in the next step
  - two devices move two people, and the recording ends with the same bits in plain `Sim`.

### 2. Walk through a scenario
- **Build:** `eng-view --play <person>`, `--record <file>`, `--replay <file>`. The camera is at the eyes, at the height where the ears are too, turns with the mouse at once and follows a moving floor. `Steered` keeps place, height, `Runner::ahead` and look of the last 34 steps (films go back 32), and pictures blend between two of them. A replay runs in plain `Sim` through `Replay`, without `Steered`, and keeps and blends the same 34 steps. One's own body is hidden. Flying and Tab are off.
- `cargo xtask video --replay <file>` films a recording from the eyes. The recording is written on closing, on failure and every 10 s.
- **Files:** `crates/eng-bevy/src/view.rs`, `capture.rs`, `controls.rs`, `play.rs`, both programs in `src/bin`, `xtask/src/visual/video.rs`.
- **Size:** about 400 lines.
- **Done when:** at 144 pictures a second the eyes are within 1 mm and 0.01 degrees of the drawn person and floor, also crouched and on a turning floor. A replay ends with its fingerprint, and one cut off by a crash still plays. Another agent sees the walk in a film, no body in the way.

### 3. Far sounds come later, big things sound big
- **Build:** a sound starts in the first step in which it has travelled, at 343 m/s, as far as the listener is away **by then**. After a jump of the listener (faster than sound, such as a camera cut), whatever would have passed is forgotten. The list of those on their way is limited: the quietest at the listener goes and is counted.
- Pitch falls with the **mass** of the falling thing, which `Event` now carries: `Foley` knows no size. If the mass isn't known, the pitch stays. How strongly pitch falls is a number in the bank, and 0 turns it off. Loudness grows on, more gently, up to 100,000 Ns. Today 1 t and 20 t sound alike.
- **Files:** `crates/eng-audio/src/player.rs`, `foley.rs`, `lib.rs`, tests there and in `sandboxes/land` (add the travel time, stay as strict).
- **Size:** about 220 lines.
- **Done when:** a bang 171.5 m away is heard after 30 steps, after 42 by someone flying away at 100 m/s, after 23 by someone coming, each give or take one. One nearer than 2 m comes at once. A camera cut starts no more than three. Of 1,000 bangs of rising strength the loudest 32 are heard. A 20 t block sounds lower and louder than 1 t. Things at rest are silent.

### 4. Hearing moves into the engine
- **Build:** `Hearing`, from `sandboxes/land`. After each step it plays footsteps, hits, wind and rain for whoever listens. `step` takes one struct, so that lasting sounds can be added without a rebuild. **What a thing is made of comes from the thing itself,** the same word that breaking uses, and the bank finds the sound for `oak` or else for its kind, `wood` ([the words](../../assets/materials/words.ron), handed in as data). For things that don't say it yet, and for exceptions, a text file does, and `Hearing::made_of(name, material)` for what comes later. Things left out get the bank's ordinary sound, a wrong name is an error. Without a weather file the air is still. New: it follows what comes, goes or gets another body (`Frame::since`).
- Footsteps keep `Foley`'s counter here. Moving to the one that makes footprints ([People](./PEOPLE.md)) changes the sound, so it is a pull request of its own.
- **Files:** `crates/eng-audio`: new `src/hearing.rs`, `src/foley.rs`, `Cargo.toml`, `src/lib.rs`. `sandboxes/land`.
- **Size:** about 250 lines.
- **Done when:** land's sound file has the same bytes as just before this step, with old and new code run in one test. A **metal** crate added in play sounds as metal, also after it got another body. If only `oak` is said, it sounds as wood. Of a thousand crates that came and went, `Hearing::remembers()`, which counts `Foley`'s lists too, gives the number from before.

### 5a. Sound in videos
- **Build:** `--sounds <folder>` (bank, materials, weather) for `cargo xtask video`. The ears are the person's, or at the camera, whose own speed makes no wind.
- **Files:** `crates/eng-bevy` (new `src/heard.rs`, `lib.rs`, `capture.rs`, `Cargo.toml`), `xtask/src/visual/video.rs`.
- **Size:** about 250 lines.
- **Done when,** measured from the finished video's sound track: in still air, metal crates of 200 kg fall 10 m and 171.5 m away, each heard as late as its distance says, give or take two steps. One on the left is louder on the left. Behind a wall, metal on stone is at least 20 dB quieter with the change of pitch off and at least 12 with it on (low sounds pass a wall more easily), and wood on grass at least 12. The simulation ends the same with and without sound. **`@saaf1` gets one video.**

### 5b. Sound in the window
- **Build:** the same for `eng-view`. Speakers are a build feature. Without a sound card, or if it goes away, one line says so, the picture goes on and nothing piles up in memory.
- **Files:** `crates/eng-bevy/src/view.rs`, `heard.rs`.
- **Size:** about 150 lines.
- **Done when:** the simulation ends the same without a card, and when a made-up one fails in the middle.

## When to stop
- After two honest tries at the same fault, park the step. 1 and 2 are useful without 3 to 5a, and the reverse.

## What waits
**Lasting sounds are the next plan after this one:** engines, sails, water, wheels, things that slide or creak. All of those are silent until then.

A camera behind the person, which must stop at walls (ears stay at the head). Steering a car or a ship instead of a person. Menus. Split screen. Music. Echo. A limit for many equal hits. The biggest battles.

## Questions for `@saaf1`
Without an answer the default is built.
1. **Through the person's eyes first, a camera behind them later?** Default: yes.
2. **Does one ask to play with `--play`, while opening a scenario only shows it?** Default: yes.
3. **May playing begin with small and middle-sized scenes?** Default: yes.
