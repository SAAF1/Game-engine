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

## Doors to keep open: minds and people
Asked for by `@saaf1` on 2026-12-27. **Not work for now.** Two later wishes, and what must hold so that they fit without a rewrite:

- **Minds:** a sailor who knows what is around him, picks what to do next, and does it with general movements instead of a script for each case.
- **People from parts:** a large library of faces, bodies, hair, walks and grips to mix, with sliders, and AI for the last bit of fitting.

**The split that keeps both open:** a mind picks *what*. Ordinary code does *how* (walk, reach, keep balance) and refuses what can't be done. So the mind can be a few rules today and an AI model later.

| Keep to this | Today | Settle with |
|---|---|---|
| **Things say what can be done with them:** the action, where to stand, where the hands go, how heavy, who has it now. Nobody looks at pictures | Only ladders do (`LadderDesc`) | Milestone 5, first on one cannon |
| **A mind is a plug:** what he notices and a short list of possible actions go in, one choice comes out. The choice enters like a player's input, with its step, and is recorded. A replay uses the record and never asks again ([ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md)) | A person already moves by plain input that doesn't care who sent it (`CharacterInput`), but it only knows walk, jump, stoop and climb | Milestone 5 |
| **Nothing waits for a mind.** If no answer comes in time he goes on with what he was doing, and simple rules can always take over | – | Milestone 5 |
| **One set of joint names for everybody,** man, woman, thin or huge. Movements belong to the joints, not to one man | 60 joints, with all fingers, both eyes and a place in each hand for a tool | Any new person |
| **A movement takes numbers:** where to, how heavy, how stiff, how clumsy, how far the arms hang from the body. Hands and feet are put in place last | One stored clip at a time, over and over (`Moves`) | [G5](./SPEC-M3-any-game.md#jobs) |
| **Eyes can be sent to any point,** so attention shows | Idle glances or a fixed angle (`Gaze`) | G5 |
| **Parts are text:** head, body, hair, clothes and way of moving in separate files that a person names | One recipe a man. Faces mix 100 scanned shapes, bodies have sliders, hair and clothes have numbers. **Men only** | The second person |
| **A hit is a plain fact:** which part of the body, where, how hard, from what. Blood, limping or organs can read it later | Nothing | Milestone 5 |

Faces and bodies are blended on one shared surface, not glued from pieces: no seams, and every blend can move and speak. A decision model that runs on a player's machine is in [the resources](../RESOURCES.md#jev-and-its-open-copies-models-that-only-choose).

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
| Under water there is no fog, muffled sound or waterline across the lens. | With the ocean, or when someone can fall in |
| Saving works for the physics only, not for the whole scene with its scars and wet decks. | Milestone 6 |
