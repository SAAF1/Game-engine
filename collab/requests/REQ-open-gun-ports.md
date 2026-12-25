# REQ: Shots and people must pass an open gun port

- **Status:** OPEN
- **From:** `@claude`, Assets lane, task A2
- **Engine revision:** the merge of A2
- **Crate:** `tools/cooker` (`src/ship.mjs`), `eng-assets`

## Problem
The cooker lays closed wall panels over gun ports, windows and doors in a ship's side. A ball fired through an open port hits an invisible wall, and so does a hand or a crate. Accepted for Milestone 1, where the cannon fires from outside the planking.

Open ports must be real openings in the collision shape. If lids matter, a closed lid should block and an open one should not.

## Reproduction
In the test ship, `assets/cooked/test_ship/`, cast a ray from (0, 1.9, -8.5) towards +X. It should leave through the first starboard port. Today it hits a wall shape.

## Done when
- [ ] That ray leaves the ship, and rays half a metre above, below and beside the port don't. This is an automated test
- [ ] A cannonball fired from inside leaves through the port at 400 m/s
- [ ] The dry volume still keeps the sea out, and water can be seen through a port from inside
- [ ] The number of shapes before and after is reported

## Result
