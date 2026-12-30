# L8b: Richer water

- **Status:** IN PROGRESS on branch `m2/l8b-richer-water`, on top of L8a
- **Owner:** Ocean lane
- **Owns:** `crates/eng-bevy/src/water/`

## Done when
- [x] 1. Hull and sea meet: wet, dark planks that follow the waves and dry upwards, foam that clings and runs off
- [x] 2. Shallow water and shore, in the picture only
- [x] 3. Spray at the bow and off breaking crests
- [x] 4. Light through thin crests, stronger toward the sun
- [ ] 5. The V of the wake: only if gate 5 allows it

## Where it stands
- **Film** (`film.rs`, `film.wesl`): a transparent film over every floating thing, on top of whatever material it has. It darkens, shines and carries foam. 32 places along each side remember for 35 s how high the water stood, from the simulation's ocean and the recorded trail. The trail now holds a pose every 0.5 s.
- **Criss-cross ripples in calm water from above:** they come from the made-up ripples, not from the wake. With the wake's waves off they stay, with the ripples off they are gone. From 100 m up only a few of the 54 are long enough to see, and two of them cross. L7's sea replaces these ripples, so nothing is changed here.

## Where picture and physics part
Only where the ground is less than 4.5 m under the sea's middle level. From 4.5 to 1.5 m the picture slowly leaves the simulated waves, and in shallower water it has its own. Around a floating thing that has a patch (8 at most) it stays with the simulation at any depth. The simulation itself knows no shore: something without a patch that floats in the shallows can seem to hover or sink by up to a wave's height.

## The shore (`shore.rs`)
- The ground comes from the collision shapes of all static things, as a grid of 1 m cells. No scenario field is needed.
- For each cell the time a wave needs to the beach is worked out once. Crests follow lines of equal time, so they slow down, crowd and turn on their own. They grow, break at about 3/4 of the depth, run up and draw back.
- Shallow water is see-through, so the real ground shows. Only scenes with a shore pay for that.
- Wet stones: the same film as on hulls.
- Missing: the ground under water isn't bent by ripples, and has no dancing light.

## Spray and light
- **Correction:** the commit "Spray and light through crests, unfinished" didn't compile, although its message and this file said it did. The pictures taken then came from the program before it. Fixed since.
- **Spray** (`spray.rs`): 2,592 soft cards, placed by the shader from the simulated time. A bow throws some whenever it digs in, from her real sides, and breaking crests lose some around the camera. Faint on open water.
- **Bow wave:** foam climbs the planks with the square of her speed, because the water's own height has to stay.
- **Light through crests:** green, toward the sun.

## Everything together (`m2/together-l8b`)
- The ship looked parked there because `m2/together` had only L8a: flat foam can't be seen from 47 m away and 2 m up. With L8b she visibly moves.
- **The soft near sea comes mostly from smoothing over frames.** Without it, neighbouring pixels differ 1.6 times as much from top to bottom. Finer texture sampling changed nothing. Likely cause, not tested: the motion data follow the water, but ripples run across it, so several positions of a ripple are averaged.

## Bow wave, second round
The first one read as white paint on the planks. Now:
- **The white is in the water:** a sheet of foam beside the hull, and a raised curl on both sides of the stem, up to 0.85 of the height a fall needs to reach her speed (0.7 m at 4 m/s). The curl is a mesh of foam that stands on the water. The water itself, which gate 5 measures, doesn't change.
- **On the planks** only a ragged seam, thin threads and wetness are left.
- **The film no longer copies the whole ship:** only triangles from 4 m below to 3.5 m above the waterline that don't face her interior.
- **Smoothing over frames:** water ends up with alpha 2, for L2's branch `m2/water-taa`.

## Next, in this order
1. **The bow and the sea against the plate** (`sim/together/r2-a-golden-beside-target.jpg` on `m1/evidence`): the plate's bow wave curls back along her side, ours is still a puff at the stem. The plate's sea is full of short, crisp waves that mirror the bright sky, ours is smooth and dark.
   - First look at what the wind sea already has: waves shorter than 10 m (about 8 cm in standard deviation) only tilt the light and never stand up.
   - `m2/together-l8b` has all of `m2/water-taa` (finer ripples, motion of the waves). This branch has only the alpha part; the rest needs the wind sea (#29) first.
2. **The shore:** done as far as seen on the real scene at 11.5 and 13 s (breakers, run-up, colour by depth, no hard border). The wet pebbles' grey haze was turned down afterwards; not looked at yet.
3. **Hull forces** (`m2/hull-in-waves`). Straight-up columns lacked the sideways push of the waves and their fading with depth (Froude-Krylov). Worst roll of the brig over 4 minutes: 24.5 degrees before, 5.5 with both. Lift damping alone: 20.7. Open:
   - The test seas now roll the hull 6 to 8 degrees instead of 12, so gate scenes for crates measure nothing. Sim makes those seas rougher; no limit moves.
   - One recoil test fails, she drifts 10.4 m aside (limit 10), and wanders up to 26 degrees without a helm. For each: is the model wrong or the test, with a number from a textbook or a real ship?
   - Water work for 60 columns and 112 waves went up to 0.38 ms a step.
4. `check --all`, `shaders` and `external` for this branch. Only this crate's tests have run (62 pass).

## Left from the review of L8a
- Done here: no `pow` of a negative number at the edges of a wake. The V fades along the line of sight, and `reach()` no longer cuts off beyond 100 times the eye's height.
- Open: a few single blue pixels in the reflection of two ships.

## Left after the PR, worst first
1. The bow's foam is one flat pure white, also in shade: give it its own normals and shade, color 0.7 to 0.8.
2. The sheet's top still has straight cut edges. The tall spike is gone.
3. A hard line between foam and water, where the plate has lace and drops (mask: `G16/foam_lace.jpg` on `gemini/photos`).
4. Overcast spray looks like grey smoke, apart from the foam.
5. Whitecaps are flat patches (L7).
6. The teal band at the waterline is too green.
7. The first 2 m at the stem have hardly any foam.
8. Water vanishes under a jetty: `shore.rs` takes the highest fixed triangle as the ground.
9. From the review of #117, later: fog without alpha on see-through water in overcast; the 10 m grid of crest spray doesn't fit the 1,024 m after which noise repeats; the spray mesh of about 56,000 triangles is always drawn, also with no ship near.

## External references
- [`TASK-L8-resource-three-waterworks.md`](./TASK-L8-resource-three-waterworks.md) — extracted WGSL techniques from `voyager-so/three-waterworks` (Apache-2.0) targeting faults #1, #3, #7, shallow refraction/caustics, and anisotropic short-wave filtering (with M1 Pro budget caveats), plus a zero-cost `mix(det, lambda_min, 0.5)` Jacobian/minor-eigenvalue whitecap mask note for fault #5 (L7).

