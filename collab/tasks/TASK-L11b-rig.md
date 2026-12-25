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

## Decision needed
- In the decision scene the wind comes from 65 degrees off the bow, closer than a square-rigged ship can sail. She is built for a wind over the starboard quarter: waves and wind towards about 210 degrees instead of 125.

## Open
- Proportions follow Steel (1794) as quoted on a model builders' forum. The book itself couldn't be opened from here.
- The bow's plan can't get rounder without changing the hull, and so her collisions.
- Yards, sails and topmasts have no collisions.
- Speed is unmeasured: there is no real graphics card here.
