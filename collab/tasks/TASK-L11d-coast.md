# L11d: A coast that looks grown

- **Status:** IN REVIEW, on branch `m2/l11d-coast`, stacked on #38
- **Next:** the ship against the target plates: canvas with folds and stains, planks in more tones, less orange
- **Owner:** Assets lane
- **Owns:** `tools/cooker/make-shore.mjs`, `assets/surfaces/`, `crates/eng-bevy/src/surface/`
- **Depends on:** #38

## Agreed
- **Ocean:** surf, foam and all wetting are theirs. We lay a dry band of sand and grit from about 3 m inland to about 2 m deep, and bake in no wetness.
- **Sim:** the beach, the bank and the ground at the house keep the agreed outline. The hills are only broken up from about 25 m inland.
- **Gemini lane:** makes the small props. We keep ship, ground, grass, rocks and surf.

## Done
- Hills with gullies, ledges, bare earth and patches of straw and green. Rock outcrops follow the steep places, all layered one way and more than half buried. Gorse and heather grow in clumps.
- Beach with sand and grit between the pebbles, no visible repeat, and loose pebbles closer in color to the ground.
- Textures stay sharp at a slant (8x anisotropic filtering), on decks and walls too.
- No green growth inside the ship.
- 280,000 triangles near the boathouse, as before; the shore alone 95,000 instead of 36,000. Texture memory unchanged at 136 MB.

## Open
- The shore has one level, so view A pays all 95,000.
- Collisions are 2,900 convex blocks. The height ground that is now in `main` would be one shape, once the water can read its depth from it.
- Speed is unmeasured, and that includes the sharper filtering.
