# A2: Ship models and colliders

- **Status:** IN REVIEW
- **Owner:** Assets lane, same thread as A1
- **Gates:** 3, 6
- **Owns:** `tools/cooker/`, `crates/eng-assets/`
- **Depends on:** A1

## Goal
Real ships that can be walked in and floated.

## Build
- Hollow, walkable collision shapes from ship models, using CoACD. Adjust by hand where decks or doorways close up.
- The rest of the `AssetManifest`: colliders, float columns, a ballasted centre of mass, sockets such as cannon ports, and an `interior_mask` that is closed and sits slightly inside the outer planking.
- A picture tool that draws colliders over the model.
- A simple original test ship, generated from code, for public CI.

## Done when
- [x] `victory.glb.gz` and its interior file cook and load
- [x] A probe the size of the character can stand on the main deck and in at least one interior space
- [x] Collider overlay pictures from outside, on deck and below deck
- [x] The ship floats upright and recovers from a 20° heel
- [x] Shape count and cooking time reported

## Known facts
- **`SAAF1/Abraham` is private and this repo is public.** Never commit its models, cooked files, or pictures of them here. Attach that repo to the thread, work outside this checkout, and report results only. The real ships will live in the game repo.
- Victory's outside and interior are separate files, with one named node per deck. `docs/ENGINE-HANDOFF.md` and `docs/engine/` in the game's repo hold deck heights, gun positions, weights and materials. They match the model: all 104 gun barrels have a clear path out of the hull.
- **Compare a ship's listed weight with the water her hull displaces before floating her.** On Victory the two disagreed by 18% (3,556 t listed, about 4,200 t displaced at her drawn waterline), so she would float 0.87 m too high. The game thread has been told.
- Rigging and surface textures aren't in the model files. Milestone 1 doesn't need them.

## Progress and result
Done, in review. How to use it: [cooker README](../../tools/cooker/README.md#ships). Pictures of the public test ship: `assets/a2-*.png` on the `m1/evidence` branch. Victory's overlay pictures were made and checked in the thread, and stay private.

| | Victory | Test ship |
|---|---|---|
| Collision shapes | 1,673 | 238 |
| Cooking, with the shapes | 3.1 s | 0.2 s |
| Decks a 1.8 m person can stand on | All 8 | Both |
| Rays that leave the rooms below deck | 0 of 3,600 per room | 0 |
| Weight at the drawn waterline | 4,225 t | 364 t |
| Off the calculated waterline after a 20 degree heel | Under 1 mm | Under 1 mm |
| Tilt left at the end | 0.1 degrees after 120 s | 0.2 degrees after 60 s |
| Physics with buoyancy, one hull | 0.09 ms a step | 0.09 ms a step |

**CoACD was tried and isn't used for hulls.** On Victory (threshold 0.05) it took 138 s and made 72 parts, but filled in 2 of 6 rooms and put floors 25 cm off (median). The cooker instead reads the hull's outline and lays wall panels and deck slabs along it, within 10 cm for walls and 1 cm for decks.

Known gaps:
- **Nobody can climb Victory's inner ladders.** Each hatch starts right at the ladder's foot, so a 1.8 m person hits their head after two steps. Opening the hatch further makes them fall down the next one, because the ladders stand above each other. The game needs crouching there, or ladders that alternate. The test ship's ladder works.
- Walls between rooms, furniture and guns have no shapes. Ports in the side are closed for collisions.
- Victory's listed 3,556 t would float her too high. Use 4,225 t in the scenario, or correct the listed weight.
- Her centre of mass is chosen for a metacentric height of 1.5 m. That is a guess, not a source.
- Victory's recipe names private data, so it isn't here. The game's thread should keep it.
