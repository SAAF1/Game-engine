# REQ: The sunset sea looks like wood grain through a spyglass

- **Status:** OPEN
- **From:** O3 review, Ocean lane
- **Engine revision:** `m1/O3-water-far`. Older than O3: O2 has it too
- **Crate:** `eng-bevy`, `src/water/`

## Problem
Looking toward a low sun through a narrow lens, the water shows hard, flat, evenly spaced stripes like wood grain. It should look like the same sea as through a normal lens, only closer.

Likely causes, not proven:
- `surface` in `water.wesl` switches from the real waves to made-up ones by distance (60 to 350 m) and ignores zoom. Through a spyglass, water at 500 m fills the picture and shows only made-up waves.
- Ripples along the view average out over a pixel, but the blur they should leave behind isn't visible.

## Reproduction
Add this camera and shot to `scenarios/fake.scenario.ron`, then run `cargo xtask shot scenarios/fake.scenario.ron --fake --light sunset`:

```ron
(name: "spyglass", follow: World, position: (600.0, 15.0, 780.0), look_at: (0.0, 4.0, 0.0), fov_deg: 5.0),
(at: 8.0, camera: "spyglass"),
```

[Picture today](https://github.com/SAAF1/Game-engine/blob/m1/evidence/ocean/req-spyglass-sunset-stripes.png)

## Done when
- [ ] The view above passes review at sunset, noon and overcast
- [ ] Before/after images
- [ ] The normal views in O2's pictures still pass, and gates 5 and 9 give the same numbers

## Result
