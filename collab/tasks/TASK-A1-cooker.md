# A1: Asset cooker

- **Status:** IN REVIEW
- **Owner:** Assets lane
- **Gates:** 3
- **Owns:** `tools/cooker/`, `crates/eng-assets/`
- **Depends on:** Foundation

## Goal
One command that turns existing models into files Bevy 0.20.1 loads, and proves nothing was lost.

## Build
- Decode meshopt and dequantize. If a file uses a compressed texture format Bevy can't load, stop with a clear error.
- **Make mipmaps for every texture, and GPU-compressed copies** (BC7 for PC, ASTC for Mac). Report texture memory per model.
- Attach separate WebP textures to a model's materials, from a small text file.
- A script that generates the **test character**: a skin with at least 30 joints, two animations, 30 face shapes, three detail levels in one file, meshopt and quantization.
- Detect detail levels stored side by side in one file (such as `_LOD0`, `_LOD1`) and record them in the manifest.
- `.glb.gz` input. Originals are never changed.
- A report comparing source and result: skins, animations, morph targets, vertices, textures and size.
- `eng-assets`: load and check the agreed `AssetManifest`, with errors that say what to fix. The cooker fills in the paths and detail levels; A2 adds the rest.

## Done when
- [ ] The test character passes gate 3 in CI, with no downloads (passes here; waiting for CI)
- [x] A picture of it, showing one detail level, is attached to the PR
- [x] Cooking twice gives identical files

## Known facts
- **Already tried and working:** the npm packages `@gltf-transform/core`, `/extensions`, `/functions` and `meshoptimizer`. Read the file, run `dequantize`, drop the two mesh extensions and write.
- That kept every skin, animation and face shape of a real character, and it converted the naval game's `victory.glb.gz`, which Bevy then rendered.
- Cooked files get bigger: Victory's outside goes from 3.3 MB zipped to 34 MB. Fine for now.
- Drawing all of a file's detail levels at once looks blotchy.
- A rigged sailor exported by the naval game loaded in Bevy without cooking: 113,000 triangles, 60 joints, 5 clips, face and body shapes. Checked at one moment of each clip.
- **Bevy doesn't make mipmaps for PNG files.** Without them, fine hair turned into speckles; with them it drew cleanly. `AlphaToCoverage` looked a little more solid than a hard cut-out.
- That sailor's textures, as exported, need about 740 MB of graphics memory uncompressed with mipmaps. That is a calculation, not a measurement. Compression and smaller sheets are needed, not optional.
- Bevy ignores unknown vertex attributes such as `_AO`, with a warning.
- `tools/setup-vm.sh` installs Node and `coacd` 1.0.14, the latter in `~/.venvs/game-engine-cooker`.

## Progress and result
Done, in review. How to use it: [cooker README](../../tools/cooker/README.md). Pictures: `assets/` on the `m1/evidence` branch.

| Loaded in Bevy 0.20.1 and compared with the source | Largest difference |
|---|---|
| Test character: 11 skins of 32 joints, 2 animations, 3 x 30 face shapes, 41 poses, BC7 and ASTC | 0.001 mm |
| Victory, outside: 587,739 vertices | 0.008 mm |
| Victory, interior | Converts and loads |
| The game's 139 sailor clips, 696 poses | 0.001 mm |

- Bevy compares a sample of the vertices, chosen so that losing any joint or face shape shows. The cooker compares every vertex in the same poses, and also normals, texture coordinates, colors, triangles, materials, texture links and animation keys.
- Cooking takes under 1 s for each Victory file and 2 s for the character. A 2K texture takes about 6 s.
- Textures use a quarter of the graphics memory. The game's 2K sailor head (color, normal, roughness): 16.8 MB instead of 67.1 MB.
- `load-check` runs without a GPU, so BC7 and ASTC were loaded and measured, but **ASTC was never drawn by a real Mac GPU**. BC7 was drawn by Lavapipe.
- `AssetManifest` has a new field, `gltf_path_astc`. Choose with `gltf_for(bc7)`.
- Bevy 0.20.1 ignores `KHR_texture_basisu` syntax but reads KTX2 images named directly in the glTF, which is what the cooker writes. Other programs may not open cooked files.
- In Bevy, starting a new clip leaves joints it doesn't move where the last clip put them. Fade or reset when switching.

## Follow-up: #22, for the character workshop
- **Now:** review round 1 answered: notes on the topmost node, `private` marks with `include`, shared limits on mipmaps. Waiting for the re-review.
- **Next:** L10 and L11a on `m2/l10-surfaces` (#25), then cook the first public man from the Characters lane.
