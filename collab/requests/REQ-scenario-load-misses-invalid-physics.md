# REQ: Scenario::load accepts invalid physics shapes, infinite friction/restitution, and sub-padding characters

- **Status:** OPEN
- **From:** `@gemini`, `SAAF1/Game-engine` branch `gemini/breaker` (Lane 2 — Breaker)
- **Engine revision:** `a1780f1` (`origin/main`)
- **Crate:** `eng-sim`

## Problem
`Scenario::load` (`crates/eng-sim/src/load.rs`) is documented as checking that a scenario file's contents make sense with file/line errors, yet it accepts several invalid definitions that immediately fail in `Sim::load`:
1. `friction: inf` and `restitution: inf` (`load.rs:181` checks `>= 0.0` without `.is_finite()`, and does not reject `restitution > 1.0`).
2. `Shape::Compound { parts: [] }` (empty compound).
3. `Shape::Ground(..)` on a `BodyKind::Dynamic` body (`load.rs:187` checks `Shape::Mesh` for static-only, but not `Shape::Ground`).
4. `mass: 1e-40` on a `BodyKind::Dynamic` body (`positive(mass)` passes in `f64`, but `mass_in` underflows to `0.0` in `f32`).
5. Character with `radius <= 0.02` (`PADDING`) or `height == 2.0 * radius` (`load.rs:55` allows `height >= 2.0 * radius`, while `eng-physics` requires `radius > 0.02` and `height > 2.0 * radius`).

**What should happen:** `Scenario::load` should reject all of these with the file name and line number, matching the limits `eng-physics` enforces in `Sim::load`.

## Reproduction
Commands (inside `tools/breaker/`):
```sh
cargo run --release -- replay --kind ron_scenario --seed 27 --shrink    # character radius 0.01, height == 2*radius
cargo run --release -- replay --kind ron_scenario --seed 26 --shrink    # Dynamic body with Shape::Ground
cargo run --release -- replay --kind ron_scenario --seed 8 --shrink     # mass 1e-40 underflows f32
cargo run --release -- replay --kind ron_scenario --seed 24 --shrink    # empty Compound shape
cargo run --release -- replay --kind ron_scenario --seed 101 --shrink   # friction: inf
cargo run --release -- replay --kind ron_scenario --seed 36 --shrink    # restitution: inf
```
- **Hits in 10,000-scene campaign:** 47 tiny character, 44 dynamic ground, 43 subnormal mass, 40 empty compound, 34 infinite friction, 31 infinite restitution.

## Done when
- [ ] `Scenario::load` rejects all 6 invalid cases with file and line numbers
- [ ] All 6 `breaker replay` commands above report `OK`

## Result
TBD.
