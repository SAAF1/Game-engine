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
In review. How to use it: [cooker README](../../tools/cooker/README.md#ships). Pictures of the public test ship: `assets/a2-*.png` on the `m1/evidence` branch. Pictures of the game's ships were checked in the thread and stay private.

The cooker reads the hull's outline from the model and lays wall panels and deck slabs along it. It can also take ready-made shapes (`solids`).

| Test ship | |
|---|---|
| Collision shapes | 248 |
| Cooking | 0.2 s |
| Decks a 1.8 m person can stand on | Both |
| Displacement at the drawn waterline | 344.7 t, as measured on her drawn hull |
| After a 20 degree heel in calm water | Upright to 0.1 degrees after 60 s |
| **Crates that never come to rest** (over 5 mm/s after 5 s) | **30 of 94** |
| Physics with buoyancy, one hull | 0.04 ms a step |

On the test ship, CI compares the shapes with the drawn model: decks within 2 cm, walls within 15 cm of the planking at 5,880 places, displacement within 1%, and the dry volume nowhere outside. The private ships cook, float and can be walked in: pass. Crates at rest on their decks: fail, for the same reason as below. Their measurements aren't here.

**KNOWN FAILURE: crates don't rest over joints.** A deck is rounded, so it needs many flat shapes, and a crate over the joint between two of them can rock for ever, even when they differ by 0.002 radians. It also happens on simple exact slabs, so the cure belongs in physics. The test `crates_come_to_rest_anywhere_on_her_decks` is ready, marked as a known failure.

**CoACD was tried and isn't used for hulls.** On the test ship (threshold 0.05) it took 85 s, made 33 parts and put floors 19 cm off (median). The cooker takes 0.2 s and stays within 2 cm.

Other gaps:
- People need to crouch on some of the game's stairs.
- Walls between rooms, furniture and guns have no shapes.
- Gun ports are closed for collisions: [REQ-open-gun-ports](../requests/REQ-open-gun-ports.md).
- Recipes of private ships aren't here.
