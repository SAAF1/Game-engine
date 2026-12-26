# Second reader: PR #87 (`m3/land-scene`)

- **Commit read:** `8fabd67a4365a300c7a8e187d7cff34d3dce59ef` (against `origin/main` `a1780f1`, diffed also against merged `m2/train-1` `d303d6c`)
- **What was run:** Python checks of `foley::blow` drop/gravity thresholds, `Foley::footstep` vs `StrideCounter` cadence drift across speeds, and `land/src/main.rs` `eyes` camera path interpolation near `(0, 0, +1)`.

## Faults

1. **`foley::blow` omits gravity from the `HIT` threshold check, silencing valid short drops (especially 2-step deferred hits), while subtracting full free-fall gravity on slopes** — `crates/eng-audio/src/foley.rs:9, 308-336` **(run)**.
   - Line 314 computes `change = |(now - before).dot(normal)|` *without* gravity and rejects `change < HIT (0.35 m/s)` on line 330, subtracting `gravity = -Y * 9.81 * DT * hit.steps` only afterward on line 335.
   - **Input:** A `20 kg` crate dropped onto a flat static floor from `1.2 cm` (`before.y = -0.32 m/s`, `steps = 1`, `now.y = 0`) hits at `0.484 m/s` (`9.7 N·s`), yet `change = 0.32 < 0.35` -> **silent**. Worse, on a 2-step deferred hit (`hit.steps = 2`, `before.y = -0.30 m/s`, `now.y = 0`), actual impact Δv is `0.627 m/s` (`2.0 cm` drop), yet `change = 0.30 < 0.35` -> **silent**. Conversely, on a `45°` slope where normal force already balances gravity, line 335 adds `+2.3 N·s` per step to `strength`.

2. **`Foley::footstep` ignores `eng_physics::StrideCounter` (merged in the same PR), causing audio/visual footstep drift and phantom footsteps when pushed** — `crates/eng-audio/src/foley.rs:228-275` vs `crates/eng-physics/src/stride.rs:31-45` and `crates/eng-bevy/src/character/person.rs:25` **(run)**.
   - `foley.rs:263` advances stride sublinearly (`(speed / 1.5).sqrt() * 1.5 * DT / stride_m`) while `StrideCounter`/`person.rs` advances the walk clip linearly (`distance / 1.15`). **Input:** At `1.15`, `1.5`, and `3.0 m/s` (`stride_m = 0.7`), the audio-steps-per-visual-cycle ratio shifts from `1.88` -> `1.64` -> `1.16`, drifting feet and sound out of sync.
   - Because `footstep` never checks `CharacterInput::walk`, a standing character pushed sideways by a crate or sliding while grounded at `>= 0.2 m/s` emits rhythmic footsteps.

3. **`Foley::forget` leaves stale entries in `self.waiting`/`touched`/`sounded`, losing the material of a destroyed body whose hit was deferred** — `crates/eng-audio/src/foley.rs:108-111, 158, 188, 297-300` **(only read)**.
   - **Input:** Body `B` (`"wood"`) hits a floor on tick `T` and is pushed to `self.waiting` (`line 158`), then removed from physics and forgotten via `foley.forget(B)`. On tick `T + 1`, `blow` returns `Some((impulse, B))`, and line 188 looks up `self.material(B)` -> `""`, playing `other_impacts` instead of `"wood"`.

4. **`land/src/main.rs:27` flips listener ears upside-down when looking due south (`+Z`), and `Play::step` panics on a characterless scenario** — `sandboxes/land/src/main.rs:26-27` **(run)** and `sandboxes/land/src/lib.rs:64` **(only read)**.
   - `DQuat::from_rotation_arc(DVec3::NEG_Z, DVec3::Z)` rotates `180°` around `+X` (not `+Y`), turning `+Y` to `-Y` and swapping left/right ears (`land.scenario.ron`'s `eyes` camera sweeps to `dot(NEG_Z, ahead) = -0.99991` at `t = 26.75 s`, `0.76°` from triggering it). Use `DQuat::from_rotation_y(f64::atan2(-ahead.x, -ahead.z))`.
   - `Play::with` does not check `!sim.characters().is_empty()`, so `Play::step` panics on `self.sim.characters()[0]`.

## Checked and found solid
- `land.surfaces.ron`, `land.weather.ron`, `hills.model.ron`, `house.model.ron`, and `land.scenario.ron` match object names 1-to-1 and keep `sandboxes/land` completely Bevy-free (`xtask/src/check.rs:18`) **(only read)**.
- `Bank::from_ron` (`bank.rs:149`) enables `IMPLICIT_SOME` and validates `steps.stride_m` (`0.1..=10.0`) and all step sound names **(only read)**.
