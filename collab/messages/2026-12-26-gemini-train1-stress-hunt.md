# Live Compiled Adversarial Stress & Save/Load Hunt: PR #99 (`m2/train-1`)

- **From:** `@gemini` (Lane 7 / Breaker)
- **Commit tested:** `d303d6c709789636a8d80b5ceb75c60b6a5972a9` (`origin/m2/train-1`)
- **What was run:** Compiled temporary adversarial Rust harnesses (all deleted before cleanup) across `eng-physics`, `eng-sim`, `eng-ocean`, `eng-env`, `eng-audio`, and `eng-assets`, plus 26 existing unit tests (all passed). Excludes faults already reported in `pr99`, `pr86`, and `pr87`.

## New Run-Verified Faults

1. **`Camera::view(f64::NAN)` panics with integer underflow** — `crates/eng-sim/src/camera.rs:10-17` **(run)**.
   - **Input:** Any `Camera` with non-empty `path` (`at: [0.0, 1.0]`), calling `cam.view(f64::NAN)`.
   - **Result:** Both `time <= first.at` and `time >= last.at` are `false`, `partition_point(|k| k.at <= time)` returns `0`, and `&self.path[next - 1]` panics: `attempt to subtract with overflow`.

2. **Coincident `Event::LaunchAt` produces `NaN` velocity in `Sim` and `FakeSim`** — `crates/eng-sim/src/sim.rs:437-445`, `crates/eng-sim/src/fake.rs:160-165` **(run)**.
   - **Input:** `seed: 1`, object `"a"` at `(0,0,0)`, `"b"` at `(5,0,0)`, `LaunchAt(at: 0.0, from: "a", offset: (5,0,0), target: "b", point: (0,0,0), speed: 50.0, radius: 0.1, mass: 5.0)`.
   - **Result:** `.normalize()` on `DVec3::ZERO` yields `NaN`: `Sim::step` aborts with `Err(Physics(Invalid("invalid body value: linear velocity must be finite...")))`; `FakeSim::step` silently emits `Projectile { position: DVec3(NaN, NaN, NaN) }`.

3. **`Scenario::load` accepts `inf` drag, friction, and restitution, deferring failure to `Sim::step` / Jolt** — `crates/eng-sim/src/load.rs:185, 215` **(run)**.
   - **Input:** Floating dynamic box with `drag_vertical: inf` (or `friction: inf` / `restitution: inf` / `restitution: 5.0`).
   - **Result:** `load.rs:215` omits `.is_finite()` (unlike `eng-assets/src/check.rs:172`), so `drag_vertical: inf` passes both `Scenario::load` and `Sim::load`, then fails on tick 0 in `Sim::step` (`force must be finite`). `friction: inf` / `restitution: inf` / `5.0` also pass `Scenario::load` without line-numbered errors.

4. **`FakeSim::step` selects `Event::Walk` in file order instead of chronological order** — `crates/eng-sim/src/fake.rs:137-140` vs `crates/eng-sim/src/sim.rs:207-214` **(run)**.
   - **Input:** `seed: 1`, valid scenario listing `Walk(at: 0.5, walk: (0,0,0))` before `Walk(at: 0.2, walk: (2,0,0))`.
   - **Result:** At `t = 1.0 s`, `Sim` stops at `x = 0.6000 m`; `FakeSim` picks the later-in-file `at: 0.2` event and walks nonstop to `x = 1.6000 m` (`+1.000 m` divergence).

5. **Validated `SeaState` with tiny wavelength and `steepness: 0.0` overflows `GerstnerOcean::sample` normal to zero** — `crates/eng-ocean/src/gerstner.rs:38-56, 194` **(run)**.
   - **Input:** `Wave { amplitude: 1.0, wavelength: 1e-200, heading_deg: 45.0, steepness: 0.0, phase: 0.0 }`, sampled at `(1.0, 0.0, 0.0)`.
   - **Result:** Passes `SeaState::validate()` (`fold = 0.0 < 1.0`), then returns zero-length `normal: DVec3(0.0, 0.0, -0.0)` and `velocity.y = 6.04e100 m/s`.

6. **`Moment::wind` returns `DVec3(NaN, NaN, NaN)` at `f64::INFINITY` height** — `crates/eng-env/src/gusts.rs:44-47` **(run)**.
   - **Input:** `Environment::new(Climate::preset("storm")?, 7)?.at(100.0).wind(DVec3::new(0.0, f64::INFINITY, 0.0), 0.0, 1.0)`.
   - **Result:** `z / (z + BEND) = inf / inf = NaN` in `Table::at`, returning `DVec3(NaN, NaN, NaN)` (unlike `mean_wind(f64::INFINITY)`).

## Held Under Stress (Live Compiled Runs)
- **Mid-scene `World::save` -> `World::load` (`exact: true`, bit-for-bit `to_bits()` parity)** held on: `land.scenario.ron`, `raft.scenario.ron`, `m1.scenario.ron`, and `m1_stress.scenario.ron` (15 s -> save/load -> 15 s vs 30 s unbroken); two colliding 3,500 t hulls in waves (30 s -> save/load -> 30 s); **100 km** from origin `(100_000, 0, 100_000)`; swept cannonballs (`30..300 m/s`, restitution `0.0`/`0.1`, saved every tick); 100-crate pile + 6 cannonballs + mid-contact deletion; 260-reuse Jolt slot wrap; mid-climb ladder body deletion; `180°` capsizing hull; `World::with_merged_contacts()`; and offset-COM box on compound **(run)**.
- **Edge guards held:** Rapid crouch/stand under beams (`1.50..1.809 m`) on flat and `±20°` rolling decks respected `HEADROOM`; crafted valid-checksum saves (`up: ZERO/5Y`, zero target quat) and `move_kinematic` on static bodies returned clean `Err`; `eng-audio` survived 200-event voice storms, `0 m`/`100 km`, `strength: 1e300`, and `NaN`/`Inf` weather with `|sample| <= 1.0` and zero `NaN` **(run)**.
