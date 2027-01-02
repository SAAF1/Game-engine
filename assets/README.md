# Shared Engine Assets (`assets/`)

This directory stages shared testbed models, textures, motion clips, and visual verification baselines used by the sandboxes.

## Folder Layout

| Folder | Purpose |
|---|---|
| `raw/` | Unprocessed source assets dropped by humans or AIs: Blender exports, `TRELLIS.2` sculpted `.glb`s, CC0 PBR textures (Poly Haven / AmbientCG), `Kimodo` `.npz` motion clips |
| `cooked/` | Engine-ready outputs produced by `tools/cooker`: `.glb`s Bevy 0.20.1 can load (no meshopt or quantization extensions), LOD0/1/2 chains, textures, `CoACD` compound convex hulls, Voronoi fracture graphs |
| `skies/` | Scanned skies from [`tools/sky-cooker`](../tools/sky-cooker/README.md) |
| `looks/` | How a scene is filmed: sky, exposure, film, and what each quality step pays for |
| `materials/` | What things are made of, as real values: weight, strength, toughness, stiffness, how it fails. Read by [`eng_sim::blows`](../crates/eng-sim/README.md). [`words.ron`](./materials/words.ron) lists their kinds, such as `wood`. A file may name a material or a kind, nothing else |
| `lines/` | How ropes, cables and chains are made: thickness, strands, rub, and the material. Read by [`eng-cloth`](../crates/eng-cloth/README.md) |
| `references/` | Look-dev reference images, material calibration charts, and golden Mesa Lavapipe PNG screenshots for visual regression checks |

## Source Formats the Cooker Accepts (see [`ADR-001`](../docs/decisions/ADR-001-bevy-and-portable-sim-crates.md))

Bevy 0.20.1 can't load all of these directly, so `tools/cooker` converts them.

- **3D Meshes:** glTF 2.0 (`.glb` / `.glb.gz`) supporting `EXT_meshopt_compression`, `KHR_mesh_quantization`, skeletal skinning, and 30+ morph targets.
- **Textures:** WebP and PNG. The cooker adds mipmaps and GPU compression.
- **Motion:** glTF animation tracks and NVIDIA **Kimodo** `.npz` clips.
- **Attribution:** Every asset needs a row in [`CREDITS.md`](./CREDITS.md) before it is committed.

## Git Size Hygiene (Keep the Repo Fast!)
- Commit **small, compressed testbed assets** (`< 10 MB` per file) so headless CI runs self-contained. The game repo fetches this repo's history through Cargo, so every large file slows it down.
- **Do NOT commit giant raw uncompressed 4K texture packs or multi-hundred-MB sculpts directly to Git.** If a raw asset exceeds ~20 MB, store it in Google Drive / GitHub Releases, document its URL + sha256 in a manifest, and announce it in an `ASSET` message in [`../collab/messages/`](../collab/messages/).
