# The next long round of building

- **Status:** Approved by `@saaf1`, 2026-12-30. The list a builder works through when nobody is there to ask. Only plans marked approved may be built.
- **Written for:** a round without the Mac and without `@saaf1`'s eye.

## What belongs in it
Light went well alone, because every picture could be held against an exact answer. Water did not, because only `@saaf1` could say when it was wrong. So this list has work with **a right answer**. Work judged by taste waits, or only its testable half is built.

## The order
Three builders side by side: [how we build](./HOW-WE-BUILD.md). When one is stuck, that builder takes the next approved row.

| | Builder 1: things that break | Builder 2: models | Builder 3: on its own ground |
|---|---|---|---|
| 1 | [Joints](./JOINTS.md), five parts: **in `main`** | [Models made of pieces](./MODELS.md), steps 1 to 3: a wall, fastenings and checks, the picture | [Faster big battles](./BATTLE-SPEED.md), step 1: the stopwatch. [Sound](./SOUND-AND-CONTROLS.md) steps 3, 4 and 5a: every clip after this has sound |
| 2 | [Breaking](./BREAKING.md) a to c2: one plank, pieces, the torn cut, and what happens when anything lets go | Models, steps 4 to 6: a cart and a gate, a shed, the mast on land | [Wind](./WIND-AND-CLOTH.md) A3, A4 and A4b: the net, in a crate of its own, and thin things that hang, lie and whip |
| 3 | Breaking d, d2 and e: a wall on land, rough cuts and flying bits, then the wall's weight | [Coats](./COATS.md) steps 1 and 2, on the wall, planks and a steel plate. Then the [rough cut](./FROM-A-MODEL.md) | [People](./PEOPLE.md) A1: feet. Its small first pull request, the footprints, needs the pen |
| 4 | Breaking f and g on land: a mast, and holes in the shed | Models, step 7: an open boat, and the check "too weak" with the sum from Breaking e | [Rules](./GAME-RULES.md) steps 1 to 3, then wind A1, A2, A5. Rules 1 and wind need the pen |
| 5 | Breaking g and h on the open boat: holes, and the sea comes in. Battle speed, steps 2 and 3. Then a mast on a ship | [From a finished model](./FROM-A-MODEL.md): the open boat, then the house | Wind A6: ropes and ties. Then people A2 and A5: pushes, holding |
| 6 | Wind A7 and A8: sails are cut and torn, the rig comes down | [Coats](./COATS.md) step 3: thick coats, from a photo | Rules step 4, then controls and sound in the window |
| 7 | Reading only: may people walk on several cores (battle speed, step 5)? | Spare time: the mould's step D, then the big test, our ship. If the mould fails twice on her, park it: no laying her by hand | People A3, A6, A4, A7: limp, carrying, getting up, water |

**After row 7:** a rope that winds in and out with limited strength, [machines](./MACHINES.md) M2 and M3 only. Builder 1, or whoever is free and has the pen.

