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
- [x] Gate 8 passes on the test hull in the test sea
- [x] Drift and grounding numbers are in the PR
- [x] Walking into the ship's side doesn't climb or pass through it
- [x] Crates pushed into the character don't launch either

## Known facts
- A naive controller drifted 4.7 cm at 7.8° tilt and 9.7 cm at 20°, and was not grounded for about 9% of ticks. The gate is 5 cm.
- Likely causes: ground velocity taken one step late, and following only linear velocity. Call `update_ground_velocity` after stepping, and consider storing the standing position in deck space.

## Progress and result
Done on `m1/P2-character`. Run `cargo test -p eng-physics -- --nocapture --include-ignored` for the numbers (2026-12-25, cloud machine).

| Test | Worst drift over 30 s | Not grounded |
|---|---|---|
| Rocking deck at 15° and at 22° of roll, in the open | 0.0 mm | 0% |
| Same, right beside the side, 4 places | 0.0 mm | 0% |
| Rocking deck, walking 160 s at 15° and at 22° | | 0% |
| Floating hull, test sea (tilt up to 9.2°), 8 × 5 min, 40 stands wherever the walk ended | 0.0 mm | 0 of 146,480 ticks |
| Beside the falling stacks, test sea, 84 stands of 35 s: 7 × 2 positions, 6 starting times | 0.0 mm. A crate touched the person in 42 of them | |
| Floating hull, waves 2.5 times as high (tilt up to 37°), 4 × 5 min, 20 stands | 0.2 mm | 0 of 73,240 ticks |

Every stand must stay within 5 cm. The voyages mostly end up away from the crates, so the 84 stands beside the stacks are what tests crates that fall on people and lean on them.

Jumps: 160 on rocking decks land up to 0.34 m from where they began, 40 at sea up to 0.24 m, and every one happens.

- **Why it drifted before:** the capsule stayed upright. As the ship tilted it rolled on its round bottom, and her side leaned over and squeezed it. Now it tilts with her, and the point under the feet is kept in deck space.
- **Why 9° of tilt and not 20°:** O1's own test treats the hull as a solid box. Jolt works the inertia out from the hollow hull: 1.51e8 kg m² in roll instead of 8.1e7.
- **Crates** now hit a solid body. Before, one dropped on a head sank 0.61 m in and then threw the person.

- **Someone who stands still ignores loose things** in their own movement. Their solid body stops those. Before, they gave way a few millimetres every step, which added up to 296 mm.

Known limits: a loose thing of any weight stops dead at a person ([REQ-people-and-loose-things](../requests/REQ-people-and-loose-things.md)); people don't collide with each other; cannonballs pass through them. People creep instead of sliding above 50°: [REQ-people-on-steep-slopes](../requests/REQ-people-on-steep-slopes.md).
