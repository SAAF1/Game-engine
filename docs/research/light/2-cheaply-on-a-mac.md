# Top-class moving light, cheaply, on an M1 Pro

28 December 2026. Research only: no engine code, no build, no test run. Sections 1 to 8 were written **before** reading `LIGHT-PLAN.md` or anything by Gemini. Section 9 came after.

Marks: **[read]** opened the source. **[extract]** seen only in search results. **[sum]** worked out here. **[guess]**. **[memory]**. "Ours" means M1 Pro, 16 graphics cores, 2560x1440 window, 1707x960 drawn.

**In short**
1. There are no 2 ms free. The four-ship battle takes 19.9 ms of the card and 20.1 ms a picture today, so new light has to be paid for by taking old light out.
2. Nobody has published bounced light over a whole scene in 2 ms on hardware like ours. Two cheap halves together can do it: near bounce from the picture, and a coarse light grid that every large thing carries.
3. The main danger is thin walls, not speed. A small project with 0.12 m walls tried a grid three times and gave up three times.
4. Don't trace rays all the time. Work out once how light comes in through each opening, then multiply.
5. Don't use Bevy's own irradiance volumes. They turn the open-air sky light off and don't know walls.

## 1. The methods side by side

| Method | Published time, machine | Memory | Delay | Thin walls | Moving rooms | For us |
|---|---|---|---|---|---|---|
| Light points in a grid, rays through distance fields (Godot SDFGI, then HDDAGI) | Static light and rays 2.43 ms, then 0.93; GeForce 1650, resolution not seen [extract, [PR 86267](https://github.com/godotengine/godot/pull/86267)] | A few 3D pictures of 128³: 4 MB each [sum] | Several pictures | Leak | Bad: grid follows the camera, so a ship sails through it | Good idea, wrong space |
| The same with distances stored (DDGI) | 1 to 2 ms, RTX 2080 Ti [extract, [author's page](https://morgan3d.github.io/articles/2019-04-01-ddgi/)]. 2.24 to 2.44 ms on a 10 W handheld, OneXFly [extract, [kooch 2210](https://github.com/lobinuxsoft/kooch/pull/2210)] | Medium | 0.1 to 1 s | Less, not none | Only if the grid moves along | Too many reads for each dot |
| Voxel cones (CryEngine SVOGI) | 3 to 4 ms for corner shading and sun bounce, under 2 for corner shading alone, Xbox One, resolution not given [extract, [CryEngine](https://www.cryengine.com/docs/static/engines/cryengine-5/categories/23756816/pages/25535599)]. NVIDIA's: filling alone 7 + 4.7 ms, GTX 980 [extract, [GDC 15](https://developer.download.nvidia.com/assets/events/GDC15/GEFORCE/VXGI_Dynamic_Global_Illumination_GDC15.pdf)] | Large | Small | Leak badly: cones get wider than walls | Refill as they move | No |
| Light spreading from cell to cell (LPV) | "A few milliseconds", Xbox 360 [extract] | Small | One cell a step | Leak | Bad | No |
| Radiance cascades in 3D, "split" | 8.6 to 11.5 ms, RTX 3080 laptop, without depth and shadow rays [extract, [paper](https://arxiv.org/abs/2607.20384)] | Medium | None to small | Few | Needs a scene of rays | 5 times over budget on a far faster card |
| Radiance cascades on the screen | 2 / 6 / 26 ms low / medium / high, machine not seen [extract, [Chalmers](https://odr.chalmers.se/items/9e42007a-bb60-440f-ba28-04410822758f/full)] | 0.03 to 3.9 GB | None | None | Free | Only sees what is on the screen |
| Discs on surfaces (EA's surfels) | 7 to 11 ms on PS5, second-hand [extract, [kooch 979](https://github.com/lobinuxsoft/kooch/issues/979)] | Medium | 0.5 s and more | Few | Good, they stick | Too dear |
| Unreal's Lumen, no ray hardware | 4 ms on consoles at 1080p for 60 FPS, 8 ms for 30, with reflections and fog [extract, [Epic](https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-performance-guide-for-unreal-engine)] | Large | Visible | Few | Fair | Twice the budget on twice the card |
| **Near bounce from the picture**, in the corner-shading pass | **+0.14 to +0.66 ms, M1 Max**, 2560x1440 at scale 0.8 [extract, [PR 145](https://github.com/GaelQuinta/minecraft-metal-shaders/pull/145)] | One picture | None | None | Free | **Yes.** Only closest metres, only what is seen |
| **Paths worked out before, light multiplied in later** (Far Cry 3, The Division) | Reading under 0.5 ms, Far Cry 3 on consoles, 760 KB [extract, [GDC 12](https://media.gdcvault.com/gdc2012/slides/Programming%20Track/Stefanov_Nikolay_DeferredRadianceTransfer.pdf)] | Small | None for light, long for walls | Leak indoors | Free if stored with the thing | **Yes**, with openings that can change |
| **Rooms joined by openings** | Spreading 0.4 ms, one thread of a 2.4 GHz Core 2 Duo, 8,000 spots, doors by changing the numbers [extract, [Barringer](https://rasmusbarr.github.io/blog/realtimegi-pt3.html)] | Tiny | None | **None** between rooms | Free | **Yes**, where there are rooms |

- **Small teams.** Teardown has **no** bounced light, only rays for shade and shadow through a block of voxels per object [extract, [80.lv](https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech)]. Tiny Glade: rays along the screen first, rays against simple shapes where that fails [extract, second-hand]. Enshrouded: own rays through distance fields, "2 to 8 times faster" in 1.0 [extract, second-hand]. I found no times for any of them. Flax: 0.5 to 0.9 ms **extra** for tracing without hardware, RTX 2080 Ti [extract]. Bevy: I found no living 3D crate for this without ray hardware.
- **Closest to us:** a [proposal for M1 and M2](https://github.com/GaelQuinta/minecraft-metal-shaders/issues/200) with one bit per block and light points. It guesses 1.5 to 3 ms **on an M1 Max**, up to twice our card, and measured nothing [extract].

## 2. Cures for light through thin walls

| Cure | Price | Works against |
|---|---|---|
| Read a bit in front of the surface | Nothing (`surface.wesl` `soaked_here` does it) | The wall you look at. **Not** the floor beside a wall: its reads still reach sideways through it |
| Mark bad cells and shift the read ([Unity](https://unity.com/blog/engine-platform/new-ways-of-applying-global-illumination-in-unity-6)); rooms as layers (Unity: at most 4) | 1 more read or mask | Most; fails when no good place is near |
| Store distances, test each neighbor (DDGI) | 16 reads for each dot instead of 4 [sum]: 0.4 to 1.2 ms ours against 0.1 to 0.3 [guess] | Most. GI-1.0 says points in the world still leak [extract] |
| Light stored on the surfaces | No leak at all. Needs every surface unfolded, and again after each break. Men and smoke still need a grid | Everything |
| **A block of cells for each room, filled a cell past its walls with that room's own light** | 1 more read: which room is this? | Everything but the doorway, where two blocks must be mixed |

**Warning from someone who tried:** [biomes2](https://github.com/bobmitch/biomes2/pull/35) put indoor light in a grid three times. All failed, because the wall is 0.12 m thick and every grid was 4 to 16 times coarser [extract]. Light on the surfaces, in 12.5 cm squares, worked: a sealed room 0.0029 nits, with a 2 x 4 m doorway 48.5. Planks are as thin as that wall. So: **never let one grid cross a wall.** Give each side its own cells. I prefer that to light on surfaces because our things break.

## 3. Ways to spend less

- **Fewer rays, not fewer dots.** Bounced light changes slowly in a room's own space. A ship that sails and rolls doesn't change its inside. Recompute only when something opens, breaks or burns.
- **Half size buys little here.** We already draw 44% of the dots. Half size of that is 854x480, 11% of the window [sum], and ropes and planks are lost. Use few samples at the drawn size and let `join.wesl` smooth them over time: that is already paid for. A separate noise filter would be a second payment.
- **One light sample for a small thing**, such as a man or a barrel, not one for each dot.
- **The processor shares the memory.** Bevy keeps mappable buffers on for this kind of machine (`bevy_render renderer/mod.rs:323`), so the processor can write them with no copy. wgpu can't let it write **3D pictures** (`wgpu-hal metal/device.rs:561`); they need a copy. For 100,000 cells of 24 bytes, 2.4 MB: about 0.01 ms [sum].
- **Work beside other work.** wgpu has one queue on Metal (`adapter.rs:78`) and no separate "async compute". But Apple says shape, dot and compute work run side by side "whenever there are no data dependencies" ([WWDC20](https://developer.apple.com/videos/play/wwdc2020/10632/)) [read]. So a light step that needs nothing of **this** picture, put first, can hide beside the shapes and shadows. One that reads this picture's depth can't. Nobody has measured it here.
- **Packing.** RG11B10: 4 bytes, can be written by compute here (`adapter.rs:262`). RGB9E5 can't, through wgpu. Six directions take 24 bytes a cell; one ship at 1 m, 14,400 cells: 0.35 MB [sum]. Build up over time in 16-bit floats and copy out, or dark rooms get stripes [memory].
- **Fog.** Let the haze step read the same grid: 427x240 dots, 8 steps, about 1 million reads: 0.1 to 0.2 ms [sum, guess].

## 4. What the chip likes

- **Bytes to and from memory cost most.** "These actions consume the majority of your app's system bandwidth" [read, WWDC20]. Each extra full step that reads and writes the picture moves 26 MB: 0.13 ms at 200 GB/s [sum]. So read the grid **inside** the main pass, not in a step of its own.
- **Not reachable through wgpu 30:** tile shaders, imageblocks, reading the dot being drawn. So Apple's one-pass deferred light is closed to us, and staying "forward" is right.
- **Pictures beat buffers for reading in 3D.** They have a cache of their own and are stored in a friendly order [read, [tech talk](https://developer.apple.com/videos/play/tech-talks/10580/)]. But a picture that compute may write gets **no lossless packing** [read, [Apple](https://developer.apple.com/documentation/metal/optimizing-texture-data)]. That is why the format must be small.
- **16-bit maths** works and we use none. Apple said double rate on the A13 [read, [WWDC20](https://developer.apple.com/videos/play/wwdc2020/10603/)]; others measured the same rate on M1 but less waiting [read, [benchmarks](https://github.com/philipturner/metal-benchmarks)].
- **Group memory** 32 KB [read, [Apple's table](https://developer.apple.com/metal/Metal-Feature-Set-Tables.pdf)], enough for a 16³ block of cells. Group operations (subgroups) work.
- **Rays without ray hardware.** The M1 Pro does offer Metal's ray queries, in software (`adapter.rs:1163`, `:1326`). A plain M1 did 20.1 million rays a second in Sponza at 1280x720 [extract, [Usher](https://www.willusher.io/graphics/2020/12/20/rt-dive-m1/)]. Twice that is 40,000 rays in 1 ms [sum]. A walk through bits should be several times faster [guess].
- **Rays can hang our card.** `docs/SPEED-IDEAS.md` ("What hangs the card: rays over the whole picture"): 4 of 33 starts [read]. Keep every batch small and capped.

## 5. What we have, and what we would pay twice

**In Bevy 0.20.1** (`bevy_pbr-0.20.1/src`)

| Part | Finding |
|---|---|
| Irradiance volumes | **Trap 1:** with one in view, `found_diffuse_indirect = true` is set for **every** dot (`render/pbr_functions.wesl:711`), also outside the volume. The sky's soft light goes out in the open. **Trap 2:** more than one needs the binding arrays that `one_sky` turns off (`eng-bevy/src/lib.rs:71`), 3 ms in our battle. **Trap 3:** no walls. Nothing fills them live |
| Contact shadows | 16 depth reads for each dot **and each lamp**: for one or two lamps |
| Area lights | Cast no shadow: they shine through walls |
| Volumetric fog | 64 steps for each dot, sun only, needs shadow maps. We would pay for haze twice |
| Reflections on the screen, atmosphere, Solari | Need deferred drawing; doubles our sky; needs ray hardware. No |
| Auto exposure | Fits. We use a fixed exposure for each light (`cinema/mod.rs:434`). Deck to dark hold needs something, and it costs little next to light |

**In our engine.** The newest frame ([job 94](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/94-new-water-everywhere), four ships, overcast) [read]: shadows and choosing 1.93, depth 3.60, corners and sky 1.34, main 9.49, end 3.51.

| We pay already | Overlap or saving |
|---|---|
| Light from straight above, with `roofed()` (`surface/surface.wesl:111`) | Under a deck it is worked out **twice**: added by Bevy, then taken off again (`from_above`, `:136`, `:539`). A grid that knows the sky replaces both. Leaving it out saved 0.2 to 1.0 ms ([job 17](https://github.com/SAAF1/Game-engine/tree/mac/speed-results/docs/mac-speed-hour/17-one-last-step)). **This is the first money for the new light** |
| Corner shading, 0.7 to 1.5 ms | Finds which directions are blocked, then keeps **one number** (`cinema/corners.wesl`). Direction and near bounce are thrown away |
| Haze, 0.4 to 0.9 ms | Reads only the sky's color. Move it to the grid, don't add a second fog |
| Lamp shadows | Up to 92,000 triangles a picture. **And one lamp with shadows keeps every man moving, seen or not** (`scene.rs:350`; `docs/SPEED-IDEAS.md:420`), and all people together cost 2 to 7 ms. This may cost more than the light. I found no lamp or night job among the Mac's results |
| `soaked_cells` (`surface.wesl:86`) | A 3D grid that a thing carries in its own space. It works: copy its pattern |
| Smoke flashes | Light without shadow, also through decks |

**On/off tests can't judge this.** The same scene moves by 1 to 4 ms within one run. In job 58 the picture got 2.4 to 2.9 ms **dearer** without corner shading, in all three rounds, unexplained. Use the times of single steps, in turns, **and** the whole picture.

## 6. Three unusual ideas

**A. Openings are the lamps.** For a closed space, all outside light comes through a few holes. For each cell, store how much it sees of its strongest 4 openings, from 6 sides, bounce included. At run time each opening gets one color: what the sky or sea looks like in the direction it faces **now**. As the ship rolls, the hatch swings from cloud to dark sea and the hold breathes with it, for nothing.
- *Sum:* 14,400 cells x 4 openings x 6 sides x 3 colors = 1 million multiply-adds for each ship: about 0.01 ms.
- A door is one number from 0 to 1. A shot through the wall is a new opening: 16 rays from the 4,000 nearest cells, 64,000 rays, spread over 2 to 4 pictures. Light falls in within 0.07 s.
- *Weak spot:* storage grows with the number of openings (4 x 24 bytes a cell: 1.4 MB a ship). Forests and lattices have no countable openings; there use a plain "how much sky" grid.

**B. A light network of rooms, on the processor.** Each room is 6 flat sides. Openings are the lines between rooms. Solve who lights whom, every picture, on a spare core, and send the answers through shared memory. No line runs through a wall, so nothing can leak.
- *Sum:* 200 rooms x 6 sides x 10 links x 3 colors x 4 rounds = 144,000 multiply-adds. Barringer did 312,000 in 0.4 ms on a laptop core from about 2008. Ours: well under 0.1 ms, **none of it on the card**.
- *Weak spot:* someone must find the rooms. Automatic in houses and ships, vague in caves.

**C. Lamp shadows that stay with the ship.** One byte for each lamp and cell of 0.25 m: does the lamp reach it? A fixed lamp then costs **nothing** a picture, however the ship moves. When a door moves: 137,000 rays for a reach of 8 m [sum], over several pictures.
- *Weak spot:* a swinging lantern changes always, and edges are soft. Keep the real shadow map for the one nearest lamp.

## 7. My pick

**Two layers, one storage, nothing traced for each dot.**
1. *Near:* `corners.wesl` also returns the open direction and the bounce of the last picture.
2. *Far:* each large thing or piece of world carries walls as bits (0.25 m; 115 KB a ship) and light cells (1 m, six directions) **in a separate block for each room**. Filled by idea A, joined by idea B. Outdoors the same cells only hold "how much sky" and one bounce of the ground.
3. The haze and the men read the same cells. The light from above and `roofed()` go out.

| Cost, ours | ms |
|---|---|
| Near bounce: M1 Max 0.14 to 0.66, x 0.69 for dots, x 1.5 to 2 for cores | 0.15 to 0.9 [sum] |
| Rays, at most 32,000 a picture, only after a change | 0 to 0.4 [guess] |
| Reading in the main pass: 4 reads on 60% of the dots, 4 million | 0.1 to 0.3 [sum, guess] |
| Haze | 0.1 to 0.2 [guess] |
| **New work together** | **0.35 to 1.8** |
| Light from above goes (time of a picture, near the noise) | -0.2 to -1.0 [read] |

Far layer first: dark holds and lit doorways are what one notices.

**Smallest tests that could prove it wrong**
1. *Leaks and the 4 openings, no card needed.* One real hull, on the processor. Three pictures: sealed, hatch open, hole in the side. **It fails if** the sealed hold gets more than 0.1% of the deck's light anywhere, if the open hold is off by more than 20% from the exact answer, or if a bright line shows where a floor meets the hull. Published experience says a plain grid fails here, so also draw the plain grid beside it.
2. *Cost, before any real light.* In the hatch scene and the battle: 1 + 3 dummy reads in the surface shader, and one early step with 32,000 walks through random bits. Ten rounds in turns, times of single steps. **It fails if** the main pass grows by more than 0.4 ms or the picture by more than 0.8.
3. *A lamp, today's code.* Same battle with one lamp with shadows, then without shadows. If men and shadow maps cost more than 2 ms, fix that before anything else.

## 8. Blocked pages worth opening

| Page | Look for |
|---|---|
| https://github.com/GaelQuinta/minecraft-metal-shaders/pull/145 (and issues 139, 200; its `SSGI.md`) | The only times on an M1. Full or half size? Number of samples? Which column is which? |
| https://github.com/bobmitch/biomes2/pull/34 and /35 | Why three grids failed at 0.12 m walls. Cost of light on surfaces |
| https://advances.realtimerendering.com/s2025/index.html, "Fast as Hell: idTech 8 Global Illumination" | Times on Xbox Series S, and how they stop leaks. 60 FPS on all consoles |
| https://media.gdcvault.com/gdc2012/slides/Programming%20Track/Stefanov_Nikolay_DeferredRadianceTransfer.pdf | How 760 KB and 0.5 ms were done |
| http://mrakobes.com/Nikolay.Stefanov.GDC.2016.pdf | The Division: how light is kept out of rooms, PS4 times |
| https://www.youtube.com/watch?v=jusWW2pPnA0 | Tiny Glade: what stands in where the screen ends, times on old cards |

## 9. Against `LIGHT-PLAN.md`

Read only after all of the above. **We agree on the heart of it:** each large thing carries its walls and a light grid, everything reads that grid, Bevy's own shader for it won't do, sharp shadows stay. These points don't hold up:

1. **The leak is in the reading, not in the rays.** "A shut side between two boxes" keeps *rays* from crossing a 2 cm plank. A dot on the floor beside that plank still mixes the points on both sides of it. Reading away from the wall doesn't help there. The grid is 25 times coarser than the plank, and biomes2 failed three times at 4 to 16 times. Our own trial, with 50 cm cells, was 3 to 4 times too bright in its worst tenth. The third cure (a sight test for every fourth dot, 0.35 to 0.6 ms) is dear and has to be smeared over the edge where the error is. **Separate cells for each room belong in the design from the first day**, not on a list of cures.
2. **"1 to 1.5 ms" contradicts the plan's own table.** It cites under 5 ms on a GTX 970M *at lowest quality* and puts the M1 Pro above that card. With about twice its power [memory], that gives some **2.5 ms at lowest quality** [sum]. The Flax row looks too low as well: 0.5 to 0.9 ms is what tracing without hardware costs *extra* [extract]; its author names 1 ms plus 1.1 ms on an RTX 3070. The price is only in reach if rays are **not** traced in every picture.
3. **The grid is too fine for its rays.** 50 cm in a 60 x 12 x 20 m ship is 115,000 points. At 16 rays each and 32,000 a picture (my numbers; the plan gives none) that is 58 pictures: 1 s for one ship, 4 s for four [sum]. At 1 m: 0.12 and 0.5 s. Points near a door go first, which helps the first room, not the ones behind it.
4. **"Prepared or live" is the wrong choice, and our own trial said so.** It stored paths, not finished light, but with the hatch shut; so the open hatch stayed 98% too dark. Its task file names the way out: "let live sun and sky through a list of openings". The plan leaves that out. Bake with every door open and give each opening its own share: sun, sky and doors are then live for almost nothing. Lamps go through the rooms (idea B). Only new holes need rays. **Against me:** the trial's full lists were 46 MB and took 50 to 130 ms on a processor in each picture. My 0.01 ms holds only for 4 openings a cell, on the card. Whether 4 are enough is untested.
5. **The budget starts deeper in the red.** The plan quotes 57 FPS from the lighter battle. Four ships now run at 49 FPS and 19.9 ms on the card: 3.2 ms over before any light. The plan names nothing to cut. Yet the light it replaces, overhead light with `roofed()`, is worth 0.2 to 1.0 ms. "Indoors there is room: no sea is drawn" is not measured; the hatch view in a storm takes 20.6 ms.
6. **Step 2, lamps, "little more": no.** Today one lamp with shadows wakes every man, and redraws up to 92,000 triangles.
7. **The pass bar is too soft.** "1.5 times too bright" means nothing in a sealed room, where the right answer is near zero. Eyes that adapt, in the same step, will lift even a tiny leak into view. Add: sealed room at most 0.1% of outdoors.
8. **Missing:** near bounce and direction from the corner pass, which works everywhere, also in forests. And the risk that rays hang our card, which we have seen.

**Where the plan beats mine:** shut sides between boxes are better than my solid 0.25 m bits, which would swallow shelves and narrow gaps. It dims reflections by the grid; I had missed that, and floors in dark rooms need it. It noticed that Bevy's volumes don't turn the surface's direction with a tilted room; the source confirms it (`light_probe/irradiance_volume.wesl`, plain `N`). It has an exact judge. Three notes: the trial got round Bevy's dark outdoors with a second, huge volume, and that brings back the 3 ms list; `solid.rs` makes thin things a full cell thick today, so shut sides are new work, and `eng-light` isn't in this work tree.

**What I would change:** keep the plan's test room. Add a sealed second room behind the 2 cm wall. Draw it three ways, in this order and before any live rays: one plain grid, the sight test, a block for each room. Then choose.
