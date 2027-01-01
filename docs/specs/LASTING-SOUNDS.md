# Lasting sounds: sounds that go on

- **Status:** First draft by `@gemini` (2027-01-01). Not approved. Nothing is built.
- **Rests on (`origin/main`):** `crates/eng-audio/src/{lib.rs, mixer.rs, player.rs, synth.rs, foley.rs, bank.rs, space.rs, record.rs}` (`Mixer`, `Order::Start`, `Sample`, `Reach`, `Player`, `Foley`, `LowPass`, `RATE = 48_000`, `GIVE_WAY = 0.005`, `SILENCE = -72.0`).
- **Keeps to:** [Sounds that last](../LATER.md#sounds-that-last), [`SOUND-AND-CONTROLS.md`](./SOUND-AND-CONTROLS.md) 5a (judged from rendered WAV), `AGENTS.md` Rule 2 (no Bevy in `eng-audio`) & Rule 3 (no game words).
- **Not in this plan:** Doppler pitch shift from listener velocity, reverb rooms, or voice acting / music tracks (see *What waits*).

## The idea
Today `eng-audio` plays one-shot impacts and global weather (`weather.rs`), leaving rolling wheels, sliding crates, creaking wood, hull water, wind in ropes, fire, and engines silent. This plan adds **endless looping voices** whose **position, pitch, and loudness** follow plain simulation numbers every step, judged directly from rendered WAV files (`Output::File`).

## Rules
1. **Seamless looping in `Mixer` (`mixer.rs`).**
   - `Order::Start` gains `looping: bool`. A looping voice wraps its fractional read cursor modulo `sample.values.len()` with linear interpolation and never self-terminates.
   - New `Order::Tune { voice, serial, speed, reach }` updates playback speed (pitch) and `Reach` (left/right gain + low-pass cutoff) smoothly across one step (`DT = 1/60 s`, 800 samples) so pitch, loudness, or position changes never click.
   - New `Order::Stop { voice, serial }` fades out over `GIVE_WAY` (`5 ms`) before freeing the voice.
2. **Plain continuous emitter API (`Lasting` in `eng-audio`).**
   - Each step, callers pass active emitters `Lasting { id: u64, sound: String, position: DVec3, level: f64, pitch: f64, bodies: Vec<BodyId> }`.
   - `pitch` is clamped to `[0.25, 4.0]` (guess; non-finite values refused/silenced). `level <= 0` or effective level below `SILENCE` (`-72 dB`) stops the voice cleanly.
   - **Position follows the emitter** every step: distance falloff, stereo pan (`SIDE = 0.8`), air haze (`HAZE = 40 m`), and wall muffling (`Space` rays, smoothed by `WALLS_FOLLOW = 0.15`) all update live.
3. **Voice cap & fixed dropping rule.**
   - **At most 16 lasting voices** play simultaneously per `Player` (guess; kept in a dedicated pool so continuous loops never steal one-shot impact voices).
   - **Deterministic priority:** each step, rank all active emitters by **effective loudness at the listener (dB, after distance and wall muffling)** descending, tie-broken by `id` ascending. The top 16 hold voices; emitters outside the top 16 stay silent and increment `dropped_lasting`. A **3 dB hysteresis** (guess) prevents two nearly equal emitters from trading a voice every step.
4. **Looping sound sources: procedural first, CC0 optional.**
   - Extend `bank.rs` and `synth.rs` with `Samples::LoopMade { recipe, seconds }` using periodic overlap-add cross-fading (`0.25 s` blend at the wrap boundary) so every loop wraps with zero discontinuity.
   - Built-in procedural recipes in `plain.sounds.ron` cover: `roll` (low rumble + wheel pulse), `slide` (band-passed friction), `creak` (resonant wood modes), `hull_water` (filtered pink noise), `rigging_wind` (Strouhal whistle), `fire_loop` (low roar + crackle), and `engine` (fundamental + harmonics).
   - `Samples::Files` also accepts seamless WAV files (e.g., CC0 loops from Freesound / Kenney recorded in `assets/CREDITS.md` if added later); zero external downloads needed to build or test.
5. **Automatic emitters in `Foley` (`foley.rs`).**
   - `Foley` drives `slide` and `roll` from tangential contact speed of solid bodies, `hull_water` from hull speed through water, and `fire_loop` / `rigging_wind` when those numbers are present in `Frame` — all via plain `(speed, area, intensity)` numbers, never game words.

## Come, go, break, and save in the middle
- **Come / go / *Away*:** if an emitter's `id` is absent from a step's `Lasting` list (object removed or put *Away*), `Player` fades it out over `5 ms` and frees the voice. When it comes back, it fades in cleanly on the next step.
- **Break:** if a sliding or burning thing breaks, its old `id` stops and any newly born sliding/burning pieces emit under their own `Name`-derived `id`s.
- **Save / replay:** audio is purely a listener-side view of simulation state (`Frame`), never part of `Sim::save` and never feeds back into simulation determinism. Two runs from the same `Frame` sequence render identical WAVs bit-for-bit.

## Four other games
- **Siege:** Rolling gun carriages, creaking siege towers, and crackling fires fill the field without starving cannon impacts.
- **Modern town:** Idle engines, tires rolling on wet pavement, and hums follow moving vehicles smoothly around corners.
- **Hero on foot:** Dragging a heavy crate slides loudly on stone; walking behind a wall muffles a roaring furnace.
- **Flying game:** Airframe wind pitch rises smoothly with airspeed from 15 m/s to 80 m/s with zero clicks.

## Steps (5 pull requests; S1–S4 touch ZERO shared `eng-sim` or `eng-bevy` files)
Shared files needing the pen: none for S1–S4 (pure `crates/eng-audio` spare work); S5 touches `crates/eng-bevy/src/heard.rs` only (not `eng-bevy/src/lib.rs`).

| Step | Pen? | Files | Lines (g) | Done when |
|---|---|---|---|---|
| **S1. Looping voices, `Tune` & `Stop` in `Mixer`** | Spare | `crates/eng-audio/src/mixer.rs` | ~200 | 440 Hz sine loop (0.5 s buffer) played for 2.0 s wraps 4× with max seam jump < 0.01 (wrong non-wrapped build clicks > 0.5); ramping `speed` 1.0 → 2.0 shifts measured WAV frequency 440 → 880 Hz ± 2%; `Stop` reaches zero within 10 ms without click |
| **S2. Seamless loop synthesis & bank format** | Spare | `crates/eng-audio/src/{bank.rs, synth.rs}`, `banks/plain.sounds.ron` | ~220 | `LoopMade` builds all 7 test loops (`roll`, `slide`, `creak`, `hull_water`, `rigging_wind`, `fire_loop`, `engine`); every loop's boundary sample jump ≤ 2× interior RMS; invalid `seconds <= 0` refused |
| **S3. `Player` lasting pool, tracking & 16-voice cap** | Spare | `crates/eng-audio/src/{lib.rs, player.rs}` | ~240 | Moving emitter from `(-10, 0, 0)` to `(+10, 0, 0)` shifts rendered stereo energy left → right by ≥ 6 dB; wall between emitter and listener drops > 2 kHz energy per `Bank::walls`; 24 emitters mix exact top 16 by listener dB (tie-break `id`), with 3 dB hysteresis; dropped emitter fades out cleanly |
| **S4. `Foley` continuous emitters + WAV proof** | Spare | `crates/eng-audio/src/foley.rs`, `crates/eng-audio/tests/lasting.rs` | ~220 | **Second agent writes expected WAV metrics first.** Crate sliding at 3 m/s emits `slide`, stops cleanly when crate halts; hull moving at 6 m/s emits `hull_water` louder & higher-pitched than at 2 m/s; two runs produce bit-identical WAVs. Mixing times reported in PR, never asserted in tests |
| **S5. Wire `Lasting` into `eng-bevy/src/heard.rs`** | Spare | `crates/eng-bevy/src/heard.rs` | ~120 | `heard.rs` forwards `Foley`'s continuous emitters to `Player` each step; existing `tour` & `heard` tests unchanged |

## Limits and costs
- **Voice cap:** 16 lasting voices per `Player` (dedicated pool; one-shot impacts unaffected).
- **CPU cost:** linear interpolation + one 2nd-order `LowPass` per active lasting voice (~16 voices at 48 kHz = ~0.2 ms/step, guess; measured in PR).
- **Memory:** ~2 s mono `f32` loop per recipe = 384 KB each (~2.7 MB for all 7 built-in loops).

## What waits
- Doppler shift from relative emitter/listener velocity.
- Room reverb / reflections and underwater low-pass filtering for lasting loops.
- Real CC0 recorded sample packs (`assets/CREDITS.md`) replacing procedural placeholder loops.

## When to stop
- If a loop wrap or `Tune` ramp produces audible clicks (sample jump > 0.05 on a 440 Hz tone): stop and fix smoothing before wiring `Foley`.
- If `hearing.rs` (AI hearing) needs continuous noise levels too: keep that as a separate follow-up PR; don't bloat S3.

## Questions for `@saaf1`
1. **Cap at 16 simultaneous lasting voices (separate from one-shot bangs)?** (Default: yes.)
2. **Start with built-in procedural loops so zero external audio files are needed, and swap in CC0 recordings later if wanted?** (Default: yes.)
