# Making things: from a wish to a finished thing

- **Status:** Draft, being talked through with `@saaf1`. Nothing is built.
- **Rests on:** [Models made of pieces](./MODELS.md), [From a finished model](./FROM-A-MODEL.md). How many ways to build there are is being tested separately.

## Four jobs, kept apart

| Job | Who | Knows |
|---|---|---|
| **Physics** | The engine | Weight, strength, ropes, water. Never what a thing is |
| **Know-how** | An AI agent, by research | How such things are really built. Kept as text, in the library |
| **Workshop** | Fixed tools | Turns a recipe into pieces, checks them, takes pictures |
| **Look** | Image AI and our surfaces | How it looks when it is worn and old |

Out of scope: an app with menus, "one photo in, working machine out", polished art in bulk.

## The library: from general to one
Each level writes down **only what differs** from the one above.

> ship → wooden sailing warship → ship of the line → British three-decker of the 1760s → HMS Victory

A Spanish ship of the line is another branch at the fourth level and gets the first three for nothing.

**Three kinds of text**

| Text | Holds |
|---|---|
| **Fact sheet** | Each fact with number, source, how sure, and **which level it belongs to** |
| **Blueprint** (a class) | Parts, order, rules, and knobs with a range. Knobs hang together: a longer ship gets thicker masts, by a rule from the sheet |
| **Recipe** (one thing) | A blueprint, the values of its knobs, and what is special |

**Which level does a fact belong to?** Look at three examples or more. What all share belongs to the class. Where they differ, it is a knob, and one writes what it depends on. What only one has stays with that one. **A fact seen in one example only never goes to the class.**

**The test of a blueprint:** leave one real example out of the research. Build it from the blueprint with only its main sizes. Compare with its real numbers.

## The process
No step starts before the one above has what it needs.

