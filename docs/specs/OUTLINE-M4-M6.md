# Milestones 4 to 6: outlines

- **Status:** Proposed outlines. Each gets a full spec when what it waits for is known. Planning them in detail now would be guessing.

## 4. Living wind and sea
*Look track. 30 to 40 jobs. After Milestone 2's first slice.*

- **Delivers:** calm to storm in one continuous sea. Sails, flags, ropes and capes that move in the same wind. Rain, wet and drying surfaces, lightning. A ship that sails by her sails.
- **The sea follows the weather,** still as a pure function of seed and time ([ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md)). Today it is fixed when a scene loads.
- **One layer for disturbed water:** a moving grid of real height and foam round ships and splashes, with the same size and rules on every machine and quality step, felt by ships, boats and swimmers. Unlike the waves it has a memory, so it belongs to the simulation and is saved with it. It needs its own ADR first. It replaces the drawn wake. First a small trial: one ship, one grid, one boat in her wake. Estimates only: 5 or 6 jobs on top of the 30 to 40, 1 to 2 ms of one M1 core and 5 MB per 128 m. Worst risk: a ship that feels her own wave.
- **For any game:** wind, weather, cloth, ropes, wetness. Also `eng-aero`: lift and drag for sails and wings, as a separate crate.
- **Can be specified now:** the cloth and rope solver, wind on surfaces, wetness rules.
- **Waits for:** the spectral sea (L7), clouds (L9), wind core (G9), and frame budgets measured on real machines.
- **First gates to define:** no cloth passes through a mast or a body, a sailed ship reaches the speed theory predicts within 10%, and storm pictures pass the same blind look as Milestone 2.

## 5. Breaking things and crew
*Systems track. 35 to 50 jobs. After Milestone 3.*

- **Delivers:** wood, stone and masts that break where they are hit, splinters, smoke and fire. Gun flashes that light ship, sea and smoke, and smoke that is lit from inside. Ragdolls. People who find their way over decks, ladders and streets, and dozens of them at once.
- **For any game:** all of it. A fence, a house and a hull use the same breaking code.
- **Can be specified now:** the fracture data format, ragdolls, navigation on moving ground as a small test.
- **Waits for:** final ship models with separate planks and frames, climbing and animation (G4, G5), `@saaf1`'s yes to the first man, and the cost of one person on an M1.
- **First gates to define:** a broken ship floods and lists as calculated, nothing falls through anything, and 50 people move at the target frame rate on an M1.

## 6. A world
*Both tracks. 40 to 60 jobs. Last on purpose.*

- **Delivers:** islands and land from height maps, plants, roads and buildings, loading while you move, texture streaming, and a flight test over it.
- **Waits for:** memory and speed numbers from Milestone 2, and what the next game is. A walking game, a flying game and a racing game need different worlds.
- **Decide first:** the largest distance and speed we support, and whether worlds are made by hand, by rules or both.
- **Building windows (non-enterable towns/ports & distant stern galleries):** [`../references/interior-mapping-and-glass.md`](../references/interior-mapping-and-glass.md) (zero-triangle interior mapping, mid-room furniture parallax + alpha-packed glow, vertex-color room variety, `textureSampleGrad` seam fix, shared box for curved facades, and `T²`/`T` + wavy glass refraction).
