# Surfaces

Scanned materials that vary, wear, gather dirt and get wet. The scans and their settings are in
[`assets/surfaces/`](../../../../assets/surfaces/README.md); the cooker copies the settings into each model.

- **Which materials:** any with `extras.surface`. All others stay as Bevy made them.
- **Second texture coordinates** steer it. `x` is a random number for each plank or block. `y` is 0.5 for plain
  places, below that for dirty corners, above it for edges that wear, and above 1 for thin ropes: 1 plus the
  radius in metres. Those are never drawn thinner than 1.4 pixels, or they would break into dots.
  Where small pictures are joined, these are small pixels, and what that adds fades out through an alpha below 1 ([`thin.wesl`](./thin.wesl),
  mixed by `cinema/join.wesl`). Without these coordinates the surface still varies and wets.
- **Vertex colors with an alpha of 0** say how a [piece of a model](../../../../tools/cooker/README.md#craft-and-age) was made: red is the
  shade of its load, green its age, which scales wear, dirt and growth, and blue how uneven it is. Uneven faces have dents and bulges
  as wide as a hand, in the light only, and edges that have crumbled here and there. That costs up to four looks into the
  stored noise for each dot within about 20 m, two on wood.
- **Coats** ([what lies on a surface](../../../../assets/coats/README.md)) come with the material in `extras.coats`, at most four. They lie on the scan and
  its wear, and dirt and wet come on top of them. Joints and free edges are told apart by the second texture coordinate. Each costs one
  look for its patches and no picture. A material without coats skips them.
- **Marks are placed in metres on the model**, so they don't slide, repeat or follow the scan's edges.
- **The uneven marks** (wear, dirt, puddles) read their randomness from small stored blocks, made at start and repeated
  every 128 cells ([`noise.rs`](./noise.rs)). One read gives lumps of four sizes, and a blurred copy far away. `SurfaceNoise::OneBySize`
  reads a block for each size and `WorkedOut` works them out in every pixel instead.
- **`Wetness`** is one number for the whole scene: 0 dry, 1 streaming. `cargo xtask shot … --wet 0.8`. Rain wets by itself.
  Water darkens what soaks it up, by the scan's `soak`, and covers it with a film that shines, except on cloth, rope and earth.
  Level floors get puddles. Rooms, which the cooker marks as dirty corners all over, stay dry.
  Things get wet within 15 s and dry within four minutes (`wet.rs`). Sails soak and dry from the head down, in patches: `sails.rs` marks how far
  down each corner is in the red of the vertex color, so a surfaced model that is translucent can't have vertex colors of its own.
  What a wet floor mirrors besides the sky is drawn by [`cinema/gleam.rs`](../cinema/gleam.rs).
- **`MakeWet`** says "this place is wet": what it is on, where, how large and how wet. Write one wherever water lands, as often as you
  like: places near each other become one. The place moves with what it is on and dries within four minutes. At most 32 are remembered,
  and then the driest goes. Costs each pixel a distance for every place there is, and nothing without any.
- **`Soaked`** says how wet an object is in every cell of a box around it. Whoever keeps count of water writes it; today that is the
  loose water ([`damp.rs`](../water/beads/damp.rs)). It reaches corners, rooms and upright faces, and the shine goes before the dark does.
  One object at a time. One look a pixel, and none while nothing is wet.

Not done: places that dry faster in the sun or wind.