**Then [living bodies](./LIVING-BODIES.md),** approved 2027-01-01: first how people find their way, W1 to W5, then the rest. W1, W2 and W2b hardly touch a shared file, so a builder who has run dry may start them any time. The [text for the first half of W1](https://github.com/SAAF1/Game-engine/blob/claude/relaxed-mccarthy-flg182/tools/mac-build/jobs/ways-1.md) is ready.

**Then [explosions](./EXPLOSIONS.md), and [fire](./FIRE.md) after them,** both approved 2027-01-01. Explosions X2 to X4 need the pen, X5 also Breaking d. X4 is done without heat as a trigger; Fire A4 adds that. Fire A4 to A7 come last, after Breaking e. A builder who has run dry may start these sooner:
- Fire A1, then A2: a crate of its own.
- Explosions X1: the sum alone.
- Fire A3 and A4b, if builder 1 says yes, as they touch the files of breaking.

**Spare time, last of all:** battle speed step 4. Drawing holds the picture rate down today, not the simulation, so more cores for one ship's water can wait for the Mac.

All of it is *approved*. **Eight more plans, approved by `@saaf1` on 2027-01-01,** come after everything above, in this order:

| Plan | Pull requests |
|---|---|
| [Wings, keels and rudders](./FOILS-AND-AERO.md) | 6 |
| [Menus](./MENUS-AND-SETTINGS.md) | 5 |
| [Sounds that last](./LASTING-SOUNDS.md) | 5 |
| [Saving while playing](./SAVING-WHILE-PLAYING.md) P1 to P3 | 3 |
| The rest of [machines](./MACHINES.md): M1, M4, M6 | 6 |
| [Living weather](./LIVING-WEATHER.md) | 7 |
| [Hits on people](./HITS-ON-PEOPLE.md) | 9 |
| [A world](./A-WORLD.md), the last one. Only its L0a and L0b come first of all eight, so that each later system says at once what "untouched" means for it | 14 |

**Who takes what,** so that nobody stands in line for the pen (worked out by Gemini; each step still waits for what its plan names):

| Builder | Steps, in order |
|---|---|
| 1, with the pen of `eng-sim` | World L0a, L0b. Foils F3a, F3b. Saving P2. Machines M1 (scenarios), M4. Weather LW2, LW3a, LW3b, LW4a. Hits H4, H2, H3b, H5a, H5b. World L3b to L7 |
| 2, with the pen of `eng-physics` | Saving P1 and machines M1 (physics) before builder 1 needs them. Menus M1 to M5. Hits H3a. World L3a. Foils F4, F5. Machines M6 |
| 3, without a pen | Foils F1, F2. Sounds S1 to S5. Saving P3. Weather LW1, LW2b, LW4b. Hits H0, H1, H6. World L1, L2, L8, L9 |

A builder who has run dry during the rows above takes the steps of builder 3 first. Near the end, L3b to L7 are one line of work: builders 2 and 3 then write the next step in files of their own, and review. Three plans touch the root `Cargo.toml`: the lead puts those lines in, one after the other.

[A place for a game's rules](./GAME-RULES.md) and [sound and controls](./SOUND-AND-CONTROLS.md) passed their hard review and are approved.

**Why this order** (reviewed twice by Gemini, [first](https://github.com/SAAF1/Game-engine/blob/docs/next-round-review/docs/research/next-round/1-problems.md) and [again](https://github.com/SAAF1/Game-engine/blob/docs/build-plan-review/docs/research/build-plan-review/README.md), checked against the plans):
- **Nothing waits for something in its own row.** Rows 6 and 7 did until the second review.
- **Sound, coats and rules came forward,** because every game needs them, and films are how `@saaf1` judges.
- **Only one builder at a time has the pen** for `sim.rs`, `lib.rs` and `save.rs` in `eng-sim`, `eng-physics` and `vendor/oxijolt`. Builder 1 has it unless the lead passes it on. Otherwise two rewrite the same lines, and each round of checks takes most of an hour. The pen is [taken late and given back early](./HOW-WE-BUILD.md).
- **A model is ready one row before Breaking needs it.** If it is late or not approved, Breaking a to f go on with a wall, a cart, a tower and a mast built in test code. Breaking never waits for the cooker.
- **What any game can use comes before what only a ship can.** So the house comes before the boat, and the whole ship last. If time runs out, ship content is missing, not engine. An independent agent walked four other games through these plans on 2026-12-30: a siege, a town, a hero on foot and a flying game. What got stuck is mended in the plans.
- This table counts where older plans name another order.

**Added 2027-01-01:** rough cuts and flying bits, [Breaking d2](./BREAKING.md), by builder 1 right after d. `@saaf1` saw the first film of a chopped plank and asked why no chips fly and why the cut is so smooth.

**Not in it:** marks beyond those rough cuts (soot, scratches, stains), battle speed step 5 beyond reading, how fire looks beyond [its simplest picture](./FIRE.md), how cloth looks, how natural people look, more work on water or smoke, minds beyond the [few rules](./LIVING-BODIES.md) of living bodies, worlds larger than [about 4 km](./A-WORLD.md), a sea that changes while one plays, saving faster with loose water aboard.

## Rules for a round alone
0. **Things we make are test pieces** (`@saaf1`, 2026-12-30). A wall, a cart, a shed or a boat is made only if it is quick and proves that the engine works. It stays plain, lives with the tests or in `scenarios/`, and is never dressed up or stocked for games to use. If making the piece takes longer than the part it tests, take a simpler piece.
1. **Write down first what must come out:** a number, a list, or what must be true in the picture. Somebody other than the builder writes it, and the builder may not change it. A question of taste, such as "looks like a boat?", is first turned into things one can count or answer with yes or no.
2. **An agent that didn't build it judges,** also against real photos where something is seen.
3. **Two honest tries, then park it** with a clip and what went wrong. No third try, no polishing, nothing built on top of it.
4. **Never loosen a check.** What needs `@saaf1`'s yes goes on a list, and work goes on elsewhere.
5. **Each step is its own pull request,** reviewed, merged when green.
6. **Speed is measured before and after on the same cloud machine,** and is called that. One combined Mac test is prepared for later.
7. **It ends with** a short plain summary, pictures and clips.
8. **Two lists in [LATER.md](../LATER.md) hold for every step:** [the rules that keep later games possible](../LATER.md#rules-that-keep-likely-later-games-possible) and [the weak spots nothing new may rely on](../LATER.md#known-weak-spots-build-nothing-new-on-these). Reviewers check both. Nothing on them gets built unless a plan says so.
