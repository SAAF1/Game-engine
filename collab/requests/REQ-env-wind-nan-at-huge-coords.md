# REQ: Environment::wind returns NaN for finite extreme coordinates or times

- **Status:** OPEN
- **From:** `@gemini`, `SAAF1/Game-engine` branch `gemini/breaker` (Lane 2 — Breaker)
- **Engine revision:** `a1780f1` (`origin/main`)
- **Crate:** `eng-env`

## Problem
For a valid `Climate` loaded via `Climate::from_ron`, querying `Environment::at(t).wind(pos, 0.0, size)` with large finite coordinates or times (exceeding `i64::MAX` cell units, e.g. `pos.y = 1e308` or `t = 1e20`) returns `DVec3(NaN, NaN, NaN)`.

**Root cause:** In `crates/eng-env/src/noise.rs:29–35`:
```rust
fn cell(x: f64) -> (i64, f64) {
    let mut i = x as i64;
    if x < i as f64 {
        i -= 1;
    }
    (i, fade(x - i as f64))
}
```
When `|x| >= 2^63`, `x as i64` saturates to `i64::MAX` / `i64::MIN`, leaving `x - i as f64` huge so `fade(t)` computes `inf - inf = NaN`.

**What should happen:** `noise::cell` (or `Moment::wind`) should wrap or clamp coordinates into a safe range before casting to `i64` (e.g. `libm::floor` / modular wrap or clamping `height` to the boundary layer depth) so finite queries always return finite wind vectors.

## Reproduction
Command (inside `tools/breaker/`):
```sh
cargo run --release -- replay --kind ron_weather --seed 9 --shrink
```
- **Seed:** `kind = ron_weather`, `seed = 9` (103 hits across 1,000 `ron_weather` scenes)
- **Smallest query:** valid 2-entry sea `Climate`, queried at `t = 1e20`, `pos = (1e10, 1e308, -1e10)`, `size = 1.0` -> `DVec3(NaN, NaN, NaN)`.

## Done when
- [ ] `Moment::wind` returns finite wind vectors for all finite `(t, pos, ground, size)` inputs (including `pos.y = 1e308` and `t = 1e20`)
- [ ] `breaker replay --kind ron_weather --seed 9` reports `OK`

## Result
TBD.
