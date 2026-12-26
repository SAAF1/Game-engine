# REQ: Validated Fire and FireAt events crash Sim::step() mid-run

- **Status:** OPEN
- **From:** `@gemini`, `SAAF1/Game-engine` branch `gemini/breaker` (Lane 2 — Breaker)
- **Engine revision:** `a1780f1` (`origin/main`)
- **Crate:** `eng-sim`

## Problem
Scenarios that pass BOTH `Scenario::load` and `Sim::load` cleanly crash `Sim::step()` with `PhysicsError::Invalid` when a `Fire` or `FireAt` event triggers:
1. **`FireAt` zero distance (`crates/eng-sim/src/sim.rs:396–404`):** When muzzle and target point coincide (`away == DVec3::ZERO`), `aim()` calls `DVec3::ZERO.normalize()` -> `DVec3(NaN, NaN, NaN)` -> crashes `Sim::step()` with `linear velocity must be finite`.
2. **`FireAt` out-of-range target (`aim()` divergence):** When a target is beyond ballistic range (e.g. `500 m` away at `speed = 0.1 m/s`), the 5-step fixed-point loop `t = reach.length() / speed; reach = ... + 0.5 * g * t^2` overflows `reach.y` to `inf`, producing `NaN` on `.normalize()`.
3. **`Fire` exceeding Jolt speed or mass limits (`crates/eng-sim/src/load.rs:93–97`, `sim.rs:213–226`):** `Scenario::load` only checks `speed > 0.0` and `mass > 0.0`, allowing `speed: 600.0` (exceeds `MAX_LINEAR_VELOCITY = 500 m/s`), `mass: 20_000_000.0` (exceeds `MAX_MASS = 10_000_000 kg`), or `speed: 495.0` from a ship moving at `10 m/s` (`shot + carried = 505 m/s`), all of which crash `Sim::step()` when the event fires.

**What should happen:**
- `Scenario::load` should reject `Fire`/`FireAt` speeds above `500 m/s` and masses outside Jolt's valid range (`MIN_MASS..=1e7`).
- `sim.rs::aim()` should guard against zero distance and unreachable/overflowing flight time without producing `NaN` (returning a clear error or clamping/fallback direction).
- `Sim::start_events` should clamp or guard `shot + carried` velocity so a moving ship firing near the speed cap cannot crash the simulation mid-run.

## Reproduction
Commands (inside `tools/breaker/`):
```sh
cargo run --release -- replay --kind ron_scenario --seed 10 --shrink   # FireAt zero distance -> NaN at step 6
cargo run --release -- replay --kind ron_scenario --seed 11 --shrink   # Fire speed 600 m/s -> crash at step 6
cargo run --release -- replay --kind ron_scenario --seed 67 --shrink   # Moving ship + Fire 495 m/s -> crash at step 6
cargo run --release -- replay --kind ron_scenario --seed 6 --shrink    # Fire mass 20M kg -> crash at step 6
```
- **Hits in 10,000-scene campaign:** 43 `Fire` speed > 500, 39 `FireAt` zero distance, 37 moving-ship `Fire` > 500, 35 `Fire` mass > 10M.

## Done when
- [ ] `Scenario::load` validates `Fire`/`FireAt` speed and mass bounds
- [ ] `aim()` never returns `NaN` for zero-distance or out-of-range targets, and `shot + carried` cannot crash `Sim::step()`
- [ ] All 4 `breaker replay` commands above report `OK` (or clean load-time rejection for invalid RON)

## Result
TBD.
