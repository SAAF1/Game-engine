# Cooker
Turns source models into files Bevy 0.20.1 loads, and checks that nothing was lost. Needs Node 22.15 or newer.

**Before you change how models are split into parts:** read [LATER.md](../../docs/LATER.md), the wishes this must leave possible.

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional.

```sh
npm ci --prefix tools/cooker                                    # once
node tools/cooker/cook.mjs ship.glb.gz sailor.cook.json --out out/cooked
npm test --prefix tools/cooker
```

It writes `<name>.glb`, `<name>.model.ron` ([`AssetManifest`](../../crates/eng-assets/README.md)) and `<name>.report.json`. A model with textures also gets `<name>.astc.glb`: the first file has BC7 textures (PC), the second ASTC (Mac). The source is never changed, and files the cooker did not write are never replaced. Nothing is written if a vertex moved more than 1 mm, or if anything else in the model changed or went missing.

## Recipe
A bare model needs none. Otherwise a `<name>.cook.json`, with paths from its own folder:

```json
{
  "source": "sailor.glb",
  "forward": "+Z",
  "maxTextureSize": 2048,
  "lodScreenHeights": [0.4, 0.15, 0],
  "textures": { "hair": { "baseColor": "hair.webp", "normal": "hair_n.webp", "alphaMode": "MASK", "alphaCutoff": 0.4 } }
}
```

- `forward`: where the source's front points. The cooked model faces the engine's -Z.
- `textures`: by material name. Slots: `baseColor`, `normal`, `occlusion`, `metallicRoughness`, `emissive`.
- `private: false` in a topmost node's notes marks a file as public. With `include`, the result keeps that mark only if every file has it on all its topmost nodes; the report names the files that don't.
- `mipLevels`, beside the slots: at most this many levels for that material's textures, for example 4 for hair sheets. A texture shared by several materials gets the smallest limit any of them sets.
- `ends`: parts that stop being drawn after their last level, for example `["pebbles_*"]`. Any other part with fewer levels keeps its last one.
- `between`: the parts that a level in between borrows from other levels, for example `{ "2B": ["shirt_LOD2", "buttons_LOD3"] }`. Without it, parts that weren't made for that level look as in the level before.
- `lodScreenHeights`: one number for each `_LOD0`, `_LOD1`… in the node names. A letter puts a level in between: `_LOD2B` comes after `_LOD2` and before `_LOD3`. Has a default. Counts in heights of the picture, so a big model may use more than 1.
- `textureQuality`: 0 to 3, default 2. `zstd`: false makes bigger files that don't depend on the Node version. `name`: name of the result.

## Ships
Add a `ship` section and the manifest gets collision shapes, float columns, balance, a dry-interior volume and sockets. Points are in the source model's own axes. [`make-ship.mjs`](./make-ship.mjs) writes a complete example.

```json
"include": ["interior.glb"],
"ship": {
  "hull": ["hull", "hull_parts:copper"],
  "decks": ["deck_*"],
  "hatches": [{ "deck": "deck_main", "from": [-1, 0, -3], "to": [1, 0, 0] }],
  "ladders": [{ "foot": [0, -0.5, 0], "head": [0, 1.6, -2], "width": 0.9 }],
  "posts": [{ "foot": [0, -2, 4], "head": [0, 19, 4], "radius": 0.3 }],
  "blocks": [{ "center": [0, 2, 9], "half": [0.8, 0.5, 1] }],
  "sockets": [{ "name": "helm", "at": [0, 1.6, 11], "facing": [0, 0, -1] }],
  "floatTop": 1.5, "mass": 344700, "metacentricHeight": 0.9
}
```

