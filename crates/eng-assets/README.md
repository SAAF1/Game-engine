# eng-assets
`AssetManifest`, the `<name>.model.ron` file that the [cooker](../../tools/cooker/README.md) writes and that simulation, rendering and the water mask read.

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional.

- `load` reads it and checks the contents. Errors say what to fix.
- `check_gltf` also checks that the glTF files exist and have the nodes that `lods` names. For renderers and tools; a simulation doesn't need the files.
- `ground` names a picture of heights beside the manifest: a PNG with 16 bits of grey, one pixel per crossing, black at `low` and white at `high`. Columns run towards +X and rows towards +Z. `load` adds it to `colliders`, so nothing else needs to know. `GroundFile::write` makes such a picture. Over 100 m, one step of grey is 1.5 mm.
- `gltf_for(bc7)` picks the file with textures this GPU can read.

Examples: [`test_character`](../../assets/cooked/test_character/test_character.model.ron), and [`fake-hull`](../../scenarios/fake-hull.model.ron), written by hand.
