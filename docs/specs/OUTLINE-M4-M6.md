# Milestones 4 to 6: outlines

- **Status:** Proposed outlines. Each gets a full spec when what it waits for is known. Planning them in detail now would be guessing.

## 4. Living wind and sea
*Look track. 30 to 40 jobs. After Milestone 2's first slice.*

- **Delivers:** calm to storm in one continuous sea. Sails, flags, ropes and capes that move in the same wind. Rain, wet and drying surfaces, lightning. A ship that sails by her sails.
- **The sea follows the weather,** still as a pure function of seed and time ([ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md)). Today it is fixed when a scene loads.
- **One layer for disturbed water:** a moving grid of real height and foam round ships and splashes, with the same size and rules on every machine and quality step, felt by ships, boats and swimmers. Unlike the waves it has a memory, so it belongs to the simulation and is saved with it. It needs its own ADR first. It replaces the drawn wake. First a small trial: one ship, one grid, one boat in her wake. Estimates only: 5 or 6 jobs on top of the 30 to 40, 1 to 2 ms of one M1 core and 5 MB per 128 m. Worst risk: a ship that feels her own wave.
- **For any game:** wind, weather, cloth, ropes, wetness. Also `eng-aero`: lift and drag for sails and wings, as a separate crate.
- **Can be specified now:** the cloth and rope solver (pure-Rust XPBD/VBD options: [`phyz` + `rapier-cloth-core`](../RESOURCES.md#xpbd-cloth-sails--stiff-ropes-m4)), wind on surfaces, wetness rules.
- **Waits for:** the spectral sea (L7), clouds (L9), wind core (G9), and frame budgets measured on real machines.
- **First gates to define:** no cloth passes through a mast or a body, a sailed ship reaches the speed theory predicts within 10%, and storm pictures pass the same blind look as Milestone 2.

## 5. Breaking things and crew
*Systems track. 35 to 50 jobs. After Milestone 3.*

- **Delivers:** wood, stone and masts that break where they are hit, splinters, smoke and fire. Gun flashes that light ship, sea and smoke, and smoke that is lit from inside. Ragdolls. People who find their way over decks, ladders and streets, and dozens of them at once.
- **Smoke starts from** [this design](../SPEED-IDEAS.md), "Round 16 of Gemini", with its one change. Started 2026-12-28, simpler: [the task](../../collab/tasks/TASK-smoke-and-fire.md).
- **Outside help to try first:** tools for hands, feet and cutting things to pieces, with our verdict on each, in [resources](../RESOURCES.md#notes-by-gemini-skies-ground-people-checking-models-breaking), [Karada Pose](../RESOURCES.md#karada-pose-cc0-biomechanical-pose-solver-and-1972-poses) (CC0 biomechanical pose solver for reaching, gripping and rolling-deck balance), and moving-deck navmesh/crowds ([`rerecast` + `landmass` + `bevy-flock-core`](../RESOURCES.md#moving-ship-navmesh--crowd-avoidance-m5--m6)).
- **For any game:** all of it. A fence, a house and a hull use the same breaking code.
- **Can be specified now:** the fracture data format, ragdolls, navigation on moving ground as a small test.
- **Waits for:** final ship models with separate planks and frames, climbing and animation (G4, G5), `@saaf1`'s yes to the first man, and the cost of one person on an M1.
- **First gates to define:** a broken ship floods and lists as calculated, nothing falls through anything, and 50 people move at the target frame rate on an M1.

## 6. A world
*Both tracks. 40 to 60 jobs. Last on purpose.*

- **Delivers:** islands and land from height maps, plants (procedural flora/LODs/impostors & Bevy 0.20 Metal grass: [`sylva` + `bevy-grass` + `boimp`](../RESOURCES.md#procedural-flora-grass--octahedral-impostors-m6--g8)), roads and buildings (for non-enterable town windows / shopfronts without interior meshes, see [multi-view depth interior mapping](../RESOURCES.md#multi-view-depth-interior-mapping-shopfront-parallax-in-4-mib); for breaking shore waves, tides, wet sand and rivers, see [three-waterworks](../RESOURCES.md#three-waterworks-mit--apache-20-webgpu-water-blueprint)), loading while you move, texture streaming, and a flight test over it.
- **Waits for:** memory and speed numbers from Milestone 2, and what the next game is. A walking game, a flying game and a racing game need different worlds.
- **Simpler copies for far away** are judged by how many pixels they are off where they appear, not by their number of triangles ([how](../references/asset-qa-and-weathering.md)).
- **Decide first:** the largest distance and speed we support, and whether worlds are made by hand, by rules or both.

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
