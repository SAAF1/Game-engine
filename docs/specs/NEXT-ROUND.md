# The next long round of building

- **Status:** Approved by `@saaf1`, 2026-12-30. The list a builder works through when nobody is there to ask. Only plans marked approved may be built.
- **Written for:** a round without the Mac and without `@saaf1`'s eye.

## What belongs in it
Light went well alone, because every picture could be held against an exact answer. Water did not, because only `@saaf1` could say when it was wrong. So this list has work with **a right answer**. Work judged by taste waits, or only its testable half is built.

## The order
Two builders side by side. When one is stuck, that builder takes the next approved row.

| | First builder: things that break | Second builder: what the first one needs next |
|---|---|---|
| 1 | [Joints](./JOINTS.md), five parts. *Approved* | [Models made of pieces](./MODELS.md), steps 1 to 3: a wall, fastenings and checks, the picture. *Approved* |
| 2 | [Breaking](./BREAKING.md) a to c: one plank, pieces, the torn cut. *Approved* | Models, steps 4 to 6: a cart and a gate, a shed, the mast on land |
| 3 | Breaking d and e: a wall on land, then its weight. *Approved* | [Faster big battles](./BATTLE-SPEED.md), step 1. [Wind](./WIND-AND-CLOTH.md) A3 and A4: the net, in a crate of its own. *Both approved* |
| 4 | Battle speed, steps 2 to 4. Then Breaking f: a mast. *Breaking is approved* | Models, step 7: an open boat, and the check "too weak" with the sum from Breaking e. Reading only: may people walk on several cores (battle speed, step 5)? |
| 5 | Breaking g and h, on the open boat: holes, and the sea comes in. *Approved* | [People](./PEOPLE.md) A1: feet. Its small first pull request, the footprints, goes into the simulation: agree it with the first builder. *Approved* |
| 6 | Wind A1, A2, A5. Then People A2 and A5 | Models, step 8: the whole ship in four pull requests, beside the old one |
| 7 | | [From a finished model](./FROM-A-MODEL.md): rough cut, boat, house, our ship. The rough cut and the house may come earlier, as spare work. *Approved* |
| Spare | A small place for a game's rules. Sound and controls in the window. [Drafts by Gemini](https://github.com/SAAF1/Game-engine/blob/docs/next-round-review/docs/research/next-round/3-draft-plans.md), *not checked and not approved* | |

**Why this order** ([review by Gemini](https://github.com/SAAF1/Game-engine/blob/docs/next-round-review/docs/research/next-round/1-problems.md), checked against the code):
- **Only the first builder changes `sim.rs`, `lib.rs` and `save.rs` in `eng-sim`, `eng-physics` and `vendor/oxijolt`.** The second one asks. Otherwise both rewrite the same lines, and each round of checks takes most of an hour.
- **A model is ready one row before Breaking needs it.** If it is late or not approved, Breaking a to f go on with a wall, a cart, a tower and a mast built in test code. Breaking never waits for the cooker.
- This table counts where older plans name another order.

**Not in it:** chips and marks, battle speed step 5 beyond reading, limp people, fire, how cloth looks, how natural people look, more work on water or smoke, minds, large worlds.

## Rules for a round alone
1. **Write down first what must come out:** a number, a list, or what must be true in the picture. Somebody other than the builder writes it, and the builder may not change it. A question of taste, such as "looks like a boat?", is first turned into things one can count or answer with yes or no.
2. **An agent that didn't build it judges,** also against real photos where something is seen.
3. **Two honest tries, then park it** with a clip and what went wrong. No third try, no polishing, nothing built on top of it.
4. **Never loosen a check.** What needs `@saaf1`'s yes goes on a list, and work goes on elsewhere.
5. **Each step is its own pull request,** reviewed, merged when green.
6. **Speed is measured before and after on the same cloud machine,** and is called that. One combined Mac test is prepared for later.
7. **It ends with** a short plain summary, pictures and clips.
