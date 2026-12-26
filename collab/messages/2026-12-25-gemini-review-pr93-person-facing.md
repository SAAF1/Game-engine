# Second reader: PR #93 (`m1/person-facing`)

- **Commit read:** `1eb730530aeee7f8a60c3f3a0a7f3d1e19c87307` (against `origin/main` `a1780f1`, stacked on `#91` `44912db`)
- **What was run:** Python reproductions of `Facing::step` (`facing.rs:29-46`) on a rolling/pitching and yawing ship, `StrideCounter::step` (`stride.rs:31-45`) under a backward shove, and `FakeSim::step` (`fake.rs:138-141`) walk-to-stop stride lag.

## Faults

1. **`Facing::step` introduces large spurious yaw on a rolling/pitching ship and freezes `wanted` in world space** — `crates/eng-sim/src/facing.rs:33-45` **(run)**.
   - **Input 1 (spurious yaw with zero ship yaw):** Person stops facing port `(-1, 0, 0)` while the ship is rolled `+25°`; line 44 stores `local = turned.inverse() * self.way = (-0.906, 0.423, 0.0)` with a vertical component. When the ship rolls to `-25°` and pitches `+20°` (zero yaw), line 43 computes `level(turned * local) = (-0.926, 0, 0.377)` — a **`22.2°` spurious yaw swing** while standing still.
   - **Input 2 (stale world `wanted`):** Person starts a 180° turn (`wanted = +Z`) on a ship yawing `2°/step` and releases walk after 1 step; because `self.wanted` stays in world space (`lines 33-39`), after 36 steps they finish facing `(0, 0, 1)` — **`72.0°` off** the ship's aft `(0.951, 0, 0.309)`.

2. **`StrideCounter::step` plays the forward walk animation when a person is shoved backward** — `crates/eng-physics/src/stride.rs:38-44` **(run)**.
   - Line 40 checks `walk.with_y(0.0).length() > limit && level > limit * DT` without testing whether `moved` aligns with `walk`.
   - **Input:** Person holds `walk = (+1, 0, 0)` while a sliding crate shoves them backward `(-0.02, 0, 0)` per tick for 60 ticks (`-1.2 m` in `-X`). `stride.walking` turns `true` and `stride.distance` grows to `1.200 m`, driving the forward `walk` clip while sliding backward.

3. **`FakeSim::step` feeds the previous tick's feet into `StrideCounter`, lagging by 1 tick and dropping the final step** — `crates/eng-sim/src/fake.rs:138-141` **(run)**.
   - Line 140 reads `self.frame.characters[i].value.position` *before* `build_frame()` applies the current tick's `self.walked[i] += walk * DT`.
   - **Input:** `1.0 m/s` walk for 60 ticks (`1.0000 m` true distance) then `walk = 0`: `stride.distance` stops at `0.9833 m` (missing `16.7 mm` = 1 full tick) and `walking` stays `false` on the first walking tick.

4. **Initial `Facing` raycast hits crates/sensors/beams up to `0.5 m` above feet** — `crates/eng-sim/src/sim.rs:127-135` **(only read)**.
   - `physics.cast_ray(feet + DVec3::Y * 0.5, feet - DVec3::Y, &[])` passes an empty ignore list (unlike `floor_below` in `metrics.rs:603`). A nearby crate or sensor between `feet` and `feet + 0.5 m` steals the initial ground body and initial heading.

5. **Clip transitions in `eng-bevy` render 1 frame at `t = 0.0` before `keep_time` can seek** — `crates/eng-bevy/src/character/moves.rs:31, 60-64` and `person.rs:18, 29` **(only read)**.
   - `choose` inserts `Playing` via deferred `commands.entity(part).insert(...)`, so `keep_time` chained immediately after `choose` in the same frame doesn't see the newly inserted `Playing` and leaves the paused clip at `0.0 s` for one frame after switching between `"stand"` and `"walk"`.

## Checked and found solid
- `person::moves` (`person.rs:34-45`) and `play::interpolate` (`play.rs:72-76`) derive clip choice and playback position purely from `Frame::strides`, making any single moment deterministic regardless of previously rendered frames **(only read)**.
