# L8a: Living water

- **Status:** IN PROGRESS
- **Owner:** Ocean lane
- **Owns:** `crates/eng-bevy/src/water/`
- **Depends on:** L3 (`m2/l3-mirror-trial`)

## Goal
Water that reacts to a ship: real foam at the hull, a bow wave and wake that depend on speed, and a complete reflection.

## Rules
- The simulated waves don't change, and the drawn height stays within gate 5 near hulls. Only normals, foam and small detail.
- Everything follows from what the simulation gives at that moment, so a picture is repeatable. Nothing builds up from frame to frame.

## Done when
- [ ] a. Foam at the hull is broken, thick at the bow, thin amidships, left behind and fading
- [ ] b. Bow wave and wake depend on speed. A still ship has none
- [ ] c. Textures in the mirror, and people if cheap
- [ ] Pictures at noon, low sun and overcast beside linked reference photos
- [ ] What can't be done without touching the height is written down

## Where it stands
Branch `m2/l8a-living-water`, on top of L3. Done: a (`water.wesl`: `wake`, `foam`), b (`wake.rs`, trails recorded in `play.rs`), textures in the mirror. A made-up ship keeps the speed it starts with (`eng-sim`, `fake.rs`), so wakes can be drawn without the real simulation.

Next: gates and full check, pictures in three lights beside reference photos, then the PR.
