# Coats: whatever lies on top of something else

- **Status:** Approved by `@saaf1` on 2026-12-30: steps 1 and 2. Step 3 was too, and is on hold since. Step 4 waits for a game that needs it. [Reviewed by Gemini](https://github.com/SAAF1/Game-engine/blob/docs/build-plan-review/docs/research/build-plan-review/1-making-objects.md) the same day. **Step 3, plaster, was then [tried by an agent who didn't write it](../research/plaster-review/README.md):** as built there it holds.
- **Built on:** the [surfaces](../../crates/eng-bevy/src/surface/README.md) we have, [Models](./MODELS.md), [Breaking](./BREAKING.md).
- **Tried:** [one function of 20 lines](../research/making-things/layers/coats.py) made limewash, plaster, moss, ice, peeling paint and rust, [see the picture](https://github.com/SAAF1/Game-engine/blob/claude/relaxed-mccarthy-flg182/docs/pictures/2026-12-30-coats/one-coat-many-things.jpg). Flat walls, outside the engine. Its speed says nothing about the engine's.

> **Step 3 is on hold** (`@saaf1`, 2026-12-30): cutting plaster as real shape may be the hard way round. First look for a shortcut: photographed plaster, height blending and parallax ([notes](../references/gta6-ground-and-surfaces.md)), a few ready-made broken edges used again and again. Steps 1 and 2 go ahead, and step 1 takes its plaster from a photo scan. Don't build step 3 until a way is chosen here.

## The idea
**Paint and plaster are the same thing with another thickness.** So there is one kind of layer, a coat, and no system for each stuff.

Is it a coat? *Take it away in your mind. Does the thing still stand, and is there nothing to pick up piece by piece?*

| | |
|---|---|
| **Coat** | Paint, tar, soot, rust, dirt, thin copper, moss, plaster, ice, a little snow |
| **Pieces** | Slates, boards, tiles: they come off one by one |
| **The thing itself** | Clay, cob, concrete, thatch: take it away and nothing is left |

A coat is never a piece for the physics and holds nothing up.

## What describes a coat

| | Question | Limewash | Plaster | Moss |
|---|---|---|---|---|
| **Stuff** | Color, shine, and a picture only if it needs one | Color | Color, shared bumps | Shared picture |
| **Where** | A rule: everywhere, edges, joints, damp foot, shade, faces up | Everywhere but worn spots | Everywhere | Damp and shaded |
| **Thick** | 0 is a stain. Under 1 cm it is painted | 0 | 2 cm | 0 |
| **Even** | Does it follow the bumps or level them out? | Follows | Levels | Follows |
| **Hides** | How much of what is below | Most | All | All |
| **Sticks** | How far it flakes round a blow | Only there | Wide | Only there |
| **Order** | What it lies on. **It goes when that goes** | Stone | Stone | Plaster |
| **Amount** | One number that time or weather may turn | | | Grows |

What it *does* to a thing has a place in the file too, and stays unused until a step needs it: weight, slipperiness, whether it burns, whether it keeps water out. Two centimetres of plaster weigh about 35 kg per square metre; ice can bring down a plane or turn a ship over.

## Does it need a picture of its own?
**Thin ones mostly not.** In the trial paint, limewash and primer are one color and some computed unevenness. Moss and rust took a picture, shared by everything that has moss or rust. Plaster went without, and `@saaf1` found it too smooth: seen up close it needs a shared picture of its bumps. A shared picture costs about 10 MB, once.

**On models from elsewhere** surfaces and coats are laid on from three sides, since such models rarely say well how a picture lies on them.

**Never a painted picture for each object.** That is what fills memory, and it makes copies look like copies. The exception is a real picture: a sign, a mural, a ship's name.

## Speed
- **A stain without a picture** costs a little arithmetic for each dot on screen.
- **A coat with a picture** costs three more looks for each dot it covers. At most two of them on one thing.
- **A thick coat saves work until it is hit.** A plastered wall of 10 by 5 m hides about 430 stones. They are neither drawn nor cast shadows until the wall is hit, and then only in the stretches the flake reaches. Those then cost more than bare stones: about 3,000 to 6,000 triangles for each hole, a few hundred far away.
- **Far away** a coat is only its average color.
- **Nothing in physics,** at rest or when hit, except its weight.

## How a thick coat is drawn
Two ways. Step 3 tries the first and falls back on the second.
1. **One closed face for each stretch of wall.** Unhurt, a stretch is drawn as one plastered face, and only those faces of stones that no plaster hides.
   - **The face is flat, its bumps are only light.** As real shape they cost more than the stones and look no better.
   - It lies outside the outermost stone. The cooker makes it from the wall's outline and closes corners and windows.
   - **A hit cuts the same face,** so nothing jumps. **Every stretch that the flake reaches** is [swapped](./MODELS.md#4-kept-apart-drawn-as-fast): real stones, a hole, and a slanted lip that ends inside the stone, at corners along both sides.
   - **Plaster stays only over a stone that this body still has.** So a falling piece takes its own along and none hangs in the air. Bits and pits smaller than a hand go.
   - The cut runs beside the frame, one stretch at a time. Until it is done the old face stays, behind the dust.
2. **Painted on the stones,** with a dark rim round the holes. Cheaper, flat from close by. Gemini's proposal.

Holes follow from the missing stones and the blows that Breaking keeps. They are always worked out from the whole list as it is saved, so loading gives the same hole. A graze gets a note of its own, place and radius, 16 bytes. **It belongs to the wall, not to the stone,** or plaster would heal when that stone falls. At most 32 for a stretch, then the nearest one grows. Where a wall only lost its hold, plaster cracks narrowly. A loose stone loses its coat and keeps a stain of its color.

## No two pieces alike
Not dice for each piece, which looks like a toy (first picture). Two dials for each part: **craft** (machine, trade, rough) and **age** (new, used, weathered, ruin).
- **Groups:** stones of one load share a color. A repair is a patch of newer ones.
- **Worn edges and dark joints.** The surface shader can do both already. The recipe has to say where.
- **Wear starts somewhere.** Rust at rivets and seams, peeling at the ends and edges of boards, moss in the joints first. In our trial picture rust sat in the middle of a clean plate, which is wrong. So "where" knows the distance to the nearest edge and seam.
- **Causes:** damp and mud at the foot, runs under sills, sun on top, hands on rails.
- **Drawn only.** Openings, hinges, floors and what one bumps into stay exact.
- **Strength differs a little** from piece to piece, so breaks are less tidy.

## Steps
Each is tried on a stone wall, a plank wall and a steel plate, none of them on a ship.

| Step | Done when |
|---|---|
| **1. Craft and age.** Groups, worn edges, dark joints, **and bumps:** tool marks, uneven faces, plaster that is not smooth | Beside a real photo, from 2 and 20 m, an agent finds nothing too smooth. An agent that didn't build it can't find the dice. The same text gives the same wall. Too little variety is refused too, or a flat wall would pass |
| **2. Stains.** Coats as text, up to four on a thing, by rule | Limewash, tar, rust, soot and moss without new code for any of them. The full battle is not slower without coats, and by less than 0.3 ms with them |
| **3. Thick coats.** After Models step 3 and Breaking part g | The seven points below |
| **4. Amount over time.** Only when a game wants it | Ice grows on a mast, adds weight, and falls off when hit |

**Step 3 is done when,** on a wall with a corner, a window and four stretches, coated on both sides, and on a round one:
1. Unhurt: at most a fifth of the bare wall's triangles, in every level and in shadows.
2. Swapped: no pixel changes further than 1 cm from the rim.
3. Six blows (middle, corner, window edge, two that overlap, a border, a graze): every open edge of the plaster lies inside stone, on the ground or at a border of stretches. No plaster without its own body's stone within 3 cm behind it. No bit under 100 cm².
4. Plaster is gone all round to 5 cm from the hole, and on half of it to 15 cm.
5. Saved and loaded: same triangles. A second blow covers nothing up again, also when a grazed stone falls.
6. A hole has up to 6,000 triangles close by, 1,200 in the far level, and takes under 8 ms beside the frame. Old scenes are not slower.
7. An agent that didn't build it looks from 2 m, straight on and from 30 degrees: is the edge thick, and does it go round corner and reveal? Yes to both.

**Two tries each.** If the closed face of step 3 looks bad from 2 m after that, use the painted way.

## Not this
Ivy and icicles that hang free, footprints in deep snow, drips that run while one watches, cracks that creep. Wetness stays as it is, since it works.

**The four games:** siege: plastered walls. Town: car paint, rust, plasterboard. Hero on foot: mossy ruins, snow. Flying: paint, soot, ice on wings.
