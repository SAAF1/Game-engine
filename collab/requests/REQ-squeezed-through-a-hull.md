# REQ: Someone squeezed from both sides gets out through the hull

- **Status:** OPEN, to be done before crews fight
- **From:** the job "Crew", 2026-12-28, with 3,200 people on four larger ships in a storm. One of them was affected
- **Engine revision:** `142e8a74` on `night/men`
- **Crate:** `eng-physics`, `character.rs`

## Problem
A person stands wedged where two walls are closer together than a person is wide: at the side of a lower floor. In a rolling sea the walls push them to and fro by about 15 cm, and then out through the hull.

## Wanted
Nobody gets through a wall by being squeezed. Being stuck is fine.

## Done when
A test with a narrowing gap between two walls that roll for 60 s passes: the person is still inside at every step.
