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
| 1. **Brief** | What, when and where, main size, how close one gets, does one go inside, what must work, what may break, how many. The agent fills in what it can and asks at most three questions |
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

**Go down until it is one lump.** Ask them of the whole, then of each part, then of each part's parts: castle, gatehouse, drawbridge, winch, axle. Stop at a piece that is one lump of a material on the shelf, or at something on the shelf already.

**The brief sets how deep.** A castle on a far hill needs 2, 12 and 13. One that gets shot at needs all of them.

### When is it enough?
1. **No blanks:** every piece has a size, a material, a place, something that holds it, and a job.
2. **Every weight has a way to the ground,** and every movement a way back to what drives it.
3. **We can say what breaks first,** and real ones broke there too.
4. **Hand it over:** another agent reads only the sheet and lists each thing it would have to guess. A guess that changes how it stands, works or breaks goes back to research. The others stay, marked as guesses.

### How to look
- **Find the handbook of the people who made them, first.** Encyclopedias tell size and story, hardly ever how a thing is put together.
- Then drawings and surveys, repair reports of the ones that are left, and reports of accidents.
- "Not found" is a good answer. A guess without a mark is not.

### What the engine can't use yet
Heat and steam inside an engine (a number can drive its wheel), dents, things that rot or rust while one plays. Write the answers down all the same when they turn up, but don't go looking.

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
- Is the cheapest model good enough? First try, 2026-12-30, on ships of the line and castles with a plain list of wishes: honest about gaps, about two minutes each, but nearly all from Wikipedia. Good on size and history. **Almost nothing on ribs, planks, joins or gates**, which a stronger model had found in a shipbuilder's handbook of the time. Second try, with the questions above and "handbook first", is running, with a farm cart beside it.
- How many ways to build are there, and how do parts meet? Being tested.
- Which class first? It should be small, and not a ship.
