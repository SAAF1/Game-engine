# Light plan

- **Status:** Proposed, 2026-12-28. Nothing is built until `@saaf1` has seen it
- **Asked:** `@saaf1`: "really cool dynamic lighting ... do a lot more research before you implement on like the absolute top tier of lighting, and then how we could try to make that happen within a reasonable budget."
- **Belongs to:** the engine, for any game. Replaces job L5 in [Milestone 2](SPEC-M2-one-breathtaking-scene.md)

## In short
The best games stopped painting light in by hand and let it travel: in at the window, off the floor, onto the ceiling. They use graphics chips made for that. The M1 Pro has none, so we do a coarse version of the same thing.

**One idea: every large thing carries a coarse map of its own walls and a grid of points that know how much light reaches them.** Everything else reads that grid: surfaces, reflections, people, smoke, dust.

![Below deck, now and in the old trial](../pictures/2026-12-28-light/room-now-and-trial.jpg)

All at noon, below deck. **1:** the engine alone. A closed room is as bright as outdoors, because sky light goes through walls. That is our largest fault in light. **2:** today. The ship's tool [paints the hold dark](../../tools/cooker/make-detailed-ship.mjs), so it works for that room only, stays dark if a wall breaks, and doesn't darken what else is in there. **3:** our own [trial from 25 December](https://github.com/SAAF1/Game-engine/blob/m2/l5-light-trial/collab/tasks/TASK-L5-light-trial.md), where light comes in by the hatch. Its ceiling is still wrong. 1 and 3 show an older ship.

**Second opinion:** [Gemini compared seven ways](https://github.com/SAAF1/Game-engine/blob/gemini/light-brainstorm/docs/research/light-brainstorm.md) and attacked this plan. It would keep the idea and change four things. What we took is under [What Gemini changed](#what-gemini-changed).

## What the best do
| Who | How | Cost they give | For us |
|---|---|---|---|
| [DOOM: The Dark Ages](https://advances.realtimerendering.com/s2025/index.html) | All bounced light live, 60 pictures a second on every machine | 1.4 to 2.1 ms on consoles (read by Gemini, slide 32) | Uses ray tracing chips. We can't, but its grid of points and its way to dim reflections carry over |
| [Unreal's Lumen](https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-technical-details-in-unreal-engine) | Without such chips: rays through a coarse map of the scene, colors from a store of its surfaces | About 8 ms on consoles at 1080p | Too dear whole, but the coarse map is the idea to take. Epic wants walls at least 10 cm thick, or light leaks |
| [Assassin's Creed Shadows](https://x.com/VisualFidelity/status/1902050972769382589) | Live at 30 on base consoles, prepared beforehand at 60: 5 days of work, 10 GB (read by Gemini) | About 15% of the frame rate in [one test](https://overclock3d.net/reviews/software/assassins-creed-shadows-pc-performance-review-and-optimisation-guide/4/) | Even they prepare it on weaker machines |
| [Flax engine](https://docs.flaxengine.com/manual/graphics/lighting/gi/realtime.html) | **Grid of points, rays through a coarse map, no special chip** | 0.5 to 1 ms on an RTX 2080 Ti | **Nearest to what we need** |
| [Research on the same](https://ar5iv.labs.arxiv.org/html/2007.14394) | Same | Under 1 ms on an RTX 2080 Ti, under 5 ms on a GTX 970M laptop at its lowest quality | Our guess: the M1 Pro lands between the two |
| [Assassin's Creed 4, air](https://bartwronski.com/wp-content/uploads/2014/03/ac4_gdc.pdf) | Beams and fog in a coarse box of air | 1.1 ms on an Xbox One | Affordable |
| [Frostbite](https://ea.com/frostbite/news/approximating-translucency-for-a-fast-cheap-and-convincing-subsurface-scattering-look) | Light through thin things, faked | None given | Nearly free |
| [Bevy's Solari](https://bevy.org/news/bevy-0-20/) | Full ray tracing, runs on macOS | None given | No: without ray tracing chips it can't be fast, and it has no noise filter on macOS |

**What was read:** Epic's page, and [AMD's manual](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/blob/v1.1.4/docs/techniques/brixelizer-gi.md) for the same idea. This machine can't open the other pages, so their rows come from search extracts and aren't checked against the source. None gives a number for an M1.

## Prepared beforehand, or live?
Our trial prepared it: 9 to 18 seconds for each model. On deck it came within 13 to 19% of the exact answer, against 27 to 56% without it. But **a hatch opened later stayed 98% too dark below.** An engine where doors open and walls break needs it live. The trial's exact but slow answer (`eng-light/src/truth.rs`) stays useful as the judge.

## The design
1. **Wall map.** Boxes of about 20 cm: solid or not, color, glowing or not. `eng-sim/src/solid.rs` already makes such a map from simple shapes, for loose water. **Light uses the same function**, so a hole that lets water through lets light through. It needs two things more: colors, and **thin walls as a shut side between two boxes**. A plank of 2 cm must not become a wall of 20.
2. **Light grid.** A point about every 50 cm. Each picture a few of them send out rays through the wall map. Where a ray ends, it takes the light there: sun, sky, lamp, fire, or the grid's own light from before, which gives further bounces for free. Points inside walls are left out. Points near something that changed, such as a door or a lamp, go first.
3. **It rides along.** Map and grid belong to the thing, so a house, ship, train or cave work alike, also while rolling.
4. **Everything reads the grid.** Surfaces for bounced light. **Reflections are dimmed by it**, or floors in dark rooms mirror the sky, as in the trial. People, smoke and dust too.
5. **Sharp shadows stay as they are** for the sun and the nearest lamps. The grid only does the soft rest.

Bevy's `IrradianceVolume` can place such a grid on any object, but **its shader isn't good enough** (checked in the pinned source): it doesn't turn with a tilted room, reads through walls, leaves everything outside a grid without sky light, and doesn't dim reflections. We swap that one shader for our own, the way `cinema/replaced.rs` already does with four others.

## "Surface scatter"
Light that goes into a thing and comes out elsewhere: a red ear against the sun, a leaf, a candle, a sail, a lampshade. Skin, hair, shirts and sails already have some, each in its own way. It becomes one setting for every material: how thin, and what color shines through. Cheap, and it looks best once the grid gives it light to work with.

## Order, by what it gives for its cost
| | Step | You see | Card, **guessed** |
|---|---|---|---|
| **1** | Wall map, light grid, dimmed reflections, eyes that adapt | Rooms are dark, light falls in and bounces. A red wall tints the floor. A door opens and the room fills with light. From indoors the outside is bright, then you step out and it settles | 1 to 1.5 ms |
| **2** | Lamps, fire and flashes feed the grid | A carried lamp lights a whole room, not a circle | Little more |
| **3** | Air: beams through windows, dust in them | The look in `@saaf1`'s two reference photos | 0.5 to 1 ms, only where wanted |
| **4** | Light through thin things | Ears, leaves, cloth, wax | Almost none |

**Not now:** hundreds of lamps with shadows each, mirrors that show the room, light bent by glass or water, a grid for whole landscapes. All can be added to the same grid later.

## What it may cost
At most **2 ms of the card's time** in a full battle at 60. The battle with guns runs at 57 today, so these 2 ms must be saved elsewhere before it is switched on there. Only the nearest things get a live grid; far ones keep a cheap average. Indoors there is room: no sea is drawn.

## First trial: one room on land
A plain room with a window, a door, a red wall and a lamp, in `sandboxes/land`. No ship.
- **In it:** one wall of 2 cm with full sun behind it, the hardest case for leaks, and a glossy panel for reflections.
- **Pictures:** door shut and open. Sun low and high. Lamp carried through at night. A hole knocked in the wall. The room tilting.
- **First our shader, with light worked out exactly by the slow judge, then the live rays.** So a fault shows where it comes from.
- **Go on if:** within 20% of the exact answer in the middle of the room, the worst tenth beside the thin wall at most 1.5 times too bright, tilting by 15 degrees changes nothing by more than a tenth, the light follows a door within half a second, and at most 1.5 ms on the Mac. Then the same code in a ship's hold, without the dark paint.
- **Stop and show it if** one round doesn't convince. The way back is the prepared version, with a state for each door.

## What could go wrong
1. **Leaks through thin walls.** The trial's worst tenth was 3 to 4 times too bright below deck. Cures in order, cheapest first: read a little away from the wall; leave out points in walls; ask the wall map whether a point can be seen from here, for every fourth dot. Gemini expects that only the last one works for thin walls, at 0.35 to 0.6 ms (its guess).
2. **Light that lags or flickers.** Few rays are noisy, averaging them is slow. A flash can't wait, so flashes go in directly.
3. **A visible edge** where a grid ends. It fades out.
4. **Two boxes at once**, such as a cart in a house. The smaller one counts.
5. **Speed on the Mac is a guess** until the trial has run there.

## What Gemini changed
| Its point | Ours |
|---|---|
| Bevy's own shader for light grids won't do | **Taken.** Checked in the source, true |
| Thin walls need their own mark in the wall map | **Taken** |
| Eyes that adapt belong in step 1: dark rooms can't be judged without | **Taken** |
| Points near a change go first | **Taken** |
| A test room with a thin wall and a tilt, with limits | **Taken** |
| Sunbeams: Bevy's fog works them out for every dot and ignores the light grid. One coarse box of air instead | **Taken**, for step 3 |
| Outdoors: a second, coarse grid that moves with the camera | **Later.** Sums say a town in 50 cm steps would need 3.8 GB, so the fine grid is for rooms and things that move |
| Wall maps that leave out empty and full space, for caves and long ships | **Later.** One room needs 60,000 boxes |
| Total 1.1 to 2 ms | A guess like ours, and it just fits. The Mac decides |
