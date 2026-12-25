# P3: Crates on the joints of a deck

- **Status:** IN REVIEW
- **Owner:** Physics lane
- **Gates:** None. Gates 6 to 8 must stay as good as before
- **Owns:** `crates/eng-physics/`
- **Depends on:** P2

## Goal
Crates come to rest on decks made of many slightly tilted flat parts, as on real ships.

## Progress and result
Two causes. One is fixed.

1. **Fixed: slow decks fell asleep.** Jolt let a deck slower than 3 cm/s sleep, and then every crate on it. Each time, they stood still for one step while the rest moved on. That is a kick for whatever lies there. This affects decks moved with `move_kinematic`, as in the Assets lane's test. A floating ship is kept awake by the water.
2. **Not fixed: Jolt merges the contacts of neighbouring parts.** 19 of 1,440 crates never rest on rough decks. The cure is one line in `oxijolt`, and every test passes with it, but it needs a patched copy: [REQ-crates-on-rough-joints](../requests/REQ-crates-on-rough-joints.md).

| Test | Before | Now |
|---|---|---|
| Crates over joints with angles up to 0.005 rad | Up to 30 of 30 restless while the deck moves slowly | 0 of 900, at most 1.5 mm/s |
| Touching stacks of five, same decks | Up to 30 of 30 restless | 0 of 900, at most 0.5 mm/s |
| Crates over rough joints, up to 0.02 rad | Not measured | **FAILS:** 19 of 1,440 |

Not checked: Victory, which is private. The Assets lane should measure her again. Their 6% may be lower with the current solver settings.
