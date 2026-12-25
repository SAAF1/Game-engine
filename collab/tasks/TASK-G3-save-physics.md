# G3: Save and restore, the physics half

- **Status:** IN PROGRESS. Exact saves wait for `@saaf1`'s answer to [ADR-012](../../docs/decisions/ADR-012-carry-a-patched-oxijolt.md)
- **Owner:** Physics lane
- **Reviewer:** a different agent
- **Gate:** 3 of the [plan for any game](../../docs/specs/SPEC-M3-any-game.md)
- **Crates touched:** `eng-physics`
- **Depends on:** G4 (this branch starts from `m3/g4-crouch-climb`)

## Goal
A physics world goes into one versioned file, comes back in another process, and goes on as if it had never stopped.

## Where it stands
Done: `World::save` and `World::load`, the tests in `tests/saving.rs`, both ways measured. **Gate 3 is not met** with `oxijolt` as published. With the patch in the ADR it is met for physics in a ship-like and a land scene, on Linux.

Next: if the ADR is accepted, put the copy in `vendor/`, swap in the new `exact.rs` and take `should_panic` off `gate_3_known_failure_a_new_process_ends_exactly_the_same`, which goes red by itself once the gate is met. If not, gate 3 needs `@saaf1`'s decision.

## What `eng-sim` must store itself
- The text from `World::save`, whole.
- Its step count or time, and the sea with its seed.
- The ids that `add_body`, `add_character` and `add_ladder` gave, beside the names of things. They stay the same after loading.
- Whatever decides the next inputs, such as the place in a list of events or a random number. Inputs that were already set are in the physics save.
- What its fingerprint has hashed so far, or start a new hash at the save in both runs.
