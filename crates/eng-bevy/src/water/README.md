# Water
Draws the simulation's waves and keeps them out of ships. Everything comes from `SceneData`, `CurrentFrame` and `Origin`.

| File | Does |
|---|---|
| `sea.rs` | Wave phases in `f64`, relative to the render origin. Adds ripples that only tilt the light |
| `grid.rs` | One mesh of rings around the camera, 118,016 triangles, no levels or seams |
| `hulls.rs` | Packs each `interior_mask` for the shader, and the distance to the hull for foam |
| `water.wesl` | Moves the mesh, leaves out water inside hulls, then uses Bevy's own lighting, shadows and fog |
| `tests.rs` | Gates 5 and 9, measured from rendered pixels. About 45 s on a cloud machine |

- **Dry hulls:** every water pixel counts the mask triangles straight above it, in the ship's own space. An odd number means inside. The camera doesn't matter, so this also works from below deck.
- A mask must be closed, or it is refused with an error in the log. Keep it slightly inside the outer planking. The nearest 8 ships are used.
- **To measure water:** insert `WaterChecks { show_depth: true, .. }` and read pixels with `water_depth`.
- Only the waves in the sea file move the surface. Beyond about 200 m the shortest ones start to fade from the mesh into the shading, where the difference is smaller than a pixel.
- Not here yet: reflections of ships, wakes, and a view from under water.
