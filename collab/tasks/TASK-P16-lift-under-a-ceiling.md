# P16: A lift doesn't push people through a ceiling

- **Status:** UNFINISHED, don't merge #133. Paused on 2026-12-26 for the owner's review
- **Owner:** Physics lane, branch `m3/lift-under-ceiling`, on top of `m3/doors-push`
- **Reviewer:** a different agent
- **Crates touched:** `eng-physics`. `CharacterState` has a new field, `squeezed`

People were put on their spot on a lift without a look at what is above it. Now they stay below what doesn't give way. The rule when nothing gives is in the README of `eng-physics`, and `tests/squeezed.rs` holds it.

**State:** the plain lift works. The review found four faults: squeezed people walk through the lift's own walls, fall through it when they take hold of a ladder beside it, are thrown off a crate, and rise only 5 cm a step after `set_pose` moves a deck up.

**Next step:** don't let feet pass through a whole body. Keep them on the floor and stoop as far as they can, and only then ignore the floor contact itself. `EASE` only for people who were squeezed. Add the four cases as tests.
