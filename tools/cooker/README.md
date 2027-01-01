# Cooker
Turns source models into files Bevy 0.20.1 loads, and checks that nothing was lost. Needs Node 22.15 or newer.

**Before you change how models are split into parts:** read [LATER.md](../../docs/LATER.md), the wishes this must leave possible.

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional.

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
- `private: false` in a topmost node's notes marks a file as public. With `include`, the result keeps that mark only if every file has it on all its topmost nodes; the report names the files that don't.
- `mipLevels`, beside the slots: at most this many levels for that material's textures, for example 4 for hair sheets. A texture shared by several materials gets the smallest limit any of them sets.
- `ends`: parts that stop being drawn after their last level, for example `["pebbles_*"]`. Any other part with fewer levels keeps its last one.
- `between`: the parts that a level in between borrows from other levels, for example `{ "2B": ["shirt_LOD2", "buttons_LOD3"] }`. Without it, parts that weren't made for that level look as in the level before.
- `lodScreenHeights`: one number for each `_LOD0`, `_LOD1`… in the node names. A letter puts a level in between: `_LOD2B` comes after `_LOD2` and before `_LOD3`. Has a default. Counts in heights of the picture, so a big model may use more than 1.
- `textureQuality`: 0 to 3, default 2. `zstd`: false makes bigger files that don't depend on the Node version. `name`: name of the result.

## Ships
Add a `ship` section and the manifest gets collision shapes, float columns, balance, a dry-interior volume and sockets. Points are in the source model's own axes. [`make-ship.mjs`](./make-ship.mjs) writes a complete example.

```json
"include": ["interior.glb"],
"ship": {
  "hull": ["hull", "hull_parts:copper"],
  "decks": ["deck_*"],
  "hatches": [{ "deck": "deck_main", "from": [-1, 0, -3], "to": [1, 0, 0] }],
  "ladders": [{ "foot": [0, -0.5, 0], "head": [0, 1.6, -2], "width": 0.9 }],
  "posts": [{ "foot": [0, -2, 4], "head": [0, 19, 4], "radius": 0.3 }],
  "blocks": [{ "center": [0, 2, 9], "half": [0.8, 0.5, 1] }],
  "sockets": [{ "name": "helm", "at": [0, 1.6, 11], "facing": [0, 0, -1] }],
  "floatTop": 1.5, "mass": 344700, "metacentricHeight": 0.9
}
```

