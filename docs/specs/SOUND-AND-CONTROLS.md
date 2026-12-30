# Build plan: sound and controls in the window

- **Status:** Approved by `@saaf1` on 2026-12-30 **on one condition:** it first survives the same hard review as the other plans, with its riskiest parts tried out. **First review, 2026-12-30: not passed yet.** [Nine faults block it](../research/sound-and-controls-review/README.md). They get mended here and are checked again before anyone builds. From the [breaking plan](./BREAKING-PLAN.md#beside-them-sound-and-controls-in-the-window).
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
6. **No shared file:** no step changes anything in `eng-sim`.

## The steps
One pull request each. 1 and 3 can go side by side. 2 needs 1, 4 needs 3, 5 comes last.

### 1. Keys become commands
- **Build:** a wrapper `Steered`. The window only collects keys, mouse and sticks. Before each step `Steered` turns them into commands and records them. A press shorter than a picture isn't lost. A mouse movement or single press counts once, even if one picture needs three steps. Without focus, all keys are up.
- A default mapping as a text file: keyboard with mouse, and gamepad.
- It also takes a [game with rules](./GAME-RULES.md), which then records. Neither waits for the other.
- **Files:** `crates/eng-bevy`: new `src/controls.rs`, `Cargo.toml`, `src/lib.rs`.
- **Size:** about 350 lines.
- **Done when,** without a window: made-up key presses at 20, 60 and 144 pictures a second give the commands written down first. Two devices move two people. A key acts in the next step. The recording ends with the same bits in plain `Sim`.

### 2. Walk through a scenario
- **Build:** `eng-view --play <person>`, `--record <file>`, `--replay <file>`. The camera is at the eyes, turns with the mouse at once and follows a moving floor (`Runner::ahead`). One's own body is hidden. Flying and Tab are off. `cargo xtask video --replay <file>` films a recording from the eyes. A finished recording is replayed once to add its fingerprint.
- **Files:** `crates/eng-bevy/src/view.rs`, `capture.rs`, `controls.rs`, both programs in `src/bin`, `xtask/src/visual/video.rs`.
- **Size:** about 400 lines.
- **Done when:** the eyes are within 1 mm of where the person's place and height say, also crouched and on a turning floor. Another agent sees the walk in a film, no body in the way.

### 3. Far sounds come later
- **Build:** a sound starts after distance ÷ 343 m/s, to the nearest step. The list of those on their way is limited: when full, the quietest goes and is counted.
- **Files:** `crates/eng-audio/src/player.rs`, tests there and in `sandboxes/land` (add the travel time, stay as strict).
- **Size:** about 150 lines.
- **Done when:** a bang 171.5 m away is heard 30 steps later, give or take one. One nearer than 2 m comes at once. A thousand bangs neither clip nor grow the list.

### 4. Hearing moves into the engine
- **Build:** `Hearing`, from `sandboxes/land`. After each step it plays footsteps, hits, wind and rain for whoever listens. A text file says what things are made of, until [material files](./BREAKING.md) do. Anything else gets the bank's ordinary sound. Without a weather file the air is still. New: it follows what comes, goes or gets another body (`Frame::since`).
- **Files:** `crates/eng-audio`: new `src/hearing.rs`, `Cargo.toml`, `src/lib.rs`. `sandboxes/land`.
- **Size:** about 250 lines.
- **Done when:** land's sound file has the same bytes before and after. A crate added in play sounds when it lands. Of a thousand crates that came and went, nothing is remembered.

### 5. Sound in the window and in videos
- **Build:** `--sounds <folder>` (bank, materials, weather) for `eng-view` and `cargo xtask video`. The ears are the player's, or at the camera. Speakers are a build feature. Without a sound card, or if it goes away, one line says so and the picture goes on.
- **Files:** `crates/eng-bevy` (new `src/heard.rs`, `lib.rs`, `view.rs`, `capture.rs`, `Cargo.toml`), `xtask/src/visual/video.rs`.
- **Size:** about 300 lines.
- **Done when:** in a video, heavy crates fall 10 m and 171.5 m away, and each bang comes as late as its distance says, give or take two steps. A drop behind a wall is at least 20 dB quieter. The simulation ends the same with and without sound, and without a sound card.

## When to stop
- After two honest tries at the same fault, park the step. 1 and 2 are useful without 3 to 5, and the reverse.

## What waits
A camera behind the person, which must stop at walls. Menus. Split screen. Music. Echo. Moving sounds. A limit for many equal hits. The biggest battles. Judging by ear.

## Questions for `@saaf1`
Without an answer the default is built.
1. **Through the person's eyes first, a camera behind them later?** Default: yes.
2. **Does one ask to play with `--play`, while opening a scenario only shows it?** Default: yes.
3. **May playing begin with small and middle-sized scenes?** Default: yes.
