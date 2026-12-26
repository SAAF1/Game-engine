# Pre-PR Review: `m2/together` @ `b870032a89038484b71c7d0d6c3b2e660578292d`

Pre-PR second-reader pass of integration branch `origin/m2/together` focusing on cross-branch regressions, shader UBs, and stale merges.

## Faults

1. **Four reversed `smoothstep(edge0, edge1, x)` calls (`edge0 > edge1` — Metal/SPIR-V UB)** — `crates/eng-bevy/src/water/water.wesl:622,887,1079` **(run)**
   - Inherited from `m2/l8b-richer-water`: `water.wesl:622` calls `smoothstep(3.0, 0.8, depth)` and `smoothstep(0.4, 0.0, depth)`, `water.wesl:887` calls `smoothstep(0.5, 0.1, here.since)`, and `water.wesl:1079` calls `smoothstep(1.0, 0.7, along)`. Fails / produces undefined behavior on Metal and strict SPIR-V drivers in any shore or moving-ship view; rewrite as `1.0 - smoothstep(lo, hi, x)`.

2. **Light-wind whitecap blowup (410% foam) from `let windy = sea.steepest > 0.0`** — `crates/eng-bevy/src/water/water.wesl:379,505,867,901-911` **(run)**
   - `m2/together` merged `m2/l7b-whitecaps` without `m2/l7e-chop`'s explicit `sea.windy != 0u` flag.
   - Reproduced in Python: for valid light wind (`wind_speed_10m = 1.5 m/s, fetch = 1000 m, swell = []`), `wind.waves()` is empty (`0.7 * peak = 6.165 > shortest = 2.483`), so `sea.steepest == 0.0`. `water.wesl:379,505,867` then sets `windy = false`, skipping ripple tiles and passing the z-score threshold `sea.whitecaps = exceeded_by(1.53e-5 / 0.75) = 4.10` directly as a multiplier into `breaks()` (`smoothstep(...) * 4.10`), flooding a calm breeze with whitecaps and spray.

3. **Stale child-branch snapshots reintroduce already-reported faults across `cinema`, `water`, `character`, and `cooker`** — `crates/eng-bevy/src/cinema/file.rs:226-241`, `crates/eng-bevy/src/cinema/mod.rs:138-148`, `crates/eng-bevy/src/water/shore.rs:103,132-141`, `crates/eng-bevy/src/cinema/haze.wesl:21-35`, `crates/eng-bevy/src/cinema/haze.rs:164-168`, `crates/eng-bevy/src/character/strand.wesl:55-67`, `tools/cooker/make-shore.mjs:88-108` **(only read)**
   - **Sky/Cinema:** Missing PR #69's `SkyFile::check` (`sun.color = (0,0,0)` divides `0/0 = NaN` in `cinema/mod.rs:143`; negative `lux`, `elevation: NaN`, and non-cubemap textures pass).
   - **Water/Haze:** Carries `l8b-richer-water`'s `shore.rs:132-141` `NEVER = 1e6` 90° wave-direction corruption and `water-taa`'s `haze.wesl` transparent-surface depth mismatch (spray and shallow water get wrong/zero fog) plus per-frame `create_bind_group` allocation (`haze.rs:164-168`).
   - **Character/Shore:** Behind `m2/paint-back` (`1c21ccc`) — `strand.wesl` still uses speckled alpha-to-coverage with unguarded `normalize()` NaNs and 0-morph strands, and `eye.wesl` drops iris reflection attenuation; behind PR #70 (`db2c892`) — `make-shore.mjs:99` still uses midpoint `skip` that leaves pebble/turf slits.

## Solid
- Cross-branch merge commits (`a8418e4`, `b870032`) cleanly reconciled `capture.rs` default look and `water/tests.rs` `phases_before` / wind fields.
