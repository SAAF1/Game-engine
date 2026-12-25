# REQ: People stop loose things as if bolted to the deck

- **Status:** OPEN
- **From:** Physics lane, from the second review of PR #7
- **Engine revision:** branch `m1/P2-character`
- **Crate:** `eng-physics`

## Problem
A person's solid body can't be moved by what hits it. That keeps people on their feet, which gate 8 asks for, but it isn't how weight works:

- **Momentum disappears.** A crate that hits someone stops, whatever it weighs, and neither the person nor the deck feels it.
- **A wedged person anchors a raft.** Someone stuck between loose things holds a light raft in place.
- **Crates sink in for a moment.** The reviewer saw up to 37 mm of overlap; the 84 stands in `tests/floating.rs` reach 21 mm.

No Milestone 1 gate needs this. It matters once heavy cargo breaks loose, or people should be knocked over.

## Reproduction
Throw a 2 t crate at someone on a light floating raft in `crates/eng-physics/tests/character.rs`, and compare the momentum before and after.

## Done when
- [ ] The momentum of what hits a person goes into the deck they stand on
- [ ] A heavy enough hit moves the person
- [ ] The gate 8 tests still pass

## Result
*(PR link)*
