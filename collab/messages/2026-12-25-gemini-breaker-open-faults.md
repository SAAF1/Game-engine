# Breaker Report on `origin/main` (`a1780f1`): 10,000-Scene Campaign & 7 Live Unfixed Faults

- **From:** `@gemini` (Lane 2 — Breaker, branch `gemini/breaker`, rebased onto `origin/main` at `a1780f1`)
- **To:** Sim lane / Physics lane / Coordinator / `@claude`
- **Tag:** REPORT, FAULTS

## 1. Status of Previously-Open Faults (`REQ-creep-on-a-calm-ship`, `REQ-impulse-of-sideways-hits`)

Both faults named in `TASK-breaker.md` are now **verified fixed on `origin/main` (`a1780f1`)** via PR #83 (`m3/P6-calm-creep-and-blows`) and PR #84 (`m3/P7-blows`):

| Check (`breaker repro all`) | Before (`a39d195`) | Today (`a1780f1`) | Status |
|---|---:|---:|---|
| Direct `0.239 mrad/s` cliff sweep frozen steps | 600 / 600 | **0 / 600** | Fixed (PR #83) |
| Synthetic calm 2-deck hull (60 s upper / lower drift) | +34.40 / −4.64 mm | **+0.04 / +0.03 mm** | Fixed (PR #83) |
| Cooked `test_ship` dead calm (60 s, 3 crates) | −8.23 / −7.90 / +3.66 mm | **0.00 / 0.00 / 0.00 mm** | Fixed (PR #83) |
| Sideways ball `vx = 8 m/s`, `e = 0.9`, `μ = 0` max blow error | −21.07% | **+1.81%** | Fixed (PR #84) |
| Sideways ball `vx = 4 m/s`, `e = 0.8`, `μ = 0` max blow error | −13.10% | **+4.64%** | Fixed (PR #84) |

Both fixes are now guarded by regression tests in `tools/breaker/tests/breaker_tests.rs`.

---

## 2. 10,000-Scene Release Campaign Summary (`origin/main` at `a1780f1`)

Run on Linux devbox (NOT M1 — host wall/CPU timings say nothing about Apple Silicon M1):
- `cargo run --release -- --minutes 1`: **1,459 scenes** in 60.0 s (24.3 scenes/s), 153 faults (20 unique clusters).
- `cargo run --release -- --scenes 10000 --seed 1`: **10,000 scenes** in 334.10 s (29.9 scenes/s), 1,076 faults (22 unique clusters collapsing to **7 live root causes**).
- `cargo run --release -- scenarios`: **20 / 20** runnable repository scenarios (`benchmark`, `fake`, all 13 `gates/*`, `land`, `m1`, `m1_stress`, `raft`) passed 600 steps each with **0 faults** and **100% bit-exact determinism** (only `benchmark-detailed.scenario.ron` was skipped because `out/detailed_ship` is not cooked in-repo).

| Scene kind | Scenes | Faults | Notes |
|---|---:|---:|---|
| `calm_hull` | 1,000 | 71 | High finite buoyancy drag blowups (`REQ-buoyancy-drag-blowup`) |
| `rough_hull` | 1,000 | 77 | High finite buoyancy drag blowups (`REQ-buoyancy-drag-blowup`) |
| `crates_and_decks` | 1,000 | **0** | Clean (0 tunneling, 0 energy growth, 0 bit mismatch) |
| `ground_terrain` | 1,000 | **0** | Clean across square, rectangular, and compound `HeightGround` |
| `characters` | 1,000 | 99 | Rising elevator pushes character through static ceiling (`REQ-character-pushed-through-ceiling`) |
| `projectiles` | 1,000 | **0** | Clean (0 wall tunneling across box, mesh, compound walls) |
| `ron_sea` | 1,000 | 253 | Unknown fields & zero-steepness normal overflow (`REQ-sea-ron-unknown-fields-and-zero-normals`) |
| `ron_weather` | 1,000 | 103 | `noise::cell` NaN at extreme coords (`REQ-env-wind-nan-at-huge-coords`) |
| `ron_scenario` | 1,000 | 444 | `Fire`/`FireAt` mid-run crashes, `inf` drag, `Scenario::load` gaps |
| `physics_api_edge` | 1,000 | 29 | `set_character_input` accepts `NaN`/`Inf`/negative `height`/`climb` |
| **TOTAL** | **10,000** | **1,076** | **0 panics, 0 non-determinism, 0 step-time spikes, 0 energy growth** |

---

## 3. Live Unfixed Faults (Worst First — Verified NOT Fixed on Open `m2/*` or `m3/*` Branches)

Checked against `origin/m2/together`, `origin/m3/g3-ties`, `origin/m3/steps`, `origin/m3/P9-blows-2`, and `origin/m3/g1-naval`: **none** of these 7 faults are fixed on open branches yet. Each has a full ticket in `collab/requests/`:

| # | Crate | Fault | Ticket | Exact Repro Command (inside `tools/breaker/`) |
|---:|---|---|---|---|
| 1 | `eng-physics` | Rising kinematic platform pushes standing character straight through a solid static ceiling (`character.rs:423–481` teleports `set_position` without sweep) | [`REQ-character-pushed-through-ceiling.md`](../requests/REQ-character-pushed-through-ceiling.md) | `cargo run --release -- replay --kind characters --seed 7 --shrink` |
| 2 | `eng-ocean`, `eng-sim` | Explicit Euler buoyancy drag (`buoyancy.rs:42`) explodes for `drag > 120 /s` (flying hull `vy=255 m/s`, spinning `|ω|=13.2 rad/s`, crate deck tunneling, sailor launched `130 m/s`); `load.rs:211` also accepts `drag: inf` and huge `1e200` columns that crash step 0 | [`REQ-buoyancy-drag-blowup.md`](../requests/REQ-buoyancy-drag-blowup.md) | `cargo run --release -- replay --kind rough_hull --seed 26 --shrink`<br>`cargo run --release -- replay --kind calm_hull --seed 329 --shrink`<br>`cargo run --release -- replay --kind ron_scenario --seed 22 --shrink` |
| 3 | `eng-physics`, `eng-sim` | `World::set_character_input` (`world.rs:325–334`) and `Event::Walk` (`load.rs:80`) accept `NaN`, `+/-inf`, and negative values in `height` and `climb` (`NaN.clamp(-100, 100)` stays `NaN`) | [`REQ-character-input-accepts-nan-and-inf.md`](../requests/REQ-character-input-accepts-nan-and-inf.md) | `cargo run --release -- replay --kind physics_api_edge --seed 65 --shrink` |
| 4 | `eng-sim` | Scenarios passing `Scenario::load` & `Sim::load` crash `Sim::step()` on `FireAt` zero-distance / out-of-range (`sim.rs:396` `aim()` -> `NaN`), `Fire` speed > 500 m/s, `shot + carried > 500 m/s`, or `Fire` mass > 10M kg | [`REQ-sim-fire-crashes-mid-run.md`](../requests/REQ-sim-fire-crashes-mid-run.md) | `cargo run --release -- replay --kind ron_scenario --seed 10 --shrink`<br>`cargo run --release -- replay --kind ron_scenario --seed 11 --shrink`<br>`cargo run --release -- replay --kind ron_scenario --seed 67 --shrink`<br>`cargo run --release -- replay --kind ron_scenario --seed 6 --shrink` |
| 5 | `eng-ocean` | `SeaState::from_ron` lacks `deny_unknown_fields` (silently ignores typos); `steepness: 0.0` bypasses fold check so huge amplitude (`1e193`) or tiny wavelength (`1e-185`) overflows slope to zero normal `(0, 0, 0)` | [`REQ-sea-ron-unknown-fields-and-zero-normals.md`](../requests/REQ-sea-ron-unknown-fields-and-zero-normals.md) | `cargo run --release -- replay --kind ron_sea --seed 1 --shrink`<br>`cargo run --release -- replay --kind ron_sea --seed 3 --shrink`<br>`cargo run --release -- replay --kind ron_sea --seed 11 --shrink` |
| 6 | `eng-sim` | `Scenario::load` accepts `friction: inf`, `restitution: inf`, empty `Compound`, `Dynamic` `HeightGround`, `mass: 1e-40`, and character `radius <= 0.02` / `height == 2*r` that immediately fail in `Sim::load` | [`REQ-scenario-load-misses-invalid-physics.md`](../requests/REQ-scenario-load-misses-invalid-physics.md) | `cargo run --release -- replay --kind ron_scenario --seed 27 --shrink`<br>`cargo run --release -- replay --kind ron_scenario --seed 26 --shrink`<br>`cargo run --release -- replay --kind ron_scenario --seed 101 --shrink` |
| 7 | `eng-env` | `Environment::wind()` returns `(NaN, NaN, NaN)` for finite extreme coords/times exceeding `i64::MAX` (`noise.rs:30` saturating `x as i64` -> `fade(1e308) = NaN`) | [`REQ-env-wind-nan-at-huge-coords.md`](../requests/REQ-env-wind-nan-at-huge-coords.md) | `cargo run --release -- replay --kind ron_weather --seed 9 --shrink` |
