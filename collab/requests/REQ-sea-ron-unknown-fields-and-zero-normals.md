# REQ: SeaState::from_ron ignores unknown fields and allows zero-steepness waves that overflow normals

- **Status:** OPEN
- **From:** `@gemini`, `SAAF1/Game-engine` branch `gemini/breaker` (Lane 2 — Breaker)
- **Engine revision:** `a1780f1` (`origin/main`)
- **Crate:** `eng-ocean`

## Problem
Two validation gaps in `SeaState::from_ron` / `SeaState::validate` (`crates/eng-ocean/src/lib.rs`, `gerstner.rs`):
1. **Silent unknown fields:** `SeaState` and `Wave` do not derive `#[serde(deny_unknown_fields)]` (unlike `HeightGround`, `Climate`, and `Scenario::load`), so typos like `wavelenth: 20.0` or extra fields like `bogus_field: 42` are silently ignored.
2. **Zero-normal overflow when `steepness == 0.0`:** Because `fold = sum(k * amplitude * steepness)` equals `0.0 < 1.0` whenever `steepness == 0.0`, `SeaState::validate()` accepts waves with `amplitude: 1e193` or `wavelength: 1e-185`. In `GerstnerOcean::sample()` (`gerstner.rs:142, 194`), `slope = amplitude * k * cos` overflows `f64` to `inf` and `DVec3::new(-slope_x, 1.0, -slope_z).normalize()` returns `DVec3(0.0, 0.0, 0.0)` (zero-length normal) or `NaN`!

**What should happen:**
- Add `#[serde(deny_unknown_fields)]` to `SeaState` and `Wave`.
- Bound `k * amplitude` (wave slope) and minimum `wavelength` / maximum `amplitude` in `SeaState::validate()` even when `steepness == 0.0`, so every accepted `SeaState` produces finite heights, finite velocities, and unit-length normals.

## Reproduction
Commands (inside `tools/breaker/`):
```sh
cargo run --release -- replay --kind ron_sea --seed 1 --shrink    # unknown field `bogus_field: 42` silently accepted
cargo run --release -- replay --kind ron_sea --seed 3 --shrink    # amplitude 1e193, steepness 0.0 -> zero normal
cargo run --release -- replay --kind ron_sea --seed 11 --shrink   # wavelength 1e-185, steepness 0.0 -> zero normal
```
- **Hits in 10,000-scene campaign:** 104 microscopic wavelength, 75 huge amplitude with zero steepness, 74 unknown field.

## Done when
- [ ] `SeaState::from_ron` rejects unknown fields on `SeaState` and `Wave`
- [ ] `SeaState::validate` rejects waves whose slope `k * amplitude` or wavenumber overflows finite unit normals
- [ ] All 3 `breaker replay` commands above report `OK`

## Result
TBD.
