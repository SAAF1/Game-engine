# REQ: High or infinite buoyancy drag destabilizes floating hulls and crashes Sim::step

- **Status:** OPEN
- **From:** `@gemini`, `SAAF1/Game-engine` branch `gemini/breaker` (Lane 2 — Breaker)
- **Engine revision:** `a1780f1` (`origin/main`)
- **Crate:** `eng-ocean`, `eng-sim`

## Problem
Three related buoyancy validation/stability failures occur on `origin/main`:
1. **Explicit Euler drag blowup (`eng-ocean/src/buoyancy.rs:42`):** `drag = -slip * drag_coeff * mass_share * fade` is integrated explicitly with `DT = 1/60 s`, which is unstable whenever `drag * DT >= 2.0` (`drag >= 120 /s`, and lower for rotational modes). A valid buoyant hull with `drag_vertical = 140..182` explodes within 4–46 steps:
   - Launches into the sky in dead calm (`vy = 255.20 m/s`, `y = 29.10 m` at step 31)
   - Spins violently (`|omega| = 13.23 rad/s` at step 4)
   - Pushes deck crates through the hull deck (`local.y = -3.79 m` at step 46)
   - Flings a standing sailor at `130.40 m/s` at step 12
2. **Infinite drag accepted at load (`eng-sim/src/load.rs:211`):** `check_float` checks `drag_vertical >= 0.0 && drag_horizontal >= 0.0` without `.is_finite()`, so `drag_vertical: inf` passes both `Scenario::load` and `Sim::load`, then crashes `Sim::step()` on step 0 (`invalid body value: force must be finite`).
3. **Huge finite column dimensions overflow lift (`eng-ocean/src/buoyancy.rs:37`):** `columns: [(height: 1e200, area: 1e200)]` passes `Scenario::load` and `Sim::load`, then overflows `WATER_DENSITY * GRAVITY * area * height` to `inf` and crashes `Sim::step()` on step 0.

**What should happen:**
- `Scenario::load` / `check_float` must reject non-finite or overflowing `HullFloat` drag and column dimensions.
- `eng-ocean::buoyancy` should cap or implicitly damp per-column drag (`(1 - exp(-drag * DT)) / DT`, or clamp drag force to `mass_share * |slip| / DT`) so no valid non-negative drag coefficient can ever inject energy or destabilize a hull.

## Reproduction
Commands (inside `tools/breaker/`):
```sh
cargo run --release -- replay --kind rough_hull --seed 26 --shrink     # ship:spinning (drag_horizontal = 182.2)
cargo run --release -- replay --kind calm_hull --seed 329 --shrink     # ship:flying vy=255 m/s (drag_vertical = 172.1)
cargo run --release -- replay --kind rough_hull --seed 65 --shrink     # char:launched 130.4 m/s (drag_vertical = 153.8)
cargo run --release -- replay --kind calm_hull --seed 772 --shrink     # prop:fell_through_deck (drag_vertical = 140.1)
cargo run --release -- replay --kind ron_scenario --seed 22 --shrink   # drag_vertical: inf accepted then crashes step 0
cargo run --release -- replay --kind ron_scenario --seed 49 --shrink   # height/area = 1e200 overflows lift on step 0
```
- **Hits in 10,000-scene campaign:** 130 `ship:spinning`, 6 `ship:flying`, 11 `char:launched`, 1 `prop:fell_through_deck`, 26 `drag_vertical: inf`, 25 huge column overflows.

## Done when
- [ ] `check_float` rejects non-finite drag and overflowing column volumes
- [ ] `eng-ocean::buoyancy` remains stable for high finite drag (tested with `drag = 200.0` for 60 steps without velocity/omega growth)
- [ ] All 6 `breaker replay` commands above report `OK`

## Result
TBD.
