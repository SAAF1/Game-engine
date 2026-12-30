# Milestones 4 to 6: outlines

- **Status:** Proposed outlines. Each gets a full spec when what it waits for is known. Planning them in detail now would be guessing.
- **Read before planning any of them:** [the next systems](next-systems/README.md). It holds 500 proposed ideas for Milestones 4 and 5, and says which must not be split into separate milestones. [The world systems](world-systems/README.md) hold 500 more, for all three.

## 4. Living wind and sea
*Look track. 30 to 40 jobs. After Milestone 2's first slice.*

- **Delivers:** calm to storm in one continuous sea. Sails, flags, ropes and capes that move in the same wind. Rain, wet and drying surfaces, lightning. A ship that sails by her sails.
- **The sea follows the weather,** still as a pure function of seed and time ([ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md)). Today it is fixed when a scene loads.
- **One layer for disturbed water:** a moving grid of real height and foam round ships and splashes, with the same size and rules on every machine and quality step, felt by ships, boats and swimmers. Unlike the waves it has a memory, so it belongs to the simulation and is saved with it. It needs its own ADR first. It replaces the drawn wake. First a small trial: one ship, one grid, one boat in her wake. Estimates only: 5 or 6 jobs on top of the 30 to 40, 1 to 2 ms of one M1 core and 5 MB per 128 m. Worst risk: a ship that feels her own wave.
- **For any game:** wind, weather, cloth, ropes, wetness. Also `eng-aero`: lift and drag for sails and wings, as a separate crate.
- **Can be specified now:** the cloth and rope solver, wind on surfaces, wetness rules.
- **Proposed ideas:** [wind](next-systems/06-wind.md), [cloth](next-systems/07-cloth.md), [ropes](next-systems/08-ropes-and-joints.md). For what the wind sounds like: [making sounds](world-systems/04-making-sounds.md). For tides and waves at a coast: [coasts](world-systems/02-coasts-and-loading.md).
- **Waits for:** the spectral sea (L7), clouds (L9), wind core (G9), and frame budgets measured on real machines.
- **First gates to define:** no cloth passes through a mast or a body, a sailed ship reaches the speed theory predicts within 10%, and storm pictures pass the same blind look as Milestone 2.

## 5. Breaking things and crew
*Systems track. 35 to 50 jobs. After Milestone 3.*

- **Delivers:** wood, stone and masts that break where they are hit, splinters, smoke and fire. Gun flashes that light ship, sea and smoke, and smoke that is lit from inside. Ragdolls. People who find their way over decks, ladders and streets, and dozens of them at once.
- **Smoke starts from** [this design](../SPEED-IDEAS.md), "Round 16 of Gemini", with its one change. Started 2026-12-28, simpler: [the task](../../collab/tasks/TASK-smoke-and-fire.md).
- **Outside help to try first:** tools for hands, feet and cutting things to pieces, with our verdict on each, in [resources](../RESOURCES.md#notes-by-gemini-skies-ground-people-checking-models-breaking).
- **For any game:** all of it. A fence, a house and a hull use the same breaking code.
- **Can be specified now:** the fracture data format, ragdolls, navigation on moving ground as a small test.
- **Proposed ideas:** [breaking](next-systems/09-breaking.md), [holes, water, fire and smoke](next-systems/10-fire-water-and-openings.md), [falling](next-systems/02-falling-and-balance.md), [using things](next-systems/04-using-and-carrying.md), [minds](next-systems/05-minds.md), [marks and effects](world-systems/09-marks-and-effects.md), [preparing models that can break](world-systems/06-preparing-models.md).
- **Waits for:** final ship models with separate planks and frames, climbing and animation (G4, G5), `@saaf1`'s yes to the first man, and the cost of one person on an M1.
- **First gates to define:** a broken ship floods and lists as calculated, nothing falls through anything, and 50 people move at the target frame rate on an M1.

## 6. A world
*Both tracks. 40 to 60 jobs. Last on purpose.*

- **Delivers:** islands and land from height maps, plants, roads and buildings, loading while you move, texture streaming, and a flight test over it.
- **Waits for:** memory and speed numbers from Milestone 2, and what the next game is. A walking game, a flying game and a racing game need different worlds.
- **Simpler copies for far away** are judged by how many pixels they are off where they appear, not by their number of triangles ([how](../references/asset-qa-and-weathering.md)).
- **Proposed ideas:** [land](world-systems/01-land-and-far-places.md), [loading and coasts](world-systems/02-coasts-and-loading.md), [plants](world-systems/03-plants.md), [made worlds](world-systems/07-made-worlds-and-tests.md), [vehicles](world-systems/08-vehicles-and-traffic.md).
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
| The game's speakers, controls and wind exist as crates, but `eng-bevy` uses none of them yet, and a sound can't move with a ship. Proposed: [hearing](world-systems/05-hearing-in-space.md), [cameras and controls](world-systems/10-cameras-and-controls.md). | The first playable build |
| Under water there is no fog, muffled sound or waterline across the lens. | With the ocean, or when someone can fall in |
| Saving works for the physics only, not for the whole scene with its scars and wet decks. Proposed: [one list of what changed](world-systems/README.md#dont-split-these). | Milestone 6 |
