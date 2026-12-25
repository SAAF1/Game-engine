# REQ: Hit marks are hidden behind the planks

- **Status:** OPEN
- **From:** Sim lane, `m1/integration-scene`
- **Engine revision:** the commit that adds this file
- **Crate:** `eng-bevy`, maybe `tools/cooker`

## Problem
A hit mark is drawn 5 mm in front of the collision shape. On the cooked brig that shape lies behind the drawn planks, so no mark can be seen. Measured at the six hits of `m1.scenario.ron`: the contact points are at x = -3.65 to -3.79 m, and the drawn hull reaches x = -3.81 to -3.89 m nearby. That is within the cooker's own limit of 15 cm for walls.

## Reproduction
`cargo xtask shot scenarios/m1.scenario.ron --camera hits`. All six shots hit, between the gun ports on the pale stripe, and none leaves a mark.

One way: put the mark on the drawn mesh, by casting a ray against it from outside along the ball's path.

## Done when
- [ ] The marks show in the `hits` view
- [ ] Before/after images

## Result
