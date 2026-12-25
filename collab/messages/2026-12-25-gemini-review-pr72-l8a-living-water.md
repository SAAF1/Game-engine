# Second reader: PR #72 (`m2/l8a-living-water`)

- **Commit read:** `d69618b9444a5137b3c61fff4e6c47ec90cb6956` (against `origin/main` `444cf29`)
- **What was run:** Python reproductions of `water.wesl`'s `wakes`/`wake` bow-wave terms, `ship_ahead` two-ship selection, and `wake.rs:57`'s `0.05 s` filter on a surging hull.

## Faults

1. **Bow wave (`pushed`/`curl`) uses the global nearest-hull distance, painting a moving ship's bow wave onto any nearby stationary ship** — `crates/eng-bevy/src/water/water.wesl:435, 511-513, 617` **(run)**.
   - `fragment` passes `ships.distance` (nearest hull of *any* ship) into `wakes()`, which forwards the same `hull` to every `wake(i, ...)`. Inside `wake`, `pushed` and `curl` depend only on `from_bow` and `hull`, never on sideways distance `side` to ship `i`.
   - **Input/view:** Ship B sails along `-Z` at `6 m/s` (`half_length = 15 m`) past an anchored Ship A `20 m` to starboard abreast of B's bow (`place = (20, -15)`, `from_bow = 0 m`, global `hull = 0 m` beside Ship A). Evaluating `wake(B, ...)` gives `pushed = 1.000`, `curl = 1.000`, `going * 1.25 * pushed = 1.250` — erupting a full-strength bow wave and milky foam collar around the stationary Ship A.

2. **`ship_ahead` picks a closer off-axis ship over a straight-ahead ship, dimming and mis-shifting the far ship's reflection** — `crates/eng-bevy/src/water/water.wesl:548-568, 578-594` **(run)**.
   - `ship_ahead` keeps whichever hull has `toward = smoothstep(0.0, 0.1, dot(heading, way)) > 0` and minimum `far`. A nearby hull almost perpendicular to the reflected ray (`dot ∈ (0, 0.1)`) beats a farther hull directly along the ray (`dot = 1.0`).
   - **Input/view:** Water at `(0, 0)` with reflected ray `heading = (0, -1)` pointing straight at Ship B at `(0, -45)` (`far = 33.0 m`, `dot = 1.0`, `toward = 1.0`), while Ship A sits off to starboard at `(12, -9.15)` (`far = 9.0 m`, `dot = 0.0125`, `toward = 0.0430`). `ship_ahead` returns Ship A: `mirrored_ship` cuts Ship B's reflection brightness by `95.7%` (`* 0.043`) and shrinks `reach` by `3.7×` (wrong parallax offset).

3. **Segment 0 collapses to `0.06 s` every `1.5 s`, turning wave surge on a stationary ship into a pulsing phantom bow wave and jittering bow-wave heading** — `crates/eng-bevy/src/water/wake.rs:57` and `crates/eng-bevy/src/water/water.wesl:488, 497, 524-525` **(run)**.
   - `WakeTerm::new` filters trail points with `p.time < time - 0.05`, so segment 0's duration `b.z - a.z` drops from `1.55 s` to `0.06 s` right after each `1.5 s` sample boundary. `water.wesl:497` derives `speed = long / max(b.z - a.z, 0.05)` and extends segment 0 forward by `half_length + 10 m`.
   - **Input/view:** An anchored ship surging in swell (`x(t) = 0.3 * sin(2π t)`, `0.3 m` amplitude, `1 Hz`): at `t = 30.04 s` (`dt = 1.54 s`), `speed = 0.048 m/s` (`going = 0.0`); `20 ms` later at `t = 30.06 s` (`dt = 0.06 s`), `speed = 1.841 m/s` (`going = 0.263`), flashing bow foam/Kelvin waves every `1.5 s` and swinging the `25 m` bow projection on any 1-frame sway.

4. **Per-frame GPU bind-group creation per mirrored mesh** — `crates/eng-bevy/src/water/mirror.rs:341-346` **(only read)**.
   - `prepare()` calls `device.create_bind_group` inside the per-caster loop every frame instead of caching by `AssetId<Image>`, even when dozens of meshes share the same texture or fallback image.

## Checked and found solid
- `Trails::record` (`play.rs:43-58`) keys sampling to whole `DT` ticks so trail output is independent of render/step chunking, and `wake.rs:59` breaks trails on teleport jumps before the next sample arrives **(only read)**.
- `band_behind` (`water.wesl:451-464`) fades to `0` by `ago = 34 s` (before the `36 s` trail cutoff) and takes `max` across segments so self-crossing paths don't clip **(only read)**.
