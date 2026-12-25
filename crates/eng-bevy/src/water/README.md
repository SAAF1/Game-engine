# Water
Draws the simulation's waves and keeps them out of ships. Everything comes from `SceneData`, `CurrentFrame` and `Origin`.

| File | Does |
|---|---|
| `sea.rs` | Wave phases in `f64`, relative to the render origin. Adds distant waves and ripples that only tilt the light |
| `ripples.rs` | The short waves of a wind's sea: three tiles of slopes, transformed on the CPU each frame |
| `grid.rs` | The meshes: one sea of 112,112 triangles spread over what the camera sees, and a patch of 7,680 around each floating ship in view |
| `hulls.rs` | Packs each `interior_mask` for the shader, and the distance to the hull for foam |
| `mirror.rs`, `mirror.wesl` | Draws ships upside down for the water to reflect, in the main camera's own schedule. Off unless `ENG_MIRROR=1` or `WaterMirror(true)` |
| `wake.rs` | Where each ship has been, for her bow wave, wake and foam |
| `water.wesl` | Moves the mesh, leaves out water inside hulls, then uses Bevy's own lighting, shadows and fog |
| `tests.rs` | Gates 5 and 9, far water and gaps, measured from rendered pixels. About a minute on a cloud machine |

- **Dry hulls:** every water pixel looks straight up, in the ship's own space, and counts the mask triangles that lead out minus those that lead in. Not zero means inside, also where parts of a mask overlap. The camera doesn't matter, so this also works from below deck.
- **Masks** must be closed, or they are refused with an error in the log and water shows inside that ship. All parts must face the same way, normally outwards. If they don't, a warning is logged, because water shows where they overlap. Keep a mask slightly inside the outer planking.
- **At most 8 ships are kept dry**, those in view first, then the nearest. More than 8 in view gives one warning.
- **How exact the surface is:** gate 5 (within 5 cm of the simulation) passes within 150 m of the camera and **fails beyond on open water**. Measured in 360 lines: up to 1.9 m, which is under 1 pixel through a normal lens and up to 3 pixels through a lens ten times narrower. In 1080 lines, count on up to three times as many pixels.
- **Beside a floating ship** it stays within 5 cm out to 3 km, up to 5 m from the hull. From there to the patch's edge it blends into the open sea, and is off by more than 5 cm when the ship is over 300 m away.
- **The sea has a fixed number of triangles.** The rings are fixed; the sectors follow the zoom. Neither may depend on the camera's height, nor the rings on its tilt: when they did, distant water twitched in a spyglass. Tests guard this.
- **At most 8 ships in view get a patch**, the nearest first. It reaches 10 m beyond the hull and 25 m behind it. At its edge it follows the sea's coarse triangles, so there is no gap.
- **The sea's few waves would line up in rows toward the horizon.** From 60 m on, the light therefore gradually comes from made-up waves instead. Only the shading changes, never the surface. Ripples, down to 4 cm, are made up too.
- **To measure water:** insert `WaterChecks { show_depth: true, .. }` and read pixels with `water_depth`.
- **Wakes** follow from a ship's recorded path, never from earlier pictures. They change light and foam only, not the surface.
- **A sea made by a wind** ([how](../../../eng-ocean/README.md#a-sea-made-by-a-wind)) needs no made-up waves. Its long waves are the simulation's, and `ripples.rs` adds the rest of the same spectrum. Every pixel adds up 112 long waves, against 67 waves of any kind for the sea of three, plus three texture reads. Not measured on a real GPU.
- **Through a ten times narrower lens a wind's sea is coarser**: 99% of pixels within 4.0 pixels, against 3.0 for the sea of three waves, with the same triangles.
- **Looking straight down from above 45 m**, a wind's sea switches to a mesh with twice the sectors and half the rings, with as many triangles. With the usual one it was 133 mm off from 100 m up; now 35 mm.
- **Whitecaps on a wind's sea** cover the share measured at sea for that wind (Monahan and O'Muircheartaigh 1980): 1.8% at 12 m/s. They break where long crests, short crests and a pattern of streaks along the wind add up. `ripples.rs` and `breaking` in the shader decide where and how much; `foam` decides how it looks.
- **Short waves have sharp crests,** because water bunches up there. The bunching is exact only for waves that all run one way.
- **Motion vectors** follow the real waves' surface, from the phases in the last picture. Ripples and foam are only shading
  that slides over it, so smoothing over several frames still softens them a little.
- Not here yet: people in reflections, spray, a bow wave with real height, and a view from under water.
