# eng-input

Commands, plain-name input mappings, delta-only RON recordings, and deterministic replay.
Standalone workspace under `incoming/eng-input/` — no Bevy, no clock, no threads, no `unsafe`, and no game words.

## Core types
- `Command`: `step: u64`, `player: PlayerId(u32)`, `walk: [f64; 2]` (`[right, ahead]`, length `0..=1`), `look: Look { yaw, pitch }` (radians, absolute — never delta), `jump: bool` (one-step pulse), `height: Option<f64>` (held target height in m, `None` stands up), `climb: Option<f64>` (held climb speed in m/s, `None` lets go), and `actions: BTreeMap<String, Action>` (`Hold(f64)` or one-step `Pulse(f64)`).
- **Conventions:** right-handed `+Y` up; yaw `0` faces `-Z`; `+yaw` turns counter-clockwise from above (left); `+pitch` tilts up. Rightward look input turns `-yaw` unless `invert_yaw` is set. `Command::walk_world(max_speed)` converts look-relative walk to world `[x, 0.0, z]` m/s using `libm::sin`/`libm::cos` (no `std` trig).
- `Mapping` / `Mapper`: RON bindings using plain names (`KeyW`, `MouseLeft`, `LeftStickX`, `ButtonSouth`). Supports dead zones (with smooth rescaling), inverted axes/look, multiple keys per action, hold vs toggle crouch, hold vs rising-edge pulse actions, and one exclusive `Device` per player. `Binding` accepts `buttons` as an alias for `positive`.

## Queue rules (`CommandQueue`)
- **Late** (`step < current_step`): dropped and reported as `Anomaly::Late`.
- **Doubled** (same `(step, player)`): first accepted wins; duplicate dropped as `Anomaly::Duplicate`.
- **Out-of-order** (`current_step <= step <= current_step + max_ahead`): buffered and delivered on its exact `step`. Further-ahead commands drop as `Anomaly::TooFarAhead`.
- **Missing** (no command when closing `step`): held state (`walk`, `look`, `height`, `climb`, `Action::Hold`) persists; pulses (`jump`, `Action::Pulse`) clear; reported as `Anomaly::Missing`.

## Recording format (version 1)
Canonical RON with `version`, `dt`, `scenario`, `scenario_hash` (stored and compared verbatim, never computed here), `players`, interned `actions`, delta entries `(dstep, player, [Op...])` one per line, and optional trailing `fingerprint`.
- Ops: `W(right,ahead)`, `L(yaw,pitch)`, `J`, `H(Some(m)|None)`, `C(Some(v)|None)`, `A(idx,v)` (hold), `R(idx)` (release hold), `P(idx,v)` (pulse).
- Only changed fields are written; `dstep` is the offset from the previous delta's step.
- `Recording::from_ron` enforces canonical order (including rejecting `[P, R]` on the same action), finite bounds, valid indices, recursion depth limit (16), and a 64 MiB file cap, and restores final held state so `record()` can continue after load; every error carries a 1-based `line`.
- `Player` (`recording.player(start_step)` / `seek(step)`) replays held state up to `start_step` while discarding earlier pulses, delivering bit-exact commands from any step.

## Measured 1-hour sizes (2 players, 216,000 steps @ 60 Hz, exact IEEE-754 floats)
- Walking half the time + turning both views 10 times/s (full non-even `f64` angles, jumps, crouch, held/pulsed actions, `76,077` deltas): **3,881,125 bytes (3.70 MiB / 3.88 MB)** — under 5 MB.
- Both views changing on every step (60 Hz, `432,000` deltas, full non-even `f64` angles): **21,943,196 bytes (20.93 MiB / 21.94 MB)**.

## Dependencies and licenses
- Runtime: `serde` (MIT/Apache-2.0), `ron` (MIT/Apache-2.0), `libm` (MIT/Apache-2.0, pure-Rust trig matching root workspace `0.2.16` for cross-machine bit identity).
- Dev-only: `eng-core` and `eng-physics` for `tests/physics_replay.rs`.

## Not measured
- No live Bevy input wiring or `eng-sim` integration yet (waits on G1 merge).
- Timing and fuzz runs were measured on a cloud Linux VM, not on an M1 Mac.
