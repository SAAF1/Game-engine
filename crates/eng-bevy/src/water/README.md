# Water
Draws the simulation's waves and keeps them out of ships. Everything comes from `SceneData`, `CurrentFrame` and `Origin`.

| File | Does |
|---|---|
| `sea.rs` | Wave phases in `f64`, relative to the render origin. Adds distant waves and ripples that only tilt the light |
| `ripples.rs` | The short waves of a wind's sea: three tiles of slopes, transformed on the CPU each frame |
| `view_grid.rs`, `view_grid.wesl` | A wind's sea, worked out once per picture on the GPU for the pixels to read |
| `kept.rs` | Which parts of that sea are kept from picture to picture, on the processor. It has no GPU code of its own |
| `grid.rs` | The meshes: one sea of 112,112 triangles spread over what the camera sees, and a patch of 7,680 around each floating ship in view |
| `hulls.rs` | Packs each `interior_mask` for the shader, and the distance to the hull for foam |
| `mirror.rs`, `mirror.wesl` | Draws ships upside down for the water to reflect, in the main camera's own schedule. Off unless `--mirror` or `WaterMirror(true)` |
| `wake.rs` | Where each ship has been, for her bow wave, wake and foam |
| `spray.rs` | Thin sheets of spray and drops that a wind of more than about 12 m/s tears off breaking crests, drops off a bow, and the sheet of foam at a moving bow. Drawn after everything see-through |
| `splash.rs`, `drops.wesl`, `splash.wesl` | What falls into the sea: the drops it throws up, and the ring of foam and waves it leaves |
| `blows.rs` | Where waves strike a hull, how hard, and when: ten places along each side and the stern. `splash.rs` throws up the water |
| `aboard.rs`, `aboard.wesl` | How wet every place on a ship is after spray came on board, for any material to ask |
| `held.rs` | The water that each hull carries: its own body of water (`eng_ocean::basin`), stepped with the ship |
| `floors.rs` | Finds in a hull's mesh how high its floors stand, and where water comes in, runs out or runs below |
| `spouts.rs` | What runs out of the holes in her sides |
| `pools.rs` | `Poured`: anything can pour water on a hull |
| `aboard_film.wesl` | Wet planks, for materials that don't ask that themselves |
| `aboard_surface.rs`, `aboard_surface.wesl` | Water that stands or runs on deck, as a surface with a height. It draws every `Held` of `eng_ocean::basin` found in `Loose` |
| `beads/` | Draws pieces of loose water that the processor moves as one skin. [README](beads/README.md) |
| `lace/` | The pattern of foam, and the script that made it from a picture |
| `film.rs`, `film.wesl` | Wet planks, and what each bow throws up |
| `wet.rs`, `wet.wesl` | Wet ground above the water, as far as each of the last waves came. At low quality it is evenly damp |
| `swash.wesl` | How far a wave runs up a beach, for both the water and the wet ground |
| `shore.rs` | How deep the water is near land and when waves arrive there |
| `breaker.rs`, `breaker.wesl` | Waves that curl over at a beach near the camera |
| `water.wesl` | Moves the mesh, leaves out water inside hulls, then uses Bevy's own lighting, shadows and fog |
| `tests.rs` | Gates 5 and 9, far water and gaps, measured from rendered pixels. About a minute on a cloud machine |

