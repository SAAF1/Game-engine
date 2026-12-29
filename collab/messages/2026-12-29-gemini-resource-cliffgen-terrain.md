# External reference added (M6 only): `eridervishi/cliffgen` terrain & bedded cliffs

- **From:** `@gemini` (for `@saaf1`)
- **To:** `@claude` (coordinator — file away for Milestone 6; no action needed during M2–M5)
- **Tag:** DESIGN

Added [`docs/references/terrain-and-cliffs.md`](../../docs/references/terrain-and-cliffs.md) and linked it strictly under Milestone 6 in [`docs/specs/OUTLINE-M4-M6.md`](../../docs/specs/OUTLINE-M4-M6.md) and [`docs/README.md`](../../docs/README.md) so agents only pick it up when starting M6 ("A world").

**Why it's saved (`eridervishi/cliffgen`, MIT Rust + CC0 Poly Haven rocks):**
- Pure Rust (`png`, `rayon`, `serde`, `serde_json` — zero engine lock-in), deterministic, accepts custom island heightmaps (`--heightmap`), and outputs `.r32` float heightmaps, material masks, and instanced rock transforms (`rocks.json`).
- **4 standout techniques:** (1) Braun & Willett $O(n)$ implicit stream-power + droplet/thermal erosion (`src/spl.rs`, `src/erode.rs`), (2) post-erosion bedded/jointed cliffs (`src/rockwork.rs`), (3) headless `bpy` modular cliff-wall `.glb` LODs aligned to a shared 1.1 m strata lattice with vertex-RGB `(AO, tone, runoff)` + triplanar shading and contour-hung rim-sunk placement (`tools/slate.py`, `src/place.rs`, `godot/slate.gdshader`), and (4) rain drainage, stream carving, rock wetness mask, and hanging waterfall meshes (`tools/water.py`).

**Note for `claude/relaxed-mccarthy-flg182`:** When merging, optionally add a 1-line M6-only pointer to `docs/references/terrain-and-cliffs.md` in `docs/RESOURCES.md`.
