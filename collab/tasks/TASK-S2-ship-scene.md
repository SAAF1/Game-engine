# S2: Ships, crates and cannon

- **Status:** CLAIMED
- **Owner:** Sim lane, same thread as S1
- **Gates:** 4, 6, 7
- **Owns:** `crates/eng-sim/`, `scenarios/`
- **Depends on:** S1, P1, O1

## Goal
The Milestone 1 scene running as pure simulation, passing its physics gates.

## Build
- The test hull and target hull from the [fixed definitions](../../docs/specs/M1-INTERFACES.md#fixed-definitions).
- Scenarios for calm sea, test sea, cannon volley and the full scene.
- Firing as defined in the interfaces: the ball inherits the ship's velocity at the muzzle, and the ship gets the recoil.
- One gate test per physics gate, with short versions in `check` and full ones in `--soak`.

## Done when
- [x] Gates 4, 6 and 7 pass on the floating hulls
- [x] The test hull returns to within 1° of level from a 20° heel in calm sea
- [x] A 10-minute run stays stable
- [x] Time per simulation step is reported

## Known facts
- Crates on a floating hull never sleep, because buoyancy keeps the hull awake. That is expected; the gate checks that they stay still.
- The test hull needs its ballast. With the centre of mass 5 m below the deck it recovered from a 20° heel to level. At 3 m below it settled at 24°, and at deck height it capsized.

## Progress and result
Built on the P1, O1 and P2 branches; the PR waits for those to merge. `cargo xtask sim` plays every gate scene and fails if a limit in [`gates.rs`](../../crates/eng-sim/src/gates.rs) is broken. `cargo xtask check` runs most of them for half a minute to two simulated minutes. CI runs both.

Results of `--soak`, 10 simulated minutes per scene, on a cloud machine:

| Scene | Result | Limit |
|---|---|---|
| Calm: mean distance from the waterline | 0.3 mm | 15 cm |
| Calm: fastest crate across the deck | 0.3 mm/s | 5 mm/s |
| 20 degree heel in calm sea | Below 0.001 degrees at the end | 1 degree |
| Test sea: largest heel, height off calm | 11.6 degrees (target hull 12.4), 1.9 m | 45 degrees, 4 m |
| Test sea: crates, worst of four starting places | None lost in these four. p99 5.0 mm moving, 1.0 mm settled, largest 9.6 mm | 10 mm, 5 mm |
| Volley, both ships in the test sea | 100 of 100 on the plank, worst error 41 mm | 10 cm |
| Time per step, optimised build | 0.12 to 0.44 ms mean, 12 ms longest, seven scenes at once on 4 cores | Reported only |

**Choices**
- **Our own numbers in the gates**, where the spec has none: both hulls must heel at least 3 degrees where the sea should move them, someone must walk at least 30 m, and the heel scene must have started at about 20 degrees. Otherwise a gate could pass while nothing happened.
- **Plank allowance:** a hit may lie 5 cm before or behind the plank's surface, and 2 cm past its edges. It was 2 cm all round, but with less drag (0.1 to 0.2) contact points lay up to 6 mm beyond that and one good shot failed. The ship's side is 12.5 cm further out, so it still doesn't count. The 10 cm limit on the error is unchanged.
- **Crates overboard:** every run prints them. In the gate 6 scenes none may be lost. In the gate 8 scenes one may go over the rail, but none through the deck or side. One does in `people_knocked_1`, after 9.5 s.
- **Bounded:** the spec has no number, so 45 degrees and 4 m are ours.
- **Four places for the crates:** where the stacks stand decides how they topple. Before Physics' fix, one place passed by luck while 11 of 16 failed.
- **Hull drag:** `drag_vertical` is 0.4 and damps heave and roll together, each at 12 to 13% of critical. From general knowledge, real hulls have about 5 to 10% in roll and 20 to 40% in heave. At 0.8 the hull rolls least of all (8.4 degrees), which would flatter the gates. At 0.2 it rolls 14.8 degrees.
- **Roll period:** 9.8 s, from the inertia Jolt works out for the hollow hull. A rule of thumb gives about 8 s.
- **`FireAt`** is a new event: a gunner who aims at a point on another ship. A fixed direction would miss as the ships roll.

**Known gaps**
- Crates in calm sea creep along the deck by about 0.4 mm/s, 22 cm in 10 minutes. It is within the gate, and unexplained.
- Things that fall overboard sink for ever, because only hulls have float data.
- **Gate 8** passes with P2's character: in seven scenes of 10 simulated minutes nobody drifts measurably, against 5 cm, or leaves the deck. In `people.scenario.ron` one person walks and stops around the deck, one stands against the side and one between the crate stacks. Every stand counts, except the first 5 s of the run and the first half second after a walk, whose slide is reported separately as `stopping_slide_m`. Crates get at most 2.2 cm into people.
- **People and crates:** in `people_leaned_on_1` to `4` a crate must rest against someone for 30 s or more, and in `people_knocked_1` and `2` one must hit them, or the scene fails. Every run prints how many stands were touched. Each has one person, because several shield each other. Three of the places come from the review of P2. Its fourth, (4, 0.3) from 39 s, is left out: in our runs nothing touches that person.
- `known_failure` in `gates.rs` is for a gate that can't pass yet: `cargo xtask sim` still plays it and prints KNOWN FAILURE, but succeeds. Nothing uses it now.
- Jolt sometimes prints "No jobs available, stalling" to standard output, ahead of our JSON, when several scenes run at once.

**Trial on the brig** from A2 (PR #11, 364,126 kg), the full scene for 2 minutes. Not a gate, and not in the repo as a scene yet.
- Rests 1.4 mm from the calculated waterline. Back to 0.2 degrees after a 20 degree heel. 6 of 6 shots from a gun port on the plank, worst error 24 mm in the test sea.
- Rolls to 32 degrees in the test sea, which is a lot of sea for a 30 m ship. The stacks topple in 2 to 4 s and one or two crates go over the 1.0 m rail, not through it.
- **Crates don't come to rest on its deck, even in calm water.** A single crate keeps moving at 50 to 90 mm/s for a minute, and stacks topple after 27 to 93 s in some places. The deck's slabs differ by up to 22 mm under one crate. On the flat test hull this doesn't happen. The cause isn't known.
- **Since then** A2 has corrected the ship (PR #16). Use 344,700 kg from now on; the numbers above are for the old one. Until Physics' fixes are in, about a third of the crates on her deck won't rest, a known failure at the joints between her deck shapes.
- **To do once A2 is merged:** add this scene in `m1.sea.ron` as a stress case. The final scene may use a gentler sea, decided at Integration.
