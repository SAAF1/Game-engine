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

The first review found saves that couldn't be loaded and one case that wasn't exact. All of it is fixed and tested, except the body that a failed `add_character` leaves behind, which is being fixed on `main`.

Left to do: wait for #39 and #40, merge `main`, run all checks again, then open the PR.

## What `eng-sim` must store itself
- The text from `World::save`, whole.
- Its step count or time, and the sea with its seed.
- Nothing for big ground: it hands `World::load` the mesh or height map of a body from the scene file.
- The ids that `add_body`, `add_character` and `add_ladder` gave, beside the names of things. They stay the same after loading.
- Whatever decides the next inputs, such as the place in a list of events or a random number. Inputs that were already set are in the physics save.
- What its fingerprint has hashed so far, or start a new hash at the save in both runs.
