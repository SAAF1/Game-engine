# Surfaces

Scanned materials that vary, wear, gather dirt and get wet. The scans and their settings are in
[`assets/surfaces/`](../../../../assets/surfaces/README.md); the cooker copies the settings into each model.

- **Which materials:** any with `extras.surface`. All others stay as Bevy made them.
- **Second texture coordinates** steer it. `x` is a random number for each plank or block. `y` is 0.5 for plain
  places, below that for dirty corners, above it for edges that wear, and above 1 for thin ropes: 1 plus the
  radius in metres. Those are never drawn thinner than 1.4 pixels, or they would break into dots. Without them the surface still varies and wets.
- **Marks are placed in metres on the model**, so they don't slide, repeat or follow the scan's edges.
- **`Wetness`** is one number for the whole scene: 0 dry, 1 streaming. `cargo xtask shot … --wet 0.8`.

Not done: wetness for single places (spray at the bow), and moving water drops.

Glass & non-enterable window tricks (two-trip `T²`/`T` transmission, `IOR ≈ 1.02` wavy antique panes, interior mapping): [`docs/references/interior-mapping-and-glass.md`](../../../../docs/references/interior-mapping-and-glass.md).
