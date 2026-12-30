# Coats: whatever lies on top of something else

- **Status:** Approved by `@saaf1` on 2026-12-30: steps 1 to 3. Step 4 waits for a game that needs it. An independent agent reviews the plan before step 1.
- **Built on:** the [surfaces](../../crates/eng-bevy/src/surface/README.md) we have, [Models](./MODELS.md), [Breaking](./BREAKING.md).
- **Tried:** [one function of 20 lines](../research/making-things/layers/coats.py) made limewash, plaster, moss, ice, peeling paint and rust, [see the picture](../pictures/2026-12-30-coats/one-coat-many-things.jpg). Flat walls, outside the engine. Its speed says nothing about the engine's.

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
| **Thick** | 0 is a stain | 0 | 2 cm | 0 |
| **Even** | Does it follow the bumps or level them out? | Follows | Levels | Follows |
| **Hides** | How much of what is below | Most | All | All |
| **Sticks** | How far it flakes round a blow | Only there | Wide | Only there |
| **Order** | What it lies on. **It goes when that goes** | Stone | Stone | Plaster |
| **Amount** | One number that time or weather may turn | | | Grows |

What it *does* to a thing has a place in the file too, and stays unused until a step needs it: weight, slipperiness, whether it burns, whether it keeps water out. Two centimetres of plaster weigh about 35 kg per square metre; ice can bring down a plane or turn a ship over.

## Does it need a picture of its own?
**Thin ones mostly not.** In the trial paint, limewash and primer are one color and some computed unevenness. Moss and rust took a picture, shared by everything that has moss or rust. Plaster went without, and `@saaf1` found it too smooth: seen up close it needs a shared picture of its bumps. A shared picture costs about 10 MB, once.

**Never a painted picture for each object.** That is what fills memory, and it makes copies look like copies. The exception is a real picture: a sign, a mural, a ship's name.

## Speed
- **A stain without a picture** costs a little arithmetic for each dot on screen.
- **A coat with a picture** costs three more looks for each dot it covers. At most two of them on one thing.
- **A thick coat saves work.** A plastered wall of 10 by 5 m hides about 430 stones. They are neither drawn nor cast shadows until the wall is hit, and then only in that stretch.
- **Far away** a coat is only its average color.
- **Nothing in physics,** at rest or when hit, except its weight.

## How a thick coat is drawn
Two ways. Step 3 tries the first and falls back on the second.
1. **A sheet in front of the wall,** as far out as the coat is thick, with ragged holes where it was hit. The real stones stand behind it, so the depth is real.
2. **Painted on the stones,** with a dark rim round the holes. Cheaper, flat from close by. Gemini's proposal.

Holes follow from the notes Breaking keeps anyway. A graze that breaks no stone needs one more small note: where and how large. A loose stone loses its coat and keeps a stain of its color.

## No two pieces alike
Not dice for each piece, which looks like a toy (first picture). Two dials for each part: **craft** (machine, trade, rough) and **age** (new, used, weathered, ruin).
- **Groups:** stones of one load share a color. A repair is a patch of newer ones.
- **Worn edges and dark joints.** The surface shader can do both already. The recipe has to say where.
- **Causes:** damp and mud at the foot, runs under sills, sun on top, hands on rails.
- **Drawn only.** Openings, hinges, floors and what one bumps into stay exact.
- **Strength differs a little** from piece to piece, so breaks are less tidy.

## Steps
Each is tried on a stone wall, a plank wall and a steel plate, none of them on a ship.

| Step | Done when |
|---|---|
| **1. Craft and age.** Groups, worn edges, dark joints, **and bumps:** tool marks, uneven faces, plaster that is not smooth | Beside a real photo, from 2 and 20 m, an agent finds nothing too smooth. An agent that didn't build it can't find the dice. The same text gives the same wall |
| **2. Stains.** Coats as text, up to four on a thing, by rule | Limewash, tar, rust, soot and moss without new code for any of them. The full battle is not slower without coats, and by less than 0.3 ms with them |
| **3. Thick coats.** After Breaking part g | Plaster hides the stones, flakes wider than the hole, and takes its moss along. An unhurt plastered wall is cheaper than the bare one, measured |
| **4. Amount over time.** Only when a game wants it | Ice grows on a mast, adds weight, and falls off when hit |

**Two tries each.** If the sheet of step 3 looks bad from 2 m after that, use the painted way.

## Not this
Ivy and icicles that hang free, footprints in deep snow, drips that run while one watches, cracks that creep. Wetness stays as it is, since it works.

**The four games:** siege: plastered walls. Town: car paint, rust, plasterboard. Hero on foot: mossy ruins, snow. Flying: paint, soot, ice on wings.
