# Light plan

- **Status:** Proposed, 2026-12-28. Nothing is built until `@saaf1` has seen it
- **Asked:** `@saaf1`: "really cool dynamic lighting ... do a lot more research before you implement on like the absolute top tier of lighting, and then how we could try to make that happen within a reasonable budget."
- **Belongs to:** the engine, for any game. Replaces job L5 in [Milestone 2](SPEC-M2-one-breathtaking-scene.md)

## In short
The best games let light travel by itself: in at the window, off the floor, onto the ceiling. Many use chips the M1 Pro doesn't have, but some of the best don't: Enshrouded and 007 First Light.

**One idea: every large thing knows its rooms, and each room has its own coarse points that know how much light reaches them.** Everything reads those points: surfaces, reflections, people, smoke, dust.

**Darkness comes first, bounce second.** What makes a place look real is mostly that the sky can't get in, that corners are dark and that shiny things indoors don't glow.

![Below deck, now and in the old trial](https://raw.githubusercontent.com/SAAF1/Game-engine/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-light/room-now-and-trial.jpg)

All at noon, below deck. **1:** the engine alone. A closed room is as bright as outdoors, because sky light goes through walls. That is our largest fault in light. **2:** today. The ship's tool [paints the hold dark](../../tools/cooker/make-detailed-ship.mjs), so it works for that room only, stays dark if a wall breaks, and doesn't darken what else is in there. **3:** our own [trial from 25 December](https://github.com/SAAF1/Game-engine/blob/m2/l5-light-trial/collab/tasks/TASK-L5-light-trial.md), where light comes in by the hatch. Its ceiling is still wrong. 1 and 3 show an older ship.

**Looked at from three sides:** [two research agents and two tests of our own](../research/light/README.md), and [Gemini](https://github.com/SAAF1/Game-engine/blob/gemini/light-brainstorm/docs/research/light-brainstorm.md). All three kept the idea. What they changed is [at the end](#what-the-reviews-changed).

## What the best do
| Who | How | Cost they give | For us |
|---|---|---|---|
| [DOOM: The Dark Ages](https://advances.realtimerendering.com/s2025/content/SOUSA_SIGGRAPH_2025_Final.pdf) (read) | Bounced light live, 60 pictures a second on every console | 1.4 to 1.7 ms on Xbox Series X and S, 1.55 on PS5 | Uses ray tracing chips. About a third of the work feeds the points; the rest is for every dot, which we leave out. We take its way to dim reflections |
| Enshrouded | Everything breaks and builds, nothing prepared, own rays through a map of distances, no special chip | None found | **Nearest to us**, and shipped |
| [007 First Light](https://advances.realtimerendering.com/s2026/content/AlexanderMueller_Smolder_Siggraph26.pdf) (read in part) | Points 60 cm apart in three boxes round the camera. Aims at 60, no special chip | None for this. "A high sampling cost": 8 points for each box | Same family. We avoid that cost |
| Teardown | No bounced light at all, only good darkness and soft shadows | None found | Shows how far darkness alone goes |
| [Unreal's Lumen](https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-technical-details-in-unreal-engine) | Without such chips: rays through a coarse map of the scene, colors from a store of its surfaces | 4 ms on consoles at 1080p for 60 pictures a second, 8 ms for 30 | Too dear whole, but the coarse map is the idea to take. Epic wants walls at least 10 cm thick, or light leaks |
| [Assassin's Creed Shadows](https://advances.realtimerendering.com/s2025/content/Advances%202025%20-%20Raytracing%20the%20world%20of%20Assassin's%20Creed%20Shadows.pdf) (read) | Points, then rays for each quarter dot, at 30 | Points 0.9 ms, the rest 4.6 ms on PS5 | **"Probe interpolation always leaks."** Testing whether a point can be seen wasn't enough. They only stopped most of it by sorting points and surfaces into indoors and outdoors |
| [Flax engine](https://docs.flaxengine.com/manual/graphics/lighting/gi/realtime.html) | **Grid of points, rays through a coarse map, no special chip** | 0.5 to 1 ms on an RTX 2080 Ti, perhaps only the extra for having no chip | Same family |
| [Research on the same](https://ar5iv.labs.arxiv.org/html/2007.14394) | Same | Under 1 ms on an RTX 2080 Ti, under 5 ms on a GTX 970M laptop at its lowest quality | About 2.5 ms for us at its lowest quality, so **rays in every picture are too dear** |
| [Assassin's Creed 4, air](https://bartwronski.com/wp-content/uploads/2014/03/ac4_gdc.pdf) | Beams and fog in a coarse box of air | 1.1 ms on an Xbox One | Affordable |
| [Far Cry 3](https://media.gdcvault.com/gdc2012/slides/Programming%20Track/Stefanov_Nikolay_DeferredRadianceTransfer.pdf) (read) | **Points that remember shares, not light.** Sun and sky multiplied in live | Under 0.5 ms and 1 MB, on consoles of 2012 such as the PS3 | **Our step 1, on far weaker machines.** Leaked indoors too, until artists placed a box in each building by hand |
| [Frostbite](https://ea.com/frostbite/news/approximating-translucency-for-a-fast-cheap-and-convincing-subsurface-scattering-look) | Light through thin things, faked | None given | Nearly free |
| [Bevy's Solari](https://bevy.org/news/bevy-0-20/) | Full ray tracing, runs on macOS | None given | No: without ray tracing chips it can't be fast, and it has no noise filter on macOS |

**What was read:** the rows marked so, Epic's page, the 2020 paper on points and rays, and [AMD's manual](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/blob/v1.1.4/docs/techniques/brixelizer-gi.md). The others come from search extracts. None gives a number for an M1 Pro.

**What it adds up to.** Two big games met our leak and ended at the same cure: keep indoors and outdoors apart. Both needed boxes or planes made beforehand, and both know only "in" and "out". **Ours finds every room by itself, also after a wall breaks.** We found nobody who has published that, so the trial has to prove it.

## The design
1. **Wall map.** Boxes of about 20 cm: open or not, color, glowing or not. `eng-sim/src/solid.rs` already makes such a map for loose water, and **light uses the same function**, so a hole that lets water through lets light through. New: colors, and thin walls as a shut side between two boxes, because a plank of 2 cm must not become a wall of 20.
2. **Rooms, found by the engine.** From the wall map alone: wide spots are rooms, narrow necks between them are openings. A door, a window, a hatch and a shot hole are all the same thing: an opening with a size. Worked out on the processor, only when a wall changes. Nobody marks rooms by hand.
3. **Each room has its own points,** 0.5 to 1 m apart. **A spot reads only the points of its own room.** That is the cure for leaks, and it costs one more read instead of eight tests. In our test a plain grid put 42% of full daylight into a sealed room; this put in none.
4. **Points remember shares, not light:** how much of each opening and lamp reaches them, bounces included. The light itself is multiplied in for each picture. So sun, clouds, a swinging door and a rolling ship cost almost nothing, and **rays are only sent when a wall or a lamp moves**, few at a time. They run in small batches: long ones have hung this card before.
5. **It rides along.** Map, rooms and points belong to the thing, so a house, ship, train or cave work alike, also while tilting.
6. **Everything reads the same points.** Surfaces, people, smoke and dust. **Reflections are dimmed by them.** Outdoors the points only say how much sky there is.
7. **Sharp shadows stay as they are** for the sun and the nearest lamps.

Bevy's `IrradianceVolume` won't do (checked in the pinned source): it doesn't turn with a tilted room, reads through walls, takes the sky's light away outside a grid, and doesn't dim reflections. We put our own reading in our surface shader.

**Rooms are worth more than light.** The same rooms can say what the camera can't see and needn't draw, how a voice echoes and is muffled by a door, where smoke and water go, and how people find their way. Those come later, but this is built so that they can ask.

## "Surface scatter"
Light that goes into a thing and comes out elsewhere: a red ear against the sun, a leaf, a candle, a sail, a lampshade. Skin, hair, shirts and sails already have some, each in its own way. It becomes one setting for every material: how thin, and what color shines through. Almost free, so it comes with step 1. It has to respect shadow, or things glow in the dark.

## Order, by what it gives for its cost
| | Step | You see | Card, **guessed** |
|---|---|---|---|
| **1** | **Darkness:** rooms, openings, dimmed reflections, eyes that adapt, light through thin things | Rooms are dark, light comes in at doors, windows and holes. A door opens and the room fills. From indoors the outside is bright, then it settles | 0.2 to 0.7 ms |
| **2** | **Bounce:** sun patches, lamps and fire color the points | A red wall tints the floor. A carried lamp lights a whole room, not a circle | Up to 0.4 ms, only after a change |
| **3** | **Air:** beams through windows, dust in them. Today's haze reads the points; no second fog beside it | The look in `@saaf1`'s two reference photos | 0.1 to 0.2 ms for haze, 0.5 to 1 for full beams, only where wanted |
| **4** | **Close bounce,** from the corner shading we already do | Color between things that nearly touch, also outdoors | 0.15 to 0.9 ms |

**Built so far:** steps 1 and 2 with sun, sky and lamps, and step 3 with beams, the glow around lamps and dust that rides with its room. Fire doesn't color the points yet. Only step 1 with the bounce of the sun has been timed on the Mac: 1.25 ms in the lit test room.

Each step stands alone. If bounce fails, the darkness stays. Eyes adapt **within limits**, or dark rooms turn gray again.

**Not now:** hundreds of lamps with shadows each, mirrors that show the room, light bent by glass or water, a grid for whole landscapes. All can be added to the same grid later.

## Outdoors, from Gemini's review (PR #145)
| Idea | Where it stands |
|---|---|
| **Shadows of clouds** drifting over sea and ships | **Built.** They darken the sun for everything at once: sea, ships, haze, smoke, spray and beams |
| Small shadows right where things touch, outdoors | **Tried, dropped.** In a before/after of the deck (Bevy's `ContactShadows`, 12 steps, 25 cm) one hardly sees a change: the shadow maps and the corner shading already do it |
| One description of sky, sun, haze and exposure | Built for each hour (`SkyChoice`). **Missing:** going smoothly from one to the next |
| Light from the sea onto the hull | Partly built: the cooked skies have a sea below the horizon (`tools/sky-cooker`). It doesn't know where the ship shades the water |
| Shadows seen through a sail, lamps mirrored in the water, smoke lit by a flash | Built |

## What it may cost
A first version may go over this. `@saaf1` expects light and atmosphere together to do so, and is fine with it as long as it stays within reason and there is a believable way back down (2026-12-29). The goal afterwards stays:

At most **2 ms of the card's time** in a full battle at 60, and that is not there today: the battle with guns runs at 57, four ships in a storm at 49. So light must pay for itself:
- It replaces today's light from above, which is worked out twice under a deck: 0.2 to 1 ms.
- One lamp with shadows keeps every man moving, seen or not (`scene.rs`, `any_way`). Fix that before step 2.
- Rooms can hide more people and things.

What isn't paid for that way is switched off in the largest battles until it is.

**Proposed savings.** Gemini's ideas for this, to weigh when it is built. Options, not decisions, and none is measured unless it says so. What the numbers mean: [SAVINGS.md](../SAVINGS.md).
- **Pays for the light:** don't draw what walls hide (E267). For the sea it is [built and parked](../SAVINGS.md#ships-land-and-walls). Rooms can say what is hidden (F27).
- **Cheaper to read:** 2 looks instead of 6 (E084), corner shading at half size (E054), sun shadows worked out once per dot (E053).
- **Cheaper to keep up:** light stored by where it comes from follows a rolling ship at once (E051), the last bounces by formula (E063), walls sorted once (E066, built; E067), fixed lanterns remember where their light reaches (E068, [tried, small gain](../research/efficiency-500-sorted.md#the-speed-round-job-109)).
- **For later steps:** light redone only near a new hole (E074), rooms and openings worked out when the model is prepared (F36), soft light from windows as real areas (E095), soft darkness between ships side by side (E099), a map of distances to walls for everything (E086).
- **The same rooms** can serve sound (E495) and people finding their way (F22).

## First trial: two rooms on land
A small house in `sandboxes/land`. No ship. One room with a window, a red wall and a door; behind a 2 cm wall a second room without a window. A matt ball and a chrome ball in each, because leaks and glow show on them first.
- **Pictures:** door shut, half open, open. Sun low and high. A hole knocked in the wall. The house tilting. A lamp carried through at night (step 2).
- **First with light worked out by the slow, exact judge** (`eng-light/src/truth.rs`, from our [December trial](https://github.com/SAAF1/Game-engine/blob/m2/l5-light-trial/collab/tasks/TASK-L5-light-trial.md)), read in our new way. Then the fast version. So a fault shows where it comes from.
- **Go on if:** the sealed room gets at most 0.1% of the light outdoors; the middle of a lit room is within 20% of the exact answer; tilting by 15 degrees changes nothing by more than a tenth; light follows a door within a tenth of a second and a new hole within half a second; step 1 takes at most 0.7 ms on the Mac.
- **Then** the same code in a ship's hold, without the dark paint.
- **Stop and show it if** one round doesn't convince.

## What could go wrong
1. **The seam in an open doorway,** where two rooms meet. Both sides must be mixed there. Not tested yet.
2. **Rooms found wrongly** in odd shapes. Only made-up houses and a cave have been tried, no real ship.
3. **Too few shares.** We guess that four openings and lamps for each point are enough. A wall full of holes may need more.
4. **Speed on the Mac is a guess** until the trial has run there.
5. **Spots near a window or an edge** are off by a third or more with coarse points. The eye may forgive it. Corner shading helps.
6. **Forests and streets have no rooms.** There the points only say how much sky there is.

## What the reviews changed
| Point | From | Ours |
|---|---|---|
| Darkness first, bounce second | Agent 1 | **Taken** |
| Leaks come from reading the points, not from the rays: each room needs its own | Agent 2 | **Taken**, and measured |
| Openings are the lamps of a room | Both agents | **Taken** |
| Rays only after a change, because rays in every picture don't fit | Agent 2 | **Taken** |
| Someone must mark the rooms | Agent 2 | **Solved, in made-up houses:** the engine finds them |
| Nothing pays for the light | Agent 2 | **Taken** |
| Bevy's own shader won't do; thin walls need their own mark; a tilt in the trial | Gemini | **Taken** |
| Test for every fourth dot whether a point can be seen | Gemini | **Not needed:** own points for each room are as good and cheaper |
| A second, coarse grid outdoors that moves with the camera | Gemini | **Later** |
| Eyes that handle a dark room and a bright window at once | Agent 1 | **Later**, 0.2 to 0.3 ms by its guess |
