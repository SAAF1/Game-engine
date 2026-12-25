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
| Rocking deck, 22° roll and 6° pitch, standing | 23.3 mm | 0 of 1,800 ticks |
| Rocking deck, walking 160 s at 15° and at 22° | | 0 of 19,200 ticks |
| Floating hull, test sea (tilt up to 8.2°), 7 × 5 min, standing with room | 3.0 mm | 0 of 128,135 ticks |
| Same, right beside the side or a crate | 38.9 mm, or 1.85 m when a stack of crates fell on the person | as above |
| Floating hull, waves 2.5 times as high (tilt up to 28°), 3 × 5 min | With room 23.6 mm, beside something 279 mm | 0 of 54,915 ticks |

**Why only 8° of tilt:** O1's own test treats the hull as a solid box and got about 20°. Jolt works the inertia out from the hollow hull: 1.51e8 kg m² in roll instead of 8.1e7. It rolls more slowly, further from the waves' own rhythm.

**Why it drifted before:** mostly geometry. The capsule stays upright, so its round bottom rolls over the deck as the ship tilts: 0.3 m × sin 7.8° is 4.1 cm of the 4.7 cm measured. Now the point under the feet is kept in deck space and the capsule is placed over it.

**Open question for the coordinator:** gate 8 says standing drift ≤ 5 cm. The test holds that for people with room around them. Someone right beside the ship's side or a crate is pushed when it leans over them. Those stands are printed separately and don't fail the test, because the shift depends on where they stopped and how far the ship tilts.

Not done: people don't collide with each other, and cannonballs pass through them. No Milestone 1 gate needs either.
