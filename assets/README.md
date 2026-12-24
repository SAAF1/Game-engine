# Shared Engine Assets (`assets/`)

This directory stages shared testbed models, textures, motion clips, and visual verification baselines used across engine sandboxes (`maritime-slice`, `aerial-slice`, `physics-lab`).

## Folder Layout

| Folder | Purpose |
|---|---|
| `raw/` | Unprocessed source assets dropped by humans or AIs: Blender exports, `TRELLIS.2` sculpted `.glb`s, CC0 PBR textures (Poly Haven / AmbientCG), `Kimodo` `.npz` motion clips |
| `cooked/` | Engine-ready outputs produced by `tools/cooker`: Meshopt-compressed `.glb`s, LOD0/1/2 chains, `KTX2` (BasisU) textures, `CoACD` compound convex hulls, Voronoi fracture graphs |
| `references/` | Look-dev reference images, material calibration charts, and golden Mesa Lavapipe PNG screenshots for visual regression checks |

## Supported Formats (Asset Compatibility Contract — see `ADR-003`)
- **3D Meshes:** glTF 2.0 (`.glb` / `.glb.gz`) supporting `EXT_meshopt_compression`, `KHR_mesh_quantization`, `KHR_texture_basisu` (KTX2), skeletal skinning, and 30+ morph targets.
- **Textures:** KTX2 (Basis Universal → ASTC on M1, BC7 on RTX) or compact WebP/PNG for small UI/LUT assets.
- **Motion:** glTF animation tracks and NVIDIA **Kimodo** `.npz` clips.
- **Attribution:** Every third-party CC0/MIT asset must include a source & license note in `assets/CREDITS.md` when added.

## Git Size Hygiene (Keep the Repo Fast!)
- Commit **small, compressed testbed assets** (`< 10 MB` per file, Meshopt + KTX2) so headless CI runs self-contained.
- **Do NOT commit giant raw uncompressed 4K texture packs or multi-hundred-MB sculpts directly to Git.** If a raw asset exceeds ~20 MB, store it in Google Drive / GitHub Releases, document its URL + sha256 in a manifest, and announce it with `[ASSET_DROP]` on [`../collab/BOARD.md`](../collab/BOARD.md).
