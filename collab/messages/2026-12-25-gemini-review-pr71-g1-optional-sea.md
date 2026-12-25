# Second-reader review: PR #71 (`m3/g1-optional-sea`)

- **Branch / commit read:** `m3/g1-optional-sea` at `33da925ace99fbd6ec00fb6a1b9cb5f1cde1849c` (diff against `origin/main`)
- **Scope read:** Full diff across all 20 files (`crates/eng-sim/src/{lib,load,sim,fake}.rs`, `crates/eng-sim/tests/{runner,scenes}.rs`, `crates/eng-bevy/src/{lib,capture,view,look,scene,shifted,water/mod,water/tests}.rs`, `crates/eng-bevy/tests/loading.rs`, `docs/specs/M1-INTERFACES.md`, `scenarios/land.scenario.ron`).

## Faults

### 1. `FakeSim::load` silently accepts floating objects without a `sea`, diverging from `Sim::load`
- **Where:** `crates/eng-sim/src/fake.rs:77-85` (compare `crates/eng-sim/src/sim.rs:88-92`)
- **Status:** Only read.
- **Input / view that shows it:** Take `scenarios/raft.scenario.ron`, delete `sea: "m1.sea.ron",` (the exact case verified for `Sim::load` in `crates/eng-sim/tests/runner.rs:439-443`), and open it with `--fake` (`cargo xtask shot --fake` or `cargo xtask view --fake`, which call `FakeSim::load`). `Runner::with` (`sim.rs:88-92`) refuses the scenario with `"object `raft`: it has float data, but the scenario has no `sea`; add one, or use `kind: Static`"`, whereas `FakeSim::load` neither checks inline `object.float` nor model-manifest `float` (and `Scenario::load` does not check inline `float` against `sea.is_none()` either), so `--fake` loads and renders the raft in empty space without error.

## Checked without finding a fault
- `crates/eng-bevy/src/{lib.rs,capture.rs,view.rs,water/mod.rs}`: `engine_plugins(&data)` disables `WaterPlugin` whenever `data.sea.is_none()` in both `capture` and `view`; even if a caller uses `EnginePlugins` directly with `data.sea == None`, `water::spawn` returns early at `water/mod.rs:203`, `update` is gated on `resource_exists::<Prepared>`, and both `fit_mirror` and `mirror.rs` treat `MirrorImage` as `Option<Res<MirrorImage>>`.
- `crates/eng-sim/src/load.rs:335-343`: enabling `ron::extensions::Extensions::IMPLICIT_SOME` preserves `serde_ignored` unknown-field checks and supports both implicit and explicit `Some(..)` with or without `#![enable(implicit_some)]`.
- `crates/eng-sim/src/sim.rs:339`: projectile despawn without a sea uses `flight.muzzle.y - FALL_DEPTH` (`1000.0 m` below world-space launch height), avoiding premature despawn in high-elevation or deep-valley land scenes.
- `crates/eng-bevy/src/look.rs:130-135,191-196`: land scenes switch `Atmosphere::ground_albedo` to grass color and drop the horizon planet to `BELOW_LAND` (`200 m`) cleanly; overcast scenes skip spawning `Atmosphere` as before.
