# P17: What a scenario may contain is decided in one place

- **Status:** IN REVIEW
- **Owner:** Physics lane, branch `m3/one-place-decides`. Agreed with the Sim lane, which owns `eng-sim`
- **Reviewer:** the Sim lane
- **Crates touched:** `eng-sim`, `eng-env`, `eng-physics` (one constant)

`Scenario::load` tries every object, person and ball in an empty physics world. What that refuses is a mistake with a line number, so `Sim::load` no longer refuses later, and a launch no longer stops a run midway.

Left to `Sim::load`: what comes from a model, and static maps and meshes, which can be big and are built only once.
