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

Shapes come from one of two places. **From the model**: the cooker reads the hull's outline and lays wall panels and deck slabs along it. **Ready-made** (`solids`): the game's own shapes, which also have open ports, beams and coamings.

| | Victory, game's shapes | Victory, from the model | Test ship |
|---|---|---|---|
| Collision shapes | 2,605 | 1,609 | 273 |
| Crates that come to rest, floating in calm water (5 mm/s after 5 s) | 28% | 94% | All 98 |
| Cooking | 3.4 s | 3.1 s | 0.2 s |
| Decks a 1.8 m person can stand on | All 8 | All 8 | Both |
| Weight used | 4,206 t (the game's figure) | 4,225 t (measured from the model) | 364 t |
| Off the calculated waterline after a 20 degree heel | 5 mm | Under 1 mm | Under 1 mm |
| Tilt left at the end | 0.3 degrees after 120 s | 0.1 degrees after 120 s | 0.2 degrees after 60 s |
| Physics with buoyancy, one hull | 0.1 ms a step | 0.09 ms a step | 0.09 ms a step |

**CoACD was tried and isn't used for hulls.** On Victory (threshold 0.05) it took 125 to 138 s and made 72 parts, but filled in 2 of 6 rooms and put floors 25 cm off (median).

**Use the shapes made from the model for Victory for now**, because crates slide about on the game's floors.

**Crates that never rest.** Two faults were in the shapes, and are fixed: steps of up to 1 cm between deck slabs, and slabs whose top was twisted by a fraction of a millimetre. Jolt rests a crate on one face of a shape at a time, so on a twisted top it rocks for ever. All deck shapes are now flat and share their edges. The game's floors still have such faults.

Known gaps:
- **Physics: crates over a joint between two flat shapes can still rock**, at 20 to 100 mm/s. It happens at 6% of the places tried on Victory. It also happens on exact, simple shapes: a deck of 1 m tiles, each tilted 0.002 to 0.004 radians from the next, barely moving so that nothing sleeps. A smaller `PENETRATION_SLOP` (0.1 mm) cured that simple case but not Victory. A ship that lies still hides it, because the crates fall asleep.
- Stacks of five crates stayed up for a minute on the test ship. Two stood still; two that touched a neighbour kept moving, at up to 94 mm/s at the top.
- **Victory's stairs need people who stoop.** With the game's own stairs, a 1.8 m person climbs none of the 12: they hit their heads. At 1.5 m they climb 8. The game's own check says the same for those (1.5 to 1.55 m). The 2 to the hold and the 2 to the poop failed at both heights; the game's check passes them at 1.8 m, so they are probably too steep for our character (about 69 and 53 degrees). Task for the character: crouching and climbing.
- With the game's shapes, 0.03% of rays from the hold get out: one ray in 3,600.
- Furniture and guns have no shapes yet. The game has them ready, as `pieces`.
- Shapes made from the model leave out walls between rooms, and close ports in the side.
- Victory's recipe names private data, so it isn't here.
