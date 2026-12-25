# L8b: Richer water

- **Status:** IN PROGRESS on branch `m2/l8b-richer-water`, on top of L8a
- **Owner:** Ocean lane
- **Owns:** `crates/eng-bevy/src/water/`

## Done when
- [x] 1. Hull and sea meet: wet, dark planks that follow the waves and dry upwards, foam that clings and runs off
- [ ] 2. Shallow water and shore, in the picture only
- [ ] 3. Spray at the bow and off breaking crests
- [ ] 4. Light through thin crests, stronger toward the sun
- [ ] 5. The V of the wake: only if gate 5 allows it

## Where it stands
- **Film** (`film.rs`, `film.wesl`): a transparent film over every floating thing, on top of whatever material it has. It darkens, shines and carries foam. 32 places along each side remember for 35 s how high the water stood, from the simulation's ocean and the recorded trail. The trail now holds a pose every 0.5 s.
- **Criss-cross ripples in calm water from above:** they come from the made-up ripples, not from the wake. With the wake's waves off they stay, with the ripples off they are gone. From 100 m up only a few of the 54 are long enough to see, and two of them cross. L7's sea replaces these ripples, so nothing is changed here.

## Next
The shore. Depth comes from the static objects' collision shapes, so no new scenario field.
