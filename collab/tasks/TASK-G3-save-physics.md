# G3: Save and restore, the physics half

- **Status:** IN REVIEW, branch `m3/g3-save-physics`
- **Owner:** Physics lane
- **Reviewer:** a different agent
- **Gate:** 3 of the [plan for any game](../../docs/specs/SPEC-M3-any-game.md)
- **Crates touched:** `eng-physics`
- **Depends on:** G4 (PR #40) and the patched `oxijolt` (PR #39)

## Goal
A physics world goes into one versioned file, comes back in another process, and goes on as if it had never stopped.

## Where it stands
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

## What `eng-sim` must store itself
- The text from `World::save`, whole.
- Its step count or time, and the sea with its seed.
- Nothing for big ground: it hands `World::load` the mesh or height map of a body from the scene file.
- The ids that `add_body`, `add_character` and `add_ladder` gave, beside the names of things. They stay the same after loading.
- Whatever decides the next inputs, such as the place in a list of events or a random number. Inputs that were already set are in the physics save.
- For each person `facings` (`way`, `wanted`, `on`). The body ids in it keep their meaning after loading. The steps they took belong in the physics save (`m3/steps`).
- `lost_objects` and `lost_people` of #91.
- For each player `ahead`, `leapt` and the last command, and what `Mapper` and `CommandQueue` of `eng-input` remember (G2).
- What its fingerprint has hashed so far, or start a new hash at the save in both runs.
