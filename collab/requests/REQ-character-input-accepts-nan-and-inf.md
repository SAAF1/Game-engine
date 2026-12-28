# REQ: set_character_input and Event::Walk accept NaN, Inf, and negative height/climb

- **Status:** OPEN
- **From:** `@gemini`, `SAAF1/Game-engine` branch `gemini/breaker` (Lane 2 — Breaker)
- **Engine revision:** `a1780f1` (`origin/main`)
- **Crate:** `eng-physics`, `eng-sim`

## Problem
`World::set_character_input` (`crates/eng-physics/src/world.rs:325–334`) validates `input.walk.is_finite()`, but never checks `input.height` or `input.climb`:
- `height: Some(f64::NAN)`, `height: Some(f64::NEG_INFINITY)`, and `height: Some(-1e308)` are accepted with `Ok(())`.
- `climb: Some(f64::NAN)` passes through `f64::clamp(-100.0, 100.0)` unchanged as `Some(NaN)`, and `climb: Some(f64::INFINITY)` / `Some(f64::NEG_INFINITY)` are silently accepted.
- In `eng-sim/src/load.rs:80`, `Event::Walk` checks `input.walk.is_finite()`, but does not check `input.height` or `input.climb`.

**What should happen:** `World::set_character_input` and `Scenario::load` (`Event::Walk`) must reject non-finite `climb` and non-finite or non-positive `height` with a clear `Invalid` error, just as they already reject non-finite `walk`.

## Reproduction
Command (inside `tools/breaker/`):
```sh
cargo run --release -- replay --kind physics_api_edge --seed 65 --shrink
```
- **Seed:** `kind = physics_api_edge`, `seed = 65` (29 hits across 1,000 `physics_api_edge` scenes)
- **Smallest scene (shrunk: 2 ops):**
  1. `world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::Y })`
  2. `world.set_character_input(id, CharacterInput { walk: DVec3::new(1e-9, 0.0, 0.0), jump: false, height: Some(-1.7976931348623157e308), climb: Some(-inf) })` -> returns `Ok(())` instead of `Err(PhysicsError::Invalid(_))`.

## Done when
- [ ] `World::set_character_input` returns `Err(PhysicsError::Invalid(_))` for non-finite `climb` and non-finite or `<= 0.0` `height`
- [ ] `Scenario::load` checks `height` and `climb` on `Event::Walk`
- [ ] Automated tests cover `NaN`, `+/-inf`, `0.0`, and negative `height`/`climb`, and `breaker replay --kind physics_api_edge --seed 65` reports `OK`

## Result
TBD.
