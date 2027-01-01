# Character workshop
Builds a man from a text recipe: head, body, skin, hair, clothes, joints and up to five detail levels, as standard glTF. Why it exists: [ADR-008](../../docs/decisions/ADR-008-character-workshop.md).

**Before you change how people move, act, look or get hurt, or how things are hit and break:** read [LATER.md](../../docs/LATER.md), the wishes this must leave possible.

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional.

```sh
tools/characters/setup.sh                                  # once: Blender as a Python module, public data
tools/characters/build tools/characters/recipes/public_man.toml   # writes out/characters/public_man
cargo run -p portrait -- out/characters/public_man/public_man.glb --light noon --views full,face
```

**This repo is public.** A recipe is private unless it says `private = false`. For a private man, a recipe, input, result or picture that lies inside any git checkout is refused, by the build, by `man.preview`, `man.check` and by `portrait`. Files he is built into carry the mark. The rule lives in `man/paths.py`; its tests need only Python, and `cargo xtask check` runs them. That check also refuses men in the repo, raw or cooked, whose file doesn't say `private: false`, recipes without `private = false`, pickles and packed files. **Always run `cargo xtask check` before you push:** CI only looks after a push, when the file is already public.

## How a man is made
| Step | File | What happens |
|---|---|---|
| Head | `fit.py`, `refine.py` | ICT-FaceKit's 100 identity shapes are fitted to several photos of one man, then bent further: skin marks are followed from photo to photo to find depth. Without photos, a seed gives the face |
| Eyes | `eyes.py` | Balls set behind the lids. The iris comes from four colours |
| Body | `body.py` | MakeHuman's shape, bent onto the game's skeleton and joined to the head |
| Skin | `skin.py` | The studio's light is fitted on the head and divided out. Hair is taken off and the gaps filled with his own skin |
| Hair | `hair.py` | Strands grown on the head, carried by narrow cards. Beard, brows and lashes the same way. Under them the skin is tinted a little towards the hair's colour, as roots do |
| Clothes | `tailor.py`, `drape.py`, `sew.py` | Cut flat in straight pieces, put round the man, draped by a small cloth solver, then hemmed, rolled, collared and knotted |
| Cloth | `fabric.py` | Colour, checks, wear, dirt and seams, laid along the threads. `photo` in `fabric` adds the uneven threads of a real cloth |
| File | `build.py`, `gltf.py` | Joint weights, face shapes, detail levels, report |

## Recipe
Start from [`public_man.toml`](./recipes/public_man.toml); its comments explain the fields. A man with photos adds:

```toml
[skeleton]                       # a game's own joints; without it he gets MakeHuman's
file = "clips.glb"
sha256 = "..."                   # optional everywhere: the build stops if an input changed

[clips]                          # movements to copy into the full-detail file
file = "clips.glb"
names = ["walk"]

[head]
photos = "photos"
pairs = [[0, 1], [0, 2]]         # views that see the same skin, to find depth

[[head.view]]
file = "front.jpg"               # plain backdrop, even light, mouth closed
yaw = 0                          # degrees he is turned
contour = [[40, 900, 90, 990]]   # boxes in pixels (left, top, right, bottom) where his outline is bare skin

[skin]
order = [0, 1, 2]                # best view first
# What counts as hair in his photos, from "no" to "surely", against his own cheek. Tune it by looking.
hair_signs = { stubble = [1, 3], busy = [2, 5], red = [0.1, 0.5], dark = [0.5, 1.0] }
```

### Skin from an image AI's photos
For a man without photos, `[skin] photos` lays pictures on his head that an image AI made from **our own renders** of him:

```toml
[skin]
photos = { folder = "photos", views = ["front", "left45", "right45", "chinup"], hem = { below_eyes = 10.6, tilt = 2.4 } }
```

1. Render him bald, in even light, with pore dots in his skin. Write the camera beside each picture as `<view>.json`: Blender's camera matrix with him facing +X, `lens`, `sensor`.
2. Have the AI turn each render into a photo without moving anything. Four views in one picture agree with each other better than four pictures.
3. The first view sets the tone. A closer picture wins over one from farther away. `hem` leaves out what his clothes hid: centimetres below the eyes, lower in front than behind.

