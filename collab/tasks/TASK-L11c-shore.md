# L11c: The shore for view C

- **Status:** IN REVIEW, #38, on branch `m2/l11c-shore`, stacked on #30
- **Next:** answer the review; pictures together with Ocean's shallow water (L8b)
- **Owner:** Assets lane
- **Owns:** `tools/cooker/`, `assets/surfaces/`, `crates/eng-bevy/src/surface/`
- **Depends on:** #30

## Agreed
- **Sim:** we make the ground above and under water, to the outline of the scene; the scene swaps its two `model` lines and adds one for `beach`.
- **Ocean:** reads the depth from the shore's collision shapes, and darkens the wet ground itself. So no wet band is baked in.

## Done
- Stone boathouse with a slate roof on a sagged ridge, plank doors standing open, window, slip, winch.
- Pebble beach: real stones near the camera of view C on scanned pebbles that don't visibly repeat. Weed line, driftwood, boulders, grass, posts, barrels, rowing boat, net.
- 278,000 triangles nearby, three levels. Ship and shore together use 136 MB of textures.

## Open, worst first
- At noon the pebbles look scattered on plaster. The ground between them needs its own small stones and more variation in color.
- The grass hills are a smooth green without texture. They need bushes and bare earth too.
- The boulders are all alike.
- The boathouse has no inside, only darkness and a solid floor.
- Speed is unmeasured: there is no real graphics card here.
