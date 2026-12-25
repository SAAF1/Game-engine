# Asset credits

Add a row **before** committing an asset. If the source or rights are unclear, don't commit it; ask `@saaf1`. This includes anything copied from `SAAF1/Abraham`.

| File | Source | Author / tool | License or rights | Changes |
|---|---|---|---|---|
| `cooked/public_man/*.glb`: head, eyes, teeth, face shapes | [ICT-FaceKit](https://github.com/USC-ICT/ICT-FaceKit) (light model), commit in `tools/characters/setup.sh` | USC Institute for Creative Technologies | MIT, [notice](./cooked/public_man/LICENSE-ICT-FaceKit.txt) | One random identity, joined to a body |
| `cooked/public_man/*.glb`: body, joint weights | [MPFB2](https://github.com/makehumancommunity/mpfb2) data files, commit in the same script | MakeHuman community | CC0 ([assets](https://github.com/makehumancommunity/mpfb2/blob/master/LICENSE.ASSETS.md)). The GPL program isn't used | Shape chosen by recipe, head replaced |
| `cooked/public_man/*.glb`: skin, eyes, hair, clothes, cloth | `tools/characters` | Made here by script | Ours | |

Tools whose output or help we use, but which aren't in the repo: Blender (GPL), [MediaPipe](https://github.com/google-ai-edge/mediapipe) and its face landmark model (Apache 2.0), meshoptimizer (MIT).
