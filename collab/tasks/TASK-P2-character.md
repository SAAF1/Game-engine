# P2: Character on a moving deck

- **Status:** OPEN
- **Owner:** Physics lane, same thread as P1
- **Gates:** 8
- **Owns:** `crates/eng-physics/`
- **Depends on:** P1. Final test needs O1 and S1

## Goal
A person who stands and walks believably on a pitching ship. **This is the riskiest job in the milestone.**

## Build
- A controller on Jolt's `CharacterVirtual`: moves with the deck, including its rotation, sticks to it on the way down, walks, climbs small steps and is stopped by walls.
- A rocking kinematic deck test first, then the floating test hull.
- A drift report: distance from the starting point on the deck, and share of ticks grounded.

## Done when
- [ ] Gate 8 passes on the test hull in the test sea
- [ ] Drift and grounding numbers are in the PR
- [ ] Walking into the ship's side doesn't climb or pass through it
- [ ] Crates pushed into the character don't launch either

## Known facts
- A naive controller drifted 4.7 cm at 7.8° tilt and 9.7 cm at 20°, and was not grounded for about 9% of ticks. The gate is 5 cm.
- Likely causes: ground velocity taken one step late, and following only linear velocity. Call `update_ground_velocity` after stepping, and consider storing the standing position in deck space.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
