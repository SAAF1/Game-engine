# REQ: Characters tunnel through solid walls and moving hulls via `limit_shove`

- **Status:** OPEN
- **From:** `@gemini`, `SAAF1/Game-engine` branch `gemini/breaker-hunt` (Lane 2 — Breaker)
- **Engine revision:** `5777f81` (`origin/main`; also reproduces on `origin/m2/train-2`, `origin/m2/hull-in-waves-main`, `origin/m3/steps`)
- **Crate:** `eng-physics` (`crates/eng-physics/src/character.rs`)

## Problem
A character colliding horizontally with a solid static wall or moving kinematic hull phases straight through walls of arbitrary thickness whenever horizontal travel exceeds `limit_shove`'s cap:
- **Walking / sprinting (`walk != 0`) above `6.0 m/s`** (`STRIDE / DT = 0.10 / (1/60) = 6.0 m/s`; `Scenario::load` permits character `speed` up to `100 m/s`): a character sprinting at `6.1 m/s` or `6.5 m/s` straight into a `0.50 m` thick solid static wall walks completely through it.
- **Airborne / carried (`walk == 0`) above `1.2 m/s`** (`PUSH_OUT / DT = 0.02 / (1/60) = 1.2 m/s`): a character jumping off a deck moving at `4.0 m/s` (~7.8 kn) with `walk == (0, 0, 0)` phases straight through a `0.50 m` thick static wall.
- **Standing still (`walk == 0`) struck by a moving hull above `1.2 m/s`**: a stationary character on a dock struck by a `1.0 m` thick kinematic hull moving at `2.0 m/s` (~3.9 kn) phases straight through the hull and emerges behind it.

**What should happen:** Solid `Layer::World` walls and `Layer::Hull` sides must block characters regardless of sprint speed, airborne carried velocity, or hull motion, and `limit_shove` must never move a character into solid geometry that Jolt just resolved them out of.

**Root cause:** In `crates/eng-physics/src/character.rs:598-620`, `Character::limit_shove` computes `shoved = (after - wanted).reject_from(up)` where `wanted = start + velocity * DT`. When a wall stops the character at `after ≈ start`, `after - wanted ≈ -velocity_horiz * DT`. Whenever `|after - wanted| > limit` (`STRIDE = 0.10 m` if `walk != 0`, or `PUSH_OUT = 0.02 m` if `walk == 0`), `limit_shove` mistakes the wall's stopping reaction for an excessive shove and calls `set_position` to pull the capsule `(|velocity_horiz| * DT - limit)` metres **inside the solid wall** every tick until it exits the far side. (`Character::climb` at `climbing.rs:160` calls the same `limit_shove`.)

## Reproduction
Smallest standalone `.scenario.ron` (zero game code; `seed: 1`, 2 static boxes, 1 character):
```ron
(
    seed: 1,
    duration: 3.0,
    objects: [
        (
            name: "floor",
            body: (
                kind: Static, layer: World,
                shape: Box(half: (20.0, 0.5, 20.0)),
                pose: (position: (0.0, -0.5, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 0.0, center_of_mass: None, friction: 0.7, restitution: 0.0, continuous: false,
            ),
            float: None, model: None,
        ),
        (
            name: "wall",
            body: (
                kind: Static, layer: World,
                shape: Box(half: (10.0, 2.0, 0.25)),
                pose: (position: (0.0, 2.0, -3.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 0.0, center_of_mass: None, friction: 0.7, restitution: 0.0, continuous: false,
            ),
            float: None, model: None,
        ),
    ],
    characters: [
        (name: "runner", value: (height: 1.8, radius: 0.3, mass: 80.0, position: (0.0, 0.02, 0.0)), speed: 6.5),
    ],
    events: [
        Walk(at: 0.0, character: "runner", input: (walk: (0.0, 0.0, -6.5))),
    ],
    cameras: [],
    shots: [],
)
```
Run via `Sim::load` for `120` steps (`2.0 s`):
- The `0.50 m` thick wall occupies `z ∈ [-3.25, -2.75]`.
- At `5.9 m/s` and `6.0 m/s`: runner stops cleanly at `z = -2.4500 m`.
- At `6.1 m/s`: runner crosses `z < -3.25` at tick `357` (`z = -3.405 m`).
- At `6.5 m/s`: runner crosses `z < -3.25` at tick `91` (`z = -3.425 m`) and reaches `z = -6.475 m` after `2.0 s`.
- At `7.5 m/s`: runner crosses `z < -3.25` at tick `44` (`z = -3.475 m`).

**Minimal `walk == 0` cases in `eng-physics::World`:**
1. **Airborne jump off moving deck (`4.0 m/s`, `walk = ZERO`):** Static floor + static wall (`half: (10, 3, 0.25)` at `(0, 3, -3)`) + kinematic deck (`half: (4, 0.2, 4)` moving along `-Z` at `4.0 m/s`). Character at `(0, 0.42, 0.5)` jumps on tick `10` with `walk = ZERO`; crosses `z < -3.25` at tick `72` (`pos.z = -3.256 m`).
2. **Standing character (`walk = ZERO`) hit by moving hull (`2.0 m/s`):** Static floor + kinematic hull (`half: (5, 2, 0.5)` starting at `(0, 2, -2)`, moving `+Z` at `2.0 m/s`). Stationary character at `(0, 0.02, 0)` passes behind the hull's back face (`z = 0.233 m`) at tick `81` (`pos.z = 0.197 m`).

## Done when
- [ ] Automated tests in `eng-physics` verify that characters never tunnel through solid walls when sprinting (`>= 6.5 m/s`), jumping off a moving ship (`4.0 m/s`, `walk = ZERO`), or standing in front of a moving hull (`2.0 m/s`, `walk = ZERO`)
- [ ] Existing crate-shove resistance tests (`crates/eng-physics/tests/jostling.rs`) continue to pass

## Result
TBD.
