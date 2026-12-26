# Northern Coastal Rocks (`tools/rocks/`)

Deterministic headless Blender (`bpy==5.3.1`, CPU only) sculpting, decimation, Cycles tangent-space normal/AO baking, cooking, and photo-comparison pipeline for **6 northern coastal rocks** built from multi-scale geological displacement (`81,920` high-poly triangles each -> `5,400 / 1,320 / 264` LOD triangles + `1024 x 1024` OpenGL `+Y` normal map per rock).

## Design & Multi-Scale Sculpting Architecture

Each rock starts from a uniform-density watertight icosphere (`subdivisions=7` -> **81,920 triangles**, **40,962 vertices**, zero pole pinching) scaled to real-world metres and displaced deterministically in pure NumPy/SciPy (`rock_sculpt.py`) across **three explicit physical wavelength scales**:

1. **Macro (`0.40 – 1.50 m`):** Asymmetric coastal massing, heavy seated lower third (`min_y = 0` in glTF Y-up), softened cleavage shear planes via polynomial smooth-minimum (`_smin`, never sharp geometric crystal cuts), $C^\infty$ continuous tilted sedimentary/metamorphic strata ledges with periodic bedding grooves, and lower-third wave rounding.
2. **Meso (`0.08 – 0.35 m`):** Anisotropic bedding-aligned 3D domain-warped Voronoi (`F2 - F1`) fracture crevice networks at two crack scales (primary deep joints + secondary spalled fissures), stepped joint-block offsets, and 3-octave ridged multifractal weathered shelves.
3. **Micro (`0.01 – 0.06 m`):** 3-octave granular crystalline roughness (`0.056 m`, `0.024 m`, `0.013 m`), spalled crack-edge flakes, and sea-spray tafoni pitting concentrated on lower wave-splashed flanks (plus subtle sub-centimetre Cycles shader micro-grain during normal baking).

### Decimation, UV Unwrap, Baking & Colliders (`bake_and_export.py`)

- **LOD decimation:** `81,920` HP -> `LOD0 = 5,400` (`<= 6,000`), `LOD1 = 1,320` (`<= 1,500`), `LOD2 = 264` (`<= 300`). Every LOD is verified watertight (`0` boundary edges, `0` non-manifold edges, `0` inward-facing triangles, positive signed volume, `min_y = 0.0`).
- **Clean 6-island UV unwrap:** Each rock is partitioned into **6 contiguous cube-face patches** via smooth normalized ellipsoid coordinates (avoiding micro-island fragmentation), angle-based unwrapped (`margin = 0.015`), and packed inside `[0.002, 0.998]` with `< 0.2%` overlap. `LOD1` and `LOD2` are collapse-decimated from `LOD0` while preserving `TEXCOORD_0` and `TANGENT` attributes.
- **Cycles CPU `1024 x 1024` normal & AO baking:** Uses a pre-smoothed outward-pushed ray cage (`extrusion = 6.5%` of max dimension, `margin = 16 px` `EXTEND`) to bake **OpenGL `+Y` (`+X, +Y, +Z`) tangent-space normal maps** (`maps/<rock>_normal.webp`, WebP Q90, `2.05°–2.45°` angular RMSE vs float32 bake, `0–8` repaired gutter texels out of `1,048,576`) and **AO/cavity masks** (`maps/<rock>_ao.webp`) driving crevice darkening and G16 `rock_lichen` / `rock_tide` blending.
- **Convex colliders:** `4–5` tight convex hulls (`<= 8` limit) per rock in `recipes/<rock>.solids.json`, embedded as `colliders: Compound(parts: [...])` in `out/<rock>.model.ron`.

## Measured Rock Inventory

| Rock | HP Tris | LOD0 / LOD1 / LOD2 | Hulls | Dims (W x H x D m) | Normal Map (1024² WebP) | Std R/G | Min B | +Y Corr | Bevy Max Err |
|---|---:|---|---:|---|---:|---:|---:|---:|---:|
| `sea_boulder` | 81,920 | 5,400 / 1,320 / 264 | 4 | 2.36 x 1.11 x 1.89 | 88.9 KB (`2.05°` RMSE) | 13.5 / 13.9 | 188 | `+0.430` | `0.0008 mm` |
| `tidal_outcrop` | 81,920 | 5,400 / 1,320 / 264 | 4 | 3.72 x 1.02 x 2.68 | 112.8 KB (`2.45°` RMSE) | 19.8 / 16.0 | 153 | `+0.396` | `0.0007 mm` |
| `split_talus` | 81,920 | 5,400 / 1,320 / 264 | 4 | 1.98 x 1.18 x 1.74 | 114.1 KB (`2.33°` RMSE) | 20.3 / 18.2 | 176 | `+0.520` | `0.0007 mm` |
| `shore_slab` | 81,920 | 5,400 / 1,320 / 264 | 4 | 2.90 x 0.68 x 2.14 | 108.9 KB (`2.45°` RMSE) | 15.4 / 16.2 | 141 | `+0.308` | `0.0006 mm` |
| `skerry_crag` | 81,920 | 5,400 / 1,320 / 264 | 5 | 3.44 x 2.10 x 2.53 | 120.6 KB (`2.36°` RMSE) | 22.1 / 23.5 | 164 | `+0.539` | `0.0007 mm` |
| `mossy_cobble_cluster` | 81,920 | 5,400 / 1,320 / 264 | 4 | 1.60 x 0.63 x 1.31 | 109.3 KB (`2.30°` RMSE) | 17.3 / 14.1 | 161 | `+0.440` | `0.0007 mm` |

