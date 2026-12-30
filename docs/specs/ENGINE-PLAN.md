# The engine's next mechanics

- **Status:** Proposed 2026-12-28. Nothing here is built until a critic has gone through it and `@saaf1` has seen the short version.
- **Why:** `@saaf1`: "The [sailing] game is just the first proof of concept of the game engine. And I feel like you're optimizing for the game rather than for the engine." That was right. The [first battle](../../collab/tasks/TASK-first-battle.md) began without a plan, and most of it is captains, reloading and winning. It stays a small test and doesn't grow.
- **Builds on:** [Milestones 4 to 6](OUTLINE-M4-M6.md), [LATER.md](../LATER.md) and the [breaking research](../research/round18/2-breaking.md). It puts the general parts of Milestone 5 in order and adds what was missing below them.

## The test for "engine or game?"
A mechanic belongs in the engine only if **three very different games** want it, in the same words and with the same code:

- **Siege:** on land, on foot. Walls, gates, carts, trees, many people. No water.
- **Flight:** a large creature or a plane. Fast, far, hits things from any side. No walking on decks.
- **Road:** cars and trucks in a town. Wheels, crashes, trailers, glass and steel.

The sailing game is the fourth customer. If only it wants something, it goes into the game.

## What is missing today, from reading the code
| Gap | What it stops |
|---|---|
| **A game has nowhere to put its own rules.** Orders can go in (`Runner::order`) and facts come out (`Frame`), but rules wrapped round it, like the battle's hits and reloading, are neither saved nor restored. | Every game |
| **Things can't appear** while a scene runs. Only balls can. Vanishing works, for the light trial. | Wrecks, loot, building, spawning, breaking |
| **Nothing is joined.** No hinge, wheel, rope or weld, though the physics library we carry has them. | Doors, carts, cars, cranes, ragdolls, masts |
| **Nothing says what it is made of.** Friction and bounce are typed into each body. | Breaking, sound, marks, sparks, footsteps |
| **Hits have several forms.** A ball makes an `Impact`, other bodies a `Contact`, and balls pass through people. | One rule for every blow |
| **Sound, controls and weather exist as crates, but the window uses none of them.** | Anything that can be played |
| **Some engine parts are shaped like a ship.** `Push` is steered by a `Helm` with a stern and steadied by `Sails`, and one collision layer is called `Hull`. | Not blocking, but a sign. Rename or generalise when touched. |

## The whole engine, as systems
Where each one stands, so that this plan isn't mistaken for all of the work. "Works" means in pictures or tests, not in a finished game.

| System | Today | Next |
|---|---|---|
| **Light** | Sun, sky, shadows, haze, lamps, rain, night. | Light that bounces, so rooms and shade look right. [The plan](LIGHT-PLAN.md), with a first trial in a small house on land. |
| **Surfaces** | Wood, metal, cloth and skin, with wear and wetness. | Bricks 3 and 4: each surface knows what it is made of and has an inside. |
| **Solid things** | Fall, float, collide, stack. | Bricks 1 and 2: come and go, hinges, wheels, ropes. |
| **Breaking** | Only a painted hole. | Bricks 3 to 5. |
| **Water, smoke** | Good enough, and parked. | Again with a better model ([LATER.md](../LATER.md)). |
| **Wind, cloth, weather** | Wind is worked out, but moves nothing yet. | Cloth, ropes and sails that move in it (Milestone 4). |
| **Fire** | Flashes only. | Spreads by material, after brick 3. |
| **People** | Walk, climb, crouch, in crowds. All much alike. | Hold, carry, swim, fall limp. Variety. |
| **Minds** | Follow orders. | Decide for themselves, through brick 6's door. |
| **Sound, controls** | Built and tested, not connected to the window. | Connect them. |
| **Menus** | Nothing. | Milestone 3, G7. |
| **Worlds** | One place, loaded at once. | Large land that loads as you move (Milestone 6). |
| **Rules and saving** | Physics can be saved, a whole game can't. | Brick 6. |
| **Speed** | Measured on the real Mac. | 60 FPS with thousands of people. |