| Step | Must be known at the end |
|---|---|
| 1. **Brief** | The level (0 to 3), what, when and where, main size, how close one gets, does one go inside, what must work, what may break, how many. The agent fills in what it can and asks at most three questions |
| 2. **Look on the shelf** | Is there a blueprint, or one a level above? Often steps 3 and 4 are then short or fall away |
| 3. **Research** | A fact sheet that answers [the questions](#what-must-be-known), or "not found" with a marked guess |
| 4. **Blueprint** | Parts, rules, knobs. Checked by the left-out example |
| 5. **Recipe** | Values for this one |
| 6. **Build and check** | No gaps, nothing hangs in the air, right weight ([checks](./MODELS.md#3-checks-that-refuse-a-bad-model)) |
| 7. **Try it** | Stands or floats, its moving parts work, it breaks for a reason one can see |
| 8. **Look** | Beside real photos, judged by an agent that didn't build it |
| 9. **Back on the shelf** | What was learnt goes to the level where it is true |

## What must be known
The same questions fit a castle, a cart, a pulley and an engine. Each is here because something uses the answer.

| Question | Answered by | Used by |
|---|---|---|
| **1. Job.** What is it for? What must it carry, pull or keep out? | Brief, research | Everything: the job explains the shape |
| **2. Size and shape.** Outside, inside, and which sizes follow from others | Research | Drawing, knobs |
| **3. Parts.** Which, how many, and what goes wrong if one is taken away? | Research | Recipe. "Nothing" means decoration |
| **4. Pieces.** How big could one piece be (a tree, a stone two men can lift, a rolled plate)? So how many, and where are the joins? | Research | Recipe, breaking |
| **5. Material.** What is it made of, and which way does the grain run? How heavy and how strong **as it was then and in that size**? | Shelf first, then research | Breaking, weight |
| **6. Joins.** What touches what? Held by what, and how many? How does it come loose? | Research | Breaking, joints |
| **7. The way down.** How does each weight get to the ground or the water? | Worked out from 3 to 6 | Checks: whatever has no way down falls |
| **8. Movement.** What turns or slides, how far, moved by whom or what, how strong and how fast, and what stops it? | Research | Joints, machines |
| **9. Order.** What was built first, and what held it up meanwhile? | Research | Finds hidden pieces and joins. Half-built things |
| **10. Failure.** How did real ones break or wear out? Which part first? | Research | The check on 5, 6 and 7 |
| **11. Time.** What do sun, rain, salt, frost, feet and wheels do to it, and where? What was mended or changed later? | Research | Look now. Weaker old wood later |
| **12. Look.** Colour, finish, tool marks, paint | Research, image AI | Surfaces |
| **13. Kinds.** What do all of them share, what differs, and what does that depend on? | Research on three or more | Blueprint |
| **14. On the shelf.** Which materials, joins, surfaces, parts and movements do we have? Which are missing? | Our own files | The bill: this is what it costs |

**These are a menu, not a form.** Most things need five: size and shape, how heavy, what moves, what comes off or breaks first, how it looks.

### How far down to go: a piece must earn its place
Everything starts as **one lump**. A part becomes a piece of its own only if at least one is true:
1. It **moves** by itself (wheel, door, winch).
2. It **comes off or breaks** by itself, and one would notice (bumper, plank, mast).
3. One **sees it, walks in it or uses it** by itself.

Never pieces: nuts, bolts, nails, pegs. They are a number (how strong the join is) and perhaps a drawn dot.

| Level | What it is | For example | Research |
|---|---|---|---|
| **0. Prop** | One lump with a good outside | Barrel far off, engine under a hood, statue | Photos |
| **1. Comes apart** | About 5 to 50 big pieces | Truck, cart, shed | Photos and a drawing |
| **2. Works** | Level 1 and moving parts on real joints | Crane, drawbridge, gun carriage | How it works |
| **3. Built like the real one** | Hundreds or thousands of pieces | A ship one fights in, a castle wall under fire | The handbook |

**The default is 0 or 1.** Level 3 is for the few things a game is about. One thing can mix: a truck at 1 with its engine at 0. The brief sets the level, and it can be raised later.

**What a piece costs.** At rest nothing in physics; a little memory, and drawing for what is seen. When the thing breaks, the sum grows with the pieces: 0.3 ms at 500, 1.3 at 2,000, 35 at 20,000 (cloud computer). The larger price is research, making and checking.

### When it can't be found, or isn't worth finding
Infer, in this order: a similar thing on the shelf, the same part in a related class, plain engineering sense. Mark it as a guess and go on. **Would anyone notice if it were wrong? If not, guess at once and don't search.** Look on only for a guess that changes the outline, whether it stands or floats, how it works, or what breaks first.

### When is it enough?
1. Every piece has a size, a material, a place and something that holds it.
2. Every weight has a way to the ground, and every movement something that drives it.
3. What breaks first is believable.

### Shapes are a trouble of their own
Knowing how a thing goes together doesn't make it look good. Planks, beams, blocks and turned things come out of simple tools well. Castings, car bodies, carvings and figures don't: take those whole from a finished model or an image-to-3D tool, as one lump each.

### How to look
- **Find the handbook of the people who made them, first.** Encyclopedias tell size and story, hardly ever how a thing is put together.
- Then drawings and surveys, repair reports of the ones that are left, and reports of accidents.
- "Not found" is a good answer. A guess without a mark is not.

### What the engine can't use yet
**Metal that bends.** Only "snaps" and "knocked loose" are planned, so two trucks would lose bumpers, doors and wheels but not crumple. That needs a step of its own. Also heat and steam inside an engine (a number can drive its wheel), dents, things that rot or rust while one plays. Write the answers down all the same when they turn up, but don't go looking.

## Filling a place
"Fill this harbour" is the same process one level up. A harbour has a blueprint too: its parts are things instead of planks.
1. The agent writes a list: 7 of these, 8 of those, and why.
2. What is on the shelf is used. Only what is missing goes through the process.
3. Copies differ by their knobs, from a fixed seed. Many share pieces, so that they stay cheap to draw.
4. The list has a budget for triangles and memory before anything is made.

## Who does what, to save usage

| Work | Model |
|---|---|
| Searching, reading, filling the fact sheet | The cheapest (`@saaf1`, 2026-12-30: fine for plain research), or Gemini |
| Checking the numbers that carry load, choosing the level, writing the blueprint | A strong one |
| Building and checking | Fixed tools, no model |
| Judging the picture | One that didn't build it |

**Guard against confident mistakes:** each number comes with a link and the words of the source. A script opens the link and looks for those words. The strong one checks only what fails and the ten or so numbers that matter most.

## Still open
- **Is the cheapest model good enough? For clear text yes, for finding sources and damaged tables no** (five tries, 2026-12-30, two to five minutes each). It named its gaps, and we noticed no invented number, but once it said that a book had no size tables when it has. From a mast maker's book it took rules that match our careful table. It missed the one book with rib and plank sizes, and when given that book it couldn't read the damaged tables, which a stronger model had read in part. A farm cart: woods, order and how a tyre is shrunk on, but no sizes of a one-horse cart. So: a strong model names the sources, the cheapest reads them, and blanks are guessed as above. No more trials of this.
- How many ways to build are there, and how do parts meet? Being tested.
- Which class first? It should be small, and not a ship.
