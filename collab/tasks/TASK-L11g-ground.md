# L11g: The shore's ground as one height map

- **Status:** WORKING, on branch `m2/l11g-ground`, on top of #115
- **Next:** run all checks, a test for mistakes in a recipe's `ground`, then the PR. After that, triangles on the deck and at the boathouse
- **Owner:** Assets lane
- **Owns:** `tools/cooker/`
- **Depends on:** #115

## Done
- `shore` has one height map with a point every half metre instead of 3,800 blocks. 99.9% of the places are within 10 cm of the drawn ground; the worst is 40 cm, at a sharp edge high in the gully. Before it was 2.3 m.
- The rocks on the hills are a model of their own, `rocks`, as the ground's author asked.
- Eight people stood on the hill and in the gully after a second.

## For Sim
Every scene with `shore` needs one more object, `rocks`, with the same pose. `tools/cooker/shore.scenario.ron` shows it.
