# Second reader (R2): PR #98 (`m2/hull-in-waves-main`)

- **Commit read:** `ef3a848734c6b53587133d05d2a6a50f7feb8f94` (closed after merging via PR #116 `m2/train-2` @ `fb42e42985` -> `origin/main` `f011688`; prior review at `be0b8658b4`)
- **Verdict:** **minor fixes** (follow-up on `main` — R1 ocean edge-case faults remain live)
- **What was run:** `cargo test --locked -p eng-ocean` (`12/12` pass) and `cargo test --locked -p naval --test gates` (`7/7` pass) on merged `fb42e42985`; prior Python reproductions of `GerstnerOcean::below`, `left_below`, and `SeaState::validate`.

## Round 1 faults — status
- **Fixed:** Stale `M1-GATE-TABLE.md` conflict resolved; old scenes preserved alongside rough-sea scenes as `lifted_*` (`sandboxes/naval/src/lifted.rs`), and `m1_rough.sea.ron` doubled to `2.0x` height with `a_nudge_of_a_micrometre_fails_no_scene_with_crates` added.
- **Still live on `main`:** R1 #1 (`SeaState::validate` missing `sum(k * A) < 1`) and R1 #2 (`left_below` range/sign + unguarded `normal.y`).

## Remaining / new faults (live on `main` @ `f011688`)

1. **`SeaState::validate` still allows `sum(k * A) >= 1`, inverting vertical buoyancy downward at crests** — `crates/eng-ocean/src/gerstner.rs:54-56, 207` and `crates/eng-ocean/src/buoyancy.rs:48` **(run)**.
   - **Input:** `Wave { amplitude: 2.0, wavelength: 10.0, steepness: 0.0, heading_deg: 0.0, phase: 0.0 }` passes `validate()` (`fold = 0.0 < 1.0`), yet `rising = 1.078` over `0..0.5 m` depth, making `DVec3::Y - wave_pressure` pull the hull downward (`-0.078 * weight`). Cap `sum(k * A)` in `validate()` or clamp `rising`.

2. **`left_below` silently miscomputes `from > to` or `from < 0`, and default `WaterSurface::below` divides by unguarded `normal.y`** — `crates/eng-ocean/src/gerstner.rs:198-224` and `crates/eng-ocean/src/lib.rs:26-30` **(run)**.
   - **Input:** `ocean.below(x, z, t, 5.0, 0.0)` returns `exp(-5k)` (`0.363` at `L = 31 m`) instead of the `[0, 5]` mean (`0.629`); `from = -10.0, to = 0.0` amplifies pressure/velocity by `3.25x`; `normal.y == 0.0` in `WaterSurface::below` yields `Inf`/`NaN`.

3. **Micrometre nudge test checks `waves_1..4` for 60 s instead of the 600 s Gate 6 soak, and `lifted_*` buoyancy flag is not in the `.scenario.ron` file** — `sandboxes/naval/tests/gates.rs:193-218`, `sandboxes/naval/src/lib.rs:29-33`, and `xtask/src/sim/mod.rs:123-124, 148-151` **(only read)**.
   - `gates.rs:206` runs `sim.scenario().duration` (`60 s` for `waves_1..4`), whereas Gate 6 soak is `600 s` (`needs_s: 600.0`): a 1 µm nudge that sends a crate overboard between 60 s and 600 s is missed.
   - Because `only_lifted` lives only in `naval::GATES` (matched by canonical path in `xtask/src/sim/mod.rs:150`), running `cargo xtask sim` on any copied/temporary `lifted_*.scenario.ron` silently switches it to the new buoyancy model with no warning.

## Nice-to-have
- `gates.rs:231` writes 200 temporary `.scenario.ron` files into `CARGO_TARGET_TMPDIR` without removing them afterward.
- **Solid:** `eng-ocean` (`12/12`) and `naval --test gates` (`7/7`) pass cleanly **(run)**; keeping `lifted.rs` frozen gives an honest before/after baseline for loose cargo and characters.
