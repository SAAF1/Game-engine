# REQ: People creep down very steep slopes instead of sliding

- **Status:** OPEN
- **From:** Physics lane, from the review of PR #7
- **Engine revision:** branch `m1/P2-character`
- **Crate:** `eng-physics`

## Problem
Nobody can stand on a slope above 50°, which is right, but they should slide down it quickly. They creep instead. Without friction, two seconds on a 65° slope should end near 18 m/s.

| Slope | Speed after 2 s | Way travelled |
|---|---|---|
| 45° | Stands still | 0 m |
| 55° | 0.33 m/s | 0.8 m |
| 65° | 0.75 m/s | 1.6 m |

The likely cause: `Character::step` only keeps the vertical part of the speed that is left after a bump, and keeps that part slow while something is in the way.

It matters once a ship can capsize with people on deck. No Milestone 1 gate needs it.

## Reproduction
In a test in `crates/eng-physics`: tilt `floor()` by 65° about z, put a character on it, step for 2 s and read `World::character`.

## Done when
- [ ] The reproduction is an automated test and passes

## Result
*(PR link)*
