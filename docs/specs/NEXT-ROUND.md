# The next long round of building

- **Status:** Approved by `@saaf1`, 2026-12-30. The list a builder works through when nobody is there to ask. Only plans marked approved may be built.
- **Written for:** a round without the Mac and without `@saaf1`'s eye.

## What belongs in it
Light went well alone, because every picture could be held against an exact answer. Water did not, because only `@saaf1` could say when it was wrong. So this list has work with **a right answer**. Work judged by taste waits, or only its testable half is built.

## The order
Three builders side by side: [how we build](./HOW-WE-BUILD.md). When one is stuck, that builder takes the next approved row.

| | Builder 1: things that break | Builder 2: models | Builder 3: on its own ground |
|---|---|---|---|
| 1 | [Joints](./JOINTS.md), five parts | [Models made of pieces](./MODELS.md), steps 1 to 3: a wall, fastenings and checks, the picture | [Faster big battles](./BATTLE-SPEED.md), step 1: the stopwatch |
| 2 | [Breaking](./BREAKING.md) a to c: one plank, pieces, the torn cut | Models, steps 4 to 6: a cart and a gate, a shed, the mast on land | [Wind](./WIND-AND-CLOTH.md) A3 and A4: the net, in a crate of its own |
| 3 | Breaking d and e: a wall on land, then its weight | [From a finished model](./FROM-A-MODEL.md): the rough cut, then the house | [People](./PEOPLE.md) A1: feet. Its small first pull request, the footprints, needs the pen |
| 4 | Breaking f and g on land: a mast, and holes in the shed | Models, step 7: an open boat, and the check "too weak" with the sum from Breaking e | Wind A1, A2, A5. They need the pen |
| 5 | Breaking g and h on the open boat: holes, and the sea comes in. Battle speed, steps 2 to 4. Then a mast on a ship | From a finished model: the open boat | People A2 and A5: pushes, holding |
| 6 | Wind A7 and A8: sails are cut, torn and burnt, the rig comes down | The mould's step D: a steel tug and a plane's body with the same code. In spare time the big test, our ship. If the mould fails twice on her, park it: no laying her by hand | Wind A6: ropes and ties. Then people A3, A6, A4, A7: limp, carrying, getting up, water |
| 7 | Reading only: may people walk on several cores (battle speed, step 5)? [Coats](./COATS.md) step 3 | [Coats](./COATS.md) steps 1 and 2, on the wall, planks and a steel plate. Earlier if a row waits for Breaking | [Rules](./GAME-RULES.md), then [sound and controls](./SOUND-AND-CONTROLS.md), once their review is passed |

All of it is *approved*, except the spare plans. Written and waiting for a yes from `@saaf1`: [machines](./MACHINES.md) (needs only joints 1 to 3), [explosions](./EXPLOSIONS.md), [fire](./FIRE.md). [A place for a game's rules](./GAME-RULES.md) and [sound and controls](./SOUND-AND-CONTROLS.md) are approved on condition that they survive a hard review; until then they aren't built.

**Why this order** ([review by Gemini](https://github.com/SAAF1/Game-engine/blob/docs/next-round-review/docs/research/next-round/1-problems.md), checked against the code):
- **Only one builder at a time has the pen** for `sim.rs`, `lib.rs` and `save.rs` in `eng-sim`, `eng-physics` and `vendor/oxijolt`. Builder 1 has it unless the lead passes it on. Otherwise two rewrite the same lines, and each round of checks takes most of an hour.
- **A model is ready one row before Breaking needs it.** If it is late or not approved, Breaking a to f go on with a wall, a cart, a tower and a mast built in test code. Breaking never waits for the cooker.
- **What any game can use comes before what only a ship can.** So the house comes before the boat, and the whole ship last. If time runs out, ship content is missing, not engine. An independent agent walked four other games through these plans on 2026-12-30: a siege, a town, a hero on foot and a flying game. What got stuck is mended in the plans.
- This table counts where older plans name another order.

**Not in it:** chips and marks, battle speed step 5 beyond reading, fire, how cloth looks, how natural people look, more work on water or smoke, minds, large worlds.

## Rules for a round alone
1. **Write down first what must come out:** a number, a list, or what must be true in the picture. Somebody other than the builder writes it, and the builder may not change it. A question of taste, such as "looks like a boat?", is first turned into things one can count or answer with yes or no.
2. **An agent that didn't build it judges,** also against real photos where something is seen.
3. **Two honest tries, then park it** with a clip and what went wrong. No third try, no polishing, nothing built on top of it.
4. **Never loosen a check.** What needs `@saaf1`'s yes goes on a list, and work goes on elsewhere.
5. **Each step is its own pull request,** reviewed, merged when green.
6. **Speed is measured before and after on the same cloud machine,** and is called that. One combined Mac test is prepared for later.
7. **It ends with** a short plain summary, pictures and clips.
