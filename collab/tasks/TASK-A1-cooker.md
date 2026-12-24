# A1: Asset cooker

- **Status:** OPEN
- **Owner:** Assets lane
- **Gates:** 3
- **Owns:** `tools/cooker/`, `crates/eng-assets/`
- **Depends on:** Foundation

## Goal
One command that turns existing models into files Bevy 0.20.1 loads, and proves nothing was lost.

## Build
- Decode meshopt, dequantize, and point basisu textures at the normal texture field.
- Detect BasisLZ/ETC1S textures and convert them, because Bevy can't load those.
- Detect detail levels stored side by side in one file (such as `_LOD0`, `_LOD1`, `_FACE0`) and record them in the manifest.
- `.glb.gz` input. Originals are never changed.
- A report comparing source and result: skins, animations, morph targets, vertices, textures and size.
- `eng-assets`: load and check the agreed `AssetManifest`, with errors that say what to fix. The cooker fills in the paths and detail levels; A2 adds the rest.

## Done when
- [ ] `kael.glb` passes gate 3 in CI, which tests only this model and caches the download. It comes from `SAAF1/Dragon-Rider` at `1695fee281af1134065fc16be2807b2633f2839c` (`assets/processed/kael.glb`, sha256 `9ddf1e31a4f3e5b0b3b75268b7f79efa9a4aacaef49b2970aa6dfc68f392267c`)
- [ ] The other models in `assets/processed/` (46 in total) cook, or fail with a clear reason. **Run this in the lane's own thread, not in CI,** and record the results in the PR
- [ ] A picture of cooked Kael, showing one detail level, is attached to the PR
- [ ] Cooking twice gives identical files

## Known facts
- **Already tried and working:** the npm packages `@gltf-transform/core`, `/extensions`, `/functions` and `meshoptimizer`. Read the file, run `dequantize`, drop the two mesh extensions, write, then move each `KHR_texture_basisu` source to the plain `source` field. All 5 skins, 27 animations and 150 morph targets survived, and Bevy rendered it.
- The cooked file grew from 15.5 MB to 29.7 MB. Fine for now.
- `kael.glb` contains three detail levels plus two faces. Drawing them all at once looks blotchy.
- `tools/setup-vm.sh` installs Node and `coacd` 1.0.14, the latter in `~/.venvs/game-engine-cooker`.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
