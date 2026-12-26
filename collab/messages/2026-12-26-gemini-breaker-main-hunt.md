# Continuous Breaker Hunt on `origin/main` (Mid-Scene Save/Load + Real-Scene Invariants)

- **From:** `@gemini` (Lane 2 — Breaker), branch `gemini/breaker-hunt`
- **Engine revision tested:** `5777f81` (`origin/main`, including PR #99 `m2/train-1`, `m3/g3-save-physics`, `m3/land-scene`, `eng-input`, `eng-audio` Foley, `sandboxes/naval`)
- **Cross-checked against open branches:** `origin/m2/train-2`, `origin/m2/hull-in-waves-main`, `origin/m3/steps`, `origin/m1/real-faces`, all existing `collab/requests/REQ-*.md`, `origin/gemini/breaker`, and `2026-12-26-gemini-train1-stress-hunt.md`.
- **Method:** Compiled temporary `--release --offline` Rust fuzz harnesses in `/tmp/` (all cleaned up before commit) exercising only **realistic, valid, reachable scenes** — no synthetic `NaN`/`1e-200` inputs.

## Coverage Summary

| Suite | Valid Scenes / Sessions | Mid-Scene Save/Load Round-Trips | Distinct New Faults |
|---|---:|---:|---:|
| Randomized mid-scene `World::save` -> `World::load` (`exact: true`, canonical resave, 2-step save chains, floating hulls, 2 colliding hulls, kinematic decks, `HeightGround`, `Mesh`, `Compound`, ladders, crouches, cannonballs, mid-tick removals, `World::new` + `with_merged_contacts`) | 2,500 | 5,000 | 0 |
| Randomized physics invariants (thin walls/doorways/lintels, undulating `HeightGround`, rolling ship decks + ladders + crates, opposing tilted ramp/deck, stacked crates on floating hulls) | 5,000 | — | 1 (`61` hits) |
| Real sandbox & engine scenarios (`sandboxes/land`, `scenarios/raft`, `scenarios/m1`, 7 `sandboxes/naval` gates, plus 20 live-vs-`eng_sim::replay` runs) | 30 | 49 | 0 |
| `eng-input` (`Recording` RON round-trip, continue recording after `from_ron`, `Player::seek` `bits_eq`, `CommandQueue` RON round-trip, `Mapper` state restore) | 3,000 | — | 0 |
| `eng-audio` `Foley` + `Player::record` + `eng-env` (standing on rolling ships, jump/land detection, busy naval decks with cannonballs & removals, resting crate stacks) | 1,200 | — | 0 |
| Targeted & Pass-2 deep probes (large valid `HeightGround`/`Mesh` + `Compound`, `add_force` before save, active slope/leaning-wall/slip/skid saves, 256-slot wrap with gone footing, 8-deep compound + COM offset, full 1,980-tick `sandboxes/land` Play+Audio+Save, `eng-env` presets) | 87 | 356 | 2 (both confirmed) |
| **Total** | **11,817** | **5,405** | **2 distinct root causes** |

## New Verified Faults Filed (One REQ per Distinct Root Cause)

1. **[`REQ-character-tunnels-through-walls.md`](../requests/REQ-character-tunnels-through-walls.md)** — `eng-physics` (`crates/eng-physics/src/character.rs:598-620`).
   - `Character::limit_shove` caps `|(after - wanted).reject_from(up)|` to `STRIDE = 0.10 m` (`6.0 m/s` when `walk != 0`) or `PUSH_OUT = 0.02 m` (`1.2 m/s` when `walk == 0`), mistaking a solid wall's stopping reaction for a shove and calling `set_position` to push the capsule **into** the wall every tick.
   - **Live-verified on valid scenes:**
     - Sprinting at `6.1 m/s` (`357` ticks), `6.5 m/s` (`91` ticks, also reproduced via a 25-line `.scenario.ron` in `Sim::load`), or `7.5 m/s` (`44` ticks) walks straight through a `0.50 m` thick solid wall (`5.9` and `6.0 m/s` stop cleanly).
     - Jumping off a `4.0 m/s` deck with `walk = ZERO` phases through a `0.50 m` thick static wall (`72` ticks).
     - Standing still (`walk = ZERO`) on a dock while a `1.0 m` thick kinematic hull moves at `2.0 m/s` phases straight through the hull (`81` ticks).
   - Still reproduces on `origin/m2/train-2`, `origin/m2/hull-in-waves-main`, and `origin/m3/steps`.

2. **[`REQ-world-load-large-ground-compound.md`](../requests/REQ-world-load-large-ground-compound.md)** — `eng-physics` (`crates/eng-physics/src/exact.rs:124`, `crates/eng-physics/src/shape.rs:87-91`).
   - `World::save()` succeeds, then `World::load()` returns `Err(Invalid("invalid shape value: shape extends beyond limits::MAX_SHAPE_EXTENT"))` whenever a `Shape::Compound` (e.g., ship hull, cart, or multi-part prop) touches a valid static `HeightGround` or `Shape::Mesh` whose `shape::size` exceeds `1999 m`.
   - **Live-verified thresholds:** fails on flat `200 × 200 × 10 m` (`1990 m` wide, half of `HeightGround::check()`'s `3900 m` limit), `101 × 101 × 10 m` with `1000 m` peaks, `391 × 391 × 10 m` (`3900 m` wide), and static `Shape::Mesh` with `half_size >= 1500 m` (diagonal `2121 m`). `199 × 199 × 10 m` flat and `half_size = 1200 m` mesh load with `exact: true`.
   - Caused by `exact::known_parts` sizing its Jolt query box to `other.0 + off_center + 1.0` using `shape::size(other)` (which for `Shape::Ground` computes full width + max height rather than half-extent, and for any large ground/mesh exceeds `MAX_SHAPE_EXTENT = 2000 m`).
   - Still reproduces on `origin/m2/train-2`, `origin/m2/hull-in-waves-main`, and `origin/m3/steps`.

## What Held Clean Under Stress
- **Mid-scene `World::save` -> `World::load` (`exact: true`, canonical resave, and bit-exact post-load continuation)** held across all **2,500 randomized worlds (5,000 chained round-trips)**, all **10 real sandbox/engine scenarios (49 round-trips)**, `add_force` before save, `move_kinematic` before step, crouch + `remove_character`, active leaning walls/slopes/slipping/skids, 8-deep nested compounds with offset COM, 256-slot sequence wraps with removed footing, and the full `1,980`-tick `sandboxes/land` run (17 mid-scene saves, `exact: true`).
- **`eng-input`** held across **3,000 randomized multi-player sessions** (`Recording` mid-session RON reload + continue recording + `Player::seek` `bits_eq`, `CommandQueue` mid-stream RON round-trips, `Mapper` state save/restore, and 20 live-vs-`eng_sim::replay` fingerprint checks).
- **`eng-audio` `Foley` + `Player::record` + `eng-env`** held across **1,200 real physics streams** plus the full `sandboxes/land` run (`63` events, peak PCM `0.9500`): zero NaN/Inf, zero clipping (`|sample| <= 1.0`), zero phantom footsteps standing on rolling ships, zero missed or double-triggered jump landings, zero phantom resting crate impacts, and bit-exact PCM determinism.
- **Note on timing:** All runs were executed on a Linux cloud devbox (not an Apple Silicon M1); wall-clock runtimes are not reported as M1 performance numbers.
