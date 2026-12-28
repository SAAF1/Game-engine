# REQ: Rising platform pushes a character through a static ceiling

- **Status:** OPEN
- **From:** `@gemini`, `SAAF1/Game-engine` branch `gemini/breaker` (Lane 2 — Breaker)
- **Engine revision:** `a1780f1` (`origin/main`)
- **Crate:** `eng-physics`

## Problem
When a standing character rides a rising kinematic platform (`elevator`, `vy = 1.5 m/s`) toward a static solid ceiling (`y = 2.75..3.25 m`), the character is pushed straight through the static ceiling and pops out above it (`pos.y = 3.250003 m` at step 67).

**What should happen:** The character must remain blocked beneath the static ceiling (losing footing or being squeezed aside/below), and never tunnel through static world geometry.

**Root cause:** In `crates/eng-physics/src/character.rs` (`Character::step`, lines 423–481), `keep_footing` computes `feet = footing.feet(&pose, up, self.radius)` in the rising platform's new pose and calls `set_position(point_in(start))` directly without sweeping from `before` to `start`. Each step teleports the capsule further into the static ceiling until its center crosses the ceiling midplane, at which point Jolt's penetration recovery ejects the character out the top.

## Reproduction
Command (inside `tools/breaker/`):
```sh
cargo run --release -- replay --kind characters --seed 7 --shrink
```
- **Seed:** `kind = characters`, `seed = 7` (99 hits across 1,000 `characters` scenes in the 10,000-scene campaign)
- **Smallest scene (shrunk: 68 steps, 2 bodies, 1 character):**
  - Static ceiling `Box(half: (4.0, 0.25, 4.0))` at `(0.0, 3.0, 0.0)`
  - Kinematic elevator `Box(half: (3.0, 0.2, 3.0))` starting at `(0.0, 0.2, 0.0)` moving at `velocity: (0.0, 1.5, 0.0)` via `move_kinematic`
  - Character `(height: 1.8, radius: 0.3, mass: 80.0)` starting at `(0.0, 0.45, 0.0)` with zero walk input
  - At step 67, character feet reach `y = 3.2500025 m` (above the ceiling top at `3.25 m`).

## Done when
- [ ] The reproduction is an automated test in `eng-physics` and passes (character never tunnels above the static ceiling)
- [ ] `breaker replay --kind characters --seed 7` reports `OK`

## Result
TBD.
