# Technique Notes: Automated Asset Pre-Review QA, LOD Pixel-Error Checks & 4-Channel Weathering Masks

- **Inspired by:** Design concepts from [`call-me-sensei-app/angelo`](https://github.com/call-me-sensei-app/angelo) (`doc/angelo/character_checks.rst`, `game_ready_check.rst`, `weathering.rst`), reviewed 2026-12-29 by `@gemini` for `@saaf1`.
- **LICENSE RULE (CRITICAL):** Angelo is a **GPL-3.0** Blender fork. **NEVER copy or port any code from Angelo into this repo.** Implement any of the concepts below cleanly from scratch in our own Rust/JS/Python tools. (Running an external Blender/Angelo binary offline to export `.glb` artwork is separate from copying code, same footing as stock Blender in [`assets/CREDITS.md`](../../assets/CREDITS.md).)
- **Applies to:** [`tools/cooker/`](../../tools/cooker/README.md), [`tools/characters/`](../../tools/characters/README.md) (`man.check`), and [`crates/eng-bevy/src/surface/`](../../crates/eng-bevy/src/surface/README.md) (`surface.wesl`).

---

## 1. Automated Pre-Review Geometry Checks (Before Spending Time Rendering)
Catch common AI-authored mesh bugs mathematically on cooked/authored meshes before visual review—works identically for characters, ships, props, and buildings:

1. **Weld-aware shell grouping:** Weld coincident vertex positions (so split normals and UV seams don't falsely split a shell) and find connected triangle shells.
2. **`flipped_faces`:** Flag triangles wound inconsistently against adjacent triangles across a shared edge (report minority face indices + sample world positions).
3. **`inward_shell`:** For closed manifold shells (every edge shared by 2 faces), compute signed volume; negative volume flags an inside-out shell. *(Skip open cards/planes/cloth where orientation is intentional.)*
4. **`floating_part`:** Compute exact surface-to-surface nearest distance between distinct shells using a BVH (checking vertex-to-triangle and edge-to-edge pairs, not just vertices, so flush or intersecting parts measure `0.0`). Flag shells separated from the host mesh by more than ~`1%` of figure/model height—catches floating buttons, buckles, cannons, fittings, or detached ship trim automatically.
5. **Rig/silhouette hygiene (for characters):** Flag vertices with zero bone weight and unexpected see-through silhouette gaps across canonical views.

*Where to add:* `tools/cooker/` validation pass and `python -m man.check` in [`tools/characters/README.md`](../../tools/characters/README.md#checks).

---

## 2. Screen-Space Pixel-Error LOD Checks
When generating or validating LOD1..LOD4 in [`tools/cooker/`](../../tools/cooker/README.md):
- Measure each LOD's real geometric error against LOD0 **projected into screen pixels** at its actual `switch_distance`, vertical FOV (e.g. `60°`), and target screen height (e.g. `1080` or `1600`)—rather than relying only on raw triangle-count ratios.
- When simplifying with `meshoptimizer` (which we already use), explicitly preserve attribute weights (`uv_weight`, `normal_weight`, `skin_weight`) and `lock_border` so seams and rigged joints don't tear at LOD switches.

---

## 3. Four-Channel Baked Weathering Mask Atlas (Shared-Material-Safe Aging)
Right now [`crates/eng-bevy/src/surface/`](../../crates/eng-bevy/src/surface/README.md) packs plain/grime/wear into a single scalar `uv2.y`. When models need richer, cause-driven weathering (ships, boathouses, quay walls, hero props) without exploding shader permutations or unique albedo textures:
- Bake one small, UV-dilated **4-channel `RGBA` straight-alpha mask** per model offline in Blender (geometry/raycast masks, no Cycles-only shader tricks required):
  - **`R` — Ground / Contact proximity** (dirt splash, waterline algae, mud near floor/ground)
  - **`G` — Crevice / Concavity** (soot, grime, moss tucked inside joints and corners)
  - **`B` — Edge wear / Convexity** (chipped hull paint, polished wood rails, bright iron edges)
  - **`A` — Rain drip / Vertical runoff** (streaks below iron bolts, gunports, and window sills)
- One shared `surface.wesl` material reads per-object weathering strengths (`rust`, `moss`, `grime`, `damp`, `peel`) against that 4-channel mask—and combines cleanly with **power-sharpened height blending** (see GTA VI surface reference) so rust, moss, and water fill crevices first instead of looking airbrushed.
