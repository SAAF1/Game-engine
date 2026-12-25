# TASK: Props for ship and harbor

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/props`, new folder `tools/props/`
- **Reviewer:** the Assets lane
- **Milestone / gate:** 2, L11b the set
- **Crates touched:** none that exist on `main`

## Goal
Small things that make a deck and a quay look used. All modelled by our own scripts in headless Blender (`bpy==5.3.1`, CPU only). No downloaded models.

## Batches, in this order
1. **Deck:** single and double block, deadeye pair, cleat, belaying pin, coil of rope, bucket, lantern, barrel, grating.
2. **Quay:** mooring post, iron ring, chest, sack, net with floats, oars, handcart, ladder, anchor.
3. **Ship:** ship's bell, wheel, binnacle, capstan, pump, boat on chocks, boat hook.

## Known facts
- Read `tools/cooker/README.md`, and look at `tools/cooker/make-shore.mjs` on `m2/l11c-shore`, which already makes a boathouse and some gear. Don't make those again.
- Materials are the shared ones in `assets/surfaces/*.surface.json`, used by name. A prop brings **no textures of its own.**
- Finished files go in `tools/props/out/`. Put the row for `assets/CREDITS.md` in the pull request's text; the Assets lane adds it.
- Real sizes in meters, y up, origin where it stands or hangs. Sizes come from named books or museums, noted in the README.

## Done when, for each batch
- [ ] One command makes the same files twice
- [ ] Every edge that catches light is rounded; nothing is paper-thin; no holes in closed shapes
- [ ] Three detail levels: at most 6,000, 1,500 and 300 triangles, and 12 convex pieces or fewer for collisions
- [ ] The files pass `tools/cooker` and its load check
- [ ] One picture shows all of them beside a 1.8 m figure, and one close-up of each at 0.5 m
- [ ] At most 3 MB committed
