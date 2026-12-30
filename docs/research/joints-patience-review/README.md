# Review of pull request 173, head fedcead4

**Verdict: merge after fixes.** The rope is mended, but the new rule breaks sound joints that held before (1). The table that says a sound bracket holds is not true either (2).

## 1. New fault: one change to a light arm breaks the sound foot of the heavy thing it sits on
`crates/eng-physics/src/joints.rs:602-606` (the break), `:73-75` (the reason given), `docs/specs/JOINTS.md` "Patience doesn't pass through something heavy".

The rule compares only masses. A light arm far out can still make up all of the bend at the foot of a heavy post. While the arm settles, that foot reads the arm's load up to 1.8 times too high. Before, it had patience. Now it breaks.

Hull 50 t on the ground, mast fixed on it, a yard of 10 kg planks on one side of the mast. After 10 s plank 1 is changed **once**. The mast's foot bears so many times its steady load:

| Mast | Planks | Foot reads up to | 1.2 times | 1.5 times | 2 times | Old rule, all |
|---|---|---|---|---|---|---|
| 1,000 kg | 2 | 1.10 | holds | holds | holds | hold |
| 1,000 kg | 3 | 1.43 | **breaks** | holds | holds | hold |
| 1,000 kg | 4 | 1.56 | **breaks** | **breaks** | holds | hold |
| 1,000 kg | 6 | 1.65 | **breaks** | **breaks** | holds | hold |
| 3,000 kg | 2 | 1.76 | **breaks** | **breaks** | holds | hold |
| 3,000 kg | 3 | 1.43 | **breaks** | holds | holds | hold |
| 3,000 kg | 4 | 1.56 | **breaks** | **breaks** | holds | hold |
| 3,000 kg | 6 | 1.65 | **breaks** | **breaks** | holds | hold |

- It breaks 0 to 5 steps after the change, so nothing has to be made again and again.
- A post on a static wall, 10, 10.1 and 30 times the arm's mass, plank 1 changed every 8, 20, 45, 60, 89 or 90 steps: arms of 4 and 6 break the foot at 1.1, 1.2 and 1.5 times, every time. Arms of 1 and 2 don't. A heavier post doesn't help.
- Taking the arm's joint off and joining it again does it as well: arms of 4 and 6 read up to 1.49, and 1.1 and 1.2 times break.
- A 600 kg plate on two bolts that bear only a pull, arm of 6: reads 1.27, 1.2 times breaks. 400 kg, arm of 4: reads 1.12, only 1.1 times breaks.
- With the old rule none of these broke.

This is the author's own sound row of 6 at 1.2 times, with a heavy post between it and the wall. The spec says that such a row holds. The comment "joints on its other side read no more than a twentieth too much" is true for the beam that was measured, not for these. Breaking makes new bodies for hit things, so it would meet this at once.

**A way out, not tried:** decide for each joint and not for each body. A joint past the heavy body goes without patience only if what settles is small against *its own strength*: weight small against `pull`, and weight times farthest distance small against `bend`. The 10 kg lid is 98 N against a rope of about 1,170 N or more. Whatever is chosen, the mast above should become a test at 1.2 times.

## 2. The "sound second bracket" does break, just after the test stops
`crates/eng-sim/tests/joints.rs:471` (new test), `remade` stops at step 1,200. `docs/specs/JOINTS.md`, "Left for Breaking". Also the pull request's table.

The same test run for 5,900 steps. First break, in steps:

| Remade every | 20 | 30 | 45 | 60 | 89 | 100 |
|---|---|---|---|---|---|---|
| 1.2 times | 610 | 854 | **1,225** | **1,596** | **2,321** | 2,589 |
| 1.5 times | 1,678 | 2,450 | 3,616 | 4,782 | none | none |

- At 45 it breaks 25 steps after the test ends. It goes after 26 to 30 remakes, however far apart, so this isn't the known limit "remade very often".
- The old rule gives the same numbers, so this pull request didn't cause it. I didn't look for the reason.
- But the test's name, "breaks no sound one", and "every 20 can lose a sound neighbour" say more than is so. Write it down as it is: after about 26 remakes at any pace. The test should say that it covers 20 s.

## 3. The tests guard neither the 10 nor the adding up
`crates/eng-physics/src/joints.rs:75`, `:603-606`. All 10 tests of `eng-sim/tests/joints.rs` still pass when
- `HEAVY` is 0.5, 1, 5, 100, 400 or 1,000 instead of 10,
- several light things joined in one step are no longer added up (`*all = mass`),
- the wait for `open.is_empty()` is left out.

Taking out `held` does fail the bracket test. Needed: one test just below and just above the limit, and one with several things joined in the same step. `JointState::settling` tells directly, in a test of `eng-physics`.

## 4. A weak rope still never breaks if the hull itself is changed every second
Same swinging weight, and once a second the hull gets a new body instead of the lid a new joint. 0.45 times breaks at step 1,142; 0.65, 0.8 and 0.9 never in 20 s. The old rule does the same. "What stays" names only the swinging weight and things below ten times. In Breaking a hull that is hit gets new bodies, so this is the likelier case. Add it there.

## 5. Small
`Kg` derives `PartialEq` but orders by `total_cmp`, so the two differ for NaN and -0. Neither can be a mass here.

## What is fine
- **Lids.** One of exactly a tenth, 2 of 50 kg, 2 of 100 kg, 6 of 90 kg on a 1,000 kg beam, hanging from a rope or sticking out from a wall, joined anew all at once every 8 to 89 steps or in turn every 1 to 45: the beam's joint reads 1.00, and 1.1 times holds.
- **Static and kinematic bodies** are told by their kind, never by mass, and count as "hangs on something else".
- **Exactness.** All sets are ordered by id, and what the rule reads is in the save (masses, joints, `fresh`). 400 random groups of 6 to 15 things of 1 to 10,000 kg, some on static or kinematic ones, 1 to 3 joints made anew: a copy saved between joining and stepping gave the same save after the step, all 800 times. Joining in the opposite order settled the same joints. On paper two sums right at the limit could differ by order, but ids are saved, so a replay can't.
- **The rule does what it says.** 153 of those groups had one joint made anew: each joint that lost patience is explained by one body that is heavy enough and has nothing else holding the light side. Fresh joints always settle, and nothing settles that didn't before.
- **Old saves.** The format is unchanged and old counts load as they are. They go on differently only where something is joined later on something heavy. "The same scenes end the same" is plausible; I didn't run `cargo xtask same`.
- **Cost,** 1,500 joints on one body, one joined anew every step, middle of 60: 12.1 ms against 14.1 with the old rule; 12.4 against 13.7 where the body is too light for the rule; 22.8 against 24.6 with 2,962 joints. A quiet step is 10 to 20 ms there. (Other work ran on the computer, so take these as roughly equal or better.)
- **The rope test** fails with the old rule: 0.45 breaks at 1,142. Now 89, 155, 162 and 167 steps, as claimed. The bracket test passes with the old rule too, which is right for a guard.
- No existing test, limit or gate was loosened.

## What I ran
In my checkout with a switch for `HEAVY` ("old rule" is `HEAVY` = infinity, which spreads to everything as before) and for leaving out single conditions: all of `eng-sim/tests/joints.rs`, and trials of my own. They are in `trials/`: `eng-sim-zz_review.rs`, `eng-physics-zz_review.rs`, `knobs.patch`, and the output (`-10` new rule, `-inf` old). Not run: `cargo xtask check`, `cargo xtask same`, all other tests.

The trial programs `zz_review-*` are still in the shared target folder, because I was to clean up only in my own.
