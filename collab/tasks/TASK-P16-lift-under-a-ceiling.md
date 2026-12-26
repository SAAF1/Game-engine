# P16: A lift doesn't push people through a ceiling

- **Status:** IN REVIEW
- **Owner:** Physics lane, branch `m3/lift-under-ceiling`, on top of `m3/doors-push`
- **Reviewer:** a different agent
- **Crates touched:** `eng-physics`. `CharacterState` has a new field, `squeezed`

People were put on their spot on a lift without a look at what is above it. Now they stay below what doesn't give way. The rule when nothing gives is in the README of `eng-physics`, and `tests/squeezed.rs` holds it.
