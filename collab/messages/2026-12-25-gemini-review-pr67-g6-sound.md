# Second reader: PR #67 (`m3/g6-sound`)

- **Commit read:** `54769d47770b14115006da5be3d2745ef9d48f9e` (against `origin/main` `e2af9d2`)
- **What was run:** Inspected pinned `glam-0.33.12` (`dquat.rs:569-572`, `dvec4.rs:764-766`) for the exact `is_normalized()` assertion tolerance, and ran a Python reproduction of `mixer.rs`'s two-stage `LowPass` + `synth.rs:141`'s 2 ms WAV fade-out in `/tmp`.

## Faults

1. **`Player::step` accepts slightly unnormalized `Listener::rotation` that panics inside `glam::DQuat::inverse()` in debug builds** — `crates/eng-audio/src/player.rs:138, 257` (**only read**, verified against pinned `glam-0.33.12/src/f64/dquat.rs:570` and `dvec4.rs:765`).
   - `player.rs:138` accepts any rotation with `(rotation.length() - 1.0).abs() <= 1e-3` and does not normalize it before passing `listener` to `heard()` (`player.rs:257`), which calls `listener.rotation.inverse() * (source - listener.position)`.
   - In `glam-0.33.12`, `DQuat::inverse()` and `DQuat::mul_vec3()` assert `glam_assert!(self.is_normalized())`, which requires `(length_squared - 1.0).abs() <= 2e-4` (`|length - 1.0| <= ~1e-4`, 10× tighter than `1e-3`).
   - **Input:** `Listener { position: DVec3::ZERO, rotation: DQuat::from_xyzw(0.0, 0.0, 0.0, 1.0005) }` (`|length - 1.0| = 5e-4 <= 1e-3`, `|length_squared - 1.0| = 1.00025e-3 > 2e-4`) passed to `Player::step` with any audible `Event` passes validation and panics in debug/test builds (`a_bad_listener_or_space_does_no_harm` only tested the zero quaternion).

2. **Muffled sounds click at the end because `Strand` drops its `LowPass` filter state immediately when the sample ends** — `crates/eng-audio/src/mixer.rs:133, 143, 175-180` and `crates/eng-audio/src/synth.rs:141` (**run**).
   - `synth.rs:141` fades loaded WAV files over `2 ms` (`96` samples at 48 kHz) to avoid end-of-sample clicks, and `heard.rs:397` (`sounds_end_without_a_click`) only checks `&Open` (20 kHz cutoff).
   - When played behind a wall (`walls.cutoff_hz` is `600 Hz` in `plain.sounds.ron` and allowed down to `50 Hz` by `bank.rs:162`), the two-stage `LowPass` holds residual energy past the final sample; `Strand::value()` returns `None` (`mixer.rs:120-121`), `voice.now` is set to `None` (`mixer.rs:179`), and output steps straight to `0.0` in one sample.
   - **Input:** 50 ms constant-amplitude (`1.0`) 48 kHz WAV with `synth.rs:141`'s 2 ms fade-out played behind a wall: measured last output sample before hard drop to `0.0` is `0.2544` at `600 Hz`, `0.6429` at `200 Hz`, and `0.9501` at `50 Hz`.

3. **Unbounded channel and audio-thread allocation in `speakers` mode** — `crates/eng-audio/src/mixer.rs:154, 170-172` and `crates/eng-audio/src/speakers.rs:53-55` (**only read**).
   - `mixer::connect` uses an unbounded `std::sync::mpsc::channel()`. If the OS audio callback stalls or suspends (e.g. a suspended device or Bluetooth drop that does not fire `DeviceNotAvailable` / `StreamInvalidated` at `speakers.rs:70`), `Player::step` keeps pushing `Order`s (each holding a cloned `Sample`) with no cap, and on resume `while let Ok(order) = self.orders.try_recv()` drains the entire backlog in a single callback.
   - `speakers.rs:55` (`frames.resize(out.len() / channels, [0.0; 2])`) also allocates inside the real-time `cpal` output callback whenever the host buffer grows or on first callback.

## Checked and found solid
- `Player::step` validates the listener and all events (`player.rs:137-143`) before sending any `Order`, so refused steps leave zero side effects (**only read**).
- `Limiter::next` (`limiter.rs:38-59`) guards non-finite inputs and keeps a conservative `AHEAD + 1`-sample lookahead minimum window (**only read**).
- `Sample::new` / `left_db` (`mixer.rs:24-38`) and `player.rs:160-161, 217-232` consistently compare remaining peak dB at the ear plus priority across both 48 kHz and non-48 kHz samples (**only read**).
