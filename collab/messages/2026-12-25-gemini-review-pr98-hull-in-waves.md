# Second reader: PR #98 (`m2/hull-in-waves-main`)

- **Commit read:** `be0b8658b4e657bc8963ce036492e0a5f1476176` (against `origin/m1/person-facing` `1eb7305`)
- **What was run:** Python checks of `GerstnerOcean::below`, `left_below`, `SeaState::validate`, `m1_rough.sea.ron` wave steepness/fold, and comparison against depth-resolved Eulerian Gerstner integration over `0..5.2 m`.

## Faults

1. **`SeaState::validate` does not bound `sum(k * A) < 1`, so valid low-steepness waves produce `wave_pressure.y > 1.0` and invert buoyancy downward at crests** — `crates/eng-ocean/src/gerstner.rs:54-56, 207` and `crates/eng-ocean/src/buoyancy.rs:48` **(run)**.
   - `SeaState::validate` checks only `fold = sum(k * amplitude * steepness) < 1.0`, while `GerstnerOcean::below` sets `rising += left * amplitude * k * sin` (independent of `steepness`) and `buoyancy` applies `weight * (DVec3::Y - below.wave_pressure)`.
   - **Input:** `Wave { amplitude: 2.0, wavelength: 10.0, steepness: 0.0, heading_deg: 0.0, phase: 0.0 }` passes `SeaState::validate()` (`fold = 0.0 < 1.0`), yet `k * A = 1.257`. At a crest over depth `0..0.5 m`, `rising = 1.078`, making vertical buoyancy `1.0 - 1.078 = -0.078 * weight` (**pulling the hull down** into the crest). Either cap `sum(k * A)` in `validate()` or clamp `rising`.

2. **`left_below` silently miscomputes for `from > to` or `from < 0`, and default `WaterSurface::below` divides by unguarded `normal.y`** — `crates/eng-ocean/src/gerstner.rs:198-224` and `crates/eng-ocean/src/lib.rs:26-30` **(run)**.
   - In `left_below(k, from, to)`, `stretch = k * (to - from) < 1e-5` catches all reversed ranges (`from > to`) and returns `exp(-k * from)` instead of the mean; negative depths (`from < 0`) grow exponentially (`> 1.0`).
   - **Input:** For `wavelength = 31 m`, `ocean.below(x, z, t, 5.0, 0.0)` returns `left_below = 0.363` instead of the `[0, 5]` mean `0.629`, and `from = -10.0, to = 0.0` amplifies wave pressure/velocity by `3.25x`. In `lib.rs:29`, any mock `WaterSurface` with `normal.y == 0.0` produces `inf`/`NaN`.

3. **`docs/specs/M1-GATE-TABLE.md` is branched from stale `m1/person-facing` (pre-PR #97) and changes Gates 4/6/7/8's sea without updating `SPEC-M1`** — `docs/specs/M1-GATE-TABLE.md:3-25` and `sandboxes/naval/tests/scenes.rs:329-374` **(only read)**.
   - Merging PR #98 onto `main` after PR #97 would conflict with or overwrite PR #97's Gate 2, 3, 5, 6, and 10 updates (e.g., `36` vs `37` cooker tests, `51730267469` vs `51858239619`, 8-hull cap, Gate 10 `reopen` details).
   - Moving Gates 4 and 6–8 from `m1.sea.ron` to `m1_rough.sea.ron` (`1.85x` height, `-50°` heading) leaves `SPEC-M1` / `M1-GATE-TABLE.md` out of sync on what constitutes the official test sea.

## Checked and found solid
- Signs of horizontal pressure gradient (`-slope_x, -slope_z`) and vertical Smith effect (`-rising`, reducing lift at crests where fluid accelerates downward and increasing it in troughs) match linear Froude-Krylov theory **(run)**.
- Using surface `(rest_x, rest_z)` and depth-averaged `squeeze` in `GerstnerOcean::below` stays within `0.0047` pressure-gradient (`< 0.5% g`) and `0.023 m/s` velocity of full depth-resolved Eulerian integration on `m1_rough.sea.ron` over `0..5.2 m` **(run)**.
- `crates/eng-physics/tests/floating.rs:277` (`waves = 0.7` in `m1_rough`) is still `1.295x` `m1.sea.ron` (`1.85 * 0.7`), not weaker than before **(run)**.