- **Out of sight:** the sea isn't drawn while the camera is in a ship's interior and none of her planks leave a way out in the picture (`walls/outlook.rs`). Its waves go on for whatever else reads them. `--unseen-sea drawn` turns that off.
- **Dry hulls:** every water pixel looks straight up, in the ship's own space, and counts the mask triangles that lead out minus those that lead in. Not zero means inside, also where parts of a mask overlap. The camera doesn't matter, so this also works from below deck.
- **Masks** must be closed, or they are refused with an error in the log and water shows inside that ship. All parts must face the same way, normally outwards. If they don't, a warning is logged, because water shows where they overlap. Keep a mask slightly inside the outer planking.
- **At most 8 ships are kept dry**, those in view first, then the nearest. More than 8 in view gives one warning.
- **How exact the surface is:** measured for [gate 5](../../../../docs/specs/SPEC-M1-sea-legs-and-iron.md), which allows 5 cm near the camera and beside everything that floats, and more elsewhere. The numbers, and what still fails, are in [`REQ-gate-5-water`](../../../../collab/requests/REQ-gate-5-water.md).
- **Beside a floating ship** it stays within 5 cm out to 6 km, up to 5 m from the hull, except in a long swell that carries the water far sideways: there it was up to 20 cm off. From there to the patch's edge it blends into the open sea, and is off by more than 5 cm when the ship is over 300 m away.
- **The sea has a fixed number of triangles.** The rings are fixed; the sectors follow the zoom. Neither may depend on the camera's height, nor the rings on its tilt: when they did, distant water twitched in a spyglass. Tests guard this.
- **At most 8 ships in view get a patch**, the nearest first. It reaches 10 m beyond the hull and 25 m behind it. At its edge it follows the sea's coarse triangles, so there is no gap.
- **The sea's few waves would line up in rows toward the horizon.** From 60 m on, the light therefore gradually comes from made-up waves instead. Only the shading changes, never the surface. Ripples, down to 4 cm, are made up too.
- **To measure water:** insert `WaterChecks { show_depth: true, .. }` and read pixels with `water_depth`.
- **A sea made by a wind** ([how](../../../eng-ocean/README.md#a-sea-made-by-a-wind)) needs no made-up waves. Its long waves are the simulation's, and `ripples.rs` adds the rest of the same spectrum.
- **A wind's sea is worked out once per picture, not per pixel** (`view_grid.rs`). A compute step adds up the 112 long waves at up to 1.4 million points on spokes around the eye, inside the view only. Each pixel looks along one spoke, so it finds the first water it meets by halving a list, and reads the exact shape between the points. That passes gate 5 through every lens: at most 4 mm nearby and 0.80 pixels further out. A normal lens needs about 0.5 million points, so half as many wave sums as one for every pixel. A spyglass needs 1.2 million. Not measured on a real GPU.
- **Its waves are added up only now and then** (`kept.rs`). Tiles of 9 × 9 nodes stay at their place in the world, 2 to 90 metres between nodes, and hold two moments each. The points on the spokes are curves through those nodes and a mix of the two moments, about 25 times less work. Below 8.6° the moments are up to twice as close together, because water looks so large. If the 24,576 tiles don't suffice, every wave is added up at every point, which takes several times as long; no view tested needs more than 20,000. Pixels near a shore read their slopes from the same points.
- **Motion vectors** follow the real waves' surface, from the phases in the last picture. Ripples and foam are only shading
  that slides over it, so smoothing over several frames still softens them a little.
- **Wakes** follow from a ship's recorded path, never from earlier pictures. They change light and foam only, not the surface. A square of water looks only at the
  pieces of the path that matter there; `SeaWork::whole_wakes` makes it look at all of them, to compare.
- **On the open sea's mesh each pixel gets its color once** (`once.rs`): the mesh is drawn in the depth prepass only, and one triangle over the whole
  picture colors what it left. Many of the mesh's triangles are about a pixel large, and pixels at their edges would be worked out several times.
  `SeaWork::color_on_mesh` turns that off.
- **At a shore only shallow water is drawn over the ground.** Where less than 1% of the ground's light comes through the still water, it is solid: the
  depth prepass draws it too, with the shore's waves, and a second triangle over the whole picture colors it, with a shader that knows no curls and no
  ground. The prepass tells that one from the open sea's by the alpha of the normal. The rest, and water where a wave curls over just now, is left out of
  the prepass, and a second pass draws only those triangles, in color. Which pixels belong to which part follows from one number at the mesh's corners
  (`shows`) that both passes work out alike, so none is left out or drawn by both. `SeaPiece::DeepShore` turns that off, to compare, and
  `SeaPiece::CalmNear` only near the camera. The squares where waves curl over blend into the mesh's own triangles at their edge. They end 9 m beside a
  hull: nearer, the mesh follows the simulation's waves, which carry water sideways, and bare ground would show between the two. `SeaWork::coarse_shore` (`--coarse-shore`) brings
  back the coarse mesh with a patch around each ship.
- **Through a spyglass on a sea of a few waves** (any lens below 45°) the mesh only finds the pixels. Each pixel then follows its own ray to the exact waves, so far water is right to 0.2 pixels, holds still, and ships need no patches. The step length comes from how sharply the surface can bend along that ray (`sharpest_bend`). Far away there is a least step, which can hide at most 0.6 pixels of a crest. A ray that runs out of its 4000 steps gets flat water. This is a separate version of the shader (`TRACED`), so a normal lens doesn't pay for it. The first ten pictures use it, so that it is ready before anyone zooms in. Tests and `cargo xtask shot` wait those out, or they would show exact water through every lens.
- **Seas close to folding** keep the mesh through a spyglass, and a warning says so (`STEEPEST_TRACED`). There, and for steep seas just below that limit, the 0.2 pixels don't hold, see [`REQ-gate-5-water`](../../../../collab/requests/REQ-gate-5-water.md).
- **What a spyglass costs:** on average 10 to 40 steps for each pixel, depending on the sea, worked out on a CPU. Each adds up the real waves twice. A few rays just below the horizon take thousands. Fine for a handful of waves, **far too dear for a sea of a hundred**. A wind's sea therefore keeps its mesh (`corners.rs`), with up to 3.6 million corners below 20° instead of 280,000. `SeaWork::rays` brings the rays back.
- **Triangles seen edge-on** can be thinner than a pixel, and GPUs then put that pixel metres outside the triangle. `back_into_cell` corrects it.
- **Whitecaps on a wind's sea** cover the share measured at sea for that wind (Monahan and O'Muircheartaigh 1980): 1.8% at 12 m/s. They break where long crests, short crests and a pattern of streaks along the wind add up. `ripples.rs` and `breaking` in the shader decide where and how much; `foam` decides how it looks.
- **Short waves have sharp crests,** because water bunches up there. The bunching is exact only for waves that all run one way.
- **Foam** is decided in two steps: first how much of the water it covers here, then which spots. `lace.png` holds for each spot from how much foam on it is white, so the share stays right at any distance.
- **Foam of the open sea has three ages.** Thick and white where a crest breaks now, torn lace where it broke a moment ago, and in strong wind (from 7 m/s, all from 16) thin grey streaks along the wind. Nothing is kept between pictures: what a crest left behind follows from how high the wave stands here and how steeply it rises. White foam still covers the measured share, the grey streaks come on top. A crest's foam is a heap of lumps: white on top, gray-blue in the hollows, where less sky gets in. `SeaPiece::Ages` turns this off.
- **The sheet at a bow is only foam.** It stands up to 1 m high at 4 m/s and 2.3 m at 8, but the water under it isn't raised, and nothing floats on it. Only things with an `interior_mask` have one.
- **Splashes** come from the simulation (`Frame::splashes`): what met the water, where, how fast, how wide and with how much energy. The size of a splash is that at which lifting so much water costs that energy: 0.9 m for a crate dropped from 6 m, 2.7 m for a cannonball. Drops, foam and rings follow from that and the time since, with nothing kept between pictures. Only light and foam change, never the surface. At most 32 throw drops, waves that hit a hull (`blows.rs`) among them, and 24 leave foam at once, those that look largest first. `Low` throws 40% of the drops, leaves 8 patches of foam and draws no water on deck. `NoSplashes(true)` leaves everything out, the search for waves that hit a hull too. A window works that search out for 3 moments a picture at most (`Moments`), so a cut to another ship doesn't stop it. While nothing has fallen in, nothing is drawn.
- **What thrown water reaches gets wet** (`aboard.rs`). Each of the nearest 8 ships has a map of 16 by 64 squares, seen from above. It follows from the hits and splashes of the last half minute, so the same moment always has the same wet places. The deck is dry again after 34 s, and rooms below it stay dry. A material that wants to know binds `Wetted::buffer` as `#[storage(110, read_only)]` and calls `wetness_at(world)` from `aboard.wesl`, which gives 0 to 1.
- **Anything can pour water on a ship** (`Poured`): put a list of `Pour`s under a name of your own, each with the ship it lands on, place and size in her own space, depth, speed and time. It joins the water that she already carries. Keep everything of the last `Poured::LASTS` seconds in the list, or a jump in time would look different.
- **Anything can throw water up** (`Tossed`): put a list of `Toss`es under a name of your own, each with a line on the water, which way and how fast it is thrown, how the water moves, how much there is, and when. It flies, tears and drifts in the scene's wind like what a hull throws. Keep everything of the last `Tossed::LASTS` seconds in the list. It leaves no foam: whoever throws knows best what the water there looks like.
- **Much water runs** (`held.rs`): the nearest 4 hulls within 300 m each carry one body of water, on squares of 0.2 m, stepped 60 times a second as the ship really moved. What came in less what went out is what is there. It comes in only where the sea stands above an edge (the rail, the sill of an open port) or where a wave that burst against the side throws it over, and leaves over the same edges, through the holes in the side, down hatches (`Below` says how much through each), or into the planks (0.3 mm/s). The same moment is always the same, however you got there. A dry hull costs nothing, `Low` doesn't draw it, and nothing in the simulation feels it yet.
- **Near a shore the picture leaves the simulation:** where the water is less than 4.5 m deep, or up to 9 m under high waves, waves that run up the beach are drawn instead. Beside the 8 ships that have a patch the simulation's surface stays, so the 5 cm above hold there. A ninth floating thing in shallow water can seem to hover or sink by up to a wave's height.
- **Waves curl over within 26 m of the camera,** in the picture only. A sheet of heights can't hang over, so there the water is also moved towards the beach, on a finer mesh. Within 9 m of a hull they don't. Things that float take no part in it. Set `Quality::Low` to leave it out.
- **Every fixed thing counts as ground, by its highest point.** So under a jetty no water is drawn yet.
- Not here yet: people in reflections, a bow wave that lifts the water, and a view from under water.

## What each piece of a water pixel costs

`SeaWork::without` leaves pieces of the water's light out, see `SeaPiece`. `--mac-test l` measures them one at a time, `--mac-test m` takes away
one after another until the sea is a single color. `scenarios/breeze_from_above.scenario.ron` fills the picture with water.
