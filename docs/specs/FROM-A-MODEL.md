# From a finished model to pieces

- **Status:** Approved by `@saaf1`, 2026-12-30. Tried once, on the plain skin of our own test ship.
- **Rests on:** [Models made of pieces](./MODELS.md). Both ways write its piece list, so later steps stay as they are.
- **Sources:** most sites were blocked here. Facts with a link come from search summaries, not from the pages themselves. Open the page before using a number.

## The idea
**When this is used:** [Making things](./MAKING-THINGS.md) settled the scope later the same day and goes first where the two differ. Most curved things are taken whole or roughly cut. The mould is for the few that must break fully.

A finished model is nearly always a painted skin with nothing behind it. Cutting it up gives shards of skin.

1. **The mould:** read the shape, then build real parts to it.
2. **The rough cut:** slice a solid lump into chunks. For rocks, stumps, statues.

**The mould knows two general ways to build, and no kind of thing** (`@saaf1`, 2026-12-30: general ways to build, not one ship):

| Way | What the text gives | Builds |
|---|---|---|
| **A skin on a frame** | Frames: how far apart, how thick. Skin: strips or plates, how wide, long and thick, how joints are staggered. Material, fastening | Wooden boat, steel ship, timber house, shed, plane's body |
| **Stacked** | Size of stone or brick, bond, mortar | Walls, towers, chimneys |

A rowing boat and a big ship differ in numbers. A steel ship differs in numbers and material: plates instead of planks. (That steel then dents and tears instead of splintering is a later part of Breaking.) If a new thing needs changed code, that is written down as a gap in one of the two ways. [A trial](../research/making-things/trial/REPORT.md) showed that numbers alone don't make a wooden boat a steel one: spacing and joints change too, so it is another text.

The inside isn't in the model, so **we invent it by building rules**. Believable, not that ship's true inside.

## How real things are made

