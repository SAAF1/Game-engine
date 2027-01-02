# eng-assets
`AssetManifest`, the `<name>.model.ron` file that the [cooker](../../tools/cooker/README.md) writes and that simulation, rendering and the water mask read.

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional.

- `load` reads it and checks the contents. Errors say what to fix.
- `check_pieces` checks that the glTF files were made with the list of pieces beside them: both carry the same mark. A scene does it before it draws.
- `check_gltf` does that too, and checks that the glTF files exist and have the nodes that `lods` names. For renderers and tools; a simulation doesn't need the files.
- `ground` names a picture of heights beside the manifest: a PNG with 16 bits of grey, one pixel per crossing, black at `low` and white at `high`. Columns run towards +X and rows towards +Z. `load` adds it to `colliders`, so nothing else needs to know. `GroundFile::write` makes such a picture. Over 100 m, one step of grey is 1.5 mm.
- `gltf_for(bc7)` picks the file with textures this GPU can read.

## Pieces and what holds them
`PieceList` is `<name>.pieces.ron`: one solid thing as single pieces, for [Breaking](../../docs/specs/BREAKING.md#what-a-model-has-to-bring). The [cooker writes it](../../tools/cooker/README.md#models-made-of-pieces), such as [the test wall](./tests/wall.pieces.ron). [`bench.pieces.ron`](../../scenarios/bench.pieces.ron) is written by hand and has each way of holding. A list that `read`, `load` or `check` let through promises:

- **A piece's number is its place in the file,** from 0, and no two share a name. At most 65,536, as the picture keeps the number in 16 bits.
- **Everything is in the model's own space.** A piece's `solid` is one or more boxes, balls, capsules and hulls, ready to go into a compound shape.
- **A fastening is one face,** between two pieces that exist or a piece and the ground: where, which way from `a` into `b`, how big, and how many newtons it bears pulled and slid. All nails of a face count together. `pull: 0` only lies there. How much it bears when pressed follows from its area and the materials.
- **`by` is only for reports.** Nothing may reckon with it.
- **Nothing is mended.** A bad number, an unknown field or an unknown name is refused, with the piece or the pair in the message.

**Not promised:**
- That `of` is a known material. The reader sees only text. `cargo xtask check` refuses unknown words in the repo's files, and kinds such as `wood`, as only the exact material has the numbers for breaking.
- That all pieces hang together, and that two really touch where a fastening says so. The cooker [checks that](../../tools/cooker/README.md#what-is-refused) for the lists it writes, and nobody for one written by hand.
- How wide a face is, only its area. What tips over needs that (Breaking, part e), or takes it from the solids.

What moves is a model of its own on a [joint](../../docs/specs/JOINTS.md), and ropes are joints too, so neither is in the list.

**In a manifest,** `pieces` names the list beside it. Without `colliders` of its own, such a model is as solid as its pieces: `load` takes `PieceList::shape()`. Every corner of its picture carries the number of its piece in `uv2.x`, written by `in_corner` and read by `number_at`, which gives every number back exactly. An [enlarged](../eng-sim/src/bigger.rs) model forgets its list, as that still has the old sizes, so it can't be broken.

## Examples of a manifest
[`test_character`](../../assets/cooked/test_character/test_character.model.ron), and [`fake-hull`](../../scenarios/fake-hull.model.ron), written by hand.
