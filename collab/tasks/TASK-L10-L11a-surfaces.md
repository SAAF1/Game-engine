# L10 Real surfaces, L11a One detailed corner

- **Status:** IN REVIEW, #25, on branch `m2/l10-surfaces`, stacked on #22
- **Next:** answer the review; compare with reference photos once someone can open them; then L11b
- **Owner:** Assets lane
- **Owns:** `assets/surfaces/`, `tools/cooker/`, `crates/eng-bevy/src/surface/`
- **Depends on:** #22

## Done
- Eight CC0 scans, shared between models: 80 MB of graphics memory for the full set (320 MB uncompressed), about 6 MB in the repo. See [`assets/surfaces/`](../../assets/surfaces/README.md).
- Variation, wear, dirt, patina and wetness from a few numbers per surface. See [`surface/`](../../crates/eng-bevy/src/surface/README.md).
- `make-detailed-ship.mjs`: the whole test ship in planks, copper plates and guns, with one finished gun corner. Physics is the plain ship's, checked by a test.
- Detail levels: 265,000, 108,000 and 37,000 triangles, changing at 51 and 92 m going away, and at 47 and 84 m coming closer.

## Open
- **Soon:** the 76 MiB of textures also stay in main memory. Release them after upload; it matters on a Mac with 8 GB.
- Pale smudges on black and red planks ignore the grain and look like fog. Thin lines break into dots from 50 m.
- She isn't committed: `npm run detailed-ship` in `tools/cooker` makes her. A scene that uses her has to run that first.
- Copper, iron and rope are made from other materials' scans, because no free ones were found.
- Puddles reflect only the sky, so under an even, cloudy sky they hardly show.
- Speed is unmeasured: there is no real graphics card here.
