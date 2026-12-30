# Brief: how should an AI make things for a game?

> **History.** Written before the scope was settled. What holds now is [Making things](../../specs/MAKING-THINGS.md).

*Written 2026-12-30 for a fresh pair of eyes. It says what we want, what exists, what we tried, which answers fell short and what we don't know. Our own present answer is **not** in here on purpose. It is in [MAKING-THINGS.md](../../specs/MAKING-THINGS.md). Form your own view first.*

**In one line:** an AI has to turn "make me a castle wall / a block and tackle / a truck" into something that looks right, stands up, works, and breaks believably, for sensible effort. We can't yet say which things deserve how much of that.

---

## 1. The project
- A 3D engine layer in Rust on top of Bevy, with its own physics side. Built almost wholly by AI agents. The owner is a product designer who judges by eye and in plain words, and doesn't write code.
- **It is an engine, not one game.** The first game on it is about sailing ships and sea battles. A siege, a modern town, a hero on foot and a flying game must be just as possible.
- **Target:** 60 pictures a second in a huge battle on a laptop (M1 Pro, 16 GB).
- **The bar:** 80 to 90% of the value for 10% of the cost. No days of polishing one effect. Two honest tries, then stop or go simpler.
- **"Free until you use it":** something nobody touches or sees should cost close to nothing.
- One coherent system, not a pile of special cases.

## 2. What the owner wants, in their own words
Shortened, in the order in which they were said. The thinking moves, and that matters.

1. *"Are you creating general ways to build stuff?"* Not one ship. A smaller ship is fine.
2. *"A reusable blueprint where you can push and pull."* There is how a class of things is built, and how this one thing is built. A castle, HMS Victory, a submarine. Then: *"populate this"* with 7 of these, 8 of those, 12 of these.
3. *"What are general questions that, if you've answered all of them, you know that you've got enough?"* Size, how it was really built, how many pieces, which materials, how strong they were at that time, how they are joined, how they change with time and weather.
4. *"There gets to a point where it's a little ridiculous."* Must a car engine be hundreds of parts? *"Is it absolutely insane to say that all game assets have to be recursively broken down into the smallest constituent parts?"* *"What are we actually getting from all this, and where does the value lie?"* Guessing is fine when details can't be found.
5. *"Is there a simple version of a block and tackle?"* Weigh how much a thing matters against how complicated it is. Know what the AI makes well, and what needs a tool that turns photos into a 3D shape. *"A screening"*: when it is very complicated and likely to come out badly, maybe ask for permission. *"Are we even going to be able to generalize? It feels like we're biting off a gigantic project."*
6. **The newest, and nobody has worked on it yet:** *"You have the underlying skeleton, and then you have something on top of it."* Each cut stone has natural variation. How much is normal, for each material? Then a wall gets plaster. *"When you break it, it's not the adobe or the paint that's holding it together, it's the actual skeleton underneath."* Is that layer modelled? Is it a piece? *"What if it's a giant mixture that hardens, like clay, or paint, or moss?"*

## 3. What the engine can do, and what is planned

| Part | State | What it means for making things |
|---|---|---|
| **Things come and go** while the game runs, save, replay | Built | A thing can be dropped into a running world |
| **Joints:** hinge, ball, slider, rope, breakable | Built in part, the rest is being finished | Doors, wheels, gates, lids |
| **[Models made of pieces](../../specs/MODELS.md)** | Approved, not built | A text file lists pieces: `stick`, `block`, `turned` (round), and repeats of them. The cooker makes one melted picture that draws fast, and a list of which piece holds which. What touches within 5 mm is fastened by a table |
| **[Breaking](../../specs/BREAKING.md)** | Approved, comes next | Wood snaps **anywhere**, with a torn end. Stones are knocked out along the mortar. After a break only, one quick sweep from the top asks: does the weight still sit on something? |
| **[From a finished model](../../specs/FROM-A-MODEL.md)** | Approved, tried once | Take a painted 3D model as a mould and lay real ribs and planks to it. Or rough-cut a solid lump: rocks, stumps |
| **[Machines](../../specs/MACHINES.md)** | Written, **not approved** | Lines that are wound in, winches, cranes, drawbridges |
| **[Explosions](../../specs/EXPLOSIONS.md), [fire](../../specs/FIRE.md)** | Written, **not approved** | |
| **Metal that bends** | **Not planned** | Two trucks would lose doors and wheels, but not crumple |
| **Layers on top, natural variation** | **Not planned** | See part 6 |

**A material** is a text file of about eight numbers: weight, strength along and across the grain, toughness, whether it splits, shatters, dents or tears, and what its inside looks like. **The look is separate from the material:** a piece can be *of* oak and *look* painted.

