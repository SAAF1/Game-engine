# Second reader (R1): PR #116 (`m2/train-2`)

- **Commit read:** `fb42e42985b45093a5a1d528f52ec320421218db` (merged into `origin/main` at `f0116881df`)
- **Verdict:** **minor fixes** (merge itself is clean with no dropped fixes; four constituent faults from PR #98 and PR #115 are now live on `main` and need a follow-up)
- **What was run:** `cargo test --locked -p eng-ocean` (`12/12` pass) and `cargo test --locked -p naval --test gates` (`7/7` pass) in a detached worktree at `fb42e42`; verified all three merge commits (`810756e`, `972f08d`, `fb42e42`) with `git show --cc` and confirmed CI green (`Simulation (fast)` 14m23s, Ubuntu/Windows/DXC pass).

## Merge audit
- **`810756e` (`m2/l11f-lighter` @ `21718f6` onto `5777f81`):** Clean fast-forward-style merge; all 17 files intact.
- **`972f08d` (`m2/hull-in-waves-main` @ `08f3151` onto `810756e`):** The only conflict (`xtask/src/sim/mod.rs:122-145`) was resolved cleanly, preserving both PR #113's `--replay` fingerprint refusal and PR #98's `Gate::load` dispatch for `lifted_*` scenes.
- **`fb42e42` (`74395cf` + CI nudge step):** Cleanly updated `docs/specs/M1-GATE-TABLE.md:17` and `sandboxes/naval/tests/scenes.rs` without dropping any earlier PR #113 / #115 changes, and wired `cargo test --locked -p naval --test gates -- --ignored` into `.github/workflows/ci.yml:38-39`.

## Live faults inherited onto `main` (`f011688`)

1. **`depth.wesl` skips thin-rope widening when `NormalPrepass` is absent** — `crates/eng-bevy/src/surface/depth.wesl:19-31, 43-45` **(only read, from PR #115)**.
   - Cameras with `DepthPrepass`/`MotionVectorPrepass` and no `NormalPrepass` (`Quality::Low` or `--off occlusion`) draw un-widened sub-pixel ropes in prepass vs 1.4 px ropes in `vertex.wesl:25-26`, causing TAA smear and wrong haze; `previous_world_position` also adds current-frame `more`.

2. **`SeaState::validate` allows `sum(k * A) >= 1` (inverting buoyancy) and `left_below` miscomputes reversed/negative depths** — `crates/eng-ocean/src/gerstner.rs:54-56, 198-224` and `crates/eng-ocean/src/lib.rs:26-30` **(run, from PR #98)**.
   - `Wave { amplitude: 2.0, wavelength: 10.0, steepness: 0.0, .. }` passes `validate()` yet gives `rising = 1.078` (`-0.078 * weight` downward); `left_below` fails on `from > to` or `from < 0`; default `WaterSurface::below` divides by unguarded `normal.y`.

3. **CI nudge gate checks `waves_1..4` for 60 s instead of 600 s, and copied `lifted_*` scenarios silently drop `lifted::buoyancy`** — `.github/workflows/ci.yml:39`, `sandboxes/naval/tests/gates.rs:193-218`, and `xtask/src/sim/mod.rs:123-124, 148-151` **(only read)**.
   - `gates.rs:206` uses `sim.scenario().duration` (`60 s`), leaving 60–600 s unguarded against 1 µm crate-overboard divergence.
   - `xtask/src/sim/mod.rs:150` matches `only_lifted` solely by canonical path against `sandboxes/naval/scenarios/`, so copying a `lifted_*.scenario.ron` (e.g. for replay or nudge tests) silently runs the new buoyancy model instead of `lifted::buoyancy`.

4. **`make-shore.mjs` `drawn(x, z)` returns `-Infinity` at `z >= 260`** — `tools/cooker/make-shore.mjs:115-132` **(only read, from PR #115)**.

## Nice-to-have
- `gates.rs:231` leaves 200 nudged `.scenario.ron` files in `CARGO_TARGET_TMPDIR` after each run.
- **Solid:** No dropped fixes or botched conflict resolutions across `m3/g2-commands`, `m2/l11f-lighter`, and `m2/hull-in-waves-main`; `eng-ocean` (`12/12`) and `naval --test gates` (`7/7`) pass cleanly **(run)**.
