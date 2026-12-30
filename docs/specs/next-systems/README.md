# The next systems: 500 ideas and how they hang together

- **Status:** Proposed, 2026-12-29. Nothing here is built, tested or promised. An idea may be turned down or fail its trial, but not be forgotten.
- **Why:** `@saaf1`: "It shouldn't just be lost out of ignorance." And: "Claude has to be able to tell me, oh no, don't break these 3 things apart because they actually run on the same system."
- **From:** [Gemini's research](../../research/next-systems-500/README.md), M001 to M500. We read every entry, checked the claims that matter most against the code, and gave our own view. A second 500, for land, plants, sound, models, vehicles, effects and cameras: [the world systems](../world-systems/README.md). The order of work stays in the [engine plan](../ENGINE-PLAN.md) and the [milestone outlines](../OUTLINE-M4-M6.md).

## How to use this
1. **Before you write a plan or spec for one of these systems,** read this page and that system's page. Then open the full text of the ideas you mean to use.
2. **When `@saaf1` wants to split or reorder work,** check [Don't split these](#dont-split-these) first and say so if it cuts through one.
3. **When an idea is built, tested or turned down,** change its view to `Built` or `Dropped` and say why in its note. Never delete a row. `cargo xtask check` fails if one of the 500 is missing or listed twice, or if a spec for Milestone 4 or later doesn't link here.

| Page | What it covers |
|---|---|
| [1. Walking and feet](./01-walking-and-feet.md) | Feet that stay put, climbing, swimming, blending movements |
| [2. Falling and balance](./02-falling-and-balance.md) | Going limp, stumbling, injury, getting up |
| [3. People and faces](./03-people-and-faces.md) | Skeleton, builds, faces, eyes, speech, ways of moving |
| [4. Using and carrying](./04-using-and-carrying.md) | Levers, doors, carrying, hands, working on one thing together |
| [5. Minds](./05-minds.md) | Choosing, finding a way, seeing and hearing, teams |
| [6. Wind](./06-wind.md) | One wind that pushes everything, sails, wings, arrows |
| [7. Cloth](./07-cloth.md) | Banners, sails, clothes, tearing |
| [8. Ropes and joints](./08-ropes-and-joints.md) | Hinges, wheels, bonds, ropes, pulleys |
| [9. Breaking](./09-breaking.md) | Blows, cuts, what still stands, rubble |
| [10. Holes, water, fire, smoke](./10-fire-water-and-openings.md) | What follows from a hole, flooding, fire, smoke |

The pages number like Gemini's domains, so "domain 2" in a note is page 2.

**What the views mean**

| View | Meaning |
|---|---|
| First | Part of the smallest version that proves the system |
| Next | Clearly belongs in the real system after that |
| Test | May win or lose. Only a trial tells. Often one of several rivals for one job |
| Later | Good, but not needed for what we plan now |
| Same | Says mostly the same as another idea, which the note names. Build it once, there |
| Doubt | We wouldn't build it, and the note says why |
| Built, Dropped | Done, or turned down |

## What runs on the same thing
Fifteen parts that several systems share. Each gets **one** owner and one form. The table column "Shares" uses these words. The first idea in the third column is where to start reading.

| Word | The shared part | Start with | Used by pages |
|---|---|---|---|
| **saving** | One way to save, restore and replay everything, with names that are never reused and a fixed order within a step | M153, M351, M406 | All |
| **joints** | Hinges, sliders, ropes' limits and bonds, all saved the same way | M351, M352, M353 | 2, 4 to 10 |
| **changing shape** | A body that loses or gains parts while each part keeps its name | M401, M354, M407 | 2, 4 to 10 |
| **materials** | One text file for each material: weight, grip, strength, burning, sound | M404, M318, M454 | 1 to 4, 6 to 10 |
| **one blow** | The same plain fact for every hit, on people, walls, cloth and ropes | M403, M402, M055 | 2, 6, 7, 8, 9, 10 |
| **openings** | The simulation's walls and its list of holes: where, which way, how big, how high | M452, M451 | 1, 2, 4, 5, 6, 7, 9, 10 |
| **rooms** | What each system works out from walls and openings for itself. Water, indoor fire and smoke, draughts and room sound may share one later | M452, M455 | 5, 6, 9, 10 |
| **wind** | One place that answers "what is the wind here?", with shelter and blasts | M253 | 3, 6 to 10 |
| **pose** | One skeleton, one stride counter, one fixed order in which movements are laid over each other | M101, M001, M003, M106 | 1 to 7 |
| **strength** | One set of numbers for hurt, tired and strong, read by movement, hands and minds | M055, M072 | 1 to 6, 8, 10 |
| **use** | Things say in a file how they can be used, and who has them now | M151, M163 | 1, 2, 4 to 8 |
| **minds** | One door through which a player, a rule or an AI gives a choice | M201, M203, M204, M152 | 1 to 6, 8, 10 |
| **cloth-rope solver** | How cloth and rope pull on bodies and slide over them. The solver inside each may differ | M306, M360, M319 | 2, 4, 6 to 9 |
| **events** | One sorted list of what happened in a step | M203, M451, M403 | All |
| **less far away** | Doing less for what is far or unseen. In the simulation measured from players, never from the camera | M105, M206 | All |

## Don't split these
Each line is one piece of work, or at least one design settled on paper before any part starts. Split it, and the second half throws away the first.

| Together | Ideas | Why |
|---|---|---|
| **Saving joints, and everything made of joints** (doors, carts, ropes, limp people) | M351, M352, M356, M051 | Today loading refuses any world with a joint. One missing piece stops every save, and limp people use the same format |
| **One agreement on saving for all systems** | M351, M007, M107, M214, M305, M408, M456 | People, minds, cloth, damage and fire each add their own part to one save. Settle once how a part is added, named and numbered, before the second system saves anything |
| **Names, coming and going, breaking** | M153, M202, M401, M406, M408 | If a part's name changes when its neighbour breaks off, damage jumps to the wrong plank and replays drift apart |
| **What holds what, and what falls** | M353, M407, M410, M354 | Bonds and breaking change the same body. Two teams would build the same list twice |
| **One blow for walls and for people** | M403, M402, M055, M062 | Otherwise a ball needs one rule for oak and another for a leg. Blasts belong here too: M098, M287, M447 |
| **Breaking, holes and what goes through them** | M451, M452, M208, M432 | The hit makes the hole and writes it down once. People, light, water and sound only read it |
| **Feet, stride and footsteps** | M001, M002, M004, M023 | A second stride counter makes feet slide again. That is what went wrong in pull request 100 |
| **The skeleton and the first shared body** | M101, M103, M109, M110 | Every model, garment and movement is made for them. Change them later and all are made again |
| **The order of movements** for walking, falling, carrying and looking | M003, M106, M022, M010, M175, M126 | They all move the same joints. Order: base movement, style, action, hands and feet, eyes |
| **Leaning and balance** | M016, M083, M137, M176, M008, M056 | Four ideas make people lean. With four owners they lean four times |
| **Injury, tiredness and strength** | M055, M072, M128, M150, M174, M190 | Gemini describes several sets of these numbers. Arms, faces and minds must read the same one |
| **Using things, orders and minds** | M151, M152, M154, M158, M201, M203, M204 | What is offered, asked, happening and shown is one agreement. A player and an AI use the same |
| **Booking a place, and teams** | M163, M166, M181, M240 | Leave room for it in the first design. Added to a one-person design later, it is a rewrite |
| **Wind and cloth, at their border** | M253, M258, M307, M306 | Either the wind or the cloth works out the push, never both, and it reaches a mast only through the fastenings |
| **Where cloth and rope touch bodies** | M306, M360, M319, M369 | One way to pull, one set of shapes to slide over. The solvers (M301, M359) may be separate, so ropes needn't wait for cloth |
| **Water in rooms and its weight** | M453, M455, M475, M460 | Otherwise water is counted twice, or weighs nothing |
| **What things feel on something that moves** | M056, M002, M157, M205, M302, M466, M473 | People, cloth and fire on a braking cart need the same sums. Most exist in `eng-core` (`Pose` and `Motion`); add the felt force there once |
| **Fire weakens, breaking decides** | M464, M468, M438, M384 | One strength number. If fire had its own idea of "broken", a beam could be both |
| **How wet, burnt and scarred surfaces are drawn** | M481, M459, M326, M409 | One agreed layout, or three pictures of the same plank contradict each other. Rain, fire and breaking themselves can be built apart |

"Together" is about the design. The building can still go in steps, as long as the shared form is settled first.

## Safe to split
- **Consequences, flooding, fire and smoke** are four pieces of work, in that order. Fire and flooding don't need each other.
- **Climbing, swimming and vaulting,** each after feet. Getting out of the water goes with swimming.
- **Speech,** once there are voices. **Big crowds,** once measuring says what costs time.
- **An AI model as a mind.** Simple rules come first, and it plugs into the same door.
- **Finer wings** and folding wings, with a flying game. **Traffic,** with a driving game.
- **Small jobs that need nothing else:** softer eye movements (M133), eyes that meet at a point (M134, after M113), people who don't walk through each other (M063), clothes models (M310, M342), better light through cloth (M322), resting people that cost less (M012).

## Proposed order
**1. The [engine plan's](../ENGINE-PLAN.md#the-bricks-in-order) bricks stay the spine.** This adds which ideas start each one:

| Brick | Ideas to start from | Page |
|---|---|---|
| 1. Things come and go | M153 (M202 is the same) | 4 |
| 2. Joined parts | M351, M352, M356, M353, M354, M357, M364 | 8 |
| 3. Materials and one blow | M404, M403, M402, M401 | 9 |
| 4. Breaking | M406, M408, M410, M413 | 9 |
| 5. What follows | M451, M452, then M208, M432 and M453 with M455 | 10, 5, 9 |
| 6. The rules door | M201, M203, M204, M162 | 5, 4 |

**2. Can run beside them,** because it touches other code:
- Feet and the order of movements (page 1), with the skeleton and shared body (page 3).
- Wind that pushes plain bodies (page 6: M251 to M254). It needs no joints, so it can come earlier than the engine plan says.
- The sums inside cloth (page 7: M301, M304, M318, M323), on a pole that stands still.

Most of this is new code. But people, wind and brick 1 all change `eng-sim/src/sim.rs` and `lib.rs`, so agree who changes those files when.

**3. Waits for a brick:**

| System | Waits for |
|---|---|
| Using and carrying | Brick 1. Real doors: brick 2 |
| Going limp | Bricks 1 and 2, the blow of brick 3, and the pose from page 1 |
| Cloth and working ropes | Brick 2 and the wind |
| Minds that do something | Brick 6 and things that can be used |
| Fire | Brick 3. Fire that brings a house down: brick 4 |
| Flooding | Brick 5 |
| Smoke indoors | Fire and brick 5 |

**Where this differs from Gemini:** its waves put people, wind and cloth before breaking, and count 7 to 11 weeks in all. We see no basis for that total. We would keep breaking early, because holes, wounds, fire and falling masts all read its facts.

## Needs `@saaf1`'s yes
- **Changing the physics library:** M071, M340, M422, M460, and optional parts of M172 and M401. Each has a way round it that changes nothing. Try that first ([ADR-012](../../decisions/ADR-012-carry-a-patched-oxijolt.md)).
- **How fast wood burns.** Real beams take an hour.
- **A large library of recorded movements** (M028). Without one we use a few recordings and bend them to fit.

## How sure this is
- **No times or savings here were measured by us.** Gemini's are sums on paper. "Proven" there means known from other games.
- **Claims about our code** were checked only where a note says "checked", by reading it. Nothing was run.
- **Our views are opinions too.** `@saaf1` finds Gemini too hopeful and Claude too gloomy. So we [asked Gemini to argue back](../../../collab/messages/2026-12-29-claude-asks-gemini-about-the-500.md). [Its answer](../../../collab/messages/2026-12-29-gemini-answers-claude-about-the-500.md) and [what we made of it](../../../collab/messages/2026-12-29-claude-replies-to-gemini-about-the-500.md) are worked into these pages.
- **To settle rivals marked `Test`,** start from the ten cheap trials in part E of Gemini's answer. Each names a scene, a measurement and the result that makes Gemini give up its favourite. The limits are its proposals.

## Not among the 500
Gemini also kept [89 ideas in reserve and listed 100 it rejected](../../research/next-systems-500/GRAVEYARD.md), with reasons. Look there before proposing something "new". Rival ideas side by side: [competing groups](../../research/next-systems-500/ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md).
