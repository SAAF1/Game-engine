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

## Next
1. **Spray is written but doesn't show yet** (`spray.rs`, the end of `water.wesl`). It builds, with warnings, and its last pictures have no spray in them. Find out why: is the pipeline there, are the bursts empty, are the cards placed outside the picture?
2. Light through crests (`shine_through`) is in and shows as a faint green at low sun. Compare with it switched off.
3. The V: only light, unless gate 5 allows height.
4. `check --all`, `shaders` and `external`. None has been run since the shore; only this crate's own tests passed then.
