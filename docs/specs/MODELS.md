# Models made of pieces: the design before the code

- **Status:** Approved by `@saaf1`, 2026-12-30. [Steps 1 to 3](#the-steps) are built: [what a file says](../../tools/cooker/README.md#models-made-of-pieces), [what holds the pieces](../../tools/cooker/README.md#what-holds-them), [what is refused](../../tools/cooker/README.md#what-is-refused) and [how it is drawn](../../tools/cooker/README.md#how-it-is-drawn). It is the plan that [Breaking](./BREAKING.md#what-a-model-has-to-bring) asks for.
- **Rests on:** Breaking, [Joints](./JOINTS.md), today's cooker, and counts on the present ship. "Estimate" means a sum on paper.

## The idea
A model is a **list of pieces in a text file**. An agent writes it, by hand for a cart, by script for a ship. The cooker makes two things of it:
1. **The picture,** melted together as today, so it draws as fast. Each corner still knows its piece.
2. **The list:** a simple solid for each piece, and what holds what. Only the simulation reads it.

Nothing in this knows about ships.

## What the ship is today
Counted at the closest detail level:

| Laid one by one | How many | Triangles |
|---|---|---|
| Planks, beams, spars, gun parts | 1,336 | 116,000 |
| Copper plates | 610 | 13,000 |
| Bolts, rings, other small things | 2,051 | 72,000 |
| Bits of rope and tackle | 1,082 | 37,000 |

With sails and the plain hull underneath she has 277,000 triangles. The next levels have 89,000 and 36,000. All three together are 19.5 MB, melted into 84 parts, 54 of them drawn close by.

- **The planks hang on nothing.** There are no ribs. They lie on a closed plain shell that also fills the seams. Ribs, beams, inner planks and keel must be added: about 1,000 pieces (estimate).
- **The finished ship has about 3,000 pieces,** not 20,000.
- **Finding what touches takes 0.2 s** for all of her.
- **She would be refused today.** Even with gaps of 1 cm allowed she falls into 45 separate groups, and 27 pieces touch nothing. (Guns only roughly measured.)

## 1. The text
`<name>.build.json`. Metres, kilograms, front towards -Z.

```json
{ "name": "cart", "stands": "loose", "pieces": {
  "beam":  { "stick": [[0.5, 0.6, -1.2], [0.5, 0.6, 1.2]], "wide": 0.10, "thick": 0.14,
             "of": "oak", "look": "spar", "mirror": "x" },
  "floor": { "stick": [[-0.6, 0.69, -1.1], [0.6, 0.69, -1.1]], "wide": 0.17, "thick": 0.04,
             "of": "pine", "look": "deck", "row": { "count": 13, "step": [0, 0, 0.171] } },
  "wheel": { "turned": [[0, 0.45], [0.08, 0.45]], "at": [0.7, 0.45, 0.8], "along": [1, 0, 0],
             "of": "elm", "look": "spar", "mirror": "x", "moves": { "hinge_on": "beam" } } },
  "held": [ { "a": "floor", "b": "beam", "by": "iron nail", "count": 2 } ] }
```

| Three shapes | For |
|---|---|
| `stick`: a path with width and thickness, straight or bent | planks, beams, ribs |
| `block`: an outline and a thickness | stones, brackets, plates |
| `turned`: a profile round an axis | masts, wheels, gun barrels |

- **Three ways to repeat:** `row`, `mirror`, and `courses` for a wall with staggered stones. `courses` gives the wall's outline, openings and corners as text too, because [plaster](./COATS.md#how-a-thick-coat-is-drawn) is made from them. One stretch of plaster is one region.
- **`of`** is the material: the one place that says so, for breaking, sound, grip and fire alike, with a word from [`words.ron`](../../assets/materials/words.ron). `cargo xtask check` refuses others. **`look`** is the surface people see. Grain runs along a stick unless the file says otherwise.
- **`trim`** is for bolts, rings and nail heads: drawn, no solid, goes where its piece goes.
- **`moves`** makes a piece, with what is fastened only to it, an object of its own on a real joint. The cooker writes one model for each, and the joints as text for the scenario.
- **Names last:** `floor/3`. Numbers follow the file's order. A saved game needs the model it was made with.
- **A script may write such a file,** as a ship's curves need. Checks read only the written list.
- **From list to pieces is a plain function:** text in, bytes out. No files, clock or network inside. So one day a thing could be made while somebody plays. The text stays the only source, never what was made of it.

## 2. Fastenings are found
Pieces whose solids are at most **5 mm** apart touch: one number everywhere. Not where a third piece lies between them. The cooker measures the touching face. A text table says what it means:

| Touching | Holds by |
|---|---|
| Stone on stone | mortar, by area |
| Wood across wood, a plank on a rib | nails or pegs, by count |
| Plank beside plank | almost nothing |
| Plank end to end | nothing |
| Only lying on something | weight: it pushes, never pulls |

`held` overrules the table for a pair or a group. Ropes and hinges are always written down. The cooker prints what it found: "13 floor boards, each on 2 beams".

## 3. Checks that refuse a bad model
No silent repairs. Each message names piece and place. **For every check a small broken model stays in the tests and must be refused for that reason.**

| Fault | How it is found |
|---|---|
| Inside out, or not closed | Volume below zero, or an edge with one face |
| Hangs in the air | No way through fastenings to the ground, or to the heaviest group if it is loose |
| Gap | Pieces 5 to 20 mm apart with nothing between them. If the file says "closed", no line from inside may get out except through a named opening |
| Stuck in each other | They share over a tenth of the smaller one, unless marked as let in |
| Already too weak | Past half of its strength untouched. **Reckoned by the engine's own code,** never by a copy in the cooker: a small command that the cooker calls, as `tools/cooker/load-check` does today |
| Wrong size or weight | A cart of 40 t. The file may say what to expect |
| Fewer or more pieces than expected | The file says how many of each group, such as 16 to 20 ribs. In a trial 81 of 129 beams vanished and every other check passed |
| Solid isn't where the picture is | Over 2 cm apart, 10 cm for a hull's side |
| Costs too much | Above its file's limits on pieces, triangles, bytes, draws |

Then it makes **one picture sheet:** whole, pulled apart, by material, what hangs on what, and from afar with a piece missing.

## 4. Kept apart, drawn as fast
- **The picture stays melted** by surface and region. Untouched, the number of draws doesn't change.
- **Each corner already carries a random number for its plank,** for its shade. We make it from the piece's number, shuffled so that it can be turned back: (number + ½) ÷ 65,536. Only with a power of two does every number come back. Dividing by the number of pieces got 176 of 3,000 wrong. A model with more pieces is refused. **No extra byte.** The shade itself comes from a small table, piece by piece, so that stones of one load can share a color ([Coats](./COATS.md#no-two-pieces-alike)). A shade straight from the number would give every stone its own, the look of dice.
- **When a piece breaks,** its region gets a copy without that piece. The largest today is about 0.9 MB.
- **What nobody can see isn't drawn:** ribs between two skins, undersides of planks (17,000 triangles, left out today). They are drawn only where there is a hole.
- **The plain shell goes.** Each plank gets a dark strip behind it that reaches under its neighbour. Seams stay shut, and a hole is a hole.

| The list costs | Today | With pieces |
|---|---|---|
| Solids | 248 | 4,000 to 5,000 boxes (estimate; 1,911 counted for 1,336 pieces) |
| Text | 0.24 MB | about 1 MB more (counted: 0.6 MB for 1,946 pieces, 4,702 fastenings) |

All ships of a model share it.

## 5. Far away
**Every level keeps the pieces apart.** Two triangles for each of 3,000 pieces are 6,000, and the coarsest level has 36,000 today. Where one far strip stands for several small pieces, it has a number of its own, and a table in the model says which pieces those are. It goes when half of them are gone. A break is applied to all levels at once, with a flat cut and no splinters far off. What a far level may leave out is [one rule for everything](../../tools/cooker/README.md#how-it-is-drawn): only what is narrower than two dots where that level begins.

## The steps
Letters are the parts of Breaking. **Steps 1 to 7 need neither the Mac nor `@saaf1`.** "Agent" is one that didn't build it. It gets the sheet and answers yes or no.

| Step | Done when, by machine | By agent |
|---|---|---|
| **1. The list, and a wall** of about 200 stones (b) | Cooked twice, same bytes. Stands still for a minute in the engine | Joints staggered from row to row? No stone in the air or in another? Same gap all over? |
| **2. Fastenings and checks** (b, e) | Each broken model is refused for its own reason. Fastenings equal a list written down first. "Too weak" joins when part e has its sum | Do the messages lead to the fault? |
| **3. The picture** (c, d) | From pieces and melted: same picture, draws and triangles. Every corner gives back its piece. One stone taken out: all levels show the hole, its edge within one pixel when they change, only its region copied | Hole clean at 10, 80 and 300 m? |
| **4. A cart and a gate,** about 20 pieces each (d). A wheel is one piece, its spokes are only drawn | Wheels and hinges are joints. A board comes off, the wheels stay. Saved half-way, same end | Axles under the beams, wheels outside, hinges on one upright edge, gate swings 100 degrees? |
| **5. A shed** with door, window and roof (e) | **Only text, no new cooker code.** Untouched it stands. With one corner gone, what lost its hold is on the ground, nothing floats | Falls for a reason one can see? |
| **6. A post held by ropes,** on land (f). Then the ship's mast, **only text, no new cooker code** | The mast beside the old one: outline within a pixel, ropes end at the same points | Same mast? |
| **7. An open boat,** 100 to 200 pieces, first ribs and bent planks (g) | Refused with a rib missing. Floats within 2 cm of the sum. No light through seams. A crate lies still for ten minutes, a person walks end to end | Pointed bow, planks that run its length and meet at the stem, ribs at even gaps? |
| **8. A big model, thousands of pieces:** our ship, beside the old one (g, h). **Not laid by hand:** her hull and decks come out of [the mould](./FROM-A-MODEL.md), step E, in spare time. Only what a mould can't read, rig and guns, is text. One or two pull requests | Weight, floating and heel as today. No more draws, at most 5% more triangles close by, a step at most 0.1 ms longer. Picture differences listed place by place | Every difference explained? |

**What truly needs someone**

| Who | What | Until then |
|---|---|---|
| The Mac | Real drawing time and memory. The cloud only counts draws, triangles and bytes | Work goes on |
| `@saaf1` | Whether the new ship replaces the old one, and whether falls look right | **The old ship stays the default,** the new one is a second model |

**If a step gets stuck:** two honest tries, write down why, go on. 4, 5 and 6 don't need each other. 7 needs 1 to 3, 8 needs 6, 7 and the mould's steps B to D. If a part of Breaking isn't built yet, take the piece out by an order instead of a hit.

## Risks, tried early
- **Crates may rock and feet catch** on thousands of deck planks. So a plank's solid follows the smooth deck, not its small random offset. Tried in step 7. If it fails, today's smooth slabs stay for walking.
- **Copper** has no wood under it today. Plates become the outside of real planks, not pieces.
- **Weight:** wood alone won't make her 345 t. Ballast becomes pieces.

## When to stop
- **Pieces need more draws than today** after two tries: keep the list, draw the old picture.
- **A model needs a third special rule** for fastenings: write those pairs down by hand.
- **The ship looks worse** after two rounds: pieces only round guns and masts.
- **Never** loosen a check or change its expected answer to get a model through.

## From a finished model
Reading the shape of a finished model and building pieces to it, and cutting simple lumps roughly: [a page of its own](./FROM-A-MODEL.md), after the steps above. It needs a `stick` whose width and tilt change along its path, and a `lump`. **Build the first of the two in step 7,** as bent planks need it anyway.

## What waits
Dents and bent car bodies (a car of beams with plates bolted on works), glass, cloth, hollow barrels, simplifying shapes by itself, richer weathering.
