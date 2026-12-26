# Second reader: PR #95 (`m3/P10-other-processors`)

- **Commit read:** `ae0dc279e31ca8424807f6a41333419bed9b5530` (against `origin/main` `a1780f1`)
- **What was run:** Code and spec cross-check against `crates/eng-sim/src/gates.rs`, `Cargo.toml`, `docs/decisions/ADR-002`, `docs/decisions/ADR-010`, and `crates/eng-{ocean,buoyancy,physics,sim}/src/` (no code changes in this PR).

## Faults

1. **Gate table undercounts the gates (`13` vs `14`)** — `collab/requests/REQ-same-bits-on-other-processors.md:11-17` **(only read)**.
   - The table lists `calm`, `heel`, `volley`, `waves_1`, plus `"The other nine, with waves and crates"` (`4 + 9 = 13`).
   - **Input/view:** `crates/eng-sim/src/gates.rs` at `ae0dc27` defines **14** gates (`calm`, `heel`, `volley`, `waves_1..4`, `people`, `people_leaned_on_1..4`, `people_knocked_1..2`), so there are **ten** other gates, not nine (all ten do include waves and crates, including `people.scenario.ron` which has `crate_00..09`).

2. **Idea #2 omits `glam`'s internal `std` trig, which forbidding direct `.sin()` calls in `xtask check` would miss** — `collab/requests/REQ-same-bits-on-other-processors.md:26` and `Cargo.toml:34` **(only read)**.
   - Line 26 proposes switching direct trig calls to `libm` and forbidding system math functions in `cargo xtask check`, but `Cargo.toml:34` enables `glam = { version = "0.33", features = ["f64", "serde"] }` without `libm`.
   - **Input/view:** `DQuat::from_rotation_x/y/z` and `DVec3::angle_between` (used in `eng-sim` and `eng-physics`) still call glibc `sin_cos`/`acos` internally inside `glam` even if every direct `f64::sin` in workspace crates is replaced with `libm`. Mentioning `glam`'s `libm` feature (or ensuring `default-features = false` + `libm`) avoids a surprise when implementing this REQ.

3. **Crate header omits `eng-sim` even though `eng-sim/src/fake.rs` also calls `std` trig** — `collab/requests/REQ-same-bits-on-other-processors.md:6` and `crates/eng-sim/src/fake.rs:23-25` **(only read)**.
   - Line 6 lists only `eng-physics, eng-ocean`, while `crates/eng-sim/src/fake.rs:23-25` calls `f64::sin` directly (and `eng-sim` depends on `glam`).

## Checked and found solid
- Characterization of `ADR-010` ("same inputs give the same result on the same machine") and `ADR-002` (`oxijolt` `cross-platform-deterministic` feature) matches both ADRs accurately **(only read)**.
- `eng-env` indeed uses `libm` across `air.rs`, `climate.rs`, `gusts.rs`, `lib.rs`, and `wind.rs`, and `eng-ocean/src/gerstner.rs:7, 137` are the two `std` `sin_cos` call sites in `eng-ocean` **(only read)**.
