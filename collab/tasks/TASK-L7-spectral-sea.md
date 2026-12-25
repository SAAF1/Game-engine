# L7: Spectral sea

- **Status:** IN REVIEW
- **Owner:** the L7 thread
- **Gates:** Milestone 2's 7 and 8
- **Owns:** `crates/eng-ocean/`, and in `crates/eng-bevy/src/water/`: `sea.rs`, `tests/wind.rs` and small edits elsewhere
- **Branch:** `m2/l7-spectral-sea`

## Goal
A real wind-sea spectrum instead of three waves, the same for physics and pictures.

## Done when
- [x] Spectrum, swell, checks, and a quick exact sum on the CPU: [eng-ocean](../../crates/eng-ocean/README.md#a-sea-made-by-a-wind)
- [x] Drawn against simulated height within 5 cm up to 150 m: `water/tests/wind.rs`. Worst 42 mm in 22 views of 360 lines, 48 mm at 1080 lines. Further away it misses gate 5, see [REQ-gate-5-water](../requests/REQ-gate-5-water.md)
- [x] Milestone 1's physics gates on the new sea: `crates/eng-sim/tests/wind_sea.rs`. Seeds were picked so that crates do reach the people; 72 runs over 12 seeds never failed for another reason
- [x] Every older gate and test still passes (`cargo xtask check --all`)
- [x] Before and after pictures on `m1/evidence` under `ocean/l7/`: noon, sunset and overcast, from water level and a deck

## To go on from here
- **Now:** PR #29, both halves of its review answered on `m2/l7-review-fixes`: water, mirror and physics tests pass there. It goes to #29 once #72 (foam and wakes) is in `main` and merged in here.
- **Second PR** (`m2/l7b-whitecaps`, finished, needs `m2/l7-review-fixes` merged in), from the coordinator's review: whitecap coverage by wind (Monahan and O'Muircheartaigh 1980), in patches and streaks; L7 writes where and how much, the Ocean lane how foam looks. And sharper waves of 0.5 to 5 m seen from water level: check how steepness is shared between lengths. The reviewer's order beside plate 3: short steep waves of 1 to 5 m with real shape near the ship, more whitecaps with lace and streaks, foam at the hull.
- **Then the grid in view** ([below](#through-a-spyglass-a-proposal-not-built)), before short waves with real shape. Waves under 10 m have a standard deviation of 8 cm. Once drawn as real shape, physics has to feel them, or gate 5 fails, and the mesh's corners are 1.1 to 1.5 m apart, too coarse to show them.
- **Then short waves of 2 to 10 m with real shape:** one repeating tile of heights, worked out once on the CPU and read by physics and pictures. Rerun the physics gates.
- **Later:** Low adds up all 112 waves in each pixel; it could skip those smaller than a pixel.
- A cloud machine first needs: `mold mesa-vulkan-drivers libvulkan1 libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 libudev-dev libasound2-dev libx11-dev pkg-config`
- Pictures: `cargo xtask shot scenarios/sea.scenario.ron --stand-ins --light sunset`. For "before", point its `sea` at `m1.sea.ron`.
- Reference photos, public domain, NOAA: [force 5](https://commons.wikimedia.org/wiki/File:Beaufort_scale_5.jpg), [force 6](https://commons.wikimedia.org/wiki/File:Beaufort_scale_6.jpg). `m2.sea.ron` is force 6.
- "Wind speed" means the same here and in `eng-env`: `wind_speed_10m`, 10 minute mean, 10 m up. Directions are where it blows to.

## Through a spyglass: a proposal, not built
PR #65 lets each pixel of a narrow lens follow its ray to the exact waves. That adds up every wave about 10 to 40 times per pixel, which is fine for three waves and not for 112. Until this is built, a wind's sea keeps the mesh and misses gate 5 beyond 150 m, by up to 1.9 pixels through a normal lens and 34 through a spyglass.

**Instead, work out the waves once per picture on a grid that covers only the view,** and let the rays read the grid. Tried on a CPU, with 112 waves like those of `m2.sea.ron`, height and slopes at each point and a bicubic Hermite blend between them:

| Points every | Worst error |
|---|---|
| 2 m | 1 mm |
| 4 m | 11 mm |
| 6 m | 51 mm |

- Points needed for a fifth of a pixel: about 0.3 million out to 10 km at 5 degrees, 0.2 million at 2.5. That is about 30 million wave sums per picture, against billions for tracing 112 waves in each pixel.
- Out to 40 km it is 2 to 4 million if no two points are more than 6 m apart. Far away they can be further apart, but that isn't worked out.
- The step length needs a limit on how sharply the sea bends. If all crests met it would be 0.31 per metre; 4.5 standard deviations are 0.14. The second is quicker, and the test for hidden crests has to confirm it.
- Not tried: waves also carry water sideways, which the grid has to hold too. No time on a real GPU.
