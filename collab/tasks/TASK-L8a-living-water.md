# L8a: Living water

- **Status:** IN REVIEW on branch `m2/l8a-living-water`. The PR is open and contains L3 (#26)
- **Owner:** Ocean lane
- **Owns:** `crates/eng-bevy/src/water/`
- **Depends on:** L3 (#26)

## Goal
Water that reacts to a ship: real foam at the hull, a bow wave and wake that depend on speed, and a complete reflection.

## Rules
- The simulated waves don't change, and the drawn height stays within gate 5 near hulls. Only normals, foam and small detail.
- Everything follows from what the simulation gives at that moment, so a picture is repeatable. Nothing builds up from frame to frame.

## Done when
- [x] a. Foam at the hull is broken, thick at the bow, thin amidships, left behind and fading
- [x] b. Bow wave and wake depend on speed. A still ship has none
- [x] c. Textures in the mirror. People with a skeleton aren't cheap: they need Bevy's bone data in our pass
- [ ] Pictures at noon, low sun and overcast beside reference photos. The pictures are there; the photos aren't, because Wikimedia refused our requests (429)
- [x] What can't be done without touching the height is written down

## Where it stands
- **Trails:** `play.rs` notes where each object is every 1.5 s of simulated time and keeps 24 points, 36 s. A test finds the same trail however a run is cut into pictures.
- **Wake** (`wake.rs`, `wake` in `water.wesl`): for each water pixel, the nearest point on the ship's path says how long ago she passed, how fast, and how far to the side. From that follow the foam at the bow, the pale bubbly band with lace on its edges, and the V of short waves 19.5 degrees off her course. Nothing below 1 m/s, everything from 3.5 m/s.
- **At rest:** waves leave ragged patches along the hull instead of an even line.
- **Mirror:** base color textures and their cut-out holes, with a test.
- **For pictures:** the made-up simulation now lets a ship keep the speed she starts with (`eng-sim`, `fake.rs`).

Gates 5 and 9 pass unchanged: only the shading differs.

## Can't be done without touching the height
- A bow wave that stands up against the hull, and the hollow amidships. Seen from low down the water at the bow stays as flat as the sea around it.
- V waves with a real outline against the sky or the hull.
- Spray. It needs particles, not the water surface.

## Known gaps
- Only the nearest 8 ships whose wakes are in view get one.
- The V is hard to see at 6 to 7 m/s.
- For all of these, simple cures are enough: Milestone 4's one layer of disturbed water is to replace wakes.
- A wake is at most 34 s long, because the recorded trail ends at 36 s.
- A path is made of straight pieces 1.5 s long. In a tight turn the V may show corners. Not tried.
- Not tried with the real simulation, which has no driving force yet.
- Cost: up to 24 steps per ship in each water pixel near a trail. Not measured on a real GPU.

## Next
Review, then reference photos and a turning ship.
