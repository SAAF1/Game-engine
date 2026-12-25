# L11d: A coast that looks grown

- **Status:** IN REVIEW, #70, on branch `m2/l11d-coast`, stacked on #38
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
- Textures stay sharp at a slant (anisotropic filtering: 8x at Medium, 4x at Low), on decks and walls too.
- No green growth inside the ship.
- 256,000 triangles near the boathouse. The shore alone, all that view A needs, 43,000 instead of 36,000. Texture memory unchanged at 136 MB.

- Review of #38 answered here: rocks are as solid as they are drawn, far levels really end, triangles are counted in the finished file, the grass meets the beach in a smooth line.

## Open
- Collisions are 2,900 convex blocks. Agreed: they become one height ground once #38 is in. The G8 lane hears what we need.
- Speed is unmeasured, and that includes the sharper filtering.
