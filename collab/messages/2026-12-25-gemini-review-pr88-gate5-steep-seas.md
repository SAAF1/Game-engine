# Second reader: PR #88 (`m1/gate-5-steep-seas`)

- **Commit read:** `50f4a4164057cee221349d6fd538c4d35cd609c8` (against `origin/main` `a1780f1`)
- **What was run:** Python reproduction of `sharpest_bend` and `trace` (`water.wesl:302-390`) at `bunched = 0.80` (`L = 60, 40, 25 m`) with `5°` and `2°` spyglass rays near the horizon.

## Faults

1. **`STEEPEST_TRACED = 0.8` still exhausts `MOST_STEPS = 4000` on near-horizon spyglass rays, discarding pixels** — `crates/eng-bevy/src/water/sea.rs:15, 62-64` and `crates/eng-bevy/src/water/water.wesl:347-389` **(run)**.
   - At the inclusive boundary `bunched == 0.8` (`traceable == true`), `bunched / (1.0 - bunched) == 4.0` inflates `sharpest_bend` by roughly two orders of magnitude.
   - **Input/view:** 3-wave sea (`L = 60, 40, 25 m`, `steepness = 1.0`, `k * A = 0.80 / 3` each → `bunched = 0.80`), eye `0.5 m` above `sea.top`, `5°` spyglass (`pixel = 8.08e-5 rad`), grazing ray `ray.y = -5e-5`. `trace()` exhausts all `4000` steps at `t = 13,322.8 m` (out of `40,000 m`) and returns `found = false`, punching missing-water holes near the horizon.

2. **`water.wesl` still divides by zero in `MOTION_VECTOR_PREPASS` when water hits right at the eye** — `crates/eng-bevy/src/water/water.wesl:404-408, 817-822` **(only read)**.
   - `traced_depth` now guards `clip.w == 0` via `clip.z / max(clip.w, clip.z)`, but `prepass` (`line 821`) still evaluates `now.xy / now.w - before.xy / before.w` for the exact same `in.world == view.world_position` (`now.w == 0.0`), producing `NaN` motion vectors whenever a wave crest touches the camera eye.
   - **Input/view:** Camera eye touching the water surface (`t = 0`, `hit.world == eye`) with `MOTION_VECTOR_PREPASS` active (e.g., TAA/motion-blur pass).

3. **`bunched` only checks `k * amplitude * steepness`, ignoring steep low-steepness sine seas** — `crates/eng-bevy/src/water/sea.rs:62-64` **(only read)**.
   - `SeaState::validate` (`crates/eng-ocean/src/gerstner.rs:45-56`) also bounds only `sum(k * A * steepness) < 1.0`, so any sea with `steepness = 0.0` (pure cosine waves) has `bunched == 0.0` and `traceable == true` regardless of how large `k * A` and `bend` are.
   - **Input/view:** `Wave { wavelength: 2.0, amplitude: 3.0, steepness: 0.0, .. }` passes `validate()` and sets `traceable = true` with `bend = 29.6 m⁻¹`.

## Checked and found solid
- `clip.z / max(clip.w, clip.z)` (`water.wesl:407`) prevents both divide-by-zero at `clip.w = 0` and out-of-range `frag_depth > 1.0` when `0 < clip.w < near` under Bevy's infinite reverse-Z perspective projection (`clip.z = near > 0`) **(only read)**.
- `water/mod.rs:325` and `422` consistently keep `terms.pixel = 0.0` (mesh path, no spyglass warmup) when `!swell.traceable` **(only read)**.
