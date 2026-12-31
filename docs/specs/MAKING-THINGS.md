# Making things: from a wish to a finished thing

- **Status:** Scope settled with `@saaf1` on 2026-12-30: we build the few things a game breaks, simplify the rest, and don't try to make everything.
- **A way of working** for an agent, on top of [Models made of pieces](./MODELS.md) and [From a finished model](./FROM-A-MODEL.md). What needs code has its own plan, such as [Coats](./COATS.md).
- **Reviewed by Gemini** on 2026-12-30 ([its review](https://github.com/SAAF1/Game-engine/tree/docs/making-things-review/docs/research/making-things/review)). What we took over is worked in here.
- **Not a job on the build list.** `@saaf1`, 2026-12-30: no filling of a shelf with assets for games to reuse. What the engine needs are test pieces: quick, plain, there to prove something. Everything below, the shelf and [filling a place](#9-filling-a-place) included, is for the day a game asks for things, in that game's own repo.
- **We don't promise to make anything one can name.** We make what a game needs, one thing at a time, and keep what comes out of it.

## 1. Screen it first
One minute, no research. Three questions:

| | Low | High |
|---|---|---|
| **Worth:** how close does one get, **times how many there are**? Does the game turn on it? | One far-off barrel | The ship one sails, a crate seen 400 times |
| **Hard shape** | Straight, flat, round, repeated: planks, stones, wheels, ropes | Smooth curves, castings, carving, anything alive |
| **Hard to work** | Stands there, or turns on a hinge | Movement the engine doesn't have yet |

| | Easy | Hard |
|---|---|---|
| **Worth a lot** | **Just make it,** well, and put it on the shelf | **Ask `@saaf1`:** simple version, full version or not at all, with a guess of the cost |
| **Worth little** | Make the plainest version | **Don't make it.** Take a free model whole, or leave it out |

**The simple version comes first, always.** It must do the job and look right from where one stands. Two honest tries; if it still looks bad, take the outside from elsewhere or go down a version. Never polish on.

**The first thing in a new style** (first castle wall, first house) goes to `@saaf1` as a picture before twenty more are made.

## 2. Who makes the shape

| Shape | Made by |
|---|---|
| Straight, flat, round, repeated | Our recipes, as text |
| A curved shell over a frame: hull, plane | A finished model as the mould, or a few cross-sections |
| Castings, car bodies, carving, statues, animals | A finished free model, or an image-to-3D tool. Whole, as one lump or a few |

One thing may mix all three. Image-to-3D gives an outside only: no insides, no hinges, no idea of what holds what.

**One dress for all.** Colors and pictures that come with a foreign model are thrown away, and it gets our own surfaces and [coats](./COATS.md). Otherwise it looks like three games in one.

**Cover ugly seams as carpenters do:** a ridge cap, a corner board, a rail. That is cheaper than cutting a perfect joint, and looks more real.

## 3. Example: block and tackle
- **Worth:** high. Ships, cranes, barns, castle gates, drawbridges. **Shape:** easy: a wooden shell, a wheel, a pin, a hook. **Working:** needs one new thing, a line that is wound in ([Machines](./MACHINES.md) M2 and M3, approved, last on the list).
- **Simple version:** two blocks, a hook, a drawn rope that goes to and fro. The rope doesn't rub over the wheels: with four lengths it lifts four times as much, four times as slowly. The wheels turn along for the eye.
- **Knobs:** size, number of wheels, wood or iron, rope thickness, strength.
- **Left out:** men who haul hand over hand, rope that jumps off its wheel, a net that sags round the load.

## 4. How far down to go: a piece must earn its place
Everything starts as **one lump**. A part becomes a piece of its own only if at least one is true:
1. It **moves** by itself (wheel, door, winch).
2. It **comes off or breaks** by itself, and one would notice (bumper, plank, mast).
3. One **walks on or in it**, and that changes when it breaks.

**Being seen is no reason.** It earns drawn shape or a surface. Never pieces: nuts, bolts, nails, pegs, wheel spokes, thin copper. Small things in large numbers go in groups: six to twelve roof tiles are one piece with drawn seams.

Two switches, which have nothing to do with each other:

| **How far it breaks** | Pieces | For example |
|---|---|---|
| **Not** | 1 | Engine under a hood, far-off barrel |
| **Simply** | 2 to 40 | Statue, cart (about 20), truck |
| **Fully** | Hundreds or thousands | A wall under fire, a ship one fights in |

| **How it moves** | For example |
|---|---|
| **Still** | Castle wall |
| **On joints** | Door, wheel, lid |
| **As a machine** | Winch, crane, pulley |

**The default is "not" or "simply", and "still".** "Fully" is for the few things a game is about. The brief sets both, and they can be raised later.

**What a piece costs.** At rest nothing in physics; a little memory, and drawing for what is seen. When the thing breaks, the sum grows with the pieces: 0.3 ms at 500, 1.3 at 2,000, 35 at 20,000 (cloud computer). The larger price is research, making and checking.

## 5. When it can't be found, or isn't worth finding
Infer, in this order: a similar thing on the shelf, the same part in a related class, plain engineering sense. Mark it as a guess and go on. **Would anyone notice if it were wrong? If not, guess at once and don't search.** Look on only for a guess that changes the outline, whether it stands or floats, how it works, or what breaks first.

## 6. When is it enough?
1. Every piece has a size, a material, a place and something that holds it.
2. Every weight has a way to the ground, and every movement something that drives it.
3. What breaks first is believable.
4. **As many pieces lie there as were asked for.** In the trial 81 of 129 deck beams were missing and every other check passed.
5. Nothing looks like rolled dice or like new plastic.

Then an agent that didn't build it looks at a picture beside real photos.

## 7. How it becomes general
- **What is used again is small:** materials, joins, wheels, ropes, planks, hinges, walls. Most things are those in another order.
- **No blueprint for a class until the second one is wanted.** The first ship is just a ship. When a second is asked for, what both share moves into a blueprint, and what differs becomes a knob. If it differs in a way we don't understand, look at a third.
- **Facts note their level:** true of all ships, of this kind, or of this one.

## 8. Natural variation, and what lies on top
Own plan: [Coats](./COATS.md). In short: paint and plaster are one kind of layer with another thickness, never pieces. Variation comes in groups and from causes, set by two dials, craft and age.

**Hidden insides:** rubble in a wall is a few coarse blocks, cooked with it and [not drawn until a hole opens](./MODELS.md#4-kept-apart-drawn-as-fast). Steel in concrete and sticks in clay wait for a game that shows them.

## 9. Filling a place
A list with counts, 7 of these and 8 of those. Use the shelf, screen what is missing, change copies by their knobs. The list has a budget for triangles before anything is made. Most of it doesn't break.

**Houses are cooked beforehand, pieces and all.** At rest they cost the physics almost nothing, and plaster hides most of their stones from drawing. If a long street still costs too much, a house starts as a plain shell and is [swapped for the one of pieces](./COME-AND-GO.md) when it is first hit. The running game never makes pieces from a recipe.

## 10. Research, only for what passed the screen
A strong model names the sources, the cheapest reads them, blanks are guessed. Trials on 2026-12-30: the cheapest reads clear text well and names its gaps, but is poor at finding sources and at damaged tables, and once said that a book had no size tables when it has. For things that break fully, look for the handbook of the people who made such things. For the rest, photos are enough.

### The questions
Five, for everything:
1. **Job.** What does the player do with it?
2. **Shape.** How large is it, and who makes the shape?
3. **Movement and breaking.** What moves, and what comes off or breaks first?
4. **Stuff.** Which materials, craft and age? What lies on top? What is on the shelf already?
5. **Count.** How many pieces, and how heavy is it?

For things that break fully, three more: how large one piece could be in reality, what holds each to the next, and how each weight gets to the ground.

### What the engine can't use yet
**Metal that bends.** Only "snaps" and "knocked loose" are planned, so two trucks would lose bumpers, doors and wheels but not crumple. That needs a step of its own. A cheap stand-in would push the drawn panel inwards where it was hit. Not tried. Also heat and steam inside an engine (a number can drive its wheel), dents, things that rot or rust while one plays. Write the answers down all the same when they turn up, but don't go looking.