| Thing | Rule | For a script |
|---|---|---|
| Joints between planks | [Great Lakes rules of 1866](https://maritimehistoryofthegreatlakes.ca/Documents/Rules1866/default.asp?ID=s009): 5 feet apart on neighbouring planks, 4 feet with one plank between, on the same rib only with three between. | Exact |
| Plank length | About 24 feet on [HMS Victory](https://www.contractsfinder.service.gov.uk/Notice/Attachment/29a5d3b6-bd67-4bef-b63f-608f7d63a207) | Easy |
| Plank width | [Narrows towards the ends](https://skills.woodenboat.com/articles/planking-an-introduction-to-methods-techniques/), with [short extra planks](https://en.wikipedia.org/wiki/Strake) where the hull gets fuller | Easy, extras harder |
| Ribs | About 2 feet apart, 3 inch bottom planks on [a lake steamer of 1859](https://images.maritimehistoryofthegreatlakes.ca/details.asp?ID=29514). Warships were far denser | Spacing easy, bow and stern hard |
| Brick | [Overlap half a brick, or a quarter in English and Flemish bond](https://www.designingbuildings.co.uk/wiki/Brick_bonding) | Exact |

**Real plans come before guesses** (`@saaf1`, 2026-12-30), for things that break fully. For the rest photos and a good guess are enough. Shipbuilders printed their timber sizes in tables, class by class. [About 60 of them, with source and how sure](../research/victory-timbers.md): ribs, planks, beams, decks, ports and masts of a 98-gun ship, the nearest class to HMS Victory that is printed, and of a 38-gun frigate. Steps D and E take their numbers there. Rows marked C are guesses or damaged text.

**Not found yet:** a printed list for Victory herself, sizes for timber houses and barrels. The museum's scans are Crown copyright: numbers only, no pictures.

## How studios do it
- **They cut closed solids.** [Blast](https://docs.nvidia.com/gameworks/content/gameworkslibrary/blast/1.1/api_docs/files/pageextauthoring.html) refuses open edges, and [Unreal](https://dev.epicgames.com/documentation/en-us/unreal-engine/geometry-collections-user-guide) asks for closed models.
- **Wood needs its boards apart first.** [Houdini](https://www.sidefx.com/docs/houdini/destruction/wood.html) otherwise treats several studs as one board, with the grain wrong.

**Tools, if ever needed** (none GPL, licences checked): [Manifold](https://github.com/elalish/manifold) cuts closed solids, Apache 2.0. [CoACD](https://github.com/SarahWeiii/CoACD), MIT, makes simple solids. [fTetWild](https://github.com/wildmeshing/fTetWild), MPL 2.0, closes broken models; check what it pulls in. The trial needed none.

## What the trial showed
Input: a loose heap of triangles.

| Asked | Result |
|---|---|
| Is the model solid? | No: 1,116 open edges |
| Openings, decks, masts | All 6 ports of the side read, both decks, hatch, both masts. Port ends up to 12 cm off |
| Laid, other side mirrored | 110 rib lengths, 316 planks 11 to 25 cm wide, no joint too close. About 3 s |
| New outside against old | Middle 0.4 mm, 99% within 1.8 cm, worst 22 cm, at ports and stern |
| Hull skin alone | Same distances |

**What failed first:** readings slipped through port edges. After one repair 99% was within 2.5 cm, **yet planks zigzagged round the ports.** Only the picture showed it. So distance isn't enough, and straightness is checked too.

**Rough cut:** barrel, crate and rock into 14 lumps each, under 0.1 s, volumes add up exactly. The rock looks right. The barrel looks like a split log.

**Not tried:** beams, inner planks, bow and stern timbers, fastenings, floating, paint, a detailed model, a house. Thicknesses were guesses.

## The mould, step by step
1. **Ask.** Needed: size in metres, which way is front, right to use it, and what it is. Open edges and double skins are fine.
2. **Read** slices, outline, openings, floors, posts. Draw what was found.
3. **Lay** pieces by a small text:

```json
{ "mould": "boat.glb", "way": "skin on frame", "frames": { "every": 0.61, "wide": 0.28, "deep": 0.22 },
  "skin": { "of": "oak", "wide": 0.25, "thick": 0.08, "long": 7.3, "joints": [1.52, 1.22, "3 between"] } }
```

4. **Carry the look over.** Each outside point learns from the nearest old point **which zone** it is in, such as hull black or deck. The old pictures are thrown away, and each zone gets our own surface and [coats](./COATS.md). Only a real picture stays: a sign, a ship's name. Fresh faces get plain wood. Carving, figurehead and windows stay whole, as `trim` on the nearest piece.
5. **Check,** then the normal cooker.

**From the model:** outside, openings, floors, masts, paint. **From the text:** ribs, beams, thickness, lengths, joints, fastenings.

**Refused, with the reason:** no size, no rights, no known way to build it, or slices that can't be read in over 5% of the length (a guess).

**MODELS.md needs two additions:** a `stick` whose width and tilt change along its path (one plank changed by 15 cm), and a `lump` for rough chunks.

## The rough cut
Closed solids only; open or hollow ones are refused. Lumps are random but the same every time, long along the grain in wood. They hold each other like the material, a bit weaker. **Crates and barrels are better made from boards and staves**; rough is the fallback.

## Checks
Limits are first guesses from the trial.

| By machine | Passes when |
|---|---|
| Distance both ways | 99% within 2 cm, every worse place listed |
| Straightness | Away from the ends, seams bend at most 5 degrees in 30 cm (trial: 21 of 2,670 over) |
| Openings | Same number, edges within 3 cm |
| Rules | No joint too close, no plank too narrow |
| Rough cut | Volumes add up, every lump closed |
| Then | Every check in MODELS.md |

**By an agent:** same thing beside the original? Planks run sweetly? Any piece no builder would make?

## Order
All of these are **test pieces**, plain and quick. D and E prove that the same code does another thing and many pieces. If either needs handwork, leave it out: a boat with larger numbers tests size just as well.

| Step | When | Done when |
|---|---|---|
| **A. Rough cut** | After 3 | A rock breaks in the engine |
| **B. Open boat** | After 7 | Melt that boat into a skin and read it back: **we know the right answer** |
| **C. House** | After 5 | Same trick with the shed |
| **D. The same code, another thing** | Spare time | A small steel tug, then a plane's body: **only a new text, no changed code.** Made and melted by us, so the right answer is known. Every check above passes |
| **E. A big one** | Spare time | Our ship, thousands of pieces. It **is** step 8 of [Models](./MODELS.md#the-steps) |
| **F. HMS Victory** | A wish for later, not what this is built for | Pieces sized from the real tables. `@saaf1` says she still looks like herself. The game's own model is private, so that part happens in the game's repo |

A to E need neither the Mac nor `@saaf1`. Victory comes to [about 7,500 pieces](../research/victory-timbers.md#how-many-pieces), 12,000 with the small timbers hidden under her decks, a frigate to about 4,200 (rough sums). That many is unmeasured.

## When to stop
- **Bow or stern fails twice:** keep that end as a few big blocks.
- **Paint smears:** our own surfaces.
- **A new kind of model needs more than its rules text and one laying script:** build it from text instead.
- **Never** widen a limit to pass a model.
