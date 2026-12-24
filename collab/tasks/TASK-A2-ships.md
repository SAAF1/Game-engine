# A2: Ship models and colliders

- **Status:** OPEN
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
- [ ] `victory.glb.gz` and its interior file cook and load
- [ ] A probe the size of the character can stand on the main deck and in at least one interior space
- [ ] Collider overlay pictures from outside, on deck and below deck
- [ ] The ship floats upright and recovers from a 20° heel
- [ ] Shape count and cooking time reported

## Known facts
- **`SAAF1/Abraham` is private and this repo is public.** Never commit its models, cooked files, or pictures of them here. Attach that repo to the thread, work outside this checkout, and report results only. The real ships will live in the game repo.
- Victory's outside and interior are separate files, with one named node per deck. The game thread is writing `docs/ENGINE-HANDOFF.md` in its own repo, with deck heights, gun positions, weights and materials. Use it if it is ready, and don't wait for it.
- Rigging and surface textures aren't in the model files. Milestone 1 doesn't need them.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
