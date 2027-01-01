# Milestones 4 to 6: outlines

- **Status:** Proposed outlines. Each gets a full spec when what it waits for is known. Planning them in detail now would be guessing.

## A possible order after the next round
**A suggestion by Gemini, 2026-12-31. Not approved: nothing here may be built because it stands here.** `@saaf1` decides after [NEXT-ROUND.md](./NEXT-ROUND.md). Nothing below is cut. It would pull forward the engine work with the highest value, and leave costly or less urgent things until after Milestone 5:

1. **M1 Pro 60 FPS pass + M2 visual sign-off:** MetalFX (`bevy_metalfx`) + sharp ropes + dynamic resolution, GPU rain/spray (`bevy_hanabi`), leaner sea/shadow shading, cooker auto-LODs (`meshoptimizer-rs`), bounced room light (`L5`), and Part B visual polish for cloth & people. *(Defer M2 "Later" extras — volumetric clouds `L9`, Solari ray tracing, close-up talking faces — until after M4/M5.)*
2. **Finish Milestone 3 ("Any game" playable build):** `G5 Animation` (`Neko Animator` + `Handcraft` + `Karada Pose`), `G7 Menus & settings`, `G8 Land scene`, and `G10 Proof`.
3. **Optional 2-player LAN (`lightyear`):** Host/client over a home network using [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md) (~10–15 jobs; can run right after M3).
4. **Milestone 5 — Full battles, breaking & crew:** Full breaking & flooding + 6-way smoke (`Unity-URP-SmokeLighting`) + moving-deck navigation (`rerecast` + `landmass`) + rule-based crew AI + `bevy_open_vat` GPU crowds. *(Uses the basic wind and sail physics of the next round; keep LLM crew minds `Jev`/`GARP`, full 3,000-piece hand-built hero ships, and full `MACHINES.md` gears/engines deferred until after core M5 works.)*
5. **Milestone 4 — Living wind, weather & deep sailing:** Live calm-to-storm sea transitions + deep `eng-aero` tacking/wing aerodynamics + rain/wetness/drying & lightning polish. *(Keep the disturbed-ocean ripple grid in the roadmap, deferred to step 6.)*
6. **Milestone 6 ("A world") & deferred items:** Streaming open worlds, floating origin, forests/towns, disturbed-ocean ripple grid, LLM crew minds, and water/smoke v2.

## 4. Living wind and sea
*Look track. 30 to 40 jobs. After Milestone 2's first slice.*

