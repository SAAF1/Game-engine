# A1: Asset cooker

- **Status:** OPEN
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
- [ ] The test character passes gate 3 in CI, with no downloads
- [ ] A picture of it, showing one detail level, is attached to the PR
- [ ] Cooking twice gives identical files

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
*(keep this current: what is done, what is next, PR link, evidence)*
