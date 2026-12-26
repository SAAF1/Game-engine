# Second reader (R2): PR #69 (`m2/l2-l13-sky-camera`)

- **Commit read:** `42e4663695981f5d3c075ecaca7d2f7ccf58b1ed` (against `origin/main` `a1780f1`; prior review at `69d15e1`)
- **What was run:** Diff audit of `69d15e1..42e4663` (`d94d1d4`, `6638a6e`, `42e4663`), verification of `Player::remembering`/`play_to` frame history, `SkyFile::check`, `CinemaPlugin` scheduling, and `capture.rs`/`studio.rs` error handling.

## Round 1 faults — status
- **Fixed:** Backward `part = -31.0` extrapolation (`play.rs:27-68`, `capture.rs:215, 336` now retain `RUN_UP + 2` frames in `Player::past` and clamp interpolation).
- **Fixed:** `SkyFile::check` (`cinema/file.rs:206-217`) now validates `sun.color`, `sun.elevation` (`0..=90`), `sun.lux` (`1..=200_000`), and `Cinema::load` (`cinema/mod.rs:60`) uses `(ours - 0.5..=ours + 0.5).contains(&sun.elevation)` so `NaN` is rejected.
- **Mostly fixed:** `light_the_world` now reruns in `PreUpdate` on `Cinema`/`Look`/`Without` changes (`cinema/mod.rs:100, 174`), `director.run_up` recomputes per take (`capture.rs:445-446`), and `without.sky_light` gates `EnvironmentMapLight` (`cinema/mod.rs:285`).

## Remaining / new faults

1. **In `studio`, a failed sky load on a light switch kills the entire studio process, and a stalled post-startup sky load never times out** — `crates/eng-bevy/src/capture.rs:400-412` and `crates/eng-bevy/src/cinema/mod.rs:112-119, 141-150` **(only read)**.
   - When `studio` switches `light` (e.g., `Morning -> Noon`) and a KTX2 sky file is corrupt (`models.rs:166`) or fails `is_cubemap` (`cinema/mod.rs:144-146`), `*status` becomes `SceneStatus::Failed(...)`. `capture.rs:408-412` unconditionally writes `AppExit::error()` without checking `director.goes_on()` or setting `director.trouble`, crashing the studio server and dropping the `snap` client.
   - If a switched sky stays in `SceneStatus::Loading`, `capture.rs:404` (`if !matches!(director.step, Step::Loading) => return`) bypasses `LONGEST_LOAD`, hanging indefinitely.

2. **Runtime `Look`/`Without` changes outside `studio` leave camera sky/fog/TAA stale, and `studio` quality changes still check `over_budget` against startup quality** — `crates/eng-bevy/src/cinema/mod.rs:94, 158-165, 251-258` and `crates/eng-bevy/src/capture.rs:500` **(only read)**.
   - **Input/view:** Changing `Look` or `Without` at runtime without despawning `SceneCamera` updates `ScannedLight` (`light_the_world`) while `dress_cameras` (`Added<SceneCamera>`) leaves `Skybox`, `EnvironmentMapLight`, `Exposure`, `DistanceFog`, and `TemporalAntiAliasing` on the previous light/quality.
   - In `studio`, ordering `quality: "low"` after starting at `Medium` renders at `Low` but `capture.rs:500` still compares stats against `director.settings.quality` (`Medium`), and `filter_textures` (`cinema/mod.rs:94`) remains startup-only.

## Checked and found solid
- `6638a6e` replaces `move_the_past` with `origin.is_changed()` TAA resets (`cinema/mod.rs:240-244`), and `is_cubemap` (`cinema/mod.rs:152-156`) rejects non-square / non-6-layer / non-`Cube` KTX2 textures before GPU use **(only read)**.
- `42e4663`'s `water.wesl:822-823` (`TRACED` prepass motion vectors via `raise(hit.rest, 0.0, true)`) matches `Swell::real_phases` **(only read)**.
