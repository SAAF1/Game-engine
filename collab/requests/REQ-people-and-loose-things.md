# REQ: People stop loose things as if bolted to the deck

- **Status:** OPEN
- **From:** Physics lane, from the second review of PR #7
- **Engine revision:** branch `m1/P2-character`
- **Crate:** `eng-physics`

## Problem
A person's solid body can't be moved by what hits it. That keeps people on their feet, which gate 8 asks for, but it isn't how weight works:

- **Momentum disappears.** A crate that hits someone stops, whatever it weighs, and neither the person nor the deck feels it.
- **A wedged person anchors a raft.** Someone stuck between loose things holds a light raft in place.
- **Crates sink in.** Up to 37 mm for a moment. In 9 of 120 cases where someone walks into crates and stops, one stays more than 10 mm deep, 29 mm at worst. Moving people clear of loose things once, before they are planted, may fix that.
- **Crates get flung.** The person's body can't be moved, so someone jostling among crates can fling one. In 160 minutes of deliberate jostling, 20 steps jumped from under 2 m/s to over 2.5 m/s, once to about 21 m/s. It never happened with nobody near.
- **Jumps get lost in very high waves:** 5 of 150 in waves 2.5 times as high as the test sea. None in the test sea.

The numbers come from the last review of PR #7.

No Milestone 1 gate needs this. It matters once heavy cargo breaks loose, or people should be knocked over.

## Reproduction
Throw a 2 t crate at someone on a light floating raft in `crates/eng-physics/tests/character.rs`, and compare the momentum before and after.

## Done when
- [ ] The momentum of what hits a person goes into the deck they stand on
- [ ] A heavy enough hit moves the person
- [ ] The gate 8 tests still pass

## Result
*(PR link)*
