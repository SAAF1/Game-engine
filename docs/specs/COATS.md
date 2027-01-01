# Coats: whatever lies on top of something else

- **Status:** Approved by `@saaf1` on 2026-12-30: steps 1 to 3, with thick plaster **made from a photo and not cut as real shape**. Step 4 waits for a game that needs it. [Reviewed by Gemini](https://github.com/SAAF1/Game-engine/blob/docs/build-plan-review/docs/research/build-plan-review/1-making-objects.md) the same day, who also [found the photo way](https://github.com/SAAF1/Game-engine/blob/docs/plaster-shortcuts/docs/research/plaster-shortcuts/README.md).
- **Built on:** the [surfaces](../../crates/eng-bevy/src/surface/README.md) we have, [Models](./MODELS.md), [Breaking](./BREAKING.md). *(MIT WGSL shader references for tiling/wetness/depth: [`vgpu.sh/primitives`](../RESOURCES.md#vgpushprimitives-104-mit-wgsl-shader-primitives-first-stop-shader-shelf) — `Histogram-preserving tiling`, `Wetting history`, `Parallax occlusion mapping`.)*
- **Tried:** [one function of 20 lines](../research/making-things/layers/coats.py) made limewash, plaster, moss, ice, peeling paint and rust, [see the picture](https://github.com/SAAF1/Game-engine/blob/claude/relaxed-mccarthy-flg182/docs/pictures/2026-12-30-coats/one-coat-many-things.jpg). Flat walls, outside the engine. Its speed says nothing about the engine's.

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
- **A thick coat saves work until it is hit.** A plastered wall of 10 by 5 m hides about 430 stones. They are neither drawn nor cast shadows until the wall is hit, and then only in the stretches the flake reaches. Those then cost what bare stones cost, plus a few looks into the photo for each dot near a rim: 0.25 to 0.45 ms on the Mac when plaster fills the view, which is a guess.
- **Far away** a coat is only its average color.
- **Nothing in physics,** at rest or when hit, except its weight.

## How a thick coat is drawn
**A photo, a list of hits, and an edge that only looks thick.** No plaster is ever cut. [Tried outside the engine](https://github.com/SAAF1/Game-engine/blob/claude/relaxed-mccarthy-flg182/docs/pictures/2026-12-30-plaster/plaster-trick.jpg) with `plastered_wall` and `stone_brick_wall_001` from Poly Haven (free, CC0). `assets/surfaces` has no plaster yet.
1. **Unhurt, a stretch is one flat plastered face.** The cooker makes it from the wall's outline and closes corners and windows. It lies at the stones' own surface, so nothing jumps when it is swapped. Its bumps are only light.
2. **A hit swaps every stretch the flake reaches** for its [real stones](./MODELS.md#4-kept-apart-drawn-as-fast). Holes through the wall are real, because stones are missing.
3. **The surface shader lays the plaster on those stones,** in the wall's own space and not each stone's, and leaves it out round the hits. The photo's height makes the rim ragged. Within about 5 m, five steps into the depth (parallax) and a dark lip make it look 2 cm thick; further off one step does.
4. **Plaster is drawn only on stones that this body still has.** So a falling piece takes its own along and none hangs in the air.
5. **A few loose flakes and dust** fall, drawn only.

**The list of hits:** place, radius and a seed, at most 32 bytes each, worked out from the blows that Breaking keeps, so loading gives the same hole. Plaster goes 1.3 to 1.8 times as wide as what was knocked out. A graze is a small entry of its own. **The list belongs to the wall, not to the stone,** or plaster would heal when that stone falls, and a piece that comes away takes a copy along. At most 32 for a stretch, then the nearest one grows. A loose stone loses its coat and keeps a stain of its color. **The list of wet spots in `surface.wesl` can't be used as it is:** it is one for the whole scene, in places of the world. Copy how it sorts spots into a grid, so that a dot far from any hit costs nothing.

**Known limit:** along the wall, under about 15 degrees, the edge is flat. Seen steeply it can look stepped.

**Why not as real shape:** that took about 700 lines instead of about 150, up to 107 ms after a hard blow, and [still looked made by a computer](../research/plaster-review/README.md). Don't go back to it without `@saaf1`.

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
| **3. Thick coats, from a photo.** After Models step 3 and Breaking part g | The seven points below. **The same code** peels paint and lets rust through on the steel plate |
| **4. Amount over time.** Only when a game wants it | Ice grows on a mast, adds weight, and falls off when hit |

**Step 3 is done when,** on a wall with a corner, a window and four stretches, coated on both sides, and on a round one:
1. Unhurt: at most a fifth of the bare wall's triangles, in every level and in shadows.
2. Swapped: no pixel changes further than 1 cm from the rim. No thin lines show where the stones meet under the plaster.
3. Six blows (middle, corner, window edge, two that overlap, a border, a graze): no plaster in the air, and the rim goes on round the corner, into the window and over the border.
4. Plaster is gone all round to 5 cm from the hole, and on half of it to 15 cm.
5. Saved and loaded: same picture. A second blow covers nothing up again, also when a grazed stone falls.
6. No triangle beyond those of the stones, and a hit takes the processor under 0.1 ms. Old scenes are not slower. What the plaster costs the graphics card in every picture is a second number, measured on the Mac.
7. An agent that didn't build it looks from 2 m, straight on and from 30 degrees, beside a photo of real broken plaster: does the edge look thick, and does it go round the corner? Yes to both.

**Two tries each.** If the edge still looks bad from 2 m after that, leave out the depth and keep the ragged rim with its dark lip.

## Not this
Ivy and icicles that hang free, footprints in deep snow, drips that run while one watches, cracks that creep. Wetness stays as it is, since it works.

**The four games:** siege: plastered walls. Town: car paint, rust, plasterboard. Hero on foot: mossy ruins, snow. Flying: paint, soot, ice on wings.