- `hull`: the outer planking down to the keel, as `node` or `node:material`. Both sides are taken to be alike.
- `decks`: walking surfaces. Holes in the model stay open; `hatches` cuts more.
- `floatTop`: height up to which she is watertight, or the name of a deck, which then closes her as it lies, with raised ends and all. `mass`, in kg: leave it out to float at `waterline` (0). Use the same mass in the scenario.
- `metacentricHeight`: higher is stiffer. Cooking fails if she wouldn't come back from a 20 degree heel.
- `solids`: ready-made shapes instead of the ones the cooker works out: a list, or a JSON file with one, of `{ "box": { "at", "half", "turn" } }` and `{ "hull": [corners] }`. `centerOfMass`: a known point instead of the calculated one. Still list `hull` and `decks`, for floating and the dry volume. `smoothDecks: true` adds the cooker's own deck slabs to them: leave the floors and ceilings out of the list then.
- Tuning: `wall` 0.3 and `deck` 0.12 thickness, `wallTolerance` 0.1, `deckTolerance` 0.02, `columns` [6, 24], `maskMargin` 0.1, all in metres except `columns`.
- `slices`: true unless you say otherwise, and then the [water works on her shape](../../crates/eng-ocean/README.md#the-water-around-a-hull). With false she needs `dragVertical` and `dragHorizontal`, per second. The test ship does that, because scenes and limits were made with her.
- Every deck shape is flat on top and shares whole edges with its neighbours, because a twisted top makes a crate rock for ever. **Known failure:** crates over a joint between two flat shapes can still rock, which has to be cured in physics.
- The tests compare decks, walls, dry volume and displacement with the drawn model, not with the cooker's own idea of it.
- CoACD was tried first. On the test ship (threshold 0.05) it took 85 s, made 33 parts and put floors 19 cm off (median). This takes 0.2 s and stays within 2 cm.
- `holes` in the manifest are where loose water runs through a side that is closed for collisions. [`holes.mjs`](./src/holes.mjs) finds them: every gap in the drawn planks between the deck's edge and the rail, and scuppers of 40 by 20 cm every 2.4 m along that edge, which nobody draws. Hatches are open in the shapes already.
- Gun ports, windows and doors in the side are closed for collisions. Rooms inside a deck, furniture and guns aren't included.

See the shapes: add `--colliders over` or `--colliders only` to `draw`. Walk and float in her: `crates/eng-assets/tests/ship.rs`, also for private ships.

## Models made of pieces
A `<name>.build.json` lists single pieces: [the plan](../../docs/specs/MODELS.md). It gives `<name>.pieces.ron`, the [`PieceList`](../../crates/eng-assets/README.md#pieces-and-what-holds-them) that the simulation reads.

```sh
node tools/cooker/cook.mjs tools/cooker/wall.build.json --out crates/eng-assets/tests
```

```json
{ "name": "wall", "stands": "ground", "pieces": {
  "post":  { "stick": [[0, 0, 2], [0, 1, 2]], "wide": 0.1, "thick": 0.1, "of": "oak", "look": "spar" },
  "stone": { "courses": { "path": [[-3, 0], [3, 0], [3, 3]], "rows": 8, "stone": [0.6, 0.3], "gap": 0.004,
                          "openings": [{ "name": "window", "stretch": 0, "from": 2, "to": 3, "rows": [3, 6] }] },
             "thick": 0.3, "of": "stone", "look": "stone" } } }
```

Metres, up is +Y, the front looks towards -Z. `stands` is `ground` or `loose`.

| Shape | Says | Solid |
|---|---|---|
| `stick` | `[from, to]`, its middle line. `wide` lies level across it, `thick` is the other way: up, for a stick that lies. An upright stick is `wide` along X and `thick` along Z | One box |
| `block` | Corners `[right, up]` of an outline without dents, in either order, and `thick`. `at` is where `[0, 0]` is, half-way through the thickness. `along` is the way the thickness goes, `[0, 0, 1]` unless you say so, and `right` is what somebody sees who looks against it | One hull |
| `turned` | `[distance, radius]`, two or more, with growing distance from `at` along `along` | A hull of 16 sides for each stretch |
| `stick` that bends | [Three points or more](#bent-sticks) | One hull a stretch |
| `skin`, `ribs` | [Strips over a frame](#a-skin-on-a-frame): a boat's planks and what they are nailed to | One hull a stretch |
| `lump` | [A solid thing cut into chunks](#lumps), for what nobody builds: a rock, a stump | One hull a chunk |
| `courses` | A wall with staggered stones, `thick` through | One box a stone |

- **Repeat** a stick, block or turned piece with `row: { count, step }`, `mirror: "x"` (the other side of x = 0; also `y`, `z`), or both: first the row, then all of it again in the mirror.
- **Names:** `post` if there is one, else `stone/0`, `stone/1` and so on. Pieces stand in the file's order, and stones course by course from the bottom.
- **`of`** is the exact material, **`look`** the surface people will see. Grain runs along a stick. `grain` says otherwise: a direction, or `null` for none. Other shapes have none unless told.
- **`courses`:**
  - `path` is the wall's middle line from above, as `[x, z]`, with right angles only. It stands on y = 0. At a corner the stones of one stretch run through, and in the next course those of the other.
  - `rows` is how many courses. `stone` is `[length, height]` of a stone. Lengths give a little, so that each stretch is a whole number of half stones.
  - `gap` is the space between two stones everywhere, above and beside. At most 0.005, as pieces further apart don't touch.
  - Upright joints are at least a quarter of a stone from those of the next course. At a corner that works best with a wall about half a stone thick; where joints come closer than that quarter, it is refused.
  - An opening goes `from` and `to` so many metres after the start of its `stretch` of the path, counted from 0, and from course `rows[0]` up to, not with, course `rows[1]`. The stone above it reaches a quarter of a stone past both sides or more.
- **A mistake is refused with the piece's name,** never mended: an unknown word, a missing or bad number, an outline with a dent, an opening that leaves less than half a stone beside it.
- **Not yet, and refused aloud:** walls that close in a ring.
- In [`src/pieces.mjs`](./src/pieces.mjs), `build(text)` does it all: text in, text out, no files. `lay(text)` stops once the pieces lie there: it neither looks for fastenings nor checks how pieces fit together.

### Bent sticks
```json
"plank": { "stick": [[0, 0, 0], [0.1, 0, 1], [0.3, 0.1, 2]], "wide": [0.15, 0.18, 0.12], "thick": 0.02, "facing": [0, 1, 0], "of": "oak", "look": "spar" }
```

- **The middle line** goes straight from point to point. At a point between two stretches the cut lies half-way between their two ways, so they share that end: no gap and no overlap. More points make a rounder bend.
- **`wide` and `thick`** are one number, or a list with one for each point. In between they change evenly. They are measured square to each stretch, so a stick is as wide near a bend as elsewhere.
- **`facing`** is the way the thickness goes, one direction or a list with one for each point, so a stick can twist. It is made square to the middle line there; one within 5° of that line is refused. Without it the rule of the straight stick holds for each point, and a stick that would twist by over 45° from one point to the next is refused, so one that bends out of upright needs `facing`. A straight stick may have it too.
- **Grain** runs from the first point to the last.
- **Refused:** a point that turns by over 45°; a stretch that leaves that way by over 60°, as its wood would be cut across (make it of pieces); and a bend so tight that the inside of the stick folds over itself. Each says at which point.
- **It is drawn as one strip,** not stretch by stretch: shaded round its bends, with the scan bent along with it. A level leaves out the cuts that move no corner by more than half of what it may flatten. Sides that others cover stand over by as much, so seams stay shut.

### A skin on a frame
One way for a boat, a ship's side, a plane's body or a barrel. They differ only in numbers and material.

```json
"plank": { "skin": { "sections": [[[0.05, 0, -2], [0.05, 0.6, -2.3]], [[0.05, 0, 0], [0.5, 0.1, 0], [0.7, 0.6, 0]], [[0.05, 0.1, 2], [0.5, 0.6, 2]]],
                     "strips": 8, "long": 2.2, "step": 0.2 }, "thick": 0.02, "mirror": "x", "of": "pine", "look": "spar" },
"rib": { "ribs": { "under": "plank", "every": 0.4, "parts": 2 }, "wide": 0.04, "thick": 0.04, "mirror": "x", "of": "oak", "look": "spar" }
```

- **`sections`** are two or more lines across the skin's inner side, each of two points or more and all running the same way, from keel to rail. The skin goes through all of them and bends smoothly in between, both along and across. How far up its section a place is counts in shares of that section's length, and how far along the skin in shares of the length along its middle, so strips get narrower where sections are shorter and all of them run from end to end.
- **Outside** is on the left of somebody who looks from the first section to the last and whose up is the way the sections run, as in the example, where it is +X. `thick` goes outwards from the sections.
- **`strips`** is how many lie side by side. They share their edges, so nothing shows between them. **`long`** is how long a plank is at most. All strips are cut alike, into as few equal planks as the longest of them allows, and every second strip, from the second on, begins and ends with half a plank, so joints of neighbours lie half a plank apart. If one plank is long enough, every strip is one plank. **`step`** is the longest straight stretch, 0.25 m unless told.
- Planks are counted strip by strip from the first point of the sections, and in a strip from the first section: `plank/0`, `plank/1` and so on, then the mirror's.
- **`ribs`** lie on the inner side of the skin called `under`, across its strips. The first and the last are half a gap from the ends, and the gaps are even and at most `every`, measured along the middle of the skin. `wide` goes along the skin and `thick` inwards. `parts` cuts each rib into so many equal lengths that touch end to end, 1 unless told. They are counted rib by rib, each from the first point of the sections.
- **Grain** runs along each plank and each rib's part.
- Both may have `mirror` and `grain`. Where a skin comes to the middle, leave room for the keel, or ribs run into their twins in the mirror.
- **Refused:** fewer than two strips, sections that cross or meet in more than one end, a skin that bends tighter than it is thick, ribs under something that is no skin, and ribs wider than the gaps between them.

#### Read from a finished model
A finished model is nearly always a skin with nothing behind it. Instead of a list, `sections` may say where to read them. The planks, ribs and nails are still ours.

```json
"plank": { "skin": { "sections": { "model": "old-boat.glb", "first": [[0.03, 0.24, -2], [0.03, 0.74, -2.25]], "last": [[0.03, 0.08, 1.9], [0.03, 0.66, 1.9]], "every": 0.3 },
                     "strips": 8, "long": 2.4 }, "thick": 0.018, "mirror": "x", "of": "pine", "look": "spar" }
```

- **`model`** is a `.glb` beside the `.build.json`, in metres. Only its triangles count, as a loose heap: open edges, double skins and faces turned either way are fine.
- **`first` and `last`** are two straight lines up, each of two points, where the skin begins and ends. Between them lie more, each the same share of the way from the one to the other, at most `every` metres apart where the two lines are furthest from each other. Through each goes a flat cut, along the line and straight outwards, and the model is read in it from outside.
- **A section begins** as far outwards as its line's first point lies, here 3 cm beside the middle, where the keel has its room. That is measured on the model's outside. What sticks out of the skin there, such as a wale, is read as skin, so end the line below it. **It ends** where the model ends, at the rail, or as high as its line if the model goes on.
- What is read is the model's **outside**, so the sections lie `thick` further in. At the two ends the model is read 1 cm inside, and carried on to the line.
- A place with a hole in it is filled from what lies round it. The cooker says how much was missing: the share of its looks between keel and rail that met nothing. What was read is smoothed along the skin, by at most 5 mm.
- **Then it is checked** half-way between the sections, at places a few centimetres apart: 99 of 100 must lie at most 2 cm from the outside of the new planks, and the cooker lists the worst. And the edges of the strips may not zigzag: in 30 cm an edge bends at most 5° more or less than the mean of the 30 cm before and behind, except in the last 30 cm of each end.
- **Refused:** a model that isn't there (`there is no model`), lines that `cross` or have no `length`, more than 5% that can't be read (`can't be read`), planks that don't lie on the model (`not where the model is`) and edges that zigzag (`zigzags`).

### Boards on a flat side
One way for a shed's walls, a roof, a deck or a fence. What carries them is the text's own.

```json
"board front": { "boards": { "on": [[1.2, 0.05, -1.02], [-1.2, 0.05, -1.02], [1.2, 2.3, -1.02]], "model": "old-shed.glb",
                             "wide": 0.25, "gap": 0.003, "joints": [1.15] }, "thick": 0.02, "of": "pine", "look": "spar" }
```

- **`on`** is three points on the outside: the left end of the foot, the right end of the foot, both for somebody who stands outside, and a point at the height where the side ends at the latest. Only its height above the foot counts. Any tilt will do. Places on the side are `[along, up]` in metres from the first point. `thick` goes inwards.
- **What the side looks like** is told by either of two. `outline`: its corners as `[along, up]`, counter-clockwise, without a dent; with it may go `openings`, a list of `[[along, up], [along, up]]`, the lower left and the upper right corner of each. Or `model`: a finished one as in [a skin](#read-from-a-finished-model), and both are read.
- **Strips** lie along the foot, or with `"way": "up"` upright. They begin and end at the edges of the openings, so nothing is notched: the lowest and the highest place of the side, and the edges of each opening, part the room, and each room between two of them is parted into as few strips as `wide` allows, alike in width. Edges less than 1 cm apart count as one, the one further from the opening's middle. A strip under 4 cm is refused, `too narrow`. The outline's corners, as where a gable begins, part nothing.
- **`gap`** is the space between two boards, 0 to 0.005, half of it taken from each. At the outline and at openings nothing is taken. Where a board lies beside another for only a part of its length, as under a window, half the gap goes all along that edge.
- **Boards:** a strip ends at the outline, slanting if that slants, and at openings that it meets. `joints` are places on its way, counted as in `on`, at which every strip is parted too. What would be shorter than 1 cm or smaller than 1 cm² is left out. They are called `board front/0` and so on, also if there is only one, strip by strip from the foot or the left, and in a strip along its way. Grain runs along the strip.
- **Reading a model:** it is looked at from outside, square to the side, at places 1 cm apart. Where any face of it lies within 2 cm of the side, there is wall, also behind something that stands in front. Everything else is none: an opening through which one sees a far wall, and the sky. Only what lies between both ends of the foot and up to the height of `on` is read.
  - Gaps narrower than 3 cm, as between boards, are no openings, and holes from 3 to 5 cm are boarded over. The outline is the tightest one without a dent round all wall, its edges straight.
  - An opening is where the outline holds no wall, at least 5 cm wide and high. It is a rectangle along and square to the foot. It may lie at the outline, such as a door that reaches the foot. Edges are found to 2 mm where the model's are straight.
  - What stands in an opening flush with the side, such as a shut door, is read as wall. Take it out of the model first.
- **Then it is checked,** half-way between the places read: 99 of 100 must have a board where the model has wall and none where it has none, save within 1 cm of an edge. Else the message says `the boards are not where the model is`. The cooker says how many openings it found and where.
- **Refused:** a foot without length or a height of 0 (`length`), an outline with a dent or clockwise (`outline`), openings that overlap or stand out of the outline (`openings`), both or neither of `outline` and `model`, a model that isn't there (`there is no model`), one with no wall there (`no wall`), and an opening that isn't a rectangle (`not square`), also where a corner of the side is missing with a dent: one whose own rectangle is less than 95 of 100 open.

### Lumps
The fallback for things without parts of their own. What is made of boards, staves or stones is better made from those.

```json
"rock": { "lump": { "corners": [[0, 0, 0], [1, 0, 0], [0, 0, 1], [0.2, 0.8, 0.2]], "faces": [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]], "into": 14 },
          "of": "stone", "look": "stone" }
```

- **`corners`** are places in metres, **`faces`** three corners each, counted from 0, counter-clockwise for somebody outside. Without `faces` it is the hull round the corners, at least four that aren't all in one plane. **`into`** is how many chunks, 1 to 1000.
- **Only closed solids.** Refused, each with its word: `open`, where a side of a face isn't met by exactly one other face running the other way; `inside out`, where the volume comes out below 0; and `hollow or dented`, see below.
- **The cuts** are flat and go right through between two chunks. Where they lie is random, but the same text gives the same chunks, and another name of the entry gives others. The chunks are about alike in size: none is under a fifth or over three times the average. With a `grain` they are about three times as long along it as across.
- **Volumes add up:** the chunks together are as large as the lump, to a millionth of it if it has no dents.
- **A chunk is one hull.** Where the lump has a dent, its hull reaches over it. If the hulls together are over 5% larger than the lump, it is refused as `hollow or dented`; more chunks follow the dents better.
- It may have `grain`, `moves`, `row`, `mirror` and `trim` like a stick. `trim` and `moves` go with every chunk, so `moves` needs `"into": 1`, and so does `trim`; with more it is refused. Chunks are called `rock/0`, `rock/1` and so on; with a `row` the numbers go on.
- **They hold each other by `itself`:** the way of the material, a bit weaker, in place of what the table says, for two chunks of one lump. Each m² bears 0.8 of what the material bears bent, pulled and slid alike. Where the cut lies beside the grain, which is when the way through it is over 45° from the grain, it bears a twentieth of that. Two copies in a `row` hold each other as the table says. `held` overrules it as always.

### What floats
`"floats": true` beside `pieces` gives a `loose` thing what the sea needs to carry it: `float` in its `.model.ron`, upright columns that push like it does, and slices along Z for [the water around it](../../crates/eng-ocean/README.md#the-water-around-a-hull), its bow towards -Z.

- **Water stays out where it can't get in.** The wood itself pushes water aside, and so does the air that it keeps dry: up to the lowest place where the sea could run in, over the rail or through a hole in the side or the bottom. Shut in all round, all of it is dry. A gap narrower than 2 cm, or than a 150th of the thing's longest side if that is more, counts as shut, so seams do. One up to twice as wide may.
- **It says how it lies** in still water, if it stayed upright: `floats at y = 0.131, and the sea comes in at y = 0.497`, the second only if it keeps air dry that the sea could reach. Salt water, 1025 kg/m³. That level is within 1 cm of the exact one for things up to 5 m long.
- `build(text)` gives `float`: `{ columns: [{ bottom: [x, y, z], height, area }], slices: { bow, stern, count }, level, entry }`, where `bow` and `stern` are the lowest and highest Z, `level` is where it floats, and `entry` is where the sea comes in, or null. Columns may lie over each other, as with two decks that have sea between them, and together hold as much under `level` as the thing weighs.
- **No sea is drawn inside.** `float.mask`, the `interior_mask` of the `.model.ron`, is a closed volume `{ vertices, triangles }` around all air below `entry` that stays dry. Its sides are in the wood, so nothing of the sea shows between it and the planks, and it hides none outside. Null if there is no `entry`.
- What `moves` by itself has no columns of its own, but its weight counts.
- **Refused:** on something that stands on the `ground`, and `sinks`, if it weighs more than all it can push aside.

### What holds them
The cooker finds it. Two solids at most **5 mm** apart touch, and so does a piece and the ground (y = 0) if the model stands on it. Their face is all the area where they are that close, seen square to it. Where a flat side lies on another, only those two count, not what leans away beside them. Under 0.25 cm² it is none. `at` is its middle, half-way between the two, `a` is the piece that comes first in the file, and what several solids of one piece touch in one plane is one face.

**What lies between two pieces parts them,** however thin it is. Where a third one fills some of the space, the two don't face each other there: a steel plate between two stones leaves mortar only beside it. A gap of 5 to 20 mm with something in it is meant, such as a board between joist and post, and each pair is still asked by itself.

Two weak spots: where two directions are as good as each other, `toward` depends on the order in the file. And an outline with many corners is slow: 3.7 s for one with 100.

[`fastenings.json`](./fastenings.json) says what a face means. Its strengths are round numbers, in newtons: mortar as [measured](../../docs/specs/BREAKING.md#what-to-hold-it-against), a nail 5 cm deep in pine, a peg of 2 cm, the seam a guess.

| Touching | By | Bears pulled, slid |
|---|---|---|
| Stone on stone, stone on the ground | `mortar` | 80,000 and 110,000 for each m² |
| Wood whose grain crosses, by more than 45° | `iron nail`, 2 a face | 500 and 800 a nail |
| Wood beside wood, the grain alike | `seam` | 100 and 100 for each m² |
| Wood end to end, the grain alike | nothing, so it isn't in the list | |
| Anything else, such as wood without grain. Also an end that stands on another end | `weight` | 0 and 0: it pushes, never pulls |

Kinds such as wood are those of [`words.ron`](../../assets/materials/words.ron). `held`, beside `pieces`, overrules the table. Later lines overrule earlier ones:

```json
"held": [ { "a": "floor", "b": "beam", "by": "iron nail", "count": 3 },
          { "a": "post", "b": "ground", "by": "dug in", "pull": 2000, "slide": 9000 },
          { "a": "tenon", "b": "post/1", "by": "peg", "let_in": true },
          { "a": "door", "b": "post", "by": "nothing" } ]
```

- `a` and `b` are a whole entry of `pieces`, one of its pieces, or `ground`. The line counts for every face between the two, and is refused if there is none.
- `by` is a way from the table, with `count` if it goes by number. Or any other word, with `pull` and `slide` in newtons for each face.
- `nothing` leaves the faces out and allows a gap there: the two are apart on purpose. `let_in` allows them to be in each other.

### What moves
`moves` on a stick, block or turned piece makes it an object of its own, on a real hinge:

```json
"wheel": { "turned": [[0, 0.45], [0.08, 0.45]], "at": [0.7, 0.45, 0.8], "along": [1, 0, 0], "of": "elm", "look": "spar",
           "mirror": "x", "moves": { "hinge_on": "beam" } },
"stile": { "stick": [[0.1, 0.1, 0], [0.1, 1.3, 0]], "wide": 0.1, "thick": 0.05, "of": "oak", "look": "spar",
           "moves": { "hinge_on": "post", "at": [[0.03, 0.3, 0], [0.03, 1.1, 0]], "axis": [0, 1, 0], "limits": [-100, 100], "grip": 2 } }
```

- **`hinge_on`** is the piece that carries it, or an entry of `pieces`: then the one of it whose solid is nearest to the first `at`, and the first in the file of two alike. The two needn't touch. What the table finds between the moving piece and any piece of `hinge_on` is left out, as the hinge holds there.
- **`at`** lists where the hinges sit: one point, or several on one line along `axis`. One joint each. A `turned` piece needs neither: it turns about its own axis, at the middle of its length. Of all pieces of the two objects, those that the hinge is on must be the nearest to each point, by the boxes round their solids: once something comes off, the engine lets a joint go with what is nearest. Else the model is refused, and the message names the one that is nearer.
- **`axis`** is the line it turns about. `limits`, in degrees, says how far, from below or at 0 to above or at 0, and 0 is as it is drawn: above 0 is counter-clockwise for somebody whom `axis` points at. Without them it goes round and round. `grip` in N m is how hard it is to turn. `strength: { "pull": N, "bend": N m }` is what tears it off; without it nothing does.
- **What is fastened only to it goes along,** whatever holds it, `weight` too. If that leads back to a piece that stays, or to a second piece that `moves`, the model is refused, and the message says which two hold each other. `held` with `nothing` parts them. What moves may carry something that moves on it.
- **`row` and `mirror`** repeat the hinges too. In the mirror the same `limits` open the other way, as the two wings of a gate do, and two wheels have the same `axis`.
- Between two objects a gap is never a fault, but being in each other is. [Hanging in the air](#what-is-refused) is asked of each object by itself, and what moves counts as `loose`.
- **Wheels don't roll freely yet.** Their solid has 16 flat sides, not a round one. So the cart stays put without a brake on slopes of 1° to 5°, and after a push to 3 m/s it stops within 4.7 m. Its test drives all four wheels, so it doesn't notice. See [the weak spots](../../docs/LATER.md#known-weak-spots-build-nothing-new-on-these).

`build` gives `objects`: first the one that stays, called as the model, then each that moves in the file's order. Each has its `name`, `file`, `origin`, `stands`, `pieces`, `fastenings`, `mass` and `text`. `origin` is where its own [0, 0, 0] lies in the model: the first hinge, or [0, 0, 0] for the one that stays. `joints` lists `{ name, a, b, at, axis, limits, grip, strength }`, with `a` the carrier's object, `b` the moving one and `at` seen from `a`.

| | The cart | Its second wheel |
|---|---|---|
| Object in the scenario | `cart` | `cart wheel/1` |
| Files | `cart.pieces.ron`, `cart.model.ron` … | `cart_wheel_1.pieces.ron` … |
| Joint | | `cart wheel/1 hinge`, and with several `at`: `cart wheel/1 hinge 1`, `… 2` |

`cook.mjs` also writes `<name>.scenario.ron` then: all its objects and joints on flat ground, as they are drawn. It runs by itself, and is the text to copy into a scene.

**Loose by itself:** `"moves": "free"` makes a piece, with what is fastened only to it, an object without a hinge, such as a stone that lies there or a mast that only stands. The piece itself may stand on the ground: what the table finds there stays in its own list, and its object `stands` on `ground`, else it is `loose`. If it touches another piece that stands on the ground, that one stays, and the model is refused until `held` parts them with `nothing`. If nothing would be left that isn't free, the model is refused. Its `origin` is [0, 0, 0].

### Ropes
`ropes`, beside `pieces`, lists what hangs between two objects, or between one and the ground. One of the two has to be able to move:

```json
"ropes": { "stay": { "ends": [["post", [0.05, 3, 0]], ["ground", [2, 0, 0]]], "longest": 3.6, "pull": 12000, "gives": 0.03, "mirror": "x" } }
```

- **`ends`:** twice a piece, an entry of `pieces` or `ground`, and the place on it. Of an entry it is the piece whose solid is nearest to the place, and the first in the file of two alike. A place may lie in the solid or up to 5 mm from it. Further away is refused, and the message says how far.
- **`longest`** is in metres. Without it, it is as long as the two places are apart, so it is tight. Shorter than that is refused.
- **`pull`** in newtons is what tears it; without it nothing does. **`gives`** is by how much of its length it stretches just before, above 0 up to 1. It needs `pull`, and the engine takes 0.03 if it isn't there.
- **`row` and `mirror`** move the places of both ends. The names in `ends` stay, so name an entry where each copy has a piece of its own. Names go as for pieces: `stay/0`, `stay/1`.
- **Both ends on one object is refused** for now, as a rope is a joint between two. That comes with [Breaking](../../docs/specs/BREAKING.md), when a mast can be cut out of a ship.
- The checks don't look at ropes. What hangs on one is an object, so it is asked by itself whether it holds together. A rope isn't a piece and weighs nothing. The engine draws it.

In `joints` a rope is `{ name, kind: "rope", a, b, at, to, longest, strength, gives }`: `name` is the model's, a space and its own (`camp stay/0`), `a` and `b` are the objects of the first and second end, or `ground`, `at` is seen from `a` and `to` from `b`, from the ground as in the model. `strength` is `{ pull }`. `strength` and `gives` are left out if the file doesn't say them. Ropes stand after all hinges, in the file's order. In the scenario the ground is the object `the field`.

### What is refused
Never mended. A message names the kind of fault, each piece and its place. Only the first kind in this list is told, because others often follow from it.

| Fault | The message says | When |
|---|---|---|
| Count | `count` | `expect.count` says another number |
| Size, weight | `size`, `weighs` | `expect.size` or `expect.mass` says another. The mass is that of the solids, by the `density` of their materials |
| Stuck | `stuck in each other` | Two pieces share over a tenth of the smaller one, unless `let_in` |
| Gap | `gap` | Two pieces, or one and the ground, face each other 5 to 20 mm apart |
| In the air | `hangs in the air` | See below |
| Not closed | `not closed` | A line from `expect.closed.from` gets out |
| Cost | `costs` | Over `expect.most` |

- **What holds a piece up:** it lies on something held, on a face that looks up by 30° or more, or its fastenings to held pieces bear its own weight together. It begins at the ground, or for a loose thing at its heaviest group of pieces that bear each other so. Whether all of it is strong enough is another question: that check comes with step 7.
- **`expect`** is optional, and so is each line in it. Without one, nobody checks that:

```json
"expect": { "count": { "rib": [16, 20], "keel": 1 }, "mass": [450, 520], "size": [[1.4, 1.6], [0.9, 1.1], [2.3, 2.5]],
            "closed": { "from": [[0, 1, 0]], "openings": [{ "name": "hatch", "from": [-1, 2, -1], "to": [1, 2.1, 1] }] },
            "most": { "pieces": 300, "fastenings": 900, "bytes": 200000 } }
```

- `count` is by entry of `pieces`, `[least, most]` or one number. `mass` in kg, `size` along x, y and z, `bytes` of the `.pieces.ron`.
- `closed`: seen from each point of `from`, no line may leave but through an opening: a box from corner to corner, or an opening of a wall in `courses`. Gaps of up to 5 mm count as shut, and the ground is shut for what stands on it. The cooker looks past every edge of every solid, so it finds holes of a few centimetres, not each pinhole.

### How it is drawn
`cook.mjs` also writes `<name>.glb`, `<name>.astc.glb` and `<name>.model.ron`, whose `pieces` names the list. What one sees is made from the same solids. It is melted together by `look` and region, so a thousand pieces need no more draws than one.

- **Each corner knows its piece:** `uv2.x` is (s + ½) ÷ 65,536, where s = number × 40,503 modulo 65,536, and the number is the piece's place in the list. Shuffled, because the surface takes its shade from it. [`PieceList::number_at`](../../crates/eng-assets/README.md#pieces-and-what-holds-them) turns it back.
- **Regions:** up to 250 pieces are one. More are halved, across the longest side of the box round their middles, until each part is that small. A piece is never in two regions.
- **Nodes** are called `<look>_<region>_LOD<level>`, with `/` in a look as `_`, and regions counted from 0.
- **Nobody sees it, so it isn't drawn:** a side that other pieces, or the ground, cover whole at 5 mm or less. What pieces cover is kept in `<look>_<region>_hidden_LOD<level>`, which no level lists. There `uv2.y` is the number of the piece that covers it, written as in `uv2.x`. But if whatever covers it ends right at one of its edges, and nothing goes on past that edge on the other side of it either, one could see in there, so it is drawn. A side with several covers is there once for each. Take a piece out, and [the renderer adds what it covered](../../crates/eng-bevy/README.md#pieces-that-are-gone).
- **Seams stay shut:** behind each seam, 6 mm deep where the rounding ends, lies a dark strip over to the neighbour. It belongs to one of the two, or to the one whose edge it is. Where seams cross, each stone also closes the corner that its own rounding cuts off (so nothing of it reaches out into a hole). Only what touches at that very spot counts, not whether a whole side is covered.
- **Farther away less is drawn, by one rule:** a level leaves out or flattens only what is narrower than 2 dots of a picture 1,440 high, at the distance where the level begins. So a level that leaves out *w* metres begins where the whole model, *m* metres from corner to corner, is 2 *m* ÷ (1,440 *w*) pictures high (20 at most). That is the `min_screen_height` of the level before; the last one's is 0.

| Step | Drawn | Leaves out what is narrower than |
|---|---|---|
| 0 | Rounded edges, seams, all `trim` | nothing |
| 1 | Plain sides that meet in the middle of a seam, with worn edges and dark seams only coloured and lit as if they were round | 6 mm |
| 2 | Plain sides alone | 4.4 cm |
| 3 | The same | 11 cm |

- **How wide something is** counts where it looks widest, across its narrow side. A bolt's head is as wide as the whole head, however flat; a spoke is as wide as it is thick, however long. `trim` goes by that alone, and turned pieces get fewer sides where that moves their edge by no more. Wider than about 1.8 m they have 16 at every level, like their solid.
- **A step that isn't worth it is no level:** it is left out if it saves less than a tenth of the triangles of the level before. So [the wall](./wall.build.json) has three levels, which change 4.6 m and 34 m away with a lens of 50°, and `_LOD` counts those there are.

`trim`, in a stick, block or turned piece, is a list of shapes that are only drawn: bolts, spokes, rings. They have no solid and no weight, hold nothing, and go where their piece goes, through its `row` and `mirror` too.

```json
"wheel": { "turned": [[0, 0.45], [0.08, 0.45]], "at": [0.7, 0.45, 0.8], "along": [1, 0, 0], "of": "elm", "look": "spar",
           "trim": [{ "turned": [[0, 0.06], [0.03, 0.06]], "at": [0.78, 0.45, 0.8], "along": [1, 0, 0], "look": "iron" }] }
```

Each has one of `stick`, `block` and `turned` with its settings, its own `look`, and may have a `row`. No `of`, `grain` or `mirror`.

After the faults in [the list above](#what-is-refused) come three of the picture:

| Fault | The message says | When |
|---|---|---|
| Inside out, or not closed | `not a closed shape` | What is drawn of a piece, with its hidden sides, has an edge with one side only, or a volume below 0 |
| Solid elsewhere | `isn't where its solid is` | What is drawn of a piece, without `trim`, reaches over 2 cm out of its solid, or stays over 2 cm inside it |
| Cost | `costs` | Over `expect.most.triangles` at the finest level, or over `expect.most.draws`: nodes of one level |

In [`src/draw.mjs`](./src/draw.mjs), `draw(pieces, { stands, library, melted = true })` gives `{ document, levels, draws, triangles }`, where `levels` has the node names of each level, and `draws` and `triangles` a number for each. `melted: false` makes a node for each piece, to compare. `library` is the folder of surfaces. `checkDrawn(mesh, solid, name)` refuses one piece, where `mesh` is `{ p, index }` with three numbers a corner and three corners a triangle.

### Craft and age
No two pieces alike, but not by dice: [the plan](../../docs/specs/COATS.md#no-two-pieces-alike). Only what is drawn changes, never a solid, a fastening or a weight.

```json
{ "name": "wall", "stands": "ground", "craft": "rough", "age": "weathered",
  "repairs": [{ "at": [1.2, 1.5, 0], "within": 0.7 }],
  "pieces": { "stone": { "courses": { … }, "load": 30, "of": "stone", "look": "stone" },
              "lintel": { "stick": [ … ], "craft": "trade", "age": "used", "of": "oak", "look": "spar" } } }
```

- **`craft`:** `machine`, `trade` or `rough`: how even the sides are and how straight the edges. **`age`:** `new`, `used`, `weathered` or `ruin`: how far wear and dirt have gone. Both go on the model, on an entry of `pieces`, or both, and then the entry's counts. Said nowhere, they are `trade` and `used`.
- **`load`** (an entry only): how many of its pieces came in one load, 24 unless told, a whole number of 1 or more. Pieces of a load share a shade. An entry with n pieces has n ÷ `load` loads, rounded up, but never fewer than 2 if it has 8 pieces or more and its craft isn't `machine`. Each load lies together in a patch with a ragged border. Every load has at least one piece. Repaired pieces count in n.
- **`repairs`** (the model only): pieces whose middle (that of the box round them) is `within` so many metres of `at` are one load of their own for each repair and entry, and their age is one step younger, `new` at the least. Where two reach a piece, the first counts. Counted from 0. One that reaches no piece is refused: `repairs/0 reaches no piece`.
- **Too little variety is refused,** `alike`: 8 pieces or more of an entry that aren't of `machine` craft, all of one load, or on a surface that makes too little of it (the share of the shades their loads span, times the surface's `variation`, is under 0.05).
- **Trim** looks like the piece it is on.
- **In the picture** every corner has a `COLOR_0` of four bytes, the same all over a piece, in every level and where it is hidden: red is the shade of its load, 0 to 255, green the age (0, 85, 170, 255), blue the craft (0, 128, 255), and alpha 0, which tells the surface that this isn't a sail. The shades of an entry's loads are spread evenly over red in an order without a pattern, so two loads of one entry are never the same shade as long as there are 64 or fewer, and two loads are at least 80 apart if there are just two.
- The same text gives the same bytes. Another `name` of the model deals other loads.
- `draw(pieces, { …, dress })` takes what `dress(text, pieces)` of [`src/dress.mjs`](./src/dress.mjs) gives: a list with `{ load, shade, age, craft }` for each piece in the list's order, where `load` is `"<entry>/<number>"`, or `"<entry>/repair <number>"`, and the other three are the bytes above. Without `dress` all are like the defaults, and the shade is 128.
- What is torn in the game gets plain colors, so craft and age aren't carried over to the parts yet ([`torn.rs`](../../crates/eng-bevy/src/torn.rs)).

### Coats
`coats` on the model or on an entry says what lies on its pieces: [which there are, and how to say it](../../assets/coats/README.md). Trim has those of its piece. An empty list on an entry takes the model's away.

- **One surface with two lists of coats is two materials,** so two draws for each region. A material is called `surface:<look>`, and with coats `surface:<look>+<coat>+<coat>`, in the list's order. A coat with an amount under 1 is written `<coat>:<amount>`, one that lies on another `<coat>@<other>`, both `<coat>:<amount>@<other>`. Nodes are called the same way, with each of `/`, `+`, `:`, `@` and `.` as `_`.
- **The cooked model's materials** have `coats` in their extras, beside `surface`: `{ foot, list }`, where `foot` is the lowest place of the thing in metres, and `list` has for each coat `{ color, roughness, metal, hides, levels, patchy, size, soft, where, amount, on }`, `where` always with all eight of its numbers, and `on` the other's place in the list, counted from 0, or -1. `about` and the name stay out. Materials without coats don't have `coats`.
- `coatsOf(text, pieces, folder)` of [`src/coats.mjs`](./src/coats.mjs) gives the list for each piece in the list's order, `{ name, amount, on }` each, `on` a name or `null`, without those of amount 0. `folder` is `assets/coats` unless told. `draw(pieces, { …, coats })` takes it. `readCoat(folder, name)` reads and checks one file, and `listCoats(folder)` gives the names that there are, sorted.

**One picture sheet** of a model, with the real renderer: whole, pulled apart, by material, what hangs on what, from 2.5 m, and with a piece missing from 10, 80 and 300 m. If anything `moves`, also with its hinges turned. Look at it after every change of a `.build.json`.

```sh
node tools/cooker/cook-surfaces.mjs                                  # once
node tools/cooker/sheet.mjs tools/cooker/wall.build.json [stone/57]  # out/sheet/wall/sheet.jpg
```

## Surfaces
Materials named `surface:<name>` share the scans of a library instead of carrying their own pictures: see [`assets/surfaces/`](../../assets/surfaces/README.md). A recipe names the library with `surfaces: { from, link }`, and `cook-surfaces.mjs` cooks it.

`make-detailed-ship.mjs` dresses the test ship with planks, copper plates, guns, a rig and sails. One gun, at the fourth port from the bow to starboard, is finished for close pictures. Her collisions, floating and dry inside come from the plain ship, through the recipe's `shapesFrom`, and a test checks that they are the same. She isn't committed (19 MB), so make her first. The sails settle once in a steady wind while she is made: `WIND_FROM` in `src/rig.mjs` turns wind, yards and sails together. The spars follow Steel's proportions of 1794, taken from a [transcription by a model builder](https://modelshipworld.com/topic/13503-mast-lengths-and-their-above-deck-heights-for-hmb-endeavour/page/3) and not from the book. Mast heights are our own. Nothing above the plain ship's masts can be collided with.

```sh
npm run detailed-ship   # in tools/cooker; two minutes the first time
cargo xtask shot tools/cooker/detailed-ship.scenario.ron --light morning --wet 0.8
```

| Level | Triangles | Used up to, in a 45° picture |
|---|---|---|
| 0 | 279,000 | 59 m coming closer, 65 m going away |
| 1 | 103,000 | 106 m coming closer, 116 m going away |
| 2 | 36,000 | any distance |

A level is kept until she is 10% past its limit, which is why the two differ.

- `shapesFrom`: a plainer model of the same ship, for everything under `ship`. Decoration then can't change how she floats or is walked in.

### The shore
`make-shore.mjs` generates the shore of the ship-and-shore scene: `shore` (ground above and under water, scrub), `rocks` (the rocks on the hills), `beach` (pebbles, grass, weed, driftwood, gear, and the finer rocks and scrub near the house) and `boathouse`. `npm run shore` makes and cooks them, and `shore.scenario.ron` shows them without the ship. One function, `ground(x, z)`, gives the picture, the collisions and `out/shore/shore.heights.json`.

| | Level 0 | Level 1 | Level 2 |
|---|---|---|---|
| shore | 33,000 | | |
| rocks | 12,500 | | |
| beach | 153,000 | 37,000 | 4,300 |
| boathouse | 61,000 | 6,900 | 3,200 |

For things that stand still, `solids` beside `source` gives collisions, in the same form as a ship's. `ground` gives them a height map instead: `{ "file", "spacing", "low", "high", "at" }`, a PNG with 16 bits of grey beside the recipe (see [`eng-assets`](../../crates/eng-assets/README.md)). `at` is the middle of the map. Rocks belong in a model of their own.

## Good to know
- Mipmaps are averaged as light, normals keep their length, and cut-outs (`MASK`) keep their density.
- Texture sides are rounded to multiples of 4, which Bevy needs.
- Refused, with advice: Draco, textures that are already GPU-compressed, more than 4 joints per vertex, more than 256 joints or face shapes.
- A 2K texture takes about 6 s on 4 cores.

- Kept as they are: notes (`extras`) on nodes, meshes and materials, names of face shapes, tangents, vertex colors and every set of texture coordinates.

## Checks in Bevy
`load-check` is a small Bevy program. The first build takes long.

```sh
cargo run -p cooker-load-check -- poses x.model.ron x.poses.json   # x.poses.json comes from `cook.mjs --poses`
cargo run -p cooker-load-check -- draw x.model.ron --eye 1,1.5,-3 --at 0,1,0 --lod 1 --clip walk --time 0.3
```

## Test models
- Made of pieces, as `.build.json`: `wall`, `cart`, `gate`, `shed`, `held-post` and `ship-mast`. The mast is the ship's main mast on land: [the same outline within a pixel of 2 cm, and the same 17 ropes](./test/ship-mast.test.mjs). Its ratlines and its foot inside the hull aren't there. Two things in it are only drawn: the topmast shrouds, as both ends are on the mast, and one cross-tree that touches nothing on the old mast either. The lower shrouds pass through plank 1 of the platform.
- `make-character.mjs`: 32 joints, 2 animations, 30 face shapes, 3 detail levels, 5 textures, meshopt and quantization.
- `make-ship.mjs`: a 30 m brig with gun ports, two decks, a hatch and a ladder.

The cooked results are in `assets/cooked/`. After changing a generator or the cooker, run `npm run commit-assets` here; a test fails if you forget.
