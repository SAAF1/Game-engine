# L8b: Richer water

- **Status:** IN PROGRESS on branch `m2/l8b-richer-water`, on top of L8a
- **Owner:** Ocean lane
- **Owns:** `crates/eng-bevy/src/water/`

## Done when
- [x] 1. Hull and sea meet: wet, dark planks that follow the waves and dry upwards, foam that clings and runs off
- [x] 2. Shallow water and shore, in the picture only
- [ ] 3. Spray at the bow and off breaking crests
- [ ] 4. Light through thin crests, stronger toward the sun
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

## Next
1. `check --all`, `shaders` and `external`, then review. Compare with real photos.
2. Hull forces: see `m2/hull-in-waves`.

## Overcast sea beside plate 9 (on `m2/together-l8b`)
- Done: the water finds the first wave face each line of sight meets, for the two larger ripple tiles, and the water's own color is less blue. Color is near the plate. Contrast is not: spread 10 against the plate's 24 (7 before).
- Open question, asked of the coordinator: ripples 1.8 to 2.2 times steeper than measured look closer to the plate (spread 16) but fail `as_steep_as_measured_at_sea_and_quick`. Not committed. A 12 m/s wind instead of 8 keeps the check and also helps, with more foam.
