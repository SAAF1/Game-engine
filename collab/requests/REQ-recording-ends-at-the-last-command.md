# REQ: A recording forgets the steps after the last command

- **Status:** DONE, with this ticket
- **From:** Physics lane, which tried to break recording and replay ([#113](https://github.com/SAAF1/Game-engine/pull/113))
- **Crates:** `eng-input` (`Recording`), a line in `eng-sim`

## Problem
A run of 100 steps with one command in step 0 can't be replayed: "the replay ended with 60fc…, the recording with 1e3f…". Nothing went differently. `Recording::steps` is one past the last *command*, so the replay stops after 1 step, and there is no way to say that the run went on.

Commands may have gaps, and in the middle of a run those replay fine. Only the end is lost. A game that calls `Mapper::sample` each step never sees this. An AI, a network player who drops out, or a test does.

## Smallest case
```rust
let command = Command { walk: [0.0, 1.0], ..Command::idle(0, PlayerId(0)) };
recording.record(&command)?;
live.command(&[command])?;
for _ in 0..100 {
    live.step()?;
    recorder.observe(&live)?;
}
recording.set_fingerprint(Some(recorder.report(&live)?.fingerprint));
replay(&mut Sim::load(path)?, &recording)?; // fails
```

## Direction
The file has `steps` already and may end later than its last change. Something like `Recording::end(steps)`, which refuses to go back, and a line in its documentation to call it before `set_fingerprint`.

## What held
1,200 random sessions of 100 to 800 steps with two or three players replayed to the same fingerprint, and their files read back and written again were the same text. They had commands in 1 to 100% of the steps, people on the ladder, the turning platform and the ground, crouching, jumping, negative zeros, tiny numbers and yaws up to a million radians. Commands that `validate` refuses were refused by both sides.

Not tried: saving in the middle of a session, which isn't built yet.

## Done when
- [x] The case above replays, also after writing and reading the file
- [x] Ending before the last command is refused

## Result
`Recording::end(steps)`, called before `set_fingerprint`. The format is the same, so old files load as before.