- **Delivers:** calm to storm in one continuous sea. Sails, flags, ropes and capes that move in the same wind. Rain, wet and drying surfaces, lightning. A ship that sails by her sails.
- **The sea follows the weather,** still as a pure function of seed and time ([ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md)). Today it is fixed when a scene loads.
- **One layer for disturbed water:** a moving grid of real height and foam round ships and splashes, with the same size and rules on every machine and quality step, felt by ships, boats and swimmers. Unlike the waves it has a memory, so it belongs to the simulation and is saved with it. It needs its own ADR first. It replaces the drawn wake. First a small trial: one ship, one grid, one boat in her wake. Estimates only: 5 or 6 jobs on top of the 30 to 40, 1 to 2 ms of one M1 core and 5 MB per 128 m. Worst risk: a ship that feels her own wave.
- **For any game:** wind, weather, cloth, ropes, wetness. Also `eng-aero`: lift and drag for sails and wings, as a separate crate. Emit plain-fact weather/event signals so future minds and directors wake on interrupts instead of polling ([LATER.md](../LATER.md#sailors-who-decide-for-themselves)).
- **Can be specified now:** the cloth and rope solver (pure-Rust XPBD/VBD options: [`phyz` + `rapier-cloth-core`](../RESOURCES.md#xpbd-cloth-sails--stiff-ropes-m4)), wind on surfaces, wetness rules. *(First-stop MIT WGSL shader primitives for cloth sheen/translucency & wetting: [`vgpu.sh/primitives`](../RESOURCES.md#vgpushprimitives-104-mit-wgsl-shader-primitives-first-stop-shader-shelf).)*
- **Waits for:** the spectral sea (L7), clouds (L9), wind core (G9), and frame budgets measured on real machines.
- **First gates to define:** no cloth passes through a mast or a body, a sailed ship reaches the speed theory predicts within 10%, and storm pictures pass the same blind look as Milestone 2.

**Proposed savings.** Gemini's ideas for this, to weigh when it is built. Options, not decisions, and none is measured unless it says so. What the numbers mean: [SAVINGS.md](../SAVINGS.md).
- **Sails:** each sail moves by mixing 4 to 6 stored shapes (F01, E288), or a coarse cloth is worked out and fine wrinkles are only drawn (F02). Masts count as simple rods for the cloth (F03). A sail that is set and still costs nothing (F07).
- **Ropes:** hang and sway by a formula (F05). Only ropes that hold, pull or snap need real physics (E447).
- **Sails that drive the ship:** lift read from tables made beforehand (F06). Wind that swirls behind sails and hulls (E440).
- **The sea following the weather:** mix a few stored seas, so a storm grows smoothly and stays a pure function of time (F08). One weather for haze, clouds, fog and rain (E024). Rain curtains seen from afar (E040).
- **The layer for disturbed water:** wakes and splashes kept on a map make any number of them possible (E113, E140).
- **Rain, wet, burnt and holed** in one map for each ship, read once (F09).

## 5. Breaking things and crew
*Systems track. 35 to 50 jobs. After Milestone 3.*

- **Delivers:** wood, stone and masts that break where they are hit, splinters, smoke and fire. Gun flashes that light ship, sea and smoke, and smoke that is lit from inside. Ragdolls. People who find their way over decks, ladders and streets, and dozens of them at once.
- **Smoke starts from** [this design](../SPEED-IDEAS.md), "Round 16 of Gemini", with its one change. Started 2026-12-28, simpler: [the task](../../collab/tasks/TASK-smoke-and-fire.md).
- **Outside help to try first:** tools for hands, feet and cutting things to pieces, with our verdict on each, in [resources](../RESOURCES.md#notes-by-gemini-skies-ground-people-checking-models-breaking), [Karada Pose](../RESOURCES.md#karada-pose-cc0-biomechanical-pose-solver-and-1972-poses) (CC0 biomechanical pose solver for reaching, gripping and rolling-deck balance), moving-deck navmesh/crowds ([`rerecast` + `landmass` + `bevy-flock-core`](../RESOURCES.md#moving-ship-navmesh--crowd-avoidance-m5--m6)), GPU crowds & active ragdolls ([`bevy_open_vat` + `active-ragdoll-rs`](../RESOURCES.md#gpu-crowd-rendering-active-ragdolls--motion-matching-m5--speed-ideas)), plane-cut fracture & persistent damage maps ([`bevy_carnage` + `csgrs`](../RESOURCES.md#plane-cut-fracture-persistent-damage-maps--csg-m5--latermd)), GPU particles / 6-way smoke ([`bevy_hanabi` + `Unity-URP-SmokeLighting`](../RESOURCES.md#gpu-particles-6-way-smoke--volumetric-clouds-speed-ideas--m5)), and MIT WGSL fire/smoke/skinning primitives ([`vgpu.sh/primitives`](../RESOURCES.md#vgpushprimitives-104-mit-wgsl-shader-primitives-first-stop-shader-shelf) — `Blackbody color`, `Volume lighting`, `Volume loop`, `Dual quaternion skinning`).
- **Don't close the door on AI minds:** keep `eng-mind` async/outside `eng-sim`, feed choices through the recorded input door, emit plain-fact events (breaches, explosions, fallen masts, orders), and pass each mind only a **local perception view** (never full world truth) so decision models ([`gemini-decision-2`](../RESOURCES.md#jev-and-its-open-copies-models-that-only-choose)) and [Semantic Physics](../CONSIDER-LATER.md#5-semantic-physics--decision-model-brainstorms-move-37) plug in without a rewrite ([LATER.md](../LATER.md#sailors-who-decide-for-themselves)).
- **For any game:** all of it. A fence, a house and a hull use the same breaking code.
- **Can be specified now:** the fracture data format, ragdolls, navigation on moving ground as a small test.
- **Waits for:** final ship models with separate planks and frames, climbing and animation (G4, G5), `@saaf1`'s yes to the first man, and the cost of one person on an M1.
- **First gates to define:** a broken ship floods and lists as calculated, nothing falls through anything, and 50 people move at the target frame rate on an M1.

**Proposed savings.** Gemini's ideas for this, to weigh when it is built. Options, not decisions, and none is measured unless it says so. What the numbers mean: [SAVINGS.md](../SAVINGS.md).
- **Breaking:** first E254, or every hit searches the whole ship. Ships in groups of parts, so that only one group is rebuilt after a hit (E412, F17). Untouched parts stay one piece and cost nothing (F11). A few stored ways that oak or stone splits, turned to fit the blow (F13). Which part holds which, kept as a graph (F12). Holes without cutting the model (E286), light worked out again only near a hole (E074).
- **Splinters:** two to four real beams, the rest drawn by the graphics card (F16, E233).
- **Smoke and fire:** smoke lit from within on a grid (E211), swirling around masts (E242), old puffs joined (E221). Fire that spreads over a coarse map of the walls (F18).
- **People:** a few full ragdolls near you, simpler falls farther off (F19, E431). A fixed budget for people that goes to those who matter most (E311). One mind for a gun crew instead of one for each man (F20, E312). Minds that never hold up the game (F21). The rooms we already find for the light double as a map for walking (F22).
- **Very large crowds:** far men as moving pictures (E313), with simpler bodies (E401), in the ship's own frame (E417), pushing like a stream (E446). Cheap far men are [measured and parked](../SAVINGS.md#people-as-they-are-drawn), with when to look again.
- **Sound of a hit** made live from the thing that was hit (E496, F15).

## 6. A world
*Both tracks. 40 to 60 jobs. Last on purpose.*

- **Delivers:** islands and land from height maps (GPU geometry clipmaps: [`bevy-clipmap`](../RESOURCES.md#large-world-terrain-clipmaps-wfc-towns--lanrollback-networking-m6--adr-010) or [`vgpu.sh` `Geometry clipmaps` / `Virtual pipe erosion` / `Depth pyramid culling`](../RESOURCES.md#vgpushprimitives-104-mit-wgsl-shader-primitives-first-stop-shader-shelf)), plants (procedural flora/LODs/impostors & Bevy 0.20 Metal grass: [`sylva` + `bevy-grass` + `boimp`](../RESOURCES.md#procedural-flora-grass--octahedral-impostors-m6--g8) + [`vgpu.sh` `Length-preserving wind bend`](../RESOURCES.md#vgpushprimitives-104-mit-wgsl-shader-primitives-first-stop-shader-shelf)), roads and buildings (WFC modular towns & deterministic island/river/village/enterable-house layout recipes: [`ghx_proc_gen` + `procedural-island-skills`](../RESOURCES.md#large-world-terrain-clipmaps-wfc-towns--lanrollback-networking-m6--adr-010); non-enterable town windows / shopfronts without interior meshes: [multi-view depth interior mapping](../RESOURCES.md#multi-view-depth-interior-mapping-shopfront-parallax-in-4-mib); breaking shore waves, tides, wet sand and rivers: [three-waterworks](../RESOURCES.md#three-waterworks-mit--apache-20-webgpu-water-blueprint)), loading while you move, texture streaming, and a flight test over it.
- **Waits for:** memory and speed numbers from Milestone 2, and what the next game is. A walking game, a flying game and a racing game need different worlds.
- **Simpler copies for far away** are judged by how many pixels they are off where they appear, not by their number of triangles ([how](../references/asset-qa-and-weathering.md)).
- **Decide first:** the largest distance and speed we support, and whether worlds are made by hand, by rules or both.

**Proposed savings.** Gemini's ideas for this, to weigh when it is built. Options, not decisions, and none is measured unless it says so. What the numbers mean: [SAVINGS.md](../SAVINGS.md).
- **Land:** fewer triangles where it is flat or far (E283, F23), drawn and loaded in tiles (E284). Its shape for the physics is built in the background, or loading stops the game (E461, F26).
- **Plants and stones** scattered by rule on the graphics card (E289, F24). Cliffs from repeated pieces (F30).
- **Far away:** ships, trees and islands as pictures that update now and then (E281, E282, F25). Far ships move by formula (E426). Towns and fleets out of reach are only a few numbers (F31).
- **Loading:** detail as you come near (E472), only the parts of pictures you can see (F28), equal parts stored once (E473), ahead of a fast flyer (F29).
- **Towns:** rooms say what can't be seen (F27), windows that seem to have rooms behind them (E291), hundreds of lamps (E080, E082).
- **Large new bases,** only if the simpler ways fail: draw only the visible small parts of a model (E296), first find what each dot shows and then light it (E297).

## Wishes that must stay possible
Sailors who decide for themselves, people mixed from a library of parts, bodies that are really hurt, and things that break the way they were hit: [LATER.md](../LATER.md). **Read it before writing the full spec of any of these milestones,** and say there how the spec keeps to it.

## Holes found
From [Gemini's round 15](https://github.com/SAAF1/Game-engine/blob/gemini/round-15/docs/research/round15/1-forgot.md), 2026-12-27, the ones confirmed in the code or in no plan. None is work for now: each has to be settled when its milestone starts, because it gets dearer the later it comes.

| Hole | Settle before |
|---|---|
| Ships, boats and people are fixed when a scene loads. Only balls appear and vanish while it runs. | Milestone 5: wrecks, launched boats, dead men |
| A man in the water sinks. Nobody swims or floats, and no plan says so. | Milestone 5 |
| People walk through each other, and balls pass through them. | Milestone 5: fights |
| A hull stays dry inside for ever, in the picture and in the physics. | Milestone 5: a ship that floods |
| No ropes or joints in `eng-physics`: nothing moors, lashes, tows or grapples. | Milestone 4: sails and rigging |
| The game's speakers, controls and wind exist as crates, but `eng-bevy` uses none of them yet, and a sound can't move with a ship. | The first playable build |
| Under water there is no fog, muffled sound or waterline across the lens (reference for underwater/split-waterline: [three-waterworks](../RESOURCES.md#three-waterworks-mit--apache-20-webgpu-water-blueprint); audio ~8 cm crossfade: [3D soundscapes](../RESOURCES.md#3d-soundscapes--closed-loop-audio-qa-openai-audio-blog)). | With the ocean, or when someone can fall in |
| Saving works for the physics only, not for the whole scene with its scars and wet decks. | Milestone 6 |
