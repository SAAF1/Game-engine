# Plaster, step 3 of COATS.md: tried outside the engine

**Verdict: ready after these changes.** Method 1 looks right from 2 m, but only with five rules the text lacks. Without them I got cut-off holes, plaster in the air and a face dearer than bare stone.

**Tried:** wall of 6 + 3 m, 3 m high, 40 cm thick, 227 stones, outer corner, window, four stretches; six blows; a slab breaking away; a round tower. Cutter 73 dense lines of C, own renderer, one cloud core. [The pictures](https://github.com/SAAF1/Game-engine/blob/claude/relaxed-mccarthy-flg182/docs/pictures/2026-12-30-plaster/sheet.jpg), [the cutter](./p.c), [the scene](./t.py). **Not tried:** Bevy, a graphics card, films, wooden frames, rough natural stones. (M) measured, (G) guessed.

**How:** plaster is cut from the unhurt face by one sum in 3D: distance to the hole minus an uneven width. Triangles near the rim are halved until small, clipped, and given a slanted lip down to 12 mm inside the stone. An edge is halved by its own length and place only, so neighbours always agree. The same code did corner, reveal, tower and slab.

## 1. Does it hold?
| | |
|---|---|
| Popping | None (M): 0 pixels changed more than 1 cm from the rim. True because the face is cut, not made anew |
| Corner, window, reveal | Closed at the arris (M), after a fix: the lip there must go in along both faces. Left: 52 of 2,472 open edges at the jamb stick out up to 12 mm. Hard to see at 2 m |
| **Border of two stretches** | **Fails as written.** "Only that stretch" cuts the flake off in a straight line and shows a hollow wall. Swap every stretch the flake reaches: fine |
| **Plaster in the air** | **Fails with the obvious rule** (gone near missing stones): sheets hang along the joints of missing stones. Needs: plaster only over a stone this body still has. Then the slab looks right |
| Crumbs, pits | Loose bits under about 120 cm² must go. Mine did; small stray pits remain, same cure |
| Both sides | One sum does both. **If only one side is plastered, the stones' bare side must still be drawn** |
| Curved | Works (M, tower: 108 triangles unhurt) |
| Uneven | The face must clear the outermost stone. Stones 25 mm uneven poke through 20 mm, and nobody sees it until the swap (arithmetic) |

## 2. Cheaper than bare?
| Whole wall, both sides | Triangles (M) |
|---|---|
| Bare stones, 12 each / only faces in sight | 2,724 / 908 |
| **Flat face, bumps by light only** | **116** |
| Real bumps, mesh of 10 cm / 20 cm / 40 cm | 38,320 / 9,616 / 2,420 |

- **"One bumpy face" breaks the promise** if bumps are shape: dearer than stones below about 40 cm mesh. In the pictures shape was no better than light.
- Shadows and far levels: true with the flat face, same triangles. Colouring each dot costs the same as stone (G); the gain is triangles only, so it needs the Mac.
- **Once hit it is dearer.** One blow: 2,800 to 5,500 triangles and 3 to 7 ms at 4 to 6 cm. Whole wall after six blows 15,000 at 6 cm. 14 of 59 stones gone in a stretch: 19,500 and 38 ms at 4 cm. Slab and wall together: 85 to 107 ms at 2.8 cm. So: beside the frame, one stretch at a time.
- Far: 25 cm triangles give 500 to 1,100 a blow in 0.3 to 0.7 ms, same look at 28 m.

## 3. Flakes from what Breaking stores
- **Enough for knocked-out stones:** the list of missing stones, each blow's place and width, a width from the coat, unevenness from the place on the model. Bare all round to 5 cm, half to 20 cm, little past 30 (M).
- **Two blows never heal each other** (M, 0 of 6,462 points). Order doesn't matter, so the same list gives the same hole after loading, if the live cut also uses the rounded, stored note. (Reasoned; no save was made.)
- **Fault: grazes.** Rule 2 of Breaking already notes them as scars, but on the stone, at most four. When that stone goes, its scar goes, and **8% of the graze healed on its neighbours** (M). A fifth scar does it too. So a coat keeps its own notes, on the body: place and radius, 16 bytes; past 32 a stretch, a new one makes the nearest larger.
- A body that comes away takes a copy of the notes and stays in the model's own coordinates.
- What only lost its hold should crack narrowly, 1 to 3 cm, not flake wide.

## 4. Other coats
- **Paint and moss on plaster:** free. They are painted on the face and go with it. The lip must show bare plaster.
- **Thin render, 5 mm:** at 2 m the lip is barely seen. Under 1 cm use the painted way.

## 5. Much simpler?
- **Painted (method 2):** about 85% of the look straight on, 70% from the side (my eye). No lip, joints show as hairlines, all stones always drawn. Right for thin render and as fallback.
- **Holes made only in the picture (face with pixels left out):** no mesh, but a second thin rim from the side, crumbs in the air, extra work in every shadow pass. No.
- **Method 1 with a flat face** is the simplest that keeps the promise.

## 6. Done-when
"Hides the stones", "no gap", "no thin edge" are not checkable alone. Better, below.

## 7. Changes to COATS.md
**a.** Old: "Unhurt, a stretch is drawn as one bumpy plastered face, and no stones. When it is hit, only that stretch is swapped for its real stones, with a thick ragged edge of plaster round the hole. Corners and windows are closed when the face is made, and a falling piece of wall takes its face along."
New: "Unhurt, a stretch is drawn as one plastered face, and only those faces of stones that no plaster hides. **The face is flat, its bumps are only light:** as real shape they cost more than the stones. It lies outside the outermost stone. The cooker makes it from the wall's outline and closes corners and windows. A hit cuts the same face, so nothing jumps: **every stretch that the flake reaches** gets its real stones, a hole, and a slanted lip that ends inside the stone, at corners along both sides. **Plaster stays only over a stone that this body still has,** so a falling piece takes its own along. Bits and pits smaller than a hand go. The cut runs beside the frame, one stretch at a time, and until then the old face stays behind the dust."

**b.** Old: "Holes follow from the notes Breaking keeps anyway. A graze that breaks no stone needs one more small note: where and how large."
New: "Holes follow from the missing stones and the blows that Breaking keeps. They are always worked out from the whole list as it is saved, so loading gives the same hole. A graze gets a note of its own, place and radius, 16 bytes. **It belongs to the wall, not to the stone,** or plaster would heal when that stone falls. At most 32 a stretch, then the nearest grows. Where a wall only lost its hold, plaster cracks narrowly."

**c.** Old: "**A thick coat saves work.**"
New: "**A thick coat saves work until it is hit.**" Add at the end: "A hit stretch then costs more than bare stones, about 3,000 to 6,000 triangles for each hole, a few hundred far away."

**d.** Table, plaster: "2 cm" to "2 cm. Under 1 cm it is painted".

**e.** Step 3, new: "On a wall with corner, window and four stretches, coated on both sides, and on a round one:
1. Unhurt: at most a fifth of the bare wall's triangles, in every level and in shadows.
2. Swapped: no pixel changes further than 1 cm from the rim.
3. Six blows (middle, corner, window edge, two that overlap, a border, a graze): every open edge of the plaster lies inside stone, on the ground or at a border of stretches; no plaster without its own body's stone within 3 cm behind it; no bit under 100 cm².
4. Plaster is gone all round to 5 cm from the hole, on half of it to 15 cm.
5. Saved and loaded: same triangles. A second blow covers nothing up again, also when a grazed stone falls.
6. A hole up to 6,000 triangles close by, 1,200 in the far level, under 8 ms beside the frame. Old scenes not slower.
7. An agent that didn't build it, from 2 m straight and 30 degrees from the wall: is the edge thick, does it go round corner and reveal? Yes to both."

**Size (G):** cutter 300 lines of Rust with tests; faces in the cooker 200; swap, levels and notes 200. **Needs:** Models 3 (regions; a stretch must be one region) and `courses` that give outline, openings and corners as text, which MODELS.md doesn't mention yet; Breaking d (missing stones, blows) and g (holes in far levels); COATS step 1 (bumps by light).