## The bricks, in order
**Before designing any of these, read [the next systems](next-systems/README.md):** 500 researched ideas sorted by system, which of them start each brick, and [what must not be split](next-systems/README.md#dont-split-these). For land, plants, sound, models, vehicles, effects and cameras: [the world systems](world-systems/README.md).

`@saaf1` asked why rules came first. They don't have to: nothing in bricks 1 to 5 needs them. Each uses the ones before it. Each is useful alone, so stopping after any of them wastes nothing.

### 1. Things come and go
Any object can be added or removed by an order, with its model, motion and name. Pictures, sound, saves and replays follow.
- **Siege:** a stone put on a catapult. **Flight:** something dropped. **Road:** traffic ahead, gone behind.
- **Not:** streaming of large worlds. That is Milestone 6.
- **Proof:** a thousand crates come and go in a minute. Memory and speed end where they began, and a replay gives the same run.
- **Ideas:** M153 in [using and carrying](next-systems/04-using-and-carrying.md).

### 2. Things made of joined parts
Two kinds of connection, both with a strength:
- **A bond** holds parts inside one body, like nails and mortar. It costs nothing while it holds.
- **A joint** lets two bodies move against each other: hinge, slider, wheel, rope, ball joint. It can have a motor, a spring and limits.
- **Siege:** gate, cart, drawbridge, catapult. **Flight:** a rider's harness, landing gear. **Road:** wheels, doors, a trailer.
- **Not:** cloth, bending beams or a rope of a thousand links.
- **Proof:** a cart rolls down a hill and over a stone, a gate swings and is stopped by a crate, a weight hangs from a rope on a moving thing.
- **Ideas:** [ropes and joints](next-systems/08-ropes-and-joints.md), and for limp people [falling and balance](next-systems/02-falling-and-balance.md). Carts and cars: [vehicles](world-systems/08-vehicles-and-traffic.md).

### 3. What things are made of, and one form for every blow
A text file for each material: weight, friction, hardness, toughness, grain, how it breaks, how it looks inside, how it sounds. Every hit, by a ball, axe, claw, car or falling beam, is the same fact: where, which way, how much energy, how wide, how sharp, between which materials.
- **Not:** a list of weapons, armour classes or damage points.
- **Proof:** the same ball against oak, stone, steel and a sack gives four different answers, with no code that names any of them.
- **Ideas:** M401 to M404 in [breaking](next-systems/09-breaking.md). What a hit leaves and throws up: [marks and effects](world-systems/09-marks-and-effects.md).

### 4. Breaking
A blow weakens the parts and bonds it reaches. What is no longer held by anything comes loose as a thing of its own (brick 1), with the motion it had. Marks and damage stay, are saved and add up. Untouched things cost nothing.
- **Before it starts,** the cooker checks every model: no part inside out, no part hanging in the air, no gap where two should meet ([how](../references/asset-qa-and-weathering.md)). Otherwise a model's fault looks like a fault in breaking.
- **First, by parts:** things break along the parts they were built from. What has no parts, such as a stone block, can be cut beforehand, perhaps with [Physika](../RESOURCES.md#notes-by-gemini-skies-ground-people-checking-models-breaking). **Later, if wanted:** cuts of any depth inside one part.
- **Proof, on land first:** a wall loses the stones that were hit and then what they carried. A tree falls the way it was cut. **Then** a mast, with no new code.
- **Ideas:** [breaking](next-systems/09-breaking.md). Checking models and cutting them up: [preparing models](world-systems/06-preparing-models.md).

### 5. What follows from it
A hole is an opening: people, balls, light and water go through it. Lost weight moves the balance. The thing sails, drives or flies worse because its parts are gone, not because a rule says so.
- **Proof:** walk through the hole in the wall. Then the same hole below the waterline lets the sea in.
- **Ideas:** [holes, water, fire and smoke](next-systems/10-fire-water-and-openings.md).

### 6. A small place for a game's rules
Each step: the engine gives facts, the rules answer with orders, the engine carries them out. Rules have a state of their own that is saved, restored and replayed with the scene. A player, a script, a simple mind and a network all use this one door.
- **Siege:** a gate opens when the lever is down. **Flight:** a creature tires. **Road:** a race counts laps.
- **Not:** a scripting language, a quest system, health, teams or scores.
- **Proof:** the battle's rules move onto it and get shorter. A second set of rules, on land, uses it too. Save in the middle, load, same ending.
- **Ideas:** M201 to M204 in [minds](next-systems/05-minds.md), M162 in [using and carrying](next-systems/04-using-and-carrying.md).

## Beside these, when a playable build needs it
Connect the sound, control and weather crates to the window. They are built and tested, so this is wiring. The rules door (brick 6) uses the same orders as the controls. **Ideas:** [hearing in space](world-systems/05-hearing-in-space.md), [cameras and controls](world-systems/10-cameras-and-controls.md).

## After these, each with a plan of its own
People who take hold of things, carry, use, swim and fall limp (ragdolls are brick 2). Fire and heat that spread by material. Wind that pushes everything, cloth. Larger worlds. What is proposed for each, and what each waits for: [the next systems](next-systems/README.md#proposed-order) and [the world systems](world-systems/README.md#proposed-order).

## Rules for the work
1. **The proof on land comes first**, in one small scene without water. The ship is the second customer. Both use the same code, or the brick isn't done.
2. **A page before code:** the text a person would write, the facts, the orders, what is saved, what it costs, what could go wrong.
3. **Smallest trial first.** If it doesn't convince after one round, stop and show it. No effect gets days.
4. **80 to 90% of the value for 10% of the cost.** Believable beats exact.
5. **Every brick keeps** saving, replay, two players and the frame rate.

## Not sure yet
Proposed answers, untested: 1 in M407 and M354, 2 in M410 and M418, 3 in M412 ([breaking](next-systems/09-breaking.md)), 4 in M406, 5 in M162.

1. **Changing a body's shape while it runs.** How long does the physics take to rebuild a body of 200, 1,000 or 5,000 parts when a few break off? Measure before designing brick 4. If it is slow: group parts, or do it over several steps.
2. **What stands on what.** A wall must fall when its foot is gone, without working out real forces. Is "connected to the ground, and not carrying too much" enough?
3. **The detailed ship's collision shape is slabs, not planks.** Which parts should a model keep apart, and who marks them: the model's maker or a tool?
4. **Exact replays** with things that come, go and break in the same step.
5. **Is a rules door enough,** or does each game also need its own data on each object?
