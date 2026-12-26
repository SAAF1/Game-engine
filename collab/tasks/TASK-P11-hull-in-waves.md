# P11: Waves push a hull the way real ones do

- **Status:** IN REVIEW
- **Owner:** Physics lane, branch `m2/hull-in-waves-main`. The cause was found and the forces written by the Ocean lane on `m2/hull-in-waves`
- **Reviewer:** a different agent, and the Sim lane for the scenes
- **Gate:** 4 and 6 to 8, with their limits as they were, in a rougher sea, and the old scenes beside them with the old forces
- **Crates touched:** `eng-ocean`, `eng-physics` (tests), `eng-sim` (one test), `sandboxes/naval`

Waves only pushed ships up. The brig rolled to 32 degrees in the test sea. Now they also push along the slope of their pressure, and less the deeper she reaches: 12 degrees.

The part for a wind's sea waits on `m2/hull-in-waves-l7` for L7.