- `hull`: the outer planking down to the keel, as `node` or `node:material`. Both sides are taken to be alike.
- `decks`: walking surfaces. Holes in the model stay open; `hatches` cuts more.
- `floatTop`: height up to which she is watertight, or the name of a deck, which then closes her as it lies, with raised ends and all. `mass`, in kg: leave it out to float at `waterline` (0). Use the same mass in the scenario.
- `metacentricHeight`: higher is stiffer. Cooking fails if she wouldn't come back from a 20 degree heel.
- `solids`: ready-made shapes instead of the ones the cooker works out: a list, or a JSON file with one, of `{ "box": { "at", "half", "turn" } }` and `{ "hull": [corners] }`. `centerOfMass`: a known point instead of the calculated one. Still list `hull` and `decks`, for floating and the dry volume. `smoothDecks: true` adds the cooker's own deck slabs to them: leave the floors and ceilings out of the list then.
- Tuning: `wall` 0.3 and `deck` 0.12 thickness, `wallTolerance` 0.1, `deckTolerance` 0.02, `columns` [6, 24], `maskMargin` 0.1, all in metres except `columns`.
- `slices`: true unless you say otherwise, and then the [water works on her shape](../../crates/eng-ocean/README.md#the-water-around-a-hull). With false she needs `dragVertical` and `dragHorizontal`, per second. The test ship does that, because scenes and limits were made with her.
- Every deck shape is flat on top and shares whole edges with its neighbours, because a twisted top makes a crate rock for ever. **Known failure:** crates over a joint between two flat shapes can still rock, which has to be cured in physics.
- The tests compare decks, walls, dry volume and displacement with the drawn model, not with the cooker's own idea of it.
- CoACD was tried first. On the test ship (threshold 0.05) it took 85 s, made 33 parts and put floors 19 cm off (median). This takes 0.2 s and stays within 2 cm.
- `holes` in the manifest are where loose water runs through a side that is closed for collisions. [`holes.mjs`](./src/holes.mjs) finds them: every gap in the drawn planks between the deck's edge and the rail, and scuppers of 40 by 20 cm every 2.4 m along that edge, which nobody draws. Hatches are open in the shapes already.
- Gun ports, windows and doors in the side are closed for collisions. Rooms inside a deck, furniture and guns aren't included.

See the shapes: add `--colliders over` or `--colliders only` to `draw`. Walk and float in her: `crates/eng-assets/tests/ship.rs`, also for private ships.

## Models made of pieces
A `<name>.build.json` lists single pieces: [the plan](../../docs/specs/MODELS.md). It gives `<name>.pieces.ron`, the [`PieceList`](../../crates/eng-assets/README.md#pieces-and-what-holds-them) that the simulation reads.

```sh
node tools/cooker/cook.mjs tools/cooker/wall.build.json --out crates/eng-assets/tests
```

```json
{ "name": "wall", "stands": "ground", "pieces": {
  "post":  { "stick": [[0, 0, 2], [0, 1, 2]], "wide": 0.1, "thick": 0.1, "of": "oak", "look": "spar" },
  "stone": { "courses": { "path": [[-3, 0], [3, 0], [3, 3]], "rows": 8, "stone": [0.6, 0.3], "gap": 0.004,
                          "openings": [{ "name": "window", "stretch": 0, "from": 2, "to": 3, "rows": [3, 6] }] },
             "thick": 0.3, "of": "stone", "look": "stone" } } }
```

Metres, up is +Y, the front looks towards -Z. `stands` is `ground` or `loose`.

| Shape | Says | Solid |
|---|---|---|
| `stick` | `[from, to]`, its middle line. `wide` lies level across it, `thick` is the other way: up, for a stick that lies. An upright stick is `wide` along X and `thick` along Z | One box |
| `block` | Corners `[right, up]` of an outline without dents, in either order, and `thick`. `at` is where `[0, 0]` is, half-way through the thickness. `along` is the way the thickness goes, `[0, 0, 1]` unless you say so, and `right` is what somebody sees who looks against it | One hull |
| `turned` | `[distance, radius]`, two or more, with growing distance from `at` along `along` | A hull of 16 sides for each stretch |
| `courses` | A wall with staggered stones, `thick` through | One box a stone |

- **Repeat** a stick, block or turned piece with `row: { count, step }`, `mirror: "x"` (the other side of x = 0; also `y`, `z`), or both: first the row, then all of it again in the mirror.
- **Names:** `post` if there is one, else `stone/0`, `stone/1` and so on. Pieces stand in the file's order, and stones course by course from the bottom.
- **`of`** is the exact material, **`look`** the surface people will see. Grain runs along a stick. `grain` says otherwise: a direction, or `null` for none. Other shapes have none unless told.
- **`courses`:**
  - `path` is the wall's middle line from above, as `[x, z]`, with right angles only. It stands on y = 0. At a corner the stones of one stretch run through, and in the next course those of the other.
  - `rows` is how many courses. `stone` is `[length, height]` of a stone. Lengths give a little, so that each stretch is a whole number of half stones.
  - `gap` is the space between two stones everywhere, above and beside. At most 0.005, as pieces further apart don't touch.
  - Upright joints are at least a quarter of a stone from those of the next course. At a corner that works best with a wall about half a stone thick; where joints come closer than that quarter, it is refused.
  - An opening goes `from` and `to` so many metres after the start of its `stretch` of the path, counted from 0, and from course `rows[0]` up to, not with, course `rows[1]`. The stone above it reaches a quarter of a stone past both sides or more.
- **A mistake is refused with the piece's name,** never mended: an unknown word, a missing or bad number, an outline with a dent, an opening that leaves less than half a stone beside it.
- **Not yet, and refused aloud:** sticks that bend, walls that close in a ring, `trim`, `moves` and `held`. `fastenings` stays empty until [step 2](../../docs/specs/MODELS.md#the-steps) finds them, and there is no picture before step 3.
- `build(text)` in [`src/pieces.mjs`](./src/pieces.mjs) does it all: text in, text out, no files.

## Surfaces
Materials named `surface:<name>` share the scans of a library instead of carrying their own pictures: see [`assets/surfaces/`](../../assets/surfaces/README.md). A recipe names the library with `surfaces: { from, link }`, and `cook-surfaces.mjs` cooks it.

`make-detailed-ship.mjs` dresses the test ship with planks, copper plates, guns, a rig and sails. One gun, at the fourth port from the bow to starboard, is finished for close pictures. Her collisions, floating and dry inside come from the plain ship, through the recipe's `shapesFrom`, and a test checks that they are the same. She isn't committed (19 MB), so make her first. The sails settle once in a steady wind while she is made: `WIND_FROM` in `src/rig.mjs` turns wind, yards and sails together. The spars follow Steel's proportions of 1794, taken from a [transcription by a model builder](https://modelshipworld.com/topic/13503-mast-lengths-and-their-above-deck-heights-for-hmb-endeavour/page/3) and not from the book. Mast heights are our own. Nothing above the plain ship's masts can be collided with.

```sh
npm run detailed-ship   # in tools/cooker; two minutes the first time
cargo xtask shot tools/cooker/detailed-ship.scenario.ron --light morning --wet 0.8
```

| Level | Triangles | Used up to, in a 45° picture |
|---|---|---|
| 0 | 279,000 | 59 m coming closer, 65 m going away |
| 1 | 103,000 | 106 m coming closer, 116 m going away |
| 2 | 36,000 | any distance |

A level is kept until she is 10% past its limit, which is why the two differ.

- `shapesFrom`: a plainer model of the same ship, for everything under `ship`. Decoration then can't change how she floats or is walked in.

### The shore
`make-shore.mjs` generates the shore of the ship-and-shore scene: `shore` (ground above and under water, scrub), `rocks` (the rocks on the hills), `beach` (pebbles, grass, weed, driftwood, gear, and the finer rocks and scrub near the house) and `boathouse`. `npm run shore` makes and cooks them, and `shore.scenario.ron` shows them without the ship. One function, `ground(x, z)`, gives the picture, the collisions and `out/shore/shore.heights.json`.

| | Level 0 | Level 1 | Level 2 |
|---|---|---|---|
| shore | 33,000 | | |
| rocks | 12,500 | | |
| beach | 153,000 | 37,000 | 4,300 |
| boathouse | 61,000 | 6,900 | 3,200 |

For things that stand still, `solids` beside `source` gives collisions, in the same form as a ship's. `ground` gives them a height map instead: `{ "file", "spacing", "low", "high", "at" }`, a PNG with 16 bits of grey beside the recipe (see [`eng-assets`](../../crates/eng-assets/README.md)). `at` is the middle of the map. Rocks belong in a model of their own.

## Good to know
- Mipmaps are averaged as light, normals keep their length, and cut-outs (`MASK`) keep their density.
- Texture sides are rounded to multiples of 4, which Bevy needs.
- Refused, with advice: Draco, textures that are already GPU-compressed, more than 4 joints per vertex, more than 256 joints or face shapes.
- A 2K texture takes about 6 s on 4 cores.

- Kept as they are: notes (`extras`) on nodes, meshes and materials, names of face shapes, tangents, vertex colors and every set of texture coordinates.

## Checks in Bevy
`load-check` is a small Bevy program. The first build takes long.

```sh
cargo run -p cooker-load-check -- poses x.model.ron x.poses.json   # x.poses.json comes from `cook.mjs --poses`
cargo run -p cooker-load-check -- draw x.model.ron --eye 1,1.5,-3 --at 0,1,0 --lod 1 --clip walk --time 0.3
```

Ideas for faster AI iteration here (persistent check/preview process, floating/gap numbers before rendering, co-located asset rules): [fast AI feedback loops](../../docs/references/fast-ai-feedback-loops.md). For automatic LOD generation, vertex-cache optimization, and pure-Rust ASTC/BC7/KTX2 encoding: [`meshoptimizer-rs` + `imgio`](../../docs/RESOURCES.md#asset-cooker-automatic-lods--pure-rust-gpu-texture-codecs-toolscooker).

## Test models
- `make-character.mjs`: 32 joints, 2 animations, 30 face shapes, 3 detail levels, 5 textures, meshopt and quantization.
- `make-ship.mjs`: a 30 m brig with gun ports, two decks, a hatch and a ladder.
- For new parametric greybox buildings, test rooms or hard-surface props, see [Bob](../../docs/RESOURCES.md#bob-125-mb-mit-parametric-3d-engine-for-blockouts-and-props) (MIT, ~6 ms GLB rebuilds; run its `glb_uv.py` + `glb_merge.py` when UVs/merged primitives are needed). For sculpted/organic multi-part props or creatures (figureheads, barrels, chests, rocks), see [openSculpt](../../docs/RESOURCES.md#opensculpt-headless-digital-sculpting-for-organic-props-and-creatures) (GPL-3.0 offline CLI/MCP tool like Blender; outputs GLBs with UVs).

The cooked results are in `assets/cooked/`. After changing a generator or the cooker, run `npm run commit-assets` here; a test fails if you forget.