### Cooking Mode & Committed Size Budget

Committed cooked GLBs in `out/<rock>.{glb,astc.glb}` link the shared `surface:rock` library (`../surfaces/rock_{color,normal,orm}.{bc7,astc}.ktx2`, `3.19 MB` total across all 24 cooked files) and store `extras.baked_normal_map = "maps/<rock>_normal.webp"`, `extras.baked_ao_map = "maps/<rock>_ao.webp"`, `TEXCOORD_0` aligned 1:1 with the 6-island baked maps, and `TEXCOORD_1` (`UVLook`) encoding tidal height & cavity AO. This keeps the entire committed `tools/rocks/` folder well below the `8.0 MB` budget while shipping all six `1024 x 1024` baked normal maps (`maps/*_normal.webp`), AO masks (`maps/*_ao.webp`), cooked GLBs/manifests, and Cycles photo-comparison renders.

To cook standalone GLBs with each rock's `1024 x 1024` baked normal map embedded directly as BC7/ASTC KTX2 (~1.4 MB GPU memory per rock, ~1.6 MB per cooked GLB), pass `--cook-mode baked_normal` to `make.py` (verified through `tools/cooker/cook.mjs` and Bevy `cooker-load-check poses` with `0.0007 mm` max error).

## Visual Verification Renders

- `renders/rocks_vs_photo.jpg` — All 6 normal-baked low-poly rocks (`LOD0 <= 6k`) arranged on a northern coastal shingle & tidal shore under overcast/low-sun daylight alongside real `G16/rock_lichen.jpg`, `G16/rock_tide.jpg`, and `G17/r3-c-golden.jpg` reference photos, plus a close-up of `sea_boulder` + `tidal_outcrop`.
- `renders/rocks_detail_bake.jpg` — 6-row x 3-column proof sheet comparing `[High-Poly 81,920 tris clay]` vs `[LOD0 5,400 tris WITHOUT normal map]` vs `[LOD0 5,400 tris WITH 1024 normal map + G16 surface]`.
- `renders/rocks_lineup.jpg` — All 6 rocks arranged beside a 1.80 m reference figure.

## Commands

```sh
# Generate, bake 1024x1024 normal + AO maps, cook, and verify byte-identical determinism:
/home/antigravity/.cache/bpy531-venv/bin/python tools/rocks/make.py --cook --save-highpoly --check-determinism

# Render all 3 Cycles comparison sheets:
/home/antigravity/.cache/bpy531-venv/bin/python tools/rocks/render.py

# Run verification gates + paired positive and damaged-result negative tests:
/home/antigravity/.cache/bpy531-venv/bin/python tools/rocks/verify.py
/home/antigravity/.cache/bpy531-venv/bin/python -m unittest discover -s tools/rocks -p "test_*.py" -v
```

## What Was Not Measured

- Live Bevy frame times on Apple M1 or target GPUs were not measured on this headless Linux CPU VM.
- Multi-rock shoreline instancing memory and runtime shader blending with future merged G16 surface KTX2 packs were evaluated offline in Cycles CPU rather than inside the live Bevy shore scene.

## Proposed `assets/CREDITS.md` Rows

*(For the Assets lane to copy into `assets/CREDITS.md` upon integration; `tools/rocks/` does not edit `assets/CREDITS.md` directly.)*

| File | Source | Author / tool | License or rights | Changes |
|---|---|---|---|---|
| `tools/rocks/out/{sea_boulder,tidal_outcrop,split_talus,shore_slab,skerry_crag,mossy_cobble_cluster}.{glb,astc.glb,model.ron}` | Generated procedurally by `tools/rocks/make.py` (headless Blender 5.3.1, NumPy/SciPy) | This project | Original | High-poly 81,920-tri sculpts decimated to LOD0/1/2 and cooked via `tools/cooker` |
| `tools/rocks/maps/{sea_boulder,tidal_outcrop,split_talus,shore_slab,skerry_crag,mossy_cobble_cluster}_{normal,ao}.webp` | Baked in Cycles CPU (`tools/rocks/bake_and_export.py`) from original 81,920-tri rock sculpts | This project | Original | 1024x1024 OpenGL (+Y) tangent-space normal maps and AO cavity masks saved as WebP |
| `tools/rocks/renders/rocks_{vs_photo,detail_bake,lineup}.jpg` | Rendered in Cycles CPU (`tools/rocks/render.py`) using project G16/G17 reference photos (`gemini/photos`) and fallback Poly Haven CC0 rock scans (`assets/surfaces/scans/`) | This project | Original / CC0 scans + project AI reference photos | Look-dev & normal-bake comparison sheets only (not runtime textures) |
