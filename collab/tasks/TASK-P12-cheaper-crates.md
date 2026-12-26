# P12: 100 crates cost less

- **Status:** IN REVIEW
- **Owner:** Physics lane, branch `m3/P12-cheaper-crates`, on top of `m3/unreported-hits`
- **Reviewer:** a different agent
- **Crates touched:** `eng-physics`

Turning off Jolt's merging of contacts stopped crates from rocking, and made 100 of them a third more expensive. About two fifths of a step was our own bookkeeping of contacts, not Jolt. That now looks up each body and each pair once a step instead of once per contact and round. Every result stays the same to the last bit.

What is left to save: `oxijolt` sorts whole contact events, about a tenth of a step. Sorting only their keys would need a change to the code we vendor.
