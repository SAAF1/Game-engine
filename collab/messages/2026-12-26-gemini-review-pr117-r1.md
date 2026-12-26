# Second reader (R1): PR #117 (`m2/l8b-richer-water`)

- **Commit read:** `63c52c0ebf456822b3bb36333b7210cc1556ec0d` (against `origin/main`; prior pre-PR review at `53c713bb75`)
- **Verdict:** **needs fixes**
- **What was run:** Python checks of `film.wesl:98-99` `piled` blow-up ahead of `film.low.z` and `water.wesl:1021` `show_depth` under `PREMULTIPLIED_ALPHA_BLENDING`, plus prior reproduction of `shore.rs:138` `NEVER = 1e6` rim corruption; visual inspection of `origin/m1/evidence:ocean/{l8b-pr-bow-main-left,l8b-pr-view-a-main-left,l8b-shore-noon,l8b-shore-sunset,l8b-spray-noon,l8b-hull-noon}.png`.

## Pre-PR faults — status
- **Fixed:** All four reversed `smoothstep` calls (`water.wesl:747, 1045, 1277`) now use `1.0 - smoothstep(lo, hi, x)`, and `water.wesl:1452` discards spray fragments inside hulls.
- **Still open:** `shore.rs` `NEVER = 1e6` sentinel (#1), shore blend `alpha >= 2.0` + `show_depth` corruption (#2), and `film.rs` ground mesh duplication / `1024.0` wrap (#5).

## Must-fix faults

1. **`NEVER = 1e6` sentinel corrupts shore wave direction `way` by 90° and spikes bilinear `ground.time` to thousands of seconds** — `crates/eng-bevy/src/water/shore.rs:103, 132-141` and `crates/eng-bevy/src/water/water.wesl:706-714` **(run)**.
   - `shore.rs:103` pads the height grid with 2 m of `DEEP` (`time = NEVER = 1e6`) and `shore.rs:138` computes `way = (at(x-3, z) - at(x+3, z), at(x, z-3) - at(x, z+3))` without skipping `NEVER`, rotating `way` by 90° across the entire 3-cell rim around every mesh border or deep channel (reproduced on `beach()`: world `(-20, -79)` gives `way = (0, 1)` instead of `(1, 0)`).
   - `water.wesl:706-710` bilinearly mixes shallow (`h = -2.0 m, t = 7.48 s`) and `DEEP` (`h = -1000 m, t = 1e6 s`) nodes: 2 mm past the edge, `mixed.x = -3.996 m` (`share > 0`) while `mixed.y = 2007.5 s`, driving hundreds of spurious swash cycles in one cell.

2. **Shore `PREMULTIPLIED_ALPHA_BLENDING` breaks `sea.show_depth` depth readback and leaks `alpha >= 2.0` when TAA is off** — `crates/eng-bevy/src/water/mod.rs:212-224` and `crates/eng-bevy/src/water/water.wesl:1017-1023, 1117-1122` **(run)**.
   - With `key.bind_group_data.shore == true`, `specialize` enables `PREMULTIPLIED_ALPHA_BLENDING` (`src + dst * (1 - src.a)`) and `alpha = src + dst`.
   - **Input:** In any shore scene with `sea.show_depth != 0u`, `water.wesl:1021` outputs `picture.color = vec4(floor(depth), floor(part), fract(part), 100.0)`. Blending against `dst = (0.3, 0.4, 0.5)` produces `src.rgb - 99.0 * dst.rgb = (-28.7, -34.6, -49.25)`, completely corrupting `water_depth` measurements.
   - Without TAA (`view.mip_bias == 0.0`), opaque water (`out.a = 1.0`) over sky/ground (`dst.a = 1.0`) still writes `alpha = 2.0` (and `3.0` in the sea+patch overlap seam).

3. **`film.wesl` blows up `exp(-from_bow / ...)` exponentially for ship geometry ahead of `film.low.z`** — `crates/eng-bevy/src/water/film.wesl:98-101` **(run)**.
   - `from_bow = p.z - film.low.z` is unclamped, while `film.low.z` comes from the hull collider box (`prepared.floating`), behind bowsprits, figureheads, and cutwaters (`from_bow < 0`).
   - **Input:** At `from_bow = -6.0 m, speed = 2.0 m/s`, `piled = +1.13 m`; at `from_bow = -8.0 m, speed = 1.0 m/s`, `piled = +3.10 m`, soaking parts meters above the waterline. Clamp `from_bow = max(p.z - film.low.z, 0.0)` (as `water.wesl:857` does). Also line 100 `let now = lines.z + piled` is unused.

4. **Unguarded divisions by `clip.w` / `before.w` in `water.wesl` and by `seconds` in `film.rs`** — `crates/eng-bevy/src/water/water.wesl:941-942, 1175` and `crates/eng-bevy/src/water/film.rs:383-386` **(only read)**.
   - `water.wesl:941` (`mirrored_ship`) computes `clip.xy / clip.w` *before* `if clip.w > 0.0` (line 942), emitting `±Inf`/`NaN` when `clip.w == 0.0`.
   - `water.wesl:1175` (motion-vector prepass) divides `before.xy / before.w` without checking `before.w > 0.0` (fails on fast camera turns when a water pixel was behind the previous frame's camera plane).
   - `film.rs:383-386` (`Past::bursts`) divides by `seconds = point.time - before.time` with no `seconds > 0.0` guard (`NaN`/`Inf` into `Burst` uniforms on duplicate timestamps).

## Nice-to-have / evidence renders
- `film.rs:191` passes `f32::MIN..f32::MAX` to `near_water` for static ground, duplicating 100% of island/coast meshes; `film.rs:247-249` wraps `origin` mod `1024.0`, popping wet-beach `noise(p * 0.12)` (`1024 * 0.12 = 122.88`) on origin shifts **(only read)**.
- **Renders:** `l8b-pr-bow-main-left.png` and `l8b-pr-view-a-main-left.png` bow curl, torn sheet, and overcast darkening look great. `l8b-hull-noon.png` (top-right) shows coarse staircase stepping along the top of the dark bow wet band; `l8b-shore-noon.png` / `l8b-shore-sunset.png` show a straight wet-sand edge seam (top-right) and an isolated offshore white streak (middle-left).
