# L11g: The shore's ground as one height map

- **Status:** DONE, #123
- **Next:** on `m2/l11h-faults`: the sails' streaks, then the two geometry audits of 2026-12-26 (chain plates over gun ports, slipway and boat in the air), then triangles on the deck and at the boathouse
- **Owner:** Assets lane
- **Owns:** `tools/cooker/`
- **Depends on:** nothing open

## Done
- `shore` has one height map with a point every half metre instead of 3,800 blocks. 99.9% of the places are within 10 cm of the drawn ground; the worst is 72 cm straight up and down, on a steep face high in the gully. In very narrow gullies someone can hang about 30 cm above the bottom; they can walk out. Before it was 2.3 m.
- The rocks on the hills are a model of their own, `rocks`, as the ground's author asked.
- Eight people stood on the hill and in the gully after a second.

## For Sim
Every scene with `shore` needs one more object, `rocks`, with the same pose. `tools/cooker/shore.scenario.ron` shows it.
