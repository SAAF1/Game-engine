# TASK: Builder 1, things that break

- **Status:** OPEN
- **Owner:** one builder thread
- **Reviewer:** a fresh agent for each part. Everything here is physics or saving, so always the full review
- **Files that are yours:** `crates/eng-sim`, `crates/eng-physics`, `vendor/oxijolt`. You hold the pen for `sim.rs`, `lib.rs` and `save.rs` in `eng-sim`
- **Ask the lead before touching:** `crates/eng-bevy/src/surface` and the loader of models (builder 2), `crates/eng-bevy/src/character` (builder 3)
- **Depends on:** joints, which are in `main`

## Goal
Things break where they are hit and fall under their own weight, for any game and not only at sea. The plan: [Breaking](../../docs/specs/BREAKING.md).

## In this order
- [x] **0. A small fault in joints first** (#173)**:** tried twice, left as [a known limit](../../docs/specs/JOINTS.md#left-for-breaking). Both rules broke sound joints. Tests for those cases are kept
- [x] **a. Materials and blows** (#174)**.** One plank alone, outside the engine, first. The depths to hit are in the plan, from trials of 1834
- [x] **b. Pieces and what holds them.** `eng-physics` keeps the shape of each part, and a contact says which part was hit. The list of pieces is agreed with builder 2 before you start: they write the types and an example file, and that is merged alone
  - [x] A cut out of 20,000 pieces costs clearly less than before (`cost_pieces`, moving: 2.4 to 3.0 ms instead of 3.5 to 4.5 on a slow machine), with the same ends
- [x] **c. Snapping and marks.** An order, `Strike`. Balls from `Launch` don't break anything yet: that is part d. The five faults of the review are mended, each with a test
- [ ] **c2. Letting go:** [rule 10](../../docs/specs/BREAKING.md#10-when-something-lets-go), one way for everything that can break. Not a fix for the rope and the shelf in the first film: `@saaf1` doesn't want examples patched one by one. Joints and sticks now, thin things when builder 3 has A4b. What is drawn goes into `eng-bevy`: agree the files with the lead first
  - Done, on `build/breaking-c2`: the sums, the order `Cut`, what is stored, the ends that stay, bends and swings, their picture, tests for the helper's ten sentences, the real form of a stick across, and the eight things: all within 13% when they were measured, with tests that aren't in the repo yet
  - Left: the test of the eight things is still to be committed (its files are with the helper), and the review
- [ ] **d. The wall on land** (#208)**.** If the wall from builder 2 is late, build one in test code. Never wait for it
  - Done, on `build/breaking-d`: wide strikers, balls through walls, cars and crates through their contacts, the cart, `Frame::pieces` for whoever draws, the scene `scenarios/wall.scenario.ron`. [What that showed and what misses](../../docs/specs/BREAKING.md#the-rules)
  - The review found three faults where heavy things strike as bodies. One rule in `sim/hits.rs` mends them, and `tests/strikers.rs` adds up the whole sum after every step
  - Left: GitHub's checks and the second review of #208. All balls together have no upper limit yet, see the README of `eng-sim`
- [ ] **d2. Rough cuts and flying bits,** right after d: its row in [the plan](../../docs/specs/BREAKING.md#the-order-and-when-each-is-done)
  - Done: what comes loose gets all the push that the striker lost, never more than the energy the blow has left (`snapped_energy.rs`)
  - Done: stone that cracks through (rule 4, `cracking.rs`). Blows add up as (energy / need)^1.8
  - **Open:** `harder_is_never_less` in `wall_laws.rs` fails: 1.2 m/s left of a ball at 30 m/s, 0 at 60. Both are stuck in rubble, and the test calls only 0.01 m/s stuck. Loosening it needs `@saaf1`'s yes; the lead has the question
  - Done, on `build/breaking-d2`: the push that vanished in the wall, stone that cracks, rough faces per material, and how bits are drawn (`eng-bevy/src/bits.rs`, three tests)
  - Next: hook the bits in, once `lib.rs` is free. A list in `Frame` like `remains`, filled in `strike_unit` from `blows/bits.rs`, and a system that spawns a `Burst` for each and drops the oldest. Until then lint complains about unused code. Then merge part d in, and pictures
  - Open: `harder_is_never_less` fails below the speed that gets through (the ball alone, 0 to 2 m/s). `@saaf1` decides
- [ ] **e. Falling by weight.** Film the simple way for `@saaf1`: the wall, the tower, the beam. This was promised
- [ ] **f. The mast,** on land first
- [ ] **g. Holes one can use,** in the shed, then in the boat
- [ ] **Battle speed, steps 2 and 3:** [plan](../../docs/specs/BATTLE-SPEED.md). Before the mast goes on a ship
- [ ] **h. The sea comes in,** on the open boat
- [ ] The mast on one ship
- [ ] [Wind](../../docs/specs/WIND-AND-CLOTH.md) A7 and A8, once builder 3 has A3 to A6
- [ ] Reading only: may people walk on several cores (battle speed, step 5)?
- [ ] The rope that winds in and out: [machines](../../docs/specs/MACHINES.md) M2 and M3, nothing else of that plan

A clip after each part from d on.

## The pen
Between two of your parts the lead lends it to builder 3 for one small pull request at a time: footprints (people A1), rules step 1, wind A1, A2 and A5, sound where it needs it. Say when a part is in, and don't start the next change of those three files until the lead says the pen is back. Work beside it meanwhile: tests, shapes, the cut.

## Known facts
- **A changed `vendor/oxijolt` needs `@saaf1`'s yes.** Four things in it are approved and built, no more. Look for a way without it.
- **1,000 sleeping joints, 0.2 ms:** this test has little room and may fail on a noisy computer. Run that job again and tell the lead. The limit stays.
- A test about [a crate far away](../../crates/eng-sim/tests/coming.rs) and a resting crowd must stay as it is.
- Physics runs on one core. No body spins faster than 47 radians a second.
- Measured before: torn cut of a plank 0.16 ms, of a mast 0.48; the sweep 1.3 ms at 2,000 pieces.
- `cargo xtask same --before <commit>` shows whether old scenes still end the same. 30 seconds a scene is enough for each part, the whole length once before the last.
- Two folders with the same `CARGO_TARGET_DIR` can use each other's `oxijolt` without saying so. Give each its own, or touch the sources first.

## For all three builders
- Read first: [how we build](../../docs/specs/HOW-WE-BUILD.md), [the order and the rules for a round alone](../../docs/specs/NEXT-ROUND.md), then only the plan of the row you are on, to the end, and the README of each crate you touch.
- **Read two short lists in LATER.md:** [what must stay possible](../../docs/LATER.md#rules-that-keep-likely-later-games-possible) and [what nothing new may rely on](../../docs/LATER.md#known-weak-spots-build-nothing-new-on-these). `cargo xtask check` prints which of them your files touch.
- Branches from `main`, named `build/breaking-<part>`. One pull request a part. At most two open, the second standing on the first.
- **Test here before you push, and push once.** Every push throws away a round that is running. All fixes after a review go in one push. The first check says what your change will run; `Check everything` on its own line in the pull request's text runs it all.
- Tell the lead in one message when a pull request is ready, with its number, what it does, its measured cost, and its clip or picture. The lead sends a reviewer and merges. Go on at once with the next part.
- **The expected answers come first,** from an agent that isn't you. You may not change them. If you think one is wrong, say why and let the lead decide.
- Two honest tries, then park it with a clip and what went wrong, and take the next row.
- What we make to test with is a plain test piece: quick, small, never dressed up. No stock of assets.
- Never loosen a test, a limit or a check, and never change one of these to pass. What needs `@saaf1`'s yes goes to the lead as one plain question, and you go on with something else.
- Helpers work and clean up only in folders of their own.
- Below, tick each part with its pull request number, and push at least every hour. If your thread is lost, the next one starts from this file.
