# Ways to build: a pressure test

Trial and pictures: `ways.py`, `check.py`, `recipes/`, `picture.png`, numbers in `out/`.
Links marked (S) were read only as a search summary. (R) = I read the page. (G) = my general knowledge, not looked up.

## 1. Verdict

**The claim "two general ways cover most things" is half true.**

- True, and better than claimed: a skin on a frame and a stacked wall are **the same job**. Ribs, planks, plates, studs, joists, boards, bricks, barrel staves and arch stones are all *rows laid on a surface*. One piece of code laid all of them. Only numbers differ.
- False: that this is enough. Four more jobs are needed: **sticks between points** (truss, crane, chair), **one solid** (cannon, casting, rock), **putting finished things together** (guns into ship, jib onto mast), and **surfaces made from other surfaces** (a deck inside a hull).
- Missing from the plan altogether: **the meetings**. Laying rows is easy. Corners, ridges, narrow bows and beam ends are where the trial failed, every time. That is where the work is.
- Not covered: pressed sheet (car body), loose rubble, cloth and rope. Rope and sails belong to other systems.

**Not shown by this trial:** nothing was simulated or broken. It proves pieces, contacts and gaps. It does not prove that the thing stands up.

## 2. How things are really made

| Thing | Main parts and order | What carries the load | What joins it | How it fails | Source |
|---|---|---|---|---|---|
| Clinker rowing boat | Keel, stem, sternpost. **Planks next**, each lapping the last. Ribs and seats after | The planks are the shell; light ribs stiffen | Copper rivets through the lap | Lap opens, plank splits along the grain (G) | (R) [Clinker](https://en.wikipedia.org/wiki/Clinker_(boat_building)) |
| HMS Victory | Keel, stem and stern, ribs bolted flat then raised, keelson, planks out and in, beams, knees, decks | Hull as one long beam; ribs hold shape; beams hold sides apart | Bolts, wooden pins, knees | Joints work loose, ends droop, planks smash (G) | Order: repo `docs/research/victory-timbers.md`. (S) [Carvel](https://en.wikipedia.com/wiki/Carvel-built) |
| Steel ship | Plates and stiffeners made into panels, panels into blocks, blocks joined (G). Cross framing: ribs 61–91 cm apart. Long framing: heavy webs about 3.7 m apart, many light stringers | Hull as a long beam; bulkheads keep shape | Welds, earlier rivets | Plate buckles, dents, tears; cracks run | (R) [Framing](https://en.wikipedia.org/wiki/Longitudinal_framing), (S) [Frames](https://www.marineinsight.com/naval-architecture/understanding-frames-in-ships/) |
| Timber house | Sill, joists, floor, plates and studs, next floor, rafters, boards | Studs down; boards stop it leaning | Nails, straps | **At the connections**, not in the wood | (S) [Wall framing](https://www.finehomebuilding.com/project-guides/framing/how-it-works-wall-framing), (S) [Load path](https://basc.pnnl.gov/resource-guides/continuous-load-path-provided-connections-roof-through-wall-foundation) |
| Brick house | Footing, courses, lintels over holes, floors set in, roof | Walls, only by pushing down | Mortar and overlap | Stepped cracks, wall falls outward | (G) |
| Steel tower | Columns, beams, bracing, floor slabs, hung outer wall | Frame only; the wall carries nothing | Bolts, welds | Joints, column buckling, fire | (G) |
| Concrete building | Forms, steel bars, pour, floor by floor | Columns, slabs; steel takes pull | One pour, bars run through | Column punches through slab, then floors fall in turn | (S) [Collapse overview](https://www.engr.psu.edu/ae/thesis/failures/MKP/failures/failures.wikispaces.com/Progressive_Collapse_Overview.html) |
| Stone arch, vault, castle | Wooden support first, stones, keystone, support out. Castle walls: two faces with rubble between (G) | Push only, along a line inside the stone | Weight; mortar hardly matters | Four hinges open, then it folds | (S) [Line of thrust](https://en.wikipedia.org/wiki/Line_of_thrust) |
| Truss bridge | Chords, posts, diagonals, floor beams, deck | Each stick pulls or pushes | Joint plates | I-35W fell by joint plates that were too thin | (S) [NTSB](https://www.dot.mn.gov/i35wbridge/pdf/ntsb-report.pdf) |
| Tower crane | Base, mast sections, turning ring, top, jibs, weights, ties | Lattice; balance of weights | Bolts, pins | Bolts at the ring; climbing collar | (S) [SafeWork](https://www.safework.nsw.gov.au/safety-alerts/safety-alerts/tower-crane-collapse), (S) [OSHA](https://www.osha.gov/sites/default/files/2019-12/2008_r_02.pdf) |
| Wooden cart | Hub, spokes, rim pieces, hot iron tyre; axle, bed, sides | Wheel squeezed by its tyre | Tenons and the shrunk tyre | Spokes loosen as wood dries (G) | (S) [Wheelwright](https://en.wikipedia.org/wiki/Wheelwright) |
| Barrel | Staves stood in a hoop, heated, bent, hooped, groove cut, heads in | Staves press on each other | Hoops only: no nails, no glue | Hoop off: it falls apart | (S) [Cooperage](https://nh.gov/folklife/learning-center/traditions/cooperage.htm) |
| Airliner body | Skin panels with stringers, clipped to round frames, sections joined | The skin, kept from buckling | Rivets, clips | Crack from rivet to rivet (G) | (S) [Patent](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/8038099) |
| Car body | Pressed sheets, floor, sides in a jig, roof | Folded sheet boxes | 3,000–5,000 spot welds | Folds up, welds pop | (S) [Body in white](https://en.wikipedia.com/wiki/Body_in_white) |
| Cannon | Cast in one, bored; carriage of a few thick timbers | One solid | Iron pins and straps | Bursts; carriage splits | (G) |
| Rock | None | Itself | None | Splits along flaws | (G) |
| Chair | Legs, rails, seat, back | The joints, in bending | Tenon and glue | A joint loosens, then a leg snaps | (G) |

Three lessons for the design:

1. **Most things fail where parts join.** So joints must be written in the recipe, not guessed.
2. **Real order and "who gets cut" are different.** A clinker boat is planked before its ribs. The recipe lists parts in the order they give way.
3. "Box-like" things are not boxes. A house is five or six surfaces, each framed and clad.

## 3. The smallest set that worked

| Way | In plain words |
|---|---|
| **A. Rows on a surface** | Lay strips along or across a surface: spaced apart or edge to edge, whole or in lengths, in front of or behind another part |
| **B. Sticks between points** | A stick, a row of sticks, or a braced lattice |
| **C. One solid** | Turned, a block, or a rough lump |
| **D. Put together** | Place another finished recipe, with a pin, hinge or rope |

Surfaces are named first. A surface comes from curves (hull, barrel, plane), from a flat outline (wall, roof), or **from another surface** (a deck or bulkhead cut out of a hull).

One rule does most of the work: **what comes later gives way to what is already there.** It cut studs under window heads, planks round gun ports and plane frames over stringers. None of these has its own code.

| Thing | A rows | B sticks | C solid | D together | What does not fit |
|---|---|---|---|---|---|
| Rowing boat | yes | edge pieces | | | |
| Victory | yes | keel, masts | guns | yes | Narrow bow planks, carved work, ropes, sails |
| Steel ship | yes | edge pieces | shafts | turrets | Doubly curved plates; dents |
| Timber house | yes | ridge, stairs | | yes | Angled cuts |
| Brick house | yes | lintels | | | Bond at odd corners |
| Steel tower | floors, outer wall | yes | | yes | Joint plates |
| Concrete building | slabs | beams, columns | yes | | Bars inside |
| Arch, tower | yes | | | | Crossed vaults; **rubble fill** |
| Truss bridge | deck | yes | | | Joint plates |
| Tower crane | | yes | ring, weights | yes | |
| Cart | bed, sides | shafts | hub | wheels | Repeat round an axle |
| Barrel | yes | | heads | | |
| Airliner | yes | | engines | wings | Clips |
| **Car body** | poorly | | | yes | **Pressed sheet: take it from a model** |
| Cannon | | | yes | yes | |
| **Rock** | | | yes | | Only cut into cells, for breaking |
| Chair | seat | yes | | | |

**Is a tree right?** Nearly. It is a tree of things within things (crane > jib > braces). But parts also need to look sideways: deck beams line up with the hull's webs. So: *a tree for what belongs to what, plus references that may only point backwards in the list.* No loops, no solver.

**Compared with other systems** (S for the grammars and IFC, G for the rest)

| System | Borrow | Leave |
|---|---|---|
| Building grammars, CityEngine ([paper](https://course.khoury.northeastern.edu/cs5150f14/readings/muller_buildings.pdf)) | Splitting a face into rows and openings | Rule languages. Weak on curves, and they make looks, not joints |
| Houdini node graphs | Each step's output feeds the next | A graph editor. A list in order is enough for an agent |
| Building models, IFC ([doc](https://ifc43-docs.standards.buildingsmart.org/IFC/RELEASE/IFC4x3/HTML/lexical/IfcRelDecomposes.htm)) | Whole/part, openings as their own things, joints as their own things | Hundreds of classes. "Wall" and "beam" as types are what we must avoid |
| Ship design tools | Frame stations, stringers by spacing, plates by rows | Fair-curve tools, plate nesting |
| Parametric CAD | Named sizes that others refer to | Constraint solvers |

## 4. From a wish to a thing

1. **The agent** looks up real sizes and writes the recipe text, with what it *expects*: weight, size, counts.
2. **The tool** lays the pieces and joints. No guessing.
3. **The checks** list faults by part name and place.
4. **The pictures**: outside, cut open, faults in red.
5. **The agent** mends the text and repeats. The tool never mends anything silently.

**What makes the text reliable to write.** I wrote 16 recipes. Typed positions were the main source of mistakes: five recipes had gaps or clashes of 1 to 14 cm (house wall, brick corner, crane ring, cannon, steel deck). So:

- Say "behind the planks", "on the ribs", "lined up with the webs". Avoid typing depths.
- Metres everywhere, one meaning per word, unknown words are errors.
- Every part names its material and what holds it.
- **State expected counts.** The checks missed my worst bug (section 5); a count caught it.

**Three recipes in full** are at the end: boat (21 lines, 61 pieces), steel hull (26 lines, 136), house (46 lines, 944).

**What Victory needs beyond them:** lines for bow and stern (15–20 curves), three gun decks and four lighter ones, port rows, keelson, riders, knees, wales thicker than other planks, hatches, stern galleries, rails, rudder, channels, and separate recipes for gun, mast, yard, boat, capstan. My estimate: 35–45 parts and **250–350 lines**, about six to eight times the house. The unknown is not length. It is the bow and stern.

**One path for shape?** Yes. `mould.py` (17 lines) read a finished ship's triangles into the same table of curves a person would type. Everything after was identical. It works for one clean closed outline per slice. Rails, sterns and separate parts need the mould's harder work.

## 5. The trial

The code has no word for any kind of thing. I wrote it for a boat and a wall only, then **froze it** and fed it 12 other recipes, text only. The last two, the ship from a model and the big ship, came later, on the changed code.

**First run on frozen code**

| Result | Things |
|---|---|
| Clean at once | Barrel, arch, truss bridge, chair |
| Failed by the code | Steel hull: 48% of shell open, 20 beams hanging on nothing. Plane: skin 100% open, 48 stringers loose. Round tower: 21 clashes at its seam. Concrete: beams through columns. House: 65 clashes (a bug). Brick: corner could not be bonded |
| Failed by my text | Crane jib loose, cannon barrel floating 1 cm, brick walls 1 cm apart |

**What the code needed: 31 changed or new lines (240 to 258).**

1. Wide plates must bend across as well as along.
2. A closed loop has no first and last row.
3. Rows can line up with a part on another surface.
4. Sticks are cut where they pass through something.
5. Bricks can tooth into a corner.
6. Steel frames stand upright, not square to the skin.
7. Curved decks are followed in short steps.
8. Two bugs mended.

Every change was general. None names a thing. But seven new needs from 12 things says **more will come**.

**After the changes**

| Thing | Pieces | Loose | Clashes (big) | Skin open | Still wrong |
|---|---|---|---|---|---|
| Rowing boat | 61 | 0 | 2 (0) | 0.25% | 4 of 16 planks need a board twice as wide |
| Steel hull | 136 | 0 | 0 | **5.6%** | Gaps of up to about 2 cm at the tight curve of the bilge |
| House wall | 68 | 0 | 0 | 0% | |
| House | 944 | 0 | 3 (0) | 0% | **Open notch along the ridge**, 4 stubs |
| Plane body | 229 | 0 | 44 (0) | 0.27% | 5.5 t for 12 m: far too heavy |
| Brick corner | 881 | 0 | 0 | 1.6% | 16 stubs |
| Round stone tower | 420 | 0 | 0 | 0% | 1 sliver |
| Barrel | 30 | 0 | 0 | 0% | Heads are one disc |
| Arch | 43 | 0 | 0 | | |
| Truss bridge | 129 | 0 | 0 | | 424 t of steel: solid bars, no joint plates |
| Tower crane | 230 | 0 | 1 (0) | | |
| Concrete frame | 84 | 0 | 0 | 0% | No bars inside |
| Chair | 16 | 0 | 0 | | |
| Cannon | 10 | 0 | 0 | | |
| Ship from a finished model | 1,037 | 0 | 29 (**19**) | 0% | Inner planks cross at bow and keel |
| 57 m three-decker | 4,620 | 0 | **615 (42)** | up to 0.2% | See below |

"Clash" is over 2% of the smaller piece, "big" over 10%. "Open" allows 5 mm, so **finer gaps are not seen**. In the first run it allowed 1 mm; I loosened it to match the 5 mm used for touching, which flatters the numbers a little: with the looser check the frozen code still leaves 45% of the steel shell and 100% of the plane skin open. "Loose" means not touching within 5 mm; it does not mean strong.

**The big ship is the honest result.** Amidships it is good (see the slice in the picture). At bow and stern it is not: ribs swell from 0.76 to 1.84 m wide, planks shrink to slivers of a few millimetres, and 175 deck planks need boards twice as wide. Real shipwrights turn the end ribs and stop some planks short. The code can do neither.

Counts against the repo's timber research, written before this recipe:

| | Mine | Research | Why |
|---|---|---|---|
| Outside planks | 1,056 | 1,300 | No upper works |
| Inside planks | 940 | 850 | Also laid behind decks |
| Deck planks | 1,563 | 2,450 | Four decks only |
| Beams | 129 | 290 | Four decks only, and each beam one piece |
| Ribs | 578 | 935 | No split timbers at ports or ends |

These agree in size, not closely. The "why" column is my reading, not tested.

**The most useful failure.** Change 7 silently dropped 81 of 129 deck beams. No loose pieces, no new big clash, skin closed: *every check passed*. I saw it only because a count changed. I then fixed it. Checks need "asked for" against "laid", and planted faults to prove they work.

**The picture, looked at hard.** The boat, house and barrel read as real. The steel hull has faint open seams. The plane's end is an open ring. The ports of the big ship do not follow its decks well. The ship from a model has no stern. The cannon's carriage is a sketch.

## 6. Fit with Breaking

- Every piece is made of simple six-sided cells with a material, a row direction (so a grain) and a named fastening. That is what Breaking needs, and what the pieces list in `MODELS.md` can hold. The recipe should **write that list**, not replace it.
- **Bent pieces** are several cells. Breaking must treat them as one piece that can snap between cells.

| Kind | Pieces | Join | Behaves as |
|---|---|---|---|
| Nailed, riveted, pinned | As built | Point fastenings | Works today in the plan |
| **Welded steel** | Plates and stiffeners | Seam as strong as the plate | Needs dent and tear. **Until then steel will look wrong** |
| **Poured concrete** | Cells of one pour | Full strength in push, weak in pull, plus "steel through" that still holds after the crack | Cracks, hangs on its bars |
| **Cast iron, rock** | One solid | None | Cut into cells only when hit hard |
| **Pressed by a hoop or weight** (barrel, arch) | As built | Touch only, no pull | Falls apart when the hoop or stone goes. A very good test |

- **Weight:** steel bars and plane frames are hollow or L-shaped in reality. As solid bars they came out far too heavy. Each stick needs a "kg per metre" and a strength, while its shape stays a simple bar.

## 7. The design I would stand behind

> Recipe text (surfaces, then parts in order) → one builder with four ways → the pieces list we already planned → checks and pictures → Breaking.

No ship, house or plane in the code. Finished recipes become a library an agent copies from. "Material" is a word in the recipe, but note: **changing wood to steel is not enough**. Sizes, spacing and joints change with it, so a steel boat is another recipe.

### Steps

Lines are for engine code with its tests, my estimate from the trial. Each fits one agent and one pull request.

| # | Step | Lines | Right answer known beforehand |
|---|---|---|---|
| 1 | Recipe reader: words, units, references only backwards | 250 | 12 broken recipes give 12 named errors |
| 2 | Surfaces: curves, flat outline, deck or bulkhead cut from another, openings | 400 | Area of a cylinder, cone and gable; width of a deck in a round hull |
| 3 | Rows, and "later gives way" | 500 | Studs and bricks counted by hand; brick volume equals wall volume less the window |
| 4 | Checks: loose, clash, gap, stub, **asked against laid**, expected counts | 450 | 10 planted faults, all found; the 81 lost beams among them |
| 5 | Sticks, lattice, solids, placing other recipes | 350 | Truss length by hand; volume of a cylinder; crane balance point |
| 6 | **Meetings**: cut one piece by the face of another | 400 | Ridge at 40 degrees closes to 1 mm; cut volume by hand |
| 7 | House and barrel into Breaking | 300 | Ground carries exactly the weight; hoop off, barrel falls apart |
| 8 | **Narrow ends**: rows stop short, ribs turn, cells follow the curve | 500 | Rows on a cone and a ball: no row outside its width limits, gap under 1 mm |
| 9 | Mould: triangles to the same curves | 300 | Boat from text, melted, read back within 1 cm, same counts |
| 10 | Kinds of joint and kg per metre: weld, pour with steel through, touch only | 300 | Table weight of a steel section; arch stands, then folds when a foot moves |
| 11 | Big ship recipe | text | Counts within a quarter of the research, no big clashes |

About 3,750 lines. After step 7 the owner can ask for a house, tower, crane, bridge, barrel or cart. Steps 8 to 11 are the price of ships.

### About 80–90% of the value at a small part of the cost

- Do steps 1 to 5 and 7, about 2,250 lines. Hide the ridge under a cap, as builders do.
- For ships, build the middle from the recipe and take bow and stern from the model as solid lumps, until step 8.
- Leave out: a rule language, a node editor, constraint solving, automatic strength design, joint plates, carved work, clips, pressed sheet, fitting plank shapes to real boards, more than one bond for bricks.
- Fastenings are marks and strengths, never pieces.

That is my judgement, not a measurement.

### When to stop

- **After step 5:** write five recipes nobody planned for. If more than two need changed code, stop and rethink the ways.
- **After step 7:** if the house does not stand and break believably, stop. More shapes will not help.
- **In step 8:** if two attempts still leave big clashes at the bow, keep the lumps for good.
- **Any time** a kind of thing gets its own branch in the code: stop.

## 8. Biggest doubts

1. **Nothing here has been simulated.** 4,620 pieces and 30,000 cells may be too many at once. Contacts within 5 mm are not strength.
2. **Meetings may grow without end.** Seven new needs from 12 things. I expect more from vaults, dormers and turrets.
3. **I wrote both the code and the recipes.** Another agent, given only the word list, is the real test of "writes it reliably".
4. **Bow and stern are unsolved**, and Victory depends on them.
5. **Steel without dents** will disappoint for a battleship.
6. Much of the table in section 2 rests on search summaries or my own knowledge.

## Three recipes in full

### boat
```json
{ "name": "rowing boat, clinker, 4.2 m", "stands": "loose",
  "expect": { "kg": [80, 190], "size": [1.6, 1.0, 4.4] },
  "sheets": {
    "hull": { "mirror": "x", "sections": [
      { "at": 0.0, "points": [[0.02, 0.10, -2.02], [0.02, 0.35, -2.14], [0.02, 0.80, -2.18]] },
      { "at": 0.5, "points": [[0.02, 0.05, -1.6], [0.12, 0.14, -1.6], [0.27, 0.40, -1.6], [0.38, 0.72, -1.6]] },
      { "at": 1.2, "points": [[0.02, 0.05, -0.9], [0.30, 0.10, -0.9], [0.53, 0.28, -0.9], [0.67, 0.64, -0.9]] },
      { "at": 2.1, "points": [[0.02, 0.05, 0.0], [0.42, 0.08, 0.0], [0.67, 0.24, 0.0], [0.77, 0.60, 0.0]] },
      { "at": 3.2, "points": [[0.02, 0.05, 1.1], [0.36, 0.10, 1.1], [0.60, 0.28, 1.1], [0.70, 0.62, 1.1]] },
      { "at": 4.1, "points": [[0.02, 0.08, 2.0], [0.20, 0.16, 2.0], [0.42, 0.36, 2.0], [0.52, 0.70, 2.0]] } ] },
    "stern": { "slice": { "of": "hull", "at": 4.06, "behind": "planks" }, "in": [0, 0, -1] },
    "seats": { "slice": { "of": "hull", "level": 0.42, "behind": "ribs", "from": [0.7, 3.8] } } },
  "parts": [
    { "name": "keel", "edge": ["hull", "v0"], "move": [0, -0.02, 0], "wide": 0.04, "thick": 0.09, "of": "oak" },
    { "name": "stem", "edge": ["hull", "u0"], "move": [0, 0, -0.02], "wide": 0.04, "thick": 0.07, "of": "oak" },
    { "name": "planks", "on": "hull", "along": "u", "wide": 0.13, "lap": 0.02, "thick": 0.012, "of": "larch",
      "joined": "copper rivets", "closed": true },
    { "name": "ribs", "on": "hull", "along": "v", "every": 0.22, "from": 0.35, "to": 3.95, "wide": 0.025, "thick": 0.018,
      "behind": "planks", "of": "ash", "joined": "copper rivets" },
    { "name": "transom", "on": "stern", "along": "v", "wide": 0.16, "thick": 0.025, "of": "oak", "joined": "screws" },
    { "name": "seats", "on": "seats", "along": "v", "at": [0.5, 1.5, 2.5], "wide": 0.22, "thick": 0.025, "of": "larch", "joined": "screws" } ] }
```

### steel_hull
```json
{ "name": "steel tug hull, 24 m, longitudinal framing", "stands": "loose",
  "expect": { "kg": [25000, 90000] },
  "sheets": {
    "hull": { "mirror": "x", "upright": true, "sections": [
      { "at": 0,  "points": [[0.0, 0.3, -12.0], [0.0, 1.5, -12.4], [0.0, 3.0, -12.9]] },
      { "at": 2,  "points": [[0.0, 0.0, -10], [0.5, 0.25, -10], [0.95, 1.4, -10], [1.5, 3.0, -10]] },
      { "at": 5,  "points": [[0.0, 0.0, -7], [1.5, 0.12, -7], [2.2, 0.9, -7], [2.6, 3.0, -7]] },
      { "at": 9,  "points": [[0.0, 0.0, -3], [2.5, 0.05, -3], [2.95, 0.5, -3], [3.1, 3.0, -3]] },
      { "at": 17, "points": [[0.0, 0.0, 5], [2.5, 0.05, 5], [2.95, 0.5, 5], [3.1, 3.0, 5]] },
      { "at": 24, "points": [[0.0, 1.2, 12], [1.6, 1.25, 12], [2.3, 1.6, 12], [2.6, 3.0, 12]] } ] },
    "deck":       { "slice": { "of": "hull", "level": 2.999 }, "in": [0, 1, 0] },
    "under deck": { "slice": { "of": "hull", "level": 2.98, "behind": "webs", "from": [1.5, 24] } },
    "bulkhead 1": { "slice": { "of": "hull", "at": 4.8, "behind": "webs", "top": 2.83 } },
    "bulkhead 2": { "slice": { "of": "hull", "at": 12.0, "behind": "webs", "top": 2.83 } },
    "bulkhead 3": { "slice": { "of": "hull", "at": 19.2, "behind": "webs", "top": 2.83 } },
    "transom":    { "slice": { "of": "hull", "at": 23.99, "behind": "plates" }, "in": [0, 0, -1] } },
  "parts": [
    { "name": "stem bar", "edge": ["hull", "u0"], "move": [0, 0, -0.03], "wide": 0.02, "thick": 0.08, "of": "steel", "joined": "weld" },
    { "name": "plates", "on": "hull", "along": "u", "wide": 1.5, "long": 6, "shift": 0.5, "thick": 0.01, "of": "steel", "joined": "weld", "closed": true },
    { "name": "stringers", "on": "hull", "along": "u", "every": 0.6, "margin": 0.15, "wide": 0.012, "thick": 0.12, "behind": "plates", "of": "steel", "joined": "weld" },
    { "name": "webs", "on": "hull", "along": "v", "at": [2.4, 4.8, 7.2, 9.6, 12, 14.4, 16.8, 19.2, 21.6], "wide": 0.012, "thick": 0.3, "behind": "plates", "of": "steel", "joined": "weld" },
    { "name": "bulkheads", "on": ["bulkhead 1", "bulkhead 2", "bulkhead 3"], "along": "v", "wide": 1.0, "thick": 0.008, "of": "steel", "joined": "weld" },
    { "name": "bulkhead stiffeners", "on": ["bulkhead 1", "bulkhead 2", "bulkhead 3"], "along": "u", "every": 0.6, "wide": 0.01, "thick": 0.1, "behind": "bulkheads", "of": "steel", "joined": "weld" },
    { "name": "transom", "on": "transom", "along": "v", "wide": 1.0, "thick": 0.01, "of": "steel", "joined": "weld" },
    { "name": "deck plates", "on": "deck", "along": "u", "wide": 1.5, "long": 6, "shift": 0.5, "thick": 0.008, "of": "steel", "joined": "weld", "closed": true },
    { "name": "deck beams", "on": "under deck", "along": "v", "with": "webs", "wide": 0.012, "thick": 0.15, "of": "steel", "joined": "weld" } ] }
```

### house
```json
{ "name": "two-storey timber house, 8 x 6 m", "stands": "fixed",
  "expect": { "kg": [6000, 60000] },
  "sheets": {
    "ground": { "flat": [[0, 0, 0], [8, 0, 0], 6], "up": [0, 0, 1], "in": [0, -1, 0] },
    "front 1": { "flat": [[0, 0, 0], [8, 0, 0], 2.4], "in": [0, 0, 1], "openings": {
        "door": { "along": [3.6, 4.5], "up": [0, 2.05] },
        "window": { "along": [1.2, 2.4], "up": [0.9, 2.05], "count": 2, "every": 4.4 } } },
    "back 1":  { "flat": [[0, 0, 6], [8, 0, 6], 2.4], "in": [0, 0, -1], "openings": {
        "window": { "along": [1.2, 2.4], "up": [0.9, 2.05], "count": 2, "every": 4.4 } } },
    "left 1":  { "flat": [[0, 0, 0.12], [0, 0, 5.88], 2.4], "in": [1, 0, 0] },
    "right 1": { "flat": [[8, 0, 0.12], [8, 0, 5.88], 2.4], "in": [-1, 0, 0] },
    "middle 1": { "flat": [[0.12, 0, 2.94], [7.88, 0, 2.94], 2.4], "in": [0, 0, 1], "openings": { "door": { "along": [1, 1.9], "up": [0, 2.05] } } },
    "floor":   { "flat": [[0, 2.6, 0], [8, 2.6, 0], 6], "up": [0, 0, 1], "in": [0, -1, 0], "openings": {
        "stairs": { "along": [4.0, 7.0], "across": [3.3, 4.2] } } },
    "front 2": { "flat": [[0, 2.622, 0], [8, 2.622, 0], 2.4], "in": [0, 0, 1], "openings": {
        "window": { "along": [1.2, 2.4], "up": [3.5, 4.7], "count": 3, "every": 2.2 } } },
    "back 2":  { "flat": [[0, 2.622, 6], [8, 2.622, 6], 2.4], "in": [0, 0, -1], "openings": {
        "window": { "along": [1.2, 2.4], "up": [3.5, 4.7], "count": 2, "every": 4.4 } } },
    "left 2":  { "flat": [[0, 2.622, 0.12], [0, 2.622, 5.88], 2.4], "in": [1, 0, 0] },
    "right 2": { "flat": [[8, 2.622, 0.12], [8, 2.622, 5.88], 2.4], "in": [-1, 0, 0] },
    "left gable":  { "flat": [[0, 5.022, 0.12], [0, 5.022, 5.88], [[0, 0.1], [2.88, 2.517], [5.76, 0.1]]], "in": [1, 0, 0] },
    "right gable": { "flat": [[8, 5.022, 0.12], [8, 5.022, 5.88], [[0, 0.1], [2.88, 2.517], [5.76, 0.1]]], "in": [-1, 0, 0] },
    "roof front": { "flat": [[0, 4.77, -0.3], [8, 4.77, -0.3], 4.28], "up": [0, 0.643, 0.766], "in": [0, -0.766, 0.643] },
    "roof back":  { "flat": [[0, 4.77, 6.3], [8, 4.77, 6.3], 4.28], "up": [0, 0.643, -0.766], "in": [0, -0.766, -0.643] } },
  "parts": [
    { "name": "slab", "on": "ground", "along": "u", "wide": 1, "long": 1, "shift": 1, "thick": 0.2, "of": "concrete", "joined": "one pour" },
    { "name": "plates 1", "on": ["front 1", "back 1", "left 1", "right 1", "middle 1"], "along": "u", "at": [0], "far": [0, 0.045], "wide": 0.045, "thick": 0.12, "of": "spruce", "joined": "nails" },
    { "name": "frames 1", "on": ["front 1", "back 1", "middle 1"], "round": "all", "wide": 0.045, "thick": 0.12, "head": 4, "of": "spruce", "joined": "nails" },
    { "name": "studs 1", "on": ["front 1", "back 1", "left 1", "right 1", "middle 1"], "along": "v", "every": 0.6, "wide": 0.045, "thick": 0.12, "of": "spruce", "joined": "nails" },
    { "name": "rims", "on": "floor", "along": "u", "at": [0], "far": [0], "wide": 0.045, "thick": 0.2, "of": "spruce", "joined": "nails" },
    { "name": "stair frame", "on": "floor", "round": "stairs", "sides": "full", "wide": 0.045, "thick": 0.2, "of": "spruce", "joined": "nails" },
    { "name": "joists", "on": "floor", "along": "v", "every": 0.4, "wide": 0.045, "thick": 0.2, "of": "spruce", "joined": "nails" },
    { "name": "floor boards", "on": "floor", "along": "u", "wide": 0.15, "long": 4, "ends_on": "joists", "apart": [0.8, 0.4], "thick": 0.022, "before": "joists", "of": "pine", "joined": "nails", "closed": true },
    { "name": "treads", "sticks": [[[4.2, 0.2, 3.3], [4.2, 0.2, 4.2]]], "row": { "count": 12, "step": [0.23, 0.2, 0] }, "wide": 0.25, "thick": 0.04, "of": "pine", "joined": "nails" },
    { "name": "stair sides", "sticks": [[[4.05, 0.03, 3.28], [6.99, 2.587, 3.28]], [[4.05, 0.03, 4.22], [6.99, 2.587, 4.22]]], "wide": 0.04, "thick": 0.25, "of": "pine", "joined": "nails" },
    { "name": "plates 2", "on": ["front 2", "back 2", "left 2", "right 2"], "along": "u", "at": [0], "far": [0, 0.045], "wide": 0.045, "thick": 0.12, "of": "spruce", "joined": "nails" },
    { "name": "frames 2", "on": ["front 2", "back 2"], "round": "all", "wide": 0.045, "thick": 0.12, "head": 4, "of": "spruce", "joined": "nails" },
    { "name": "studs 2", "on": ["front 2", "back 2", "left 2", "right 2"], "along": "v", "every": 0.6, "wide": 0.045, "thick": 0.12, "of": "spruce", "joined": "nails" },
    { "name": "gable plates", "on": ["left gable", "right gable"], "along": "u", "at": [0], "wide": 0.045, "thick": 0.12, "of": "spruce", "joined": "nails" },
    { "name": "gable studs", "on": ["left gable", "right gable"], "along": "v", "every": 0.6, "wide": 0.045, "thick": 0.12, "of": "spruce", "joined": "nails" },
    { "name": "ridge", "sticks": [[[0, 7.47, 3], [8, 7.47, 3]]], "wide": 0.04, "thick": 0.25, "of": "spruce", "joined": "nails" },
    { "name": "rafters", "on": ["roof front", "roof back"], "along": "v", "every": 0.6, "wide": 0.045, "depth": -0.15, "thick": 0.15, "of": "spruce", "joined": "nails" },
    { "name": "roof boards", "on": ["roof front", "roof back"], "along": "u", "wide": 0.2, "long": 4.2, "ends_on": "rafters", "apart": [0.6, 0.6], "thick": 0.022, "before": "rafters", "of": "pine", "joined": "nails", "closed": true },
    { "name": "wall boards 1", "on": ["front 1", "back 1", "left 1", "right 1"], "along": "u", "wide": 0.15, "lap": 0.025, "long": 4.2, "ends_on": "studs 1", "apart": [0.6, 0.6], "thick": 0.02, "before": "studs 1", "of": "pine", "joined": "nails", "closed": true },
    { "name": "wall boards 2", "on": ["front 2", "back 2", "left 2", "right 2"], "along": "u", "wide": 0.15, "lap": 0.025, "long": 4.2, "ends_on": "studs 2", "apart": [0.6, 0.6], "thick": 0.02, "before": "studs 2", "of": "pine", "joined": "nails", "closed": true },
    { "name": "gable boards", "on": ["left gable", "right gable"], "along": "u", "wide": 0.15, "lap": 0.025, "thick": 0.02, "before": "gable studs", "of": "pine", "joined": "nails", "closed": true } ] }
```
