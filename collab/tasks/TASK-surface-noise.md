# TASK: Cheaper surface noise, a trial

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/surface-noise`
- **Reviewer:** the Render lane
- **Milestone / gate:** 2, gate 3 (M1 speed)
- **Crates touched:** none. Only the new folder `tools/surface-noise/`
- **Depends on:** nothing. Several open branches edit `surface.wesl`, so **don't touch it**

## Goal
`rough_noise` in `crates/eng-bevy/src/surface/surface.wesl` makes 32 random numbers a call, and a pixel calls it five or six times. Find the cheapest version that looks the same, as a small program of its own.

## Known facts
- **One look-up in a 64³ picture of finished noise can't replace it.** The four layers span a factor of 9.7 in size. With two texels for the finest lump, only about 3 of the largest fit, so `broad` would repeat every 3.7 m along a ship.
- So compare at least: one smooth layer in the 3D picture, looked up four times at the four sizes; and skipping layers that `smoothstep(0.3, 0.8, width)` has already faded out.

## Done when
- [ ] A Rust program with `wgpu` 30.0.2 and nothing of ours draws a 20 m plank wall with the old and new noise, at 0.3 m, 2 m and 20 m, on the cloud machine's software renderer
- [ ] Mean and spread of each layer are within 2% of the old one, and nothing repeats visibly at 20 m
- [ ] Time per frame at 1280 × 800 for each version, five runs each. **At least twice as fast,** or the report says that it isn't worth it
- [ ] The new functions are plain WGSL in one `.wesl` file, with the old names and arguments. If they need a picture, its texture and sampler are declared at the top, and the README says how the picture is made and how much memory it takes

One of ours puts it in after the ship and shore branches have merged, with before and after pictures.
