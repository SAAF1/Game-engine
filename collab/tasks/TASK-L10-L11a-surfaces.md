# L10 Real surfaces, L11a One detailed corner

- **Status:** IN REVIEW, #25, on branch `m2/l10-surfaces`, stacked on #22
- **Next:** answer the review; compare with reference photos once someone can open them; then L11b's detail levels
- **Owner:** Assets lane
- **Owns:** `assets/surfaces/`, `tools/cooker/`, `crates/eng-bevy/src/surface/`
- **Depends on:** #22

## Done
- Eight CC0 scans, shared between models: 80 MB of graphics memory for the full set (320 MB uncompressed), 6.2 MB in the repo. See [`assets/surfaces/`](../../assets/surfaces/README.md).
- Variation, wear, dirt and wetness from a few numbers per surface, placed in metres on the ship. See [`surface/`](../../crates/eng-bevy/src/surface/README.md).
- `make-corner.mjs`: five metres of deck, side, rail and copper with a gun, ropes and bolts.
- `--wet` for `shot`, and a small plank in the fake scene so that the shader check covers the new shader.

## Open
- Copper, iron and rope are made from other materials' scans, because no free ones were found.
- The corner has about half a million triangles and no detail levels. L11b has to add them.
- Speed is unmeasured: there is no real graphics card here.
