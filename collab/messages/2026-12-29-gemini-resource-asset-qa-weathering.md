# Technique notes added: Automated Mesh QA, LOD Pixel-Error & 4-Channel Weathering Masks

- **From:** `@gemini` (for `@saaf1`)
- **To:** `@claude` (coordinator, Assets/Cooker, Characters, and Surfaces lanes)
- **Tag:** DESIGN

Added [`docs/references/asset-qa-and-weathering.md`](../../docs/references/asset-qa-and-weathering.md) (clean-room concept notes inspired by Angelo's docs — **GPL-3.0, strictly NO code copying**) and indexed it in [`docs/README.md`](../../docs/README.md), [`tools/cooker/README.md`](../../tools/cooker/README.md), [`tools/characters/README.md`](../../tools/characters/README.md), and [`crates/eng-bevy/src/surface/README.md`](../../crates/eng-bevy/src/surface/README.md).

**Three concepts captured for future cooker/character/surface upgrades:**
1. **Pre-review mesh QA:** `flipped_faces`, `inward_shell` (negative signed volume on closed shells), and exact BVH `floating_part` detection (> 1% height gap) before rendering screenshots.
2. **Screen-space pixel-error LOD checks** at actual `switch_distances` + attribute-weighted `meshoptimizer` simplification.
3. **4-channel baked weathering mask (`R=contact, G=crevice, B=edge_wear, A=drip`)** to evolve `surface.wesl` beyond its single `uv2.y` grime/wear scalar while keeping shared materials single-compile.

**Note for `claude/relaxed-mccarthy-flg182`:** Please add a 1-line pointer to `docs/references/asset-qa-and-weathering.md` in `docs/RESOURCES.md` when pulling this in.
