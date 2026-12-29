# Water
Draws the simulation's waves and keeps them out of ships. Everything comes from `SceneData`, `CurrentFrame` and `Origin`.

| File | Does |
|---|---|
| `sea.rs` | Wave phases in `f64`, relative to the render origin. Adds distant waves and ripples that only tilt the light |
| `grid.rs` | The meshes: one sea of 112,112 triangles spread over what the camera sees, and a patch of 7,680 around each floating ship in view |
| `hulls.rs` | Packs each `interior_mask` for the shader, and the distance to the hull for foam |
| `mirror.rs`, `mirror.wesl` | Draws ships upside down for the water to reflect, in the main camera's own schedule. Off unless `--mirror` or `WaterMirror(true)` |
| `wake.rs` | Where each ship has been, for her bow wave, wake and foam |
| `spray.rs` | Drops, and the sheet of foam at a moving bow. Drawn after everything see-through |
| `film.rs`, `film.wesl` | Wet planks and wet ground, and what each bow throws up |
| `shore.rs` | How deep the water is near land and when waves arrive there |
| `water.wesl` | Moves the mesh, leaves out water inside hulls, then uses Bevy's own lighting, shadows and fog |
| `tests.rs` | Gates 5 and 9, far water and gaps, measured from rendered pixels. About a minute on a cloud machine |

- **Dry hulls:** every water pixel looks straight up, in the ship's own space, and counts the mask triangles that lead out minus those that lead in. Not zero means inside, also where parts of a mask overlap. The camera doesn't matter, so this also works from below deck.
- **Masks** must be closed, or they are refused with an error in the log and water shows inside that ship. All parts must face the same way, normally outwards. If they don't, a warning is logged, because water shows where they overlap. Keep a mask slightly inside the outer planking.
- **At most 8 ships are kept dry**, those in view first, then the nearest. More than 8 in view gives one warning.
- **How exact the surface is:** measured for [gate 5](../../../../docs/specs/SPEC-M1-sea-legs-and-iron.md), which allows 5 cm near the camera and beside hulls and one pixel elsewhere. The numbers, and what still fails, are in [`REQ-gate-5-water`](../../../../collab/requests/REQ-gate-5-water.md).
- **Beside a floating ship** it stays within 5 cm out to 6 km, up to 5 m from the hull, except in a long swell that carries the water far sideways: there it was up to 20 cm off. From there to the patch's edge it blends into the open sea, and is off by more than 5 cm when the ship is over 300 m away.
- **The sea has a fixed number of triangles.** The rings are fixed; the sectors follow the zoom. Neither may depend on the camera's height, nor the rings on its tilt: when they did, distant water twitched in a spyglass. Tests guard this.
- **At most 8 ships in view get a patch**, the nearest first. It reaches 10 m beyond the hull and 25 m behind it. At its edge it follows the sea's coarse triangles, so there is no gap.
- **The sea's few waves would line up in rows toward the horizon.** From 60 m on, the light therefore gradually comes from made-up waves instead. Only the shading changes, never the surface. Ripples, down to 4 cm, are made up too.
- **To measure water:** insert `WaterChecks { show_depth: true, .. }` and read pixels with `water_depth`.
- **Motion vectors** follow the real waves' surface, from the phases in the last picture. Ripples and foam are only shading
  that slides over it, so smoothing over several frames still softens them a little.
- **Wakes** follow from a ship's recorded path, never from earlier pictures. They change light and foam only, not the surface.
- **Through a spyglass** (any lens below 45°) the mesh only finds the pixels. Each pixel then follows its own ray to the exact waves, so far water is right to 0.2 pixels, holds still, and ships need no patches. The step length comes from how sharply the surface can bend along that ray (`sharpest_bend`). Far away there is a least step, which can hide at most 0.6 pixels of a crest. A ray that runs out of its 4000 steps draws nothing. This is a separate version of the shader (`TRACED`), so a normal lens doesn't pay for it. The first ten pictures use it, so that it is ready before anyone zooms in. Tests and `cargo xtask shot` wait those out, or they would show exact water through every lens.
- **What a spyglass costs:** on average 10 to 40 steps for each pixel, depending on the sea, worked out on a CPU. Each adds up the real waves twice. A few rays just below the horizon take thousands. Fine for a handful of waves, **far too dear for a sea of a hundred**.
- **Triangles seen edge-on** can be thinner than a pixel, and GPUs then put that pixel metres outside the triangle. `back_into_cell` corrects it.
- **The sheet at a bow is only foam.** It stands up to 1 m high at 4 m/s and 2.3 m at 8, but the water under it isn't raised, and nothing floats on it. Only things with an `interior_mask` have one.
- **Near a shore the picture leaves the simulation:** where the water is less than 4.5 m deep, waves that run up the beach are drawn instead. Beside the 8 ships that have a patch the simulation's surface stays, so the 5 cm above hold there. A ninth floating thing in shallow water can seem to hover or sink by up to a wave's height.
- **Every fixed thing counts as ground, by its highest point.** So under a jetty no water is drawn yet.
- Not here yet: people in reflections, a bow wave that lifts the water, and a view from under water.
- **External reference:** curated WGSL water techniques (shaded foam lace, silhouette-safe refraction, anisotropic ripple filtering, hull meniscus/runoff, scrolling wake window) extracted from `three-waterworks` live in [`TASK-L8-resource-three-waterworks.md`](../../../../collab/tasks/TASK-L8-resource-three-waterworks.md).