**What a piece costs** (measured on a cloud computer):
- At rest nothing in physics. The ship of today draws about 3,000 laid parts as 54 lumps.
- When a thing breaks, the sum grows with its pieces: 0.3 ms at 500, 1.3 at 2,000, 35 at 20,000. A picture has 16 ms for everything.
- **The larger price is the work:** finding facts, writing the recipe, checking it.

## 4. What we tried

### 4a. One code, many things
We asked whether one small program can build very different things from text alone. [The full report](./trial/REPORT.md), with code and recipes beside it. Not reviewed yet.

[One program, many recipes](https://github.com/SAAF1/Game-engine/blob/claude/relaxed-mccarthy-flg182/docs/pictures/2026-12-30-ways-to-build/one-code-many-things.jpg)

- It was written for a boat and a house wall, then frozen and given 12 other recipes. Barrel, arch, truss bridge and chair were right at once. The steel hull, the plane's body, the round tower, the concrete frame, the house and the brick corner were not. After 31 more general lines most were good. None of those lines names a kind of thing.
- **Planks, ribs, plates, bricks, staves and arch stones are one job:** rows laid on a surface. Three more jobs are needed: sticks between points, one solid, and putting finished things together. One rule does most of the work: what comes later gives way to what is already there.
- **The meetings are the hard part:** corners, ridges, narrow ends. Seven new needs came from 12 things, so more will come.
- **The big ship is good in the middle and wrong at both ends:** 615 places where pieces cross, 42 of them badly.
- **The most useful failure:** one change silently lost 81 of 129 deck beams, and every check passed. Only counting showed it.
- **Nothing was simulated.** It shows pieces and contacts, not that anything stands up.
- **Look at the picture with your own eyes.** The structure convinces. But every stone is a clean box, and nothing looks old, made by hand or covered by anything.
- To do it properly: about 3,750 lines, or 2,250 without ridges, narrow ends and the mould (guess).

### 4b. The earlier review, "ways to build"
On branch [`docs/ways-to-build`](https://github.com/SAAF1/Game-engine/tree/docs/ways-to-build/docs/research/ways-to-build). Six ways to build, six kinds of seam, shared reference lines first, seam timbers before filling, a text recipe as the front door instead of a finished model. Much of it is convincing, above all: **the hard part is where two sections meet.**

**The trial agrees on the seams and disagrees elsewhere.** That review says that a barrel fits nowhere and that an arch needs a way of its own. The trial made both with the same code as a boat. It may be that six ways are really four. Or the trial's arch only *looks* like an arch, and nothing knows that it pushes outwards.

### 4c. A finished model as a mould
A loose heap of triangles went in. 110 lengths of rib and 316 planks came out in about 3 s, 99% within 1.8 cm of the old outside. First the planks zigzagged round the gun ports although every distance was fine. **Only the picture showed it.**

### 4d. Can cheap AI do the research?
Five trials with the cheapest model, on castles, ships and a cart, 2 to 5 minutes each.
- **Good at** reading a clear text it is pointed to, and saying what it couldn't find. With Steel's old mast-making rules in hand it found the right ones: a main mast is half as long as the lower deck and the breadth together, and an inch thick for each yard of length.
- **Bad at** finding the right book, and at damaged old tables. Once it said that a book has no size tables when it does.
- **Never found alone:** how a hull or a castle gate is actually put together. Encyclopaedias tell sizes and history, not building.

### 4e. What pictures and image-to-3D tools give
- AI photos give us good **surfaces** and something to compare with. Not shape.
- Image-to-3D gives a painted **outside** as one lump. No insides, no hinges, no idea what holds what. It has not been tried here for things in the world.
- Finished free models exist for much. Rights must allow it, and the styles differ.

## 5. Our answers so far, and why each fell short

| Answer | Why it fell short |
|---|---|
| **A pipeline for everything.** Levels from "ship" down to "HMS Victory", for each a fact sheet, a blueprint and a recipe, nine steps | A huge amount of paper before the first cart. A blueprint for a class of which we have made only one is a guess |
| **Go down until each piece is one lump of one known material** | Turns a car engine into hundreds of parts nobody sees |
| **Fourteen questions, answered in full** ([the list](../../specs/MAKING-THINGS.md#the-questions)) | Good questions, but as a form they burn effort on things nobody notices |
| **Levels: prop, comes apart, works, built like the real one** | Useful words, but doesn't say **which** thing deserves which level, or what to do if a thing is important **and** we are bad at it |
| **Screening: how much it's worth against how hard it is** | The present answer. The owner hadn't settled on it when this was written. It says nothing about variation or layers on top |

## 6. The new hole: variation, and what lies on top
Today's plans hold only this: mortar between stones, a look apart from the material, and "copper plates are the outside of the planks, not pieces". Nothing else. So this part is open ground.

**Natural variation.** Things to think about:
- What varies: size, shape, colour, the gaps, how straight it was laid, strength? What must **not** vary, so that a course still closes and a door still opens?
- How much is normal for sawn planks, hand-hewn beams, finely cut stone, field stones, brick, forged iron, rolled steel? Where does one honestly get such numbers: craft rules, measuring photos, a good guess?
- Does it belong to the material, to the maker (fine, ordinary, rough), or to age?
- **Plain dice look fake.** Real variation has causes: stones of one load share a colour, planks of one tree share a grain, a repair is newer than its surroundings, steps are worn in the middle. What is the smallest rule that gets this right?
- How different must two neighbours be, and how alike must a whole wall be? How would a program check it? How would an eye?
- How much is only drawn, while physics keeps the plain box?

**What lies on top or is mixed in.** Very different things that all sound like "a layer":

| Example | Thickness | Carries weight? |
|---|---|---|
| Paint, limewash, tar, soot, rust, stains | None to speak of | No |
| Plaster, render, thick ice, snow | Millimetres to centimetres | No, or hardly |
| Moss, lichen, ivy, barnacles | Grows, and only in some places | No |
| Copper sheathing, slates, tiles, thatch, boards on a frame | Made of parts itself | Mostly not |
| Facing stones over a rubble core; mud on woven sticks | Thick | Partly, or the other way round: the hidden part holds |
| Clay, cob, rammed earth, adobe bricks, concrete | It **is** the wall | Yes |
| Steel inside concrete | Hidden | Yes, in pull |

- Is each of these a piece, a coat, a look, a join, or something new? **What is the fewest number of ideas that covers the table?**
- What should happen when a cannonball hits plaster over stone? Over a wooden frame? When one stone behind the plaster goes?
- What does a coat hide? Perhaps a plastered wall needn't draw its stones until it is hit.
- Several coats on top of each other: stone, plaster, limewash, dirt, moss. Does the order matter? Who decides where moss grows?
- What does it cost, and what does nobody notice?

## 7. What we don't know
1. **Is the whole frame right?** Or are we asking the wrong question, and would someone sensible start elsewhere?
2. **Which things deserve what?** Is worth against difficulty the right test? Who judges "important", and how early? What if a thing is dull alone but there are 400 of it?
3. **Who makes the shape?** Where is the line between our own recipes, finished free models and image-to-3D? Can they stand side by side without looking like three different games?
4. **What does one do with an important thing that we make badly?** Simpler version, other source, ask, leave out, or hide it?
5. **When should the AI ask,** so that it isn't a nuisance and never spends a day on something ugly?
6. **How does an AI see that something looks wrong?** Distances were right while the planks zigzagged.
7. **Does it really become easier with each thing made?** What is truly used again: parts, materials, ways, words, or only experience? How would we notice that it isn't working?
8. **Where does the value lie for a player?** Coming apart is only seen when something breaks. Which things are never hit?
9. **Filling a place:** 7 of these and 8 of those, without looking copied, and without making 15 things.
10. **Bending metal:** leave it out, or is there a simple fake that is good enough?
11. **What should be thrown away?** What are we carrying that isn't worth it?

## 8. Things to try any idea on
An idea that only sounds good is no use. Walk it through these, from the owner's sentence to what a player sees, then to what happens when it is hit:

| Thing | Why it's here |
|---|---|
| **Block and tackle** | Small, simple shape, must work, used everywhere |
| **Plastered castle wall with moss** | Variation, coats, a hidden core, cannon fire |
| **Farm cart** | Should be easy. If it isn't, the idea is too heavy |
| **Two trucks that crash** | Curved metal, and it should bend |
| **Car engine** | Complicated, important to nobody, unless the game is about engines |
| **Clay hut with a thatched roof** | No pieces at all, and wood inside the walls |
| **HMS Victory** | Worth a lot, very hard, seen from close up |
| **A stone statue** | We can't make it from recipes. It should chip and topple |
| **A village street** | Twelve houses, none a copy, for the price of two |

## 9. What stays fixed
- AI does nearly all the work. The owner can't test every day, and answers in plain words.
- Everything is described in text files, and the same text always gives the same result.
- Nothing in the engine may know what a "ship" or a "castle" is.
- Nothing copied without the right to use it. No code under GPL. No spending without the owner's yes.
- Speed counts, but effort counts more.
