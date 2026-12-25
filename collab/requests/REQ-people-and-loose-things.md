# REQ: What people and loose things do to each other

- **Status:** OPEN, partly done
- **From:** Physics lane, from the reviews of PR #7
- **Engine revision:** branch `m1/P4-people-and-crates`
- **Crate:** `eng-physics`

## Done in `m1/P4-people-and-crates`
- **Flung crates.** The person's body had no give, so landing on a crate squeezed it out, once at 18 m/s. It now has the person's own mass.
- **Crates stuck in people.** They only touched. The measurement used sharp corners, but Jolt rounds the edges of boxes by 5 cm, which looks like up to 37 mm of overlap.
- **Heavy things** shove people along instead of stopping dead.

## Still open
- **Momentum disappears.** The person's body is put back after every step, so what a crate loses to someone who stands goes nowhere: neither they nor the deck feel it.
- **A wedged person** may still hold a light raft in place. Not measured again.
- **Crates sink in for a moment** when they fall on someone, up to 23 mm.
- **Heavy loads stay inside people.** Cargo of 1 t or more that leans on someone on a slope of 20 to 30 degrees can stay about 8 cm deep. Loads that fall on someone, or pin them against something, overlap them completely for a while. From the review of PR #17.
- **Jumps get lost in very high waves:** 5 of 150 in waves 2.5 times as high as the test sea. None in the test sea.

No Milestone 1 gate needs these.

## Done when
- [ ] The momentum of what hits a person goes into the deck they stand on
- [ ] No jump is lost in waves 2.5 times as high
- [ ] The gate 8 tests still pass

## Result
*(PR link)*
