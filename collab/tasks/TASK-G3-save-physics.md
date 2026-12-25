# G3: Save and restore, the physics half

- **Status:** IN PROGRESS, branch `m3/g3-save-physics`
- **Owner:** Physics lane
- **Reviewer:** a different agent
- **Gate:** 3 of the [plan for any game](../../docs/specs/SPEC-M3-any-game.md)
- **Crates touched:** `eng-physics`
- **Depends on:** G4 (PR #40) and the patched `oxijolt` (PR #39). This branch holds both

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
5. **Open.** A failed `add_character` leaves something behind. #73 mends it on `main`, where the order is the other way round. When merging it into `Character::new`: keep this branch's order, remove the solid body if `create` fails, and both if anything after that fails. The test `a_refused_person_leaves_nothing_behind` in `world.rs` tells whether it worked.
6. Done. Silly numbers and compounds nested over 8 deep are refused.
7. Done. A save names its operating system too.

### Next
1. `m1/fix-falling` and #41 are in through #40. After #39, #40 and #73: merge `main`, do 5, run all checks.
2. Second review, then the PR.
3. For the next speed test: 10 and 100 crates with merged contacts on and off, in `m2/bench-physics`.

## What `eng-sim` must store itself
- The text from `World::save`, whole.
- Its step count or time, and the sea with its seed.
- Nothing for big ground: it hands `World::load` the mesh or height map of a body from the scene file.
- The ids that `add_body`, `add_character` and `add_ladder` gave, beside the names of things. They stay the same after loading.
- Whatever decides the next inputs, such as the place in a list of events or a random number. Inputs that were already set are in the physics save.
- What its fingerprint has hashed so far, or start a new hash at the save in both runs.