Light left in the photos is taken out. Pores become pits where the photo has small dark dots; how deep is a rule per region, because a photo doesn't tell. `oil` (0 to 1) sets how much nose and forehead shine. `[eyes] photo` and `box` take the iris from a picture.

### Single hairs
`strands` in `[hair]`, `[beard]`, `[brows]` or `[lashes]` adds single hairs; farther off he keeps cards. `per_card` splits each card into that many; `count` grows them from roots of their own, which suits beards and brows. `radius` is in centimetres. Each level has fewer and thicker ones. Lashes and brows follow face shapes, a beard doesn't.

Brows, hairline and beard start from landmarks of the average head. A man's own go in his recipe, as `[sideways, up]` pairs on that head: `line` in `[brows]` and `[beard]`, `front` in `[hair]`. **The code holds no values that describe a man.** What a recipe leaves out has no effect, comes from those landmarks, or stops the build.

## The file
`<name>.glb` holds all detail levels, in nodes that end in `_LOD0`, `_LOD1` and so on, with one set of pictures and joints. The build makes four of them; `finest = 1` in a recipe leaves out the finest, which is what the public man does. Five more steps, in this order, add levels, hats and colours to a finished man:

- `python -m man.add_small` adds two for men under about 0.2 and 0.08 of the picture's height: about 2,400 and 800 triangles, each in one part with one opaque material. All his pictures are in one small sheet. Brows and stubble are painted on his skin, longer hair is a solid shape, and his eyes go with his head. The alpha of a corner's colour says what he is made of there (`small.wesl` reads it), so that low sun still shines through his shirt.
- `python -m man.add_speck` adds one of about 460 triangles without pictures, for wide shadow maps and for men under about 14 pixels tall.
- `python -m man.add_middle` puts one between `_LOD2` and `_LOD3`, with half the single hairs, for the men who stand round you.
- `python -m man.add_hats` adds a hat and a cap for each level, shaped round his own head and hair, with the weave of his trousers and no pictures of their own. `share` under `[many]` says how many men wear each.
- `python -m man.add_dyes` adds the colours of skin, hair and clothes from `[many]` in the recipe. The engine picks some for each man who shares the model, and colours the same pictures for him, so no two neighbours look alike and none costs more to draw. Of each list at most seven, besides the man as he is.

`<name>.cook.json` beside it is the recipe for [`tools/cooker`](../cooker/README.md). Each hair card carries a number of its own in the alpha of its vertex colour (1 to 0.9), so that the shader can tell cards apart. For post-M2 hair/beard improvements (unseen shadow-proxy ribbons for indoor lamps, baked sky-openness macro normals, chest-weighted shoulder hair, scalp-anchored delta skinning), see [Real-Time Hair Lessons](../../docs/references/characters-and-motion.md#2-close-up-faces-facial-mocap--character-shaders-post-m2--workshop-v2).

## Face shapes
Each part of a man carries only the shapes that move it, to save memory. Set a shape by name on every part that has it, as `sandboxes/portrait` does.

## Checks
- `python -m man.check <built>` measures light left in the skin colour, and how far cloth and skin stretch, and skin comes through cloth, in five plain test poses. With `--clips <file>` it measures a game's movements too. For wider multi-pose QA (1,972 CC0 poses + woman/man body reference), see [Karada Pose](../../docs/RESOURCES.md#karada-pose-cc0-biomechanical-pose-solver-and-1972-poses).
- `python -m man.preview <built> <out.png>` is a quick look in Cycles. `--pose arms_up` shows a test pose. Judge him in Bevy, with `portrait`.
- The same recipe gives the same bytes on the same kind of machine.
- Ideas for faster AI loops (numbers before renders, persistent preview, parametric sweep contact sheets — keeping organic faces/hair/cloth here): [fast AI feedback loops](../../docs/references/fast-ai-feedback-loops.md).
