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
| 3. **Research** | A fact sheet. Every number the blueprint needs, or "not found" with a marked guess |
| 4. **Blueprint** | Parts, rules, knobs. Checked by the left-out example |
| 5. **Recipe** | Values for this one |
| 6. **Build and check** | No gaps, nothing hangs in the air, right weight ([checks](./MODELS.md#3-checks-that-refuse-a-bad-model)) |
| 7. **Try it** | Stands or floats, its moving parts work, it breaks for a reason one can see |
| 8. **Look** | Beside real photos, judged by an agent that didn't build it |
| 9. **Back on the shelf** | What was learnt goes to the level where it is true |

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
- Is the cheapest model good enough? Being tried on ships of the line, where we already have a careful table, and on castles.
- How many ways to build are there, and how do parts meet? Being tested.
- Which class first? It should be small, and not a ship.
