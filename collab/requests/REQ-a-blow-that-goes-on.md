# REQ: A blow that goes on through a row is only reported for the first pair

- **Status:** DONE, `m3/blow-through`
- **From:** the review of [#124](https://github.com/SAAF1/Game-engine/pull/124)
- **Crate:** `eng-physics`, `blow` and `meeting` in `src/contacts.rs`

## Problem
Four crates of 20 kg stand in a row with gaps of 0.5 mm. The first is hit at 20 m/s. All of them get their speed in the same step, but only the first pair reports a blow:

| Pair | Speed the second one gains | Reported |
|---|---|---|
| 1 and 2 | 4.8 m/s | 196 N s |
| 2 and 3 | 4.8 m/s | 0 N s |
| 3 and 4 | 4.8 m/s | 0 N s |

The real blows are about 290, 190 and 95 N s. The same with a gap of 5 mm. The blow is worked out from how fast the two came together at the start of the step, and 2 and 3 both stood still then.

Sound and damage listen to this number. Behind the first crate, a hit is silent and harmless.

In piles, 0.7% of kicks over 1 m/s don't even come with a new contact, for the same reason: something is hit through a thing it already touched.

## Direction
What each body gained in the step is known, and so are the pairs that touch. In a row that is enough to work out who pushed whom. In a pile it isn't exact, so a share by contact is good enough. Jolt knows the exact numbers inside its solver but doesn't pass them on, so the last way out is a change to the vendored code.

## Done when
- [x] The row above reports each pair within 15%, also 2 kg behind 200 kg
- [x] Things that rest on each other and are not hit report nothing
- [x] `tests/hits.rs`, `bodies.rs` and `cannon.rs` pass unchanged

## Result
Where a third body is involved, the blows are shared out so that together they give each body the speed it got. Between two bodies alone nothing changes. In 60 random piles of 14 crates, 23 of 6,257 kicks over 1 m/s still come without a new contact; it was 128.

Only straight pushes are shared out, not friction and spin, so in a pile a blow is a fair estimate and not exact.
