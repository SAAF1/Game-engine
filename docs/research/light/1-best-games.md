# How top games light their worlds, and what is worth copying

Date: 2026-12-28. Research only.

**How far to trust this.** Only dev.epicgames.com opened. Everything else comes from search-result summaries, not the talks themselves.
Marks: **[read]** page opened (through the web-fetch tool's summary). **[extract]** seen only in search results. **[memory]** not checked. **[guess]** my judgement.
Published times are scarce. Where I found none, I say so.

## The short answer

1. **Getting darkness right matters more than bounced light.** Rooms must be dark because the sky cannot reach them. Corners and undersides must be darker still, and shiny things indoors must not glow with sky. Teardown, well known for its lighting [memory], has *no bounced light at all* ([1]) [extract].
2. **Full bounced light per pixel does not fit in 2 ms on our Mac.** Unreal and Frostbite spend 4 to 8 ms, on stronger machines.
3. **What fits is coarse light points ("probes") in the world**, updated a few at a time and mainly when something changes.
4. **Exposure, true light strengths and colour are nearly free and change every pixel.** Do them first. Otherwise every later step gets tuned against a wrong picture.

## 1. Bounced light

| Game or engine | What it does without ray tracing hardware | Breaks or builds? | Time |
|---|---|---|---|
| **Teardown** | No bounce. Rays through voxels (small cubes) give corner shading, soft shadows and dimmed reflections ([1], [2]) [extract] | Yes, everything | none found |
| **Enshrouded** | Own rays through a distance field (a map of "how far to the nearest surface"), chosen over hardware rays so it runs on many cards. Nothing baked. The 1.0 version added fog, water and forests to the bounce ([3], [4]) [extract] | Yes, everything. Best match to our needs | none found |
| **007 First Light** (2026) | Screen rays for detail, then probes fed by distance-field rays. No hardware rays, 60 FPS target ([5], [6]) [extract] | Not stated | none found |
| **Unreal Lumen, software** | Screen rays, then rays through one merged distance field ([7]) [read] | Yes, but thin walls leak: Epic asks for walls 10 cm or thicker ([8]) [read] | 4 ms for the 60 FPS setting, 8 ms for 30 FPS. Current consoles, 1080p inside. Covers bounce, reflections *and* fog [read] |
| **Lumen "Medium"/"Lite"** (UE 5.8, 2026) | Drops per-pixel gathering. World probes that know what blocks them, plus plain screen reflections [read] | As above | "Twice as fast" as the 60 FPS setting ([9]) [extract]. No absolute time |
| **Tiny Glade** | Screen rays, then rays against simple stand-in shapes. About 1 ray per 16 pixels, then smoothing. Probe grids were tried and dropped for leaks, instability or memory load, says a second-hand summary ([10], [11]) [extract] | Yes, live building | Headlined as 60 FPS on a GTX 1060. No split found |
| **Assassin's Creed Shadows** | Baked probes (33 time steps, 0.5 to 2 m apart) in the base-console 60 FPS mode. Real-time bounce in the player-built hideout, with a non-hardware path for old PC cards ([12], [13]) [extract] | Only the hideout | Tech director: too costly for 60 FPS on console. No ms found |
| **DOOM: The Dark Ages, Indiana Jones** | Hardware rays needed. World-space light grids and probes, 60 FPS or more ([14], [15]) [extract] | Yes | In the slides, not found |
| **Frostbite surfels** (College Football 25) | Hardware rays | Yes | **6 to 7 ms average**. The team says 60 FPS games "don't have 6ms to spare" ([16]) [extract]. Machine not shown |
| **Battlefield 6** | No ray tracing. Coarse, with visible leaks through walls, says Digital Foundry ([17]) [extract] | Breaks in set stages. How light follows was not found | none found |
| **Call of Duty** | Baked, with separate layers for each door and switchable lamp ([18]) [extract] | Only planned changes | none found |
| **Ghost of Tsushima** | Baked probe grid (16x16x3 per 200 m tile), re-lit as sun and weather change ([19]) [extract] | No | none found |
| **Last of Us 2, God of War** | Carefully baked ambient light ([20], [21]) [extract] | No | none found |
| **Death Stranding 2** | Light praised by Digital Foundry with no ray tracing ([22]) [extract]. Method not found | No evidence | none found |
| **Metro Exodus Enhanced, The Finals** | NVIDIA ray-traced bounce. The Finals offers cheaper "static" and costly "dynamic" settings ([23], [24]) [extract] | The Finals: yes | none found |

Nothing useful found on bounce in Horizon or Red Dead 2.

**Paper with real numbers:** distance-field probes. Under 5 ms on a GTX 970M at lowest quality, within 1 ms on an RTX 2080 Ti. One listed run totals 1.67 ms: probes 0.70, near-contact bounce 0.41, reading them back 0.56 ([25]) [extract]. Resolution and that run's card were not shown.

**The pattern.** Games that let players break or build walls bake nothing, and they trace rays through a *simple copy* of the world. The praised no-ray-tracing games (Death Stranding 2, Last of Us 2) are mostly fixed worlds with much artist time. We cannot copy those.

**What it would cost us.** Our Mac has about half a PS5's raw power, and 1440p has 1.78 times the pixels of 1080p [memory]. So multiply a PS5 1080p time by about 3.5 [guess]. Lumen's 4 ms becomes about 14 ms, and "Lite" perhaps 7. The *per-pixel* half is what kills us. Probe updates do not grow with resolution.

**Moving, tilting rooms:** I found no shipped game that says how it handles these. World-fixed probes would smear or leak. Probes must be stored in the room's own space and move with it [guess].

## 2. Direct light

- **Many lamps:** sorting lights into screen or world cells is standard. One breakdown of Doom Eternal counts hundreds of live lights [extract]. Lamps without shadows are cheap; shadows are the cost.
- **Shadow caching:** Doom keeps the still part of each lamp's shadow map and redraws only moving things over it, and not every map each frame ([27], on Doom 2016) [extract]. This is the biggest saving for many shadowed lamps. A lamp on a moving ship needs its cache stored relative to the ship [guess].
- **Contact shadows:** Days Gone used short screen rays toward the sun for grass, pebbles and cloth folds. The code is public ([28]) [extract]. They run per pixel per light, so limit them to the sun and one or two lamps.
- **Soft edges:** real shadows are sharp at the foot and soft further away. Distance-field shadows give this at half resolution and scale well with distance ([29]) [read]. A blur that widens with distance is the cheap version [memory].
- **Area lights:** a known formula handles glowing rectangles without noise ([30]) [extract]. Good for windows and doorways. No time found.
- **MegaLights** (many soft-shadowed lamps): needs ray tracing hardware ([31]) [read]. Not for us.

## 3. Light in air

- **Fog grid** (a coarse 3D grid stretched along the view): **1 ms on PS4** at High, 3 ms on a GTX 970 at Epic. A shadowed lamp costs about 3 times an unshadowed one ([32]) [read]. Resolution not stated.
- The Last of Us 2 lit smoke and dust *from the same grid*, which cut particle cost ([33]) [extract]. This is the best trick here.
- **Weakness:** the grid smooths over many frames, so fast lights leave trails. Epic's advice is to switch fog off for those lights ([32]) [read]. That hits carried lamps, muzzle flashes and tilting rooms.
- Thick smoke: 007 plays back more than 450 recorded volumes ([34]) [extract]. Cheaper: "six-way" smoke pictures that store light from six directions ([35]) [extract].
- Air should also get dimmed ambient light. Indoor fog lit by open sky looks like grey milk [guess].

## 4. Light in things

- **Leaves, ears, sails, wax, paper:** one back-light term scaled by local thickness, from Frostbite in 2011 ([37]) [extract]. A few instructions per light, so near free [guess]. It must respect shadows, or things glow in the dark.
- Ubisoft's own showcase for Shadows is a door opening and light flooding a room, then glowing softly through the closed paper screen ([12]) [extract]. A thin sheet that passes light is worth a lot.
- **Skin:** screen blur of light on skin. Worth it only for close faces [guess]. No current time found.

## 5. Reflections and corner shading

- **Corner shading (GTAO, from Call of Duty): 0.5 ms on PS4 at 1080p.** The same work also gives a matching way to dim reflections ([38]) [extract]. Best value of any technique with a published time.
- Lumen traces no extra rays for surfaces rougher than 0.4 and reuses bounced light instead ([7]) [read]. So most surfaces need *correct dim ambient*, not reflection rays.
- Turning Lumen reflections off for screen-space ones saves 1 ms on Xbox Series S ([7]) [read].
- **Indoor dimming:** scale sky reflections by the same "how much sky reaches here" value used for ambient light. Without it, wet or metal things glow in dark rooms.

## 6. Exposure, colour, glare

- The Ragnarok team's rule: place the lights first, not the ambient, because the lights drive the bounce ([21]) [extract].
- **Local exposure** (dark room and bright window both readable) is now standard in Unreal ([39]) [read] and was used in Ghost of Tsushima ([40]) [extract]. One second-hand claim says under 1 ms on last-generation consoles. Overdone, it looks flat and leaves halos.
- **Colour curve:** the common ACES curve turns fire flat yellow and shifts neon hues. AgX fades to white instead ([41]) [extract, a blog's view].
- Limit how far exposure may brighten a dark room. If the eye adapts fully, night and caves turn grey [guess].
- **How much of the look?** I found no measurement. My guess is a third of the "expensive" feel, at under a tenth of the cost.

## 7. What looks real, what looks fake

**Real:** objects sit in the scene through *indirect* shadow, not just sun shadow. Rooms are clearly darker than outdoors. Lamps have a visible source and a colour. Light changes when a door does.
**Fake:** light leaking through walls (Digital Foundry on Battlefield 6). Characters lit differently from the room. Flat, even ambient. Glowing edges on shiny things in shadow. White lamps with no clear source ([42]) [extract].
Digital Foundry's lighting praise in 2025 went to both ray-traced games (DOOM, Shadows) and non-ray-traced ones (Death Stranding 2, Metroid Prime 4) ([22], [26]) [extract]. **So consistency seems to matter more than the method** [guess].
One player found Shadows' ray-traced nights "overly murky" [extract, forum]. Correct is not always readable.

## Ranking: look gained per cost

Written before I read our own plan. Look is 0 to 10. All look scores and Mac costs are **[guess]** and must be measured.

| # | Technique | Look | Mac cost, 1440p | Notes |
|---|---|---|---|---|
| 1 | Real light strengths, exposure limits, good colour curve | 9 | ~0.1 ms | Affects every pixel |
| 2 | Sky and ambient blocked by walls and roofs, per room or probe | 9 | 0.1 to 0.3 | Makes indoors read as indoors |
| 3 | Reflections dimmed by that same value | 7 | ~0 | Removes the worst fake look |
| 4 | Doorways, windows and holes acting as soft lights | 8 | 0.1 to 0.2 | Follows opening and breaking |
| 5 | Light through thin things | 6 | ~0.05 | Must respect shadows |
| 6 | Corner shading done well | 7 | 0.3 to 0.5 | Half resolution is likely enough |
| 7 | Shadow caching for lamps | 6 | saves time | Pays for more shadowed lamps |
| 8 | One bounce from sun patches and lamps, into the same probes | 7 | 0.2 to 0.4 | Coloured, slow, a few probes per frame |
| 9 | Contact shadows, sun only | 5 | 0.2 to 0.3 | Mostly grass, props, rigging |
| 10 | One fog grid shared by beams, smoke and dust | 7 | 0.4 to 0.8 | Too big to always run in full |
| 11 | Local exposure | 5 | 0.2 to 0.3 | Best at doors and windows |
| 12 | Shadows that soften with distance | 4 | 0.1 to 0.3 | A plain blur first |
| 13 | Screen reflections on wet floors, metal | 4 | 0.5+ | Only where shiny |
| 14 | Skin blur | 2 | 0.2+ | Close faces only |
| 15 | Per-pixel bounced light | 8 | 7 to 14 | Not affordable |

Rows 1 to 6, 8 and 9 total roughly 1.1 to 1.9 ms. Fog takes us over, so it must scale down or replace something.

**Cheap things often missed**
- **A carried lamp's bounce as one extra soft light** placed where its beam lands, tinted by that surface. A forum post says Uncharted 4 and The Last of Us did this ([43]) [extract, weak source].
- **One "how much light reaches here" value used by everything:** walls, characters, fog, smoke, water, reflections. Sharing it creates the consistency reviewers praise.
- **A "how dark may it get" art control.** Epic ships one so rooms never go fully black ([44]) [read].

## Ideas that fit us best

1. **Darkness first.** Each enclosed space carries a small grid of probes in *its own* space. Each stores how much sky and which openings it sees. Update only when a door, wall or roof changes. It moves and tilts for free.
2. **Openings are lights.** A door, window or cannon hole is a rectangle with a size, a direction and the light from the other side. Half-open means half-size. Smooth, no noise, instant on breaking, and it works for any building, cave or ship.
3. **One slow colour bounce into those probes.** Sun patches and strong lamps only. Enshrouded, 007 and Lumen Lite all point to probes plus simple rays.
4. **One shared fog grid** that also lights smoke and dust, small by default.
5. **Get the "camera" right first:** strengths, exposure limits, colour curve, then local exposure.

**Test scenes to prove it:** a door opening on a dark room; a wall hole at noon; a lamp carried through smoke; a tilting cabin; a white ball and a chrome ball in every one. Leaks and glow show up on the balls at once.

## What I would NOT do

- Per-pixel bounced light, or a Lumen copy.
- Anything baked per level as the *base*. It fails on the first broken wall. (Baking an object's own shape is fine.)
- Soft ray-traced shadows for every lamp.
- One world-fixed probe grid for ships and moving rooms.
- Reflection rays before reflections are dimmed indoors.
- Dense recorded smoke volumes, strand hair or film-lens effects now.
- Bounced light before darkness and exposure limits are right.

## Blocked pages worth opening (best first)

1. https://advances.realtimerendering.com/s2025/content/SOUSA_SIGGRAPH_2025_Final.pdf : ms per step, grid sizes, Series S settings.
2. https://www.youtube.com/watch?v=FPPfbkN2W6I (2026) and the 2024 talk via https://graphicsprogrammingconference.com/archive/2024/ : Enshrouded's rays, update rate, leaks, fog.
3. https://reducer.xgoose.org/items/11316 : notes on Tiny Glade: why probes failed, smoothing steps.
4. https://advances.realtimerendering.com/s2025/content/Advances%202025%20-%20Raytracing%20the%20world%20of%20Assassin's%20Creed%20Shadows.pdf : thin walls, small windows, non-hardware path.
5. https://www.unrealengine.com/tech-blog/lumen-brings-real-time-global-illumination-to-fortnite-battle-royale-chapter-4 : exactly what was cut to fit 4 ms.
6. https://arxiv.org/pdf/2007.14394 : probe count, resolution, leak handling, time per card.
7. https://sms.playstation.com/media/documents/GOWR_Stephen_Mcauley_RenderingGOWR_GDC23.pdf : light units, exposure.
8. https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html : re-lit probes, local exposure, colour.
9. https://advances.realtimerendering.com/s2026/content/AlexanderMueller_Smolder_Siggraph26.pdf : smoke timing table.
10. https://www.bendstudio.com/blog/inside-bend-screen-space-shadows/ : contact shadow cost.

## Where this contradicts our own LIGHT-PLAN

Read after everything above was written. **The core is right:** probes that ride with each object, rays through a simple wall map, reflections dimmed by the same value. My own list reached the same place. But:

1. **"They use graphics chips made for that" is wrong as a general claim.** 007 First Light, Enshrouded, Tiny Glade, Teardown and Lumen's software mode do not need them. The plan calls the Flax engine "nearest to what we need" and leaves out two *shipped games* that are nearer: Enshrouded and 007 First Light.
2. **Step 1 is too cheap on paper.** It is guessed at 1 to 1.5 ms. The plan's own table says DOOM needs 1.4 to 2.1 ms on consoles *with* ray tracing chips. The plan's distance-field sources, scaled by raw chip power, give about 1.3 to 2.6 ms here [guess, very rough]. The per-dot wall check adds 0.35 to 0.6 by its own figure. With air at 0.5 to 1 ms, the total is about **2.2 to 4.2 ms, not 2**.
3. **The leak cure is in the wrong place.** The plan tries cheap cures first and the "can this point be seen?" check last. Lumen Lite, the cheap mode, has that check as a basic part. Epic asks for 10 cm walls; we want 2 cm. Tiny Glade reportedly dropped probe grids, leaks being one reason. Build the check first and pay for it from day one.
4. **It leads with bounce. It should lead with darkness.** Its own picture 1 shows the real fault: closed rooms as bright as noon. Blocked sky plus dimmed reflections fixes that without any colour bounce. Make that step 1a, with its own picture and time. Then 1b adds bounce. If 1b fails, we still keep the largest gain.
5. **Openings as lights are missing.** A few rays from points 50 cm apart may miss a narrow window or a half-open door, or flicker [guess]. A soft rectangle light at each opening is steady and instant. The wall map could find the openings, including new holes. I found no shipped game doing exactly this for broken walls, so it needs a trial.
6. **"Eyes that adapt" is too thin.** We already have lamps in lumens, a set exposure per look, two colour curves and corner shading (seen in the code). So parts of my rows 1 and 6 are done. Missing: limits on how far dark is brightened, and *local* exposure for the bright door in the dark room. Without limits, step 1's dark rooms get brightened back to grey.
7. **The air step ignores two published problems.** Moving lights leave trails in fog, and a shadowed lamp costs three times as much. The carried lamp and the rolling ship hit both. The price (0.5 to 1 ms) looks fair.
8. **Light through thin things should not be step 4.** It costs almost nothing. Do it with step 1, blocked by shadow.
9. **The Lumen row is unfair.** It quotes only the 8 ms, 30 FPS setting. There is a 4 ms setting for 60 FPS and a mode said to be twice as fast again. Still too dear for us, but the gap is smaller than shown.
10. **The Assassin's Creed row misses the useful half.** Where players can rebuild (the hideout), even the 60 FPS mode is live. That supports going live. It also undercuts the "prepared, with a state for each door" fallback, which cannot handle walls that break freely.
11. **Flashes are unclear.** Step 2 says they feed the grid; the risk list says they "go in directly". Choose direct light only.

**Changes I would make:** split step 1 into darkness, then bounce; make the wall check part of the base; try openings as lights; add exposure limits; add a matt ball and a chrome ball to the trial room; ship 1a alone if bounce does not fit on the Mac.

[1]: https://softwareengineeringdaily.com/wp-content/uploads/2024/12/SED1772-Teardown.txt
[2]: https://acko.net/blog/teardown-frame-teardown/
[3]: https://graphicsprogrammingconference.com/archive/2024/
[4]: https://www.youtube.com/watch?v=FPPfbkN2W6I
[5]: https://www.neogaf.com/threads/digital-foundry-007-first-light-a-deep-dive-into-the-evolved-glacier-engine.1697001/
[6]: https://www.tweaktown.com/news/111728/hitman-devs-show-off-new-engine-tech-in-007-first-light-including-new-real-time-global-illumination-and-software-ray-tracing/index.html
[7]: https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-performance-guide-for-unreal-engine
[8]: https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-technical-details-in-unreal-engine
[9]: https://wccftech.com/unreal-engine-5-8-lumen-lite-60-fps-switch-2/
[10]: https://reducer.xgoose.org/items/11316
[11]: https://www.resetera.com/threads/df-tiny-glade-pc-beautiful-rt-visuals-60fps-on-a-gtx-1060.998514/
[12]: https://news.ubisoft.com/en-us/article/6u0kflsdY20YlnZks7rUeG/inside-anvil-the-technology-powering-assassins-creed-shadows
[13]: https://www.ubisoft.com/en-us/game/assassins-creed/news/4XbPPtFyQEtIMWrA9xVDmZ/assassins-creed-shadows-tech-q
[14]: https://advances.realtimerendering.com/s2025/index.html
[15]: https://www.techspot.com/news/105814-indiana-jones-great-circle-requires-ray-tracing-gpu.html
[16]: https://advances.realtimerendering.com/s2024/content/EA-GIBS2/Apers_Advances-s2024_Shipping-Dynamic-GI.pdf
[17]: https://www.neogaf.com/threads/digital-foundry-battlefield-6-playstation-5-df-review-rock-sold-performance-excellent-multiplayer.1688960/
[18]: https://cs.dartmouth.edu/~wjarosz/publications/seyb20uberbake.html
[19]: https://advances.realtimerendering.com/s2021/jpatry_advances2021/index.html
[20]: https://history.siggraph.org/?p=76961
[21]: https://sms.playstation.com/media/documents/GOWR_Stephen_Mcauley_RenderingGOWR_GDC23.pdf
[22]: https://gagadget.com/en/688004-digital-foundry-experts-named-doom-the-dark-ages-and-assassins-creed-shadows-the-best-games-of-2025-in-terms-of-graphics-and-optimization/
[23]: https://www.nvidia.com/en-us/geforce/news/metro-exodus-pc-enhanced-edition-ray-tracing-dlss/
[24]: https://finalsguides.com/guide/the-finals-graphics-analysis-best-settings
[25]: https://arxiv.org/abs/2007.14394
[26]: https://www.nintendolife.com/news/2025/12/digital-foundrys-graphics-of-the-year-awards-nod-to-some-switch-2-beauties
[27]: https://adriancourreges.com/blog/2016/09/09/doom-2016-graphics-study
[28]: https://www.bendstudio.com/blog/inside-bend-screen-space-shadows/
[29]: https://dev.epicgames.com/documentation/en-us/unreal-engine/distance-field-soft-shadows-in-unreal-engine
[30]: https://blog.unity.com/technology/real-time-area-lighting-a-journey-from-research-to-production
[31]: https://dev.epicgames.com/documentation/en-us/unreal-engine/megalights-in-unreal-engine
[32]: https://dev.epicgames.com/documentation/en-us/unreal-engine/volumetric-fog-in-unreal-engine
[33]: https://dl.acm.org/doi/fullHtml/10.1145/3388767.3407393
[34]: https://gamedev.net/news/7274-siggraph-2026-smolder-real-time-volumetric-effect-rendering-in-glacier-007/
[35]: https://unity.com/blog/engine-platform/realistic-smoke-with-6-way-lighting-in-vfx-graph
[37]: https://ea.com/frostbite/news/approximating-translucency-for-a-fast-cheap-and-convincing-subsurface-scattering-look
[38]: https://research.activision.com/publications/archives/atvi-tr-16-01practical-realtime-strategies-for-accurate-indirect-occlusion
[39]: https://dev.epicgames.com/documentation/en-us/unreal-engine/auto-exposure-in-unreal-engine
[40]: https://bartwronski.com/2022/02/28/exposure-fusion-local-tonemapping-for-real-time-rendering/
[41]: https://fi.linkedin.com/in/ilarilehtinen
[42]: https://www.moddb.com/tutorials/lighting-in-game-environments-the-hows-and-whys
[43]: https://polycount.com/discussion/comment/2731026
[44]: https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-global-illumination-and-reflections-in-unreal-engine
