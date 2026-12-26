# Second reader (R2): PR #72 (`m2/l8a-living-water`)

- **Commit read:** `495db201397a4692c95bf6b0177289d03f23d4f2` (against `origin/main` `a1780f1`; prior review at `d69618b`)
- **What was run:** Diff audit of `d69618b..495db20` (both commits `2b62fa0` and `495db20` are pure `Merge main` commits), re-verifying all line numbers and conflict resolutions in `water.wesl`, `wake.rs`, `mirror.rs`, `water/mod.rs`, `play.rs`, and `fake.rs`.

## Round 1 faults — status (all 4 remain unfixed)

1. **Unfixed: Bow wave (`pushed`/`curl`) still uses global nearest-hull distance, painting a moving ship's bow wave onto any nearby stationary ship** — `crates/eng-bevy/src/water/water.wesl:642, 712-714, 856` **(run in R1, verified unchanged at R2 lines)**.
   - `fragment` (`line 856`) still passes global `ships.distance` into `wakes()`, and `wake()` (`lines 712-714`) still computes `pushed`/`curl` from `from_bow` and `hull` without using sideways distance `side` to ship `i`.
   - **Input/view:** Ship B sailing along `-Z` at `6 m/s` (`half_length = 15 m`) past anchored Ship A `20 m` to starboard (`place = (20, -15)`, `from_bow = 0`, global `hull = 0`): `pushed = 1.0`, `curl = 1.0`, erupting a full-strength bow wave around stationary Ship A.

2. **Unfixed: `ship_ahead` still picks a closer off-axis ship over a straight-ahead ship, dimming and mis-shifting the far ship's reflection** — `crates/eng-bevy/src/water/water.wesl:749-769, 779-795` **(run in R1, verified unchanged at R2 lines)**.
   - **Input/view:** Reflected ray `heading = (0, -1)` pointing straight at Ship B (`(0, -45)`, `far = 33 m`, `toward = 1.0`) with Ship A off to starboard (`(12, -9.15)`, `far = 9 m`, `toward = 0.043`): `ship_ahead` picks Ship A, dimming Ship B's reflection by `95.7%` and shrinking `reach` by `3.7x`.

3. **Unfixed: `wake.rs:57`'s `0.05 s` filter still collapses segment 0 to `0.06 s` every `1.5 s`, turning wave surge on an anchored ship into a pulsing bow wave** — `crates/eng-bevy/src/water/wake.rs:57` and `crates/eng-bevy/src/water/water.wesl:689, 698, 725-726` **(run in R1, verified unchanged at R2 lines)**.
   - **Input/view:** Anchored ship surging `0.3 * sin(2π t)`: at `t = 30.04 s` (`dt = 1.54 s`), `speed = 0.048 m/s` (`going = 0`); at `t = 30.06 s` (`dt = 0.06 s`), `speed = 1.841 m/s` (`going = 0.263`), flashing phantom bow foam/Kelvin waves every `1.5 s`.

4. **Unfixed: Per-frame GPU bind-group allocation per mirrored mesh** — `crates/eng-bevy/src/water/mirror.rs:341-346` **(only read)**.
   - `prepare()` still calls `device.create_bind_group` inside the per-caster loop every frame instead of caching per `AssetId<Image>`.

## Checked and found solid
- Merge conflicts in `495db20` (`water/mod.rs:344-349, 458`, `water.wesl:80-86, 847-859`, `fake.rs:34-58`) integrated `TRACED` spyglass water and `Option<SeaState>` cleanly without introducing new shader layout or uniform mismatches **(only read)**.
