# REQ: Shadow maps draw a simpler level of a model

- **Status:** OPEN
- **From:** Sim lane, `m2/together` at `99601eb`
- **Engine revision:** the same
- **Crate:** `eng-bevy` (Render), `tools/cooker` (Assets)

## Problem
View A of the decision scene has 1.10 million triangles at sunset and 1.24 million at noon. The budget is 650,000. Most of it is shadows: every shadow map draws the ship at the detail level that the camera sees.

| Part of view A | Triangles |
|---|---|
| Ship, finest level (263,162, and 15,972 in parts shared by all levels) | 279,134 |
| Sea and the patch around the ship | 119,792 |
| Shore, boathouse and man, all stand-ins | about 1,300 |
| **Seen by the camera** | **400,186** |
| Shadow maps, all four together | 698,252 at sunset, 835,642 at noon |
| Mirror, coarsest level, not counted by the budget | 37,602 |

The ship's middle level has 103,274 triangles with the shared parts, and the coarsest 36,258. The real shore adds more to all of this.

With the shore, the man and the bow wave (`m2/together` on 2026-12-25, golden light) it is 1.61 million: 779,038 seen, 829,764 in shadows, and 75,366 in the mirror. The beach isn't loaded for this view any more.

## Reproduction
`cargo xtask shot scenarios/m2_detailed.scenario.ron --camera a_ship --light noon` on `m2/together`, after `npm run detailed-ship` in `tools/cooker`. The numbers are in `shots.json`.

## Ideas
- Shadow maps draw one level coarser than the camera, and the far maps the coarsest.
- Small rigging stays out of the far maps. All lines are in the nodes `rope_LODN` and `rope_tarred_LODN`, and nothing else is: about 34,000 triangles at the finest level. At noon, watch the sails: thin shadows on them are easy to see.
- The budget also counts the mirror.

## Done when
- [ ] View A is within the budget in all three lights
- [ ] Before/after images show no visible difference in the shadows

## Result
