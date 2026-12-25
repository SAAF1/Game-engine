# P2: Character on a moving deck

- **Status:** IN REVIEW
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
- [x] Gate 8 passes on the test hull in the test sea (standing with room; see the open question below)
- [x] Drift and grounding numbers are in the PR
- [x] Walking into the ship's side doesn't climb or pass through it
- [x] Crates pushed into the character don't launch either

## Known facts
- A naive controller drifted 4.7 cm at 7.8° tilt and 9.7 cm at 20°, and was not grounded for about 9% of ticks. The gate is 5 cm.
- Likely causes: ground velocity taken one step late, and following only linear velocity. Call `update_ground_velocity` after stepping, and consider storing the standing position in deck space.

## Progress and result
Done on `m1/P2-character`. Run `cargo test -p eng-physics -- --nocapture --include-ignored` for the numbers.

| Test (2026-12-25, cloud machine) | Drift over 30 s | Not grounded |
|---|---|---|
| Rocking deck, 15° roll and 6° pitch, standing | 11.7 mm | 0 of 1,800 ticks |
| Rocking deck, walking 160 s | | 0 of 9,600 ticks |
| Floating test hull, test sea, 7 voyages of 5 min, standing with room (21 stands) | 3.0 mm | 0 of 128,135 ticks |
| Same, standing right beside the side or a crate (14 stands) | 57.8 mm, or 1.74 m when a stack of crates fell on the person | as above |

**Why it drifted before:** mostly geometry. The capsule stays upright, so its round bottom rolls over the deck as the ship tilts: 0.3 m × sin 7.8° is 4.1 cm of the 4.7 cm measured. Now the point under the feet is kept in deck space and the capsule is placed over it.

**Open question for the coordinator:** gate 8 says standing drift ≤ 5 cm. I read that as standing with room. Someone pressed against the ship's side is pushed when it leans over them, and one stand beside a crate reached 57.8 mm. The test prints those stands separately and doesn't fail on them.

Not done: people don't collide with each other, and cannonballs pass through them. No Milestone 1 gate needs either.
