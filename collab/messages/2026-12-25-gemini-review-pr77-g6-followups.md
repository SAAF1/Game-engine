# Second reader: PR #77 (`m3/g6-followups`)

- **Commit read:** `de866994edc956c7455ad96a3c672f6da58ba844` (against `origin/main` `444cf29`)
- **What was run:** Python reproduction of `Pulse::stopped` (`speakers.rs:48-56`) across 60 Hz, 5 Hz, 2 Hz, 1 Hz step rates and pause/resume carryover.

## Faults

1. **`Pulse::stopped` conflates slow polling with pauses and can permanently latch device loss on the very first step after a pause/sleep** — `crates/eng-audio/src/speakers.rs:30-31, 48-56` **(run)**.
   - Line 50 caps every inter-step delta at `100 ms` (`now.saturating_sub(self.looked).min(Duration::from_millis(100))`), and `Speakers::check` (`lines 30-31`) latches `stopped() == true` permanently into `OnceLock`.
   - **Input 1 (slow step rate):** When a caller steps below `10 Hz` (e.g., slow software/debug frame or menu tick) after the card is unplugged, unplug detection stretches from `1.00 s` at `60 Hz` to `2.20 s` at `5 Hz`, `5.50 s` at `2 Hz`, and `11.00 s` at `1 Hz` (`51 s` at `1 Hz` for a card that never starts).
   - **Input 2 (pause/sleep carryover):** If the card had already stalled `944 ms` (`still = 944 ms`) just before a `60 s` pause/sleep (e.g., lid close or Bluetooth sleep), the very first `step()` upon waking (`t = 62_000 ms`, `asked` still `10`) adds `100 ms` -> `still = 1044 ms > 1000 ms` and **permanently** poisons `self.lost` via `OnceLock`, even if the audio callback resumes `10 ms` later.

2. **`one_bad_event_holds_back_its_whole_step` only tests a refused step with zero playing voices** — `crates/eng-audio/tests/heard.rs:373-390` and `crates/eng-audio/src/player.rs:141-166` **(only read)**.
   - Line 378 calls `player.step(&HERE, &[], &CALM, &Open)` before the refused step on line 381, so `player.playing() == 0` when the bad event arrives.
   - **Gap:** If a future edit moves `self.resolve(event)?` after the active-voice loop (`player.rs:150-163`), `playing.age`, `playing.blocked`, and `Order::Move` would mutate already-playing sounds on a refused step, yet this test would still pass. Starting a sound one step before the refused step covers that path too.

3. **Zero-length audio callbacks still reset the unplugged watchdog** — `crates/eng-audio/src/speakers.rs:88-89` **(only read)**.
   - `asked.fetch_add(1, Relaxed)` runs unconditionally before checking `out.len() / channels`, so a buggy backend invoking 0-frame callbacks during XRUN/disconnect would keep resetting `Pulse::still` to zero. Guarding with `if !out.is_empty()` prevents false heartbeats.

## Checked and found solid
- `Player::step` (`player.rs:137-147`) validates listener and every event before calling `speakers.check()` or mutating any voice/mixer state, so a refused step truly leaves zero side effects **(only read)**.
- `Pulse::stopped` handles multi-step fixed-timestep catch-up bursts (many steps within `< 1 ms` wall time) cleanly without inflating `still` **(run)**.
