# L11b in part: rig, sails and silhouette

- **Status:** IN REVIEW, on branch `m2/l11b-rig`, stacked on #25
- **Next:** answer the review; the shore and boathouse are the rest of L11b
- **Owner:** Assets lane
- **Owns:** `tools/cooker/`, `assets/surfaces/`, `crates/eng-bevy/src/surface/`
- **Depends on:** #25

## Done
- A two-masted brig rig: masts with tops, yards, bowsprit and jib-boom, shrouds with ratlines, stays, running rigging.
- Eight sails, settled once in a steady wind by a small cloth solver in the cooker. Cloth seams, reef bands and points, bolt ropes. Light passes through them.
- Wales, cutwater, head rails, anchors, an overhanging stern with windows, rudder, open rails, wheel, companion, hatch coaming and grating.
- Collisions, floating and dry inside are unchanged; the test that compares them with the plain ship still passes.

- Wear looks the same at every level, chips follow the grain, and it is dark below the hatch and the grating.
- Textures leave main memory after they are uploaded. How much that saves isn't measured.

- Sails shade each other, also for the light that comes through them. A test checks that no rope and no other sail goes through a sail.

## Decided
- The coordinator agreed to turn the decision scene's wind and waves towards about 210 degrees, over her starboard quarter. The old wind was closer than a square-rigged ship can sail.

## Open
- The hatch ladder has no side pieces, and paint chips look like light smears instead of bare wood.
- **Next in line:** plank rows that repeat evenly on the hull, and an empty deck near the helm.
- Proportions follow Steel (1794) as quoted on a model builders' forum. The book itself couldn't be opened from here.
- The bow's plan can't get rounder without changing the hull, and so her collisions.
- Yards, sails and topmasts have no collisions.
- Beyond about 60 m, thin lines still break into dashes at 720p, although they get thicker with distance. That needs frame smoothing (L2).
- Speed is unmeasured: there is no real graphics card here.
