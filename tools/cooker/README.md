# Cooker
Turns source models into files Bevy 0.20.1 loads, and checks that nothing was lost. Needs Node 22.15 or newer.

```sh
npm ci --prefix tools/cooker                                    # once
node tools/cooker/cook.mjs ship.glb.gz sailor.cook.json --out out/cooked
npm test --prefix tools/cooker
```

It writes `<name>.glb`, `<name>.model.ron` ([`AssetManifest`](../../crates/eng-assets/README.md)) and `<name>.report.json`. A model with textures also gets `<name>.astc.glb`: the first file has BC7 textures (PC), the second ASTC (Mac). The source is never changed, and files the cooker did not write are never replaced. Nothing is written if a vertex moved more than 1 mm, or if anything else in the model changed or went missing.

## Recipe
A bare model needs none. Otherwise a `<name>.cook.json`, with paths from its own folder:

```json
{
  "source": "sailor.glb",
  "forward": "+Z",
  "maxTextureSize": 2048,
  "lodScreenHeights": [0.4, 0.15, 0],
  "textures": { "hair": { "baseColor": "hair.webp", "normal": "hair_n.webp", "alphaMode": "MASK", "alphaCutoff": 0.4 } }
}
```

- `forward`: where the source's front points. The cooked model faces the engine's -Z.
- `textures`: by material name. Slots: `baseColor`, `normal`, `occlusion`, `metallicRoughness`, `emissive`.
- `lodScreenHeights`: one number for each `_LOD0`, `_LOD1`… in the node names. Has a default.
- `textureQuality`: 0 to 3, default 2. `zstd`: false makes bigger files that don't depend on the Node version. `name`: name of the result.

## Good to know
- Mipmaps are averaged as light, normals keep their length, and cut-outs (`MASK`) keep their density.
- Texture sides are rounded to multiples of 4, which Bevy needs.
- Refused, with advice: Draco, textures that are already GPU-compressed, more than 4 joints per vertex, more than 256 joints or face shapes.
- A 2K texture takes about 6 s on 4 cores.

## Checks in Bevy
`load-check` is a small Bevy program. The first build takes long.

```sh
cargo run -p cooker-load-check -- poses x.model.ron x.poses.json   # x.poses.json comes from `cook.mjs --poses`
cargo run -p cooker-load-check -- draw x.model.ron --eye 1,1.5,-3 --at 0,1,0 --lod 1 --clip walk --time 0.3
```

## Test character
`make-character.mjs` generates it: 32 joints, 2 animations, 30 face shapes, 3 detail levels, 5 textures, meshopt and quantization. The cooked result is in `assets/cooked/test_character/`. After changing the generator or the cooker, run `npm run character:commit` here; a test fails if you forget.
