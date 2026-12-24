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
- Float columns, mass, centre of mass, interior volume for the water mask, and useful points such as cannon muzzles, all as text.
- A picture tool that draws colliders over the model.
- A simple original test ship, generated from code, for public CI.

## Done when
- [ ] `victory.glb.gz` cooks and loads
- [ ] A probe the size of the character can stand on the main deck and in at least one interior space
- [ ] Collider overlay pictures from outside, on deck and below deck
- [ ] Shape count and cooking time reported

## Known facts
- **`SAAF1/Abraham` is private and this repo is public.** Never commit its models, cooked files, or pictures of them here. Attach that repo to the thread, work outside this checkout, and report results only. The real ships will live in the game repo.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
