# Character workshop
Builds a man from a text recipe: head, body, skin, hair, clothes, joints and three detail levels, as standard glTF. Why it exists: [ADR-008](../../docs/decisions/ADR-008-character-workshop.md).

```sh
tools/characters/setup.sh                                  # once: Blender as a Python module, public data
tools/characters/build tools/characters/recipes/public_man.toml   # writes out/characters/public_man
cargo run -p portrait -- out/characters/public_man/public_man_lod0.glb --light noon --views full,face
```

**This repo is public.** A recipe is private unless it says `private = false`. Private recipes, their photos and everything built from them are refused inside this checkout.

## How a man is made
| Step | File | What happens |
|---|---|---|
| Head | `fit.py`, `refine.py` | ICT-FaceKit's 100 identity shapes are fitted to several photos of one man, then bent further: skin marks are followed from photo to photo to find depth. Without photos, a seed gives the face |
| Eyes | `eyes.py` | Balls set behind the lids. The iris comes from four colours |
| Body | `body.py` | MakeHuman's shape, bent onto the game's skeleton and joined to the head |
| Skin | `skin.py` | The studio's light is fitted on the head and divided out. Hair is taken off and the gaps filled with his own skin |
| Hair | `hair.py` | Strands grown on the head, carried by narrow cards. Beard, brows and lashes the same way. Nothing is painted on |
| Clothes | `tailor.py`, `drape.py`, `sew.py` | Cut flat in straight pieces, put round the man, draped by a small cloth solver, then hemmed, rolled, collared and knotted |
| Cloth | `fabric.py` | Colour, checks, wear, dirt and seams, laid along the threads |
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
contour = [[130, 430, 230, 580]] # boxes where his outline is bare skin

[skin]
order = [0, 1, 2]                # best view first
```

## Face shapes
Each part of a man carries only the shapes that move it, to save memory. Set a shape by name on every part that has it, as `sandboxes/portrait` does.

## Checks
- `python -m man.check <built>` measures light left in the skin colour. With `--clips <file>` it also measures stretching, and skin coming through cloth, in every movement.
- `python -m man.preview <built> <out.png>` is a quick look in Cycles. Judge him in Bevy, with `portrait`.
- The same recipe gives the same bytes on the same kind of machine.
