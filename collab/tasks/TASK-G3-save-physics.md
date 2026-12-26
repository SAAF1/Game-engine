# G3: Save and restore

- **Status:** physics half merged (#86), `eng-sim` half IN REVIEW, branch `m3/g3-save-sim`
- **Owner:** Physics lane
- **Reviewer:** a different agent
- **Gate:** 3 of the [plan for any game](../../docs/specs/SPEC-M3-any-game.md)
- **Crates touched:** `eng-physics`, `eng-sim`
- **Depends on:** G4 (PR #40) and the patched `oxijolt` (PR #39)

## Goal
A whole game state goes into one versioned file, comes back in another process, and goes on as if it had never stopped.

## The `eng-sim` half
`Sim::save` and `Sim::resume` in `crates/eng-sim/src/save.rs`, explained in the [README](../../crates/eng-sim/README.md). Gate 3 passes on land with two players, their keys and a queue, and on `m1.scenario.ron` with a ship, crates and a broadside. Leaving out any part of the state makes a test fail. Linux only.

Not in it: a game's own things (what somebody carries), sounds, and the running fingerprint. Both runs of the gate start a new fingerprint at the save, and also compare the whole state at the end.

## The physics half
**Gate 3 passes for physics.** 60 s without a break and 30 s + save + new process + 30 s end with exactly the same numbers, in a ship-like scene and on land. Worlds with height maps go on exactly too. Linux only.

Static meshes and height maps stay out of the save. `World::load` asks for them and compares a checksum.

### The first review (of 549f9e0), fixed in 0bb2b91
1. Done. Saves with something at Jolt's top speed couldn't be loaded.
2. Done. `exact` was true after slow bending, but the world went on differently. Changed `vendor/oxijolt` and its patch.
3. Done. Loading took 3.2 s after many volleys, now 80 ms.
4. Done. `set_pose` just before saving is exact now.
5. Done, with #73 merged in. A refused person is counted in the places that a save stores, too.
6. Done. Silly numbers and compounds nested over 8 deep are refused.
7. Done. A save names its operating system too.

### The second review (of 7485136), all six fixed
1. A ladder or deck removed just before a save is still remembered as gone, so people fall the same way after loading.
2. A ray that meets two bodies at the same distance names the same one after loading.
3. Places and gravity in Jolt's part have to agree with the rest of the file.
4. Something over 10,000 km away can't be saved. Saving says which body it is.
5. A static body with an infinite mass can be saved.
6. `export_state` is `unsafe`, because it isn't meant for worlds with vehicles.

### Next
For the next speed test: 10 and 100 crates with merged contacts on and off, in `m2/bench-physics`.
