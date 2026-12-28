# `breaker`: Adversarial Scene Fuzzer, Fault Shrinker & Invariant Oracle

Standalone Rust workspace (`tools/breaker/`) that generates thousands of deterministic hostile scenes from single `u64` seeds, runs them headless against `eng-sim`, `eng-physics`, `eng-ocean`, `eng-env`, and `eng-core` from `main` by path, shrinks any failure to its smallest reproducible scene, and prints a deduplicated summary table.

## Commands

Run inside `tools/breaker/`:

```sh
# 1-minute release campaign (prints summary table & shrunk fault clusters)
cargo run --release -- --minutes 1

# Fixed 10,000-scene campaign with machine-readable JSON report
cargo run --release -- --scenes 10000 --seed 1 --report-json /tmp/breaker-10k.json

# Replay & shrink a single deterministic (kind, seed) scene
cargo run --release -- replay --kind characters --seed 7 --shrink

# Verify stability & bit-exact determinism across all repository scenarios/*.scenario.ron
cargo run --release -- scenarios

# Run diagnostic experiments for REQ-creep-on-a-calm-ship and REQ-impulse-of-sideways-hits
cargo run --release -- repro all
```

## Scene Families (10)

| Kind | What it fuzzes |
|---|---|
| `calm_hull` | Floating box & compound hulls in dead calm (including 100 km coordinates, capsized tilts, crates on deck, extreme drag) |
| `rough_hull` | Floating hulls with deck crates and walking/jumping sailors in steep multi-wave Gerstner seas (fold up to 0.98) |
| `crates_and_decks` | Static & oscillating/translating compound decks, extreme mass ratios, mixed shapes (`Box`, `Sphere`, `Capsule`, `Hull`), calm energy checks |
| `ground_terrain` | Square, rectangular (`HeightGround::rectangle`), and compound (`Shape::Compound` + `Shape::Ground`) heightfields, props, hikers, raycasts |
| `characters` | Flat walk, stairs, removable trapdoor, multi-character + crates, moving platforms, ceiling squeeze, crouch under low beam, vertical/leaning ladders (including crouch stand-up & mid-climb ladder removal), extreme walk inputs |
| `projectiles` | High-speed swept projectiles (`40–450 m/s`) fired at thin box, mesh, and compound walls |
| `ron_sea` | Hostile `*.sea.ron` inputs (NaN/Inf, fold boundary, zero-steepness slope overflow, unknown/missing fields, large coords) |
| `ron_weather` | Hostile `*.weather.ron` inputs (NaN/Inf, empty timeline, inconsistent rain/cloud, unknown fields, extreme query coords/heights) |
| `ron_scenario` | Hostile `*.scenario.ron` inputs (optional `sea: None`, `Fire`/`FireAt` limits, `HullFloat`, `Event::Walk` height/climb, `HeightGround`, `Camera::path`, unknown fields) |
| `physics_api_edge` | Direct `PhysicsApi` probes (`BodyDesc`, `CharacterDesc`, `LadderDesc`, `CharacterInput`, `HeightGround`, `set_pose`, `set_motion`, `add_force`, `add_impulse`, `cast_ray`, `move_kinematic`) |

## Invariant Oracles & Negative Tests

Every oracle in `src/checks.rs` is paired with a dedicated **negative test** in `tests/breaker_tests.rs` proving that a damaged result or damaged simulation makes that check fail:

- `Panic` (`negative_check_panic_catches_unwind_and_rejected_physics_body`)
- `NonFinite` (`negative_check_non_finite_catches_nan_sea_and_sim_nan`)
- `StepTimeSpike` >20x median & >5 ms across 2 runs (`negative_check_step_time_spike_catches_confirmed_20x_spike`)
- `NonDeterminism` bit-exact fingerprint comparison (`negative_check_non_determinism_catches_single_bit_flip`)
- `EnergyGrowth` in calm scenes (`negative_check_energy_growth_catches_rising_floor_in_calm_scene`)
- `Tunneling` across floor, deck, heightfield, non-swept projectile wall, character floor, and character ceiling (`negative_check_tunneling_catches_floor_deck_ground_projectile_and_character`)
- `ShipFailure` flying, spinning, and sinking (`negative_check_ship_failure_catches_flying_spinning_and_sinking`)
- `CharacterFailure` stuck on flat floor, launched > 75 m/s, and invalid height (`negative_check_character_failure_catches_stuck_and_launched`)
- `BadRon` accepted invalid sea/weather/scenario files and terse/context-free errors (`negative_check_bad_ron_catches_accepted_invalid_and_terse_errors`)

## Measured Results on `origin/main` (`a1780f1`)

Measured on a Linux x86_64 cloud devbox (not Apple Silicon M1 — step timings here do not predict M1 performance):
- `--minutes 1`: **1,459 scenes** in 60.0 s (24.3 scenes/s)
- `--scenes 10000 --seed 1`: **10,000 scenes** in 334.10 s (29.9 scenes/s), 1,000 per family -> **7 live unfixed faults** filed in `collab/requests/REQ-*.md` and summarized in `collab/messages/2026-12-25-gemini-breaker-open-faults.md`.
- `scenarios`: **20 / 20** runnable repository scenarios passed 600 steps with 0 faults and bit-exact determinism.

## Dependencies & Licences

Uses only workspace-approved crates (`clap`, `libm`, `ron`, `serde`, `serde_json` — all MIT/Apache-2.0) plus path dependencies on `eng-core`, `eng-env`, `eng-ocean`, `eng-physics`, and `eng-sim`. No external data or copied code.

## Honest Limits

- **No save/load mid-scene bit check yet:** `m3/g3-save-physics` is not yet merged on `main`; once merged, `eval_physics` will save and reload mid-scene and compare bit-exact fingerprints against an uninterrupted run.
- **Timing platform:** CPU timings (`CLOCK_THREAD_CPUTIME_ID`) were measured on a Linux devbox, not an M1 Mac.
- **Uncooked optional models:** `scenarios/benchmark-detailed.scenario.ron` requires `out/detailed_ship` to be cooked first (`tools/cooker`) and is reported as missing model when absent.
