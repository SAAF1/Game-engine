# REQ: Gate 5: water through a spyglass, and beside hulls in a long swell

- **Status:** OPEN
- **From:** Ocean lane, `m1/gate-5-far-water`
- **Engine revision:** `main` at 0ec8a89
- **Crate:** `eng-bevy`, `src/water/`

**The gate was loosened on 2026-12-27**, see its text. What follows was measured against the stricter one.

## Problem
[Gate 5](../../docs/specs/SPEC-M1-sea-legs-and-iron.md) allows 5 cm up to 150 m from the camera and within 5 m of every hull, and one pixel at 1080 lines elsewhere, also through a spyglass.

| Part | Result |
|---|---|
| Within 150 m of the camera | **Pass** in the milestone's sea (23 mm) and a long swell (34 mm). In a steep breeze 48 mm at the origin, but **fail** by 1 mm (51) 100 km out |
| Open water, normal lens | **Pass** in the milestone's sea (0.92 pixels) and the swell (0.74). **Fail**, narrowly, in the breeze (1.04) |
| Open water, spyglass | **Fail** in every sea: up to 12 pixels at 5 degrees, up to 22 at 2.5 |
| Within 5 m of a hull | **Pass** in the milestone's sea (41 mm; the reviewer measured 42) and the breeze (20 mm), out to 6 km. **Fail** in the swell: up to 196 mm |
| 100 km from the origin | Measured for all of the above. About the same as at the origin |
| A ninth hull in view | **Fail** by design: only the nearest eight get exact water |

### Open water
1920 × 1080, three seas, four directions for each row. The worst counts every water pixel. "Not edge-on" leaves out those where the surface is seen at less than 0.6 degrees; it hardly matters, so the failures are real and not a flaw of the measurement.

At the world's origin:

| Sea | Lens | Camera height | Worst within 150 m | Pixels beyond | 99% | 99.9% | Worst, pixels | Not edge-on |
|---|---|---|---|---|---|---|---|---|
| m1 | 50° | 3 m | 22 mm | 172701 | 0.55 | 0.69 | 0.820 | 0.820 |
| m1 | 50° | 18 m | 23 mm | 1221256 | 0.56 | 0.72 | 0.884 | 0.863 |
| m1 | 50° | 70 m | 22 mm | 4896177 | 0.57 | 0.72 | 0.917 | 0.917 |
| m1 | 5° | 3 m | 19 mm | 1087856 | 5.58 | 6.86 | **8.767** | 8.767 |
| m1 | 5° | 18 m | none in view | 6589440 | 6.04 | 7.65 | **9.183** | 9.161 |
| m1 | 5° | 70 m | none in view | 6466560 | 7.18 | 8.41 | **9.360** | 9.360 |
| m1 | 2.5° | 3 m | 18 mm | 2094887 | 11.15 | 13.72 | **16.089** | 16.089 |
| m1 | 2.5° | 18 m | none in view | 6551040 | 13.06 | 16.07 | **18.502** | 18.257 |
| m1 | 2.5° | 70 m | none in view | 6305280 | 15.14 | 17.36 | **18.809** | 18.809 |
| breeze | 50° | 3 m | 48 mm | 199342 | 0.60 | 0.77 | 0.967 | 0.967 |
| breeze | 50° | 18 m | 48 mm | 1228613 | 0.62 | 0.79 | **1.010** | 1.010 |
| breeze | 50° | 70 m | 47 mm | 4887096 | 0.61 | 0.77 | **1.009** | 1.009 |
| breeze | 5° | 3 m | 19 mm | 1830667 | 6.27 | 8.04 | **10.047** | 10.047 |
| breeze | 5° | 18 m | none in view | 6589440 | 6.78 | 8.53 | **10.492** | 10.492 |
| breeze | 5° | 70 m | none in view | 6466560 | 5.04 | 6.45 | **8.017** | 8.017 |
| breeze | 2.5° | 3 m | 18 mm | 3667440 | 12.40 | 15.59 | **20.045** | 20.025 |
| breeze | 2.5° | 18 m | none in view | 6551040 | 14.49 | 17.98 | **20.603** | 20.603 |
| breeze | 2.5° | 70 m | none in view | 6305280 | 5.04 | 6.52 | **8.588** | 8.588 |
| swell | 50° | 3 m | 27 mm | 120967 | 0.43 | 0.53 | 0.625 | 0.625 |
| swell | 50° | 18 m | 26 mm | 1232974 | 0.47 | 0.57 | 0.714 | 0.714 |
| swell | 50° | 70 m | 27 mm | 4871420 | 0.47 | 0.58 | 0.730 | 0.730 |
| swell | 5° | 3 m | 34 mm | 545547 | 4.87 | 5.56 | **6.367** | 6.367 |
| swell | 5° | 18 m | none in view | 6589440 | 5.08 | 5.96 | **12.204** | 12.204 |
| swell | 5° | 70 m | none in view | 6466560 | 5.33 | 6.68 | **7.601** | 7.601 |
| swell | 2.5° | 3 m | 22 mm | 1115546 | 9.40 | 10.91 | **11.552** | 11.552 |
| swell | 2.5° | 18 m | none in view | 6551040 | 10.77 | 12.43 | **15.203** | 15.166 |
| swell | 2.5° | 70 m | none in view | 6305280 | 11.67 | 13.84 | **15.182** | 15.182 |

100 km east and 100 km north of it:

| Sea | Lens | Camera height | Worst within 150 m | Pixels beyond | 99% | 99.9% | Worst, pixels | Not edge-on |
|---|---|---|---|---|---|---|---|---|
| m1 | 50° | 3 m | 21 mm | 175271 | 0.55 | 0.69 | 0.843 | 0.826 |
| m1 | 50° | 18 m | 22 mm | 1238294 | 0.56 | 0.71 | 0.894 | 0.894 |
| m1 | 50° | 70 m | 22 mm | 4890381 | 0.57 | 0.73 | 0.916 | 0.916 |
| m1 | 5° | 3 m | 19 mm | 1656429 | 5.31 | 6.67 | **8.329** | 8.329 |
| m1 | 5° | 18 m | none in view | 6589440 | 6.11 | 7.72 | **9.253** | 9.253 |
| m1 | 5° | 70 m | none in view | 6466560 | 7.15 | 8.40 | **9.304** | 9.304 |
| m1 | 2.5° | 3 m | 19 mm | 3246376 | 10.69 | 13.34 | **17.058** | 17.058 |
| m1 | 2.5° | 18 m | none in view | 6551040 | 13.09 | 16.15 | **18.337** | 18.337 |
| m1 | 2.5° | 70 m | none in view | 6305280 | 15.09 | 17.29 | **18.598** | 18.598 |
| breeze | 50° | 3 m | 47 mm | 198038 | 0.61 | 0.78 | 0.959 | 0.959 |
| breeze | 50° | 18 m | **51 mm** | 1226149 | 0.62 | 0.78 | **1.038** | 1.020 |
| breeze | 50° | 70 m | 49 mm | 4886322 | 0.61 | 0.77 | **1.040** | 1.040 |
| breeze | 5° | 3 m | 19 mm | 1777017 | 6.30 | 8.15 | **10.353** | 10.353 |
| breeze | 5° | 18 m | none in view | 6589440 | 6.78 | 8.43 | **10.735** | 10.735 |
| breeze | 5° | 70 m | none in view | 6466560 | 5.01 | 6.46 | **8.062** | 8.062 |
| breeze | 2.5° | 3 m | 20 mm | 3526149 | 12.74 | 16.54 | **20.980** | 20.914 |
| breeze | 2.5° | 18 m | none in view | 6551040 | 14.40 | 17.82 | **21.589** | 21.589 |
| breeze | 2.5° | 70 m | none in view | 6305280 | 5.03 | 6.53 | **8.562** | 8.562 |
| swell | 50° | 3 m | 26 mm | 118485 | 0.44 | 0.55 | 0.654 | 0.632 |
| swell | 50° | 18 m | 29 mm | 1217489 | 0.47 | 0.57 | 0.737 | 0.728 |
| swell | 50° | 70 m | 27 mm | 4859649 | 0.47 | 0.58 | 0.730 | 0.717 |
| swell | 5° | 3 m | 24 mm | 973496 | 4.60 | 5.42 | **6.342** | 6.342 |
| swell | 5° | 18 m | none in view | 6589440 | 5.11 | 6.04 | **7.513** | 7.500 |
| swell | 5° | 70 m | none in view | 6466560 | 5.35 | 6.67 | **7.603** | 7.603 |
| swell | 2.5° | 3 m | 22 mm | 1988638 | 9.22 | 10.55 | **12.407** | 12.407 |
| swell | 2.5° | 18 m | none in view | 6551040 | 10.74 | 12.57 | **15.062** | 15.062 |
| swell | 2.5° | 70 m | none in view | 6305280 | 11.68 | 13.88 | **15.242** | 15.242 |

### Beside a hull
Eight poses at each distance, 40 m up. At the origin:

| Sea | Hull away | Lens | Pixels | More than 5 cm off | Worst |
|---|---|---|---|---|---|
| m1 | 200 m | 50° | 40757 | 0 | 4 mm |
| m1 | 1000 m | 5° | 41908 | 0 | 14 mm |
| m1 | 2000 m | 5° | 5263 | 0 | 26 mm |
| m1 | 3000 m | 2.5° | 8224 | 0 | 36 mm |
| m1 | 6000 m | 2.5° | 1172 | 0 | 21 mm |
| breeze | 200 m | 50° | 40195 | 0 | 17 mm |
| breeze | 1000 m | 5° | 39110 | 0 | 18 mm |
| breeze | 2000 m | 5° | 5300 | 0 | 16 mm |
| breeze | 3000 m | 2.5° | 6377 | 0 | 16 mm |
| breeze | 6000 m | 2.5° | 1300 | 0 | 17 mm |
| swell | 200 m | 50° | 38633 | 0 | 7 mm |
| swell | 1000 m | 5° | 55195 | 134 | **113 mm** |
| swell | 2000 m | 5° | 1831 | 42 | **122 mm** |
| swell | 3000 m | 2.5° | 10601 | 359 | **196 mm** |
| swell | 6000 m | 2.5° | 2108 | 2 | **54 mm** |

100 km out both ways:

| Sea | Hull away | Lens | Pixels | More than 5 cm off | Worst |
|---|---|---|---|---|---|
| m1 | 200 m | 50° | 40028 | 0 | 3 mm |
| m1 | 1000 m | 5° | 41355 | 0 | 15 mm |
| m1 | 2000 m | 5° | 5705 | 0 | 35 mm |
| m1 | 3000 m | 2.5° | 6923 | 0 | 25 mm |
| m1 | 6000 m | 2.5° | 1517 | 0 | 41 mm |
| breeze | 200 m | 50° | 40557 | 0 | 20 mm |
| breeze | 1000 m | 5° | 36626 | 0 | 19 mm |
| breeze | 2000 m | 5° | 5389 | 0 | 14 mm |
| breeze | 3000 m | 2.5° | 7556 | 0 | 15 mm |
| breeze | 6000 m | 2.5° | 1304 | 0 | 12 mm |
| swell | 200 m | 50° | 38965 | 0 | 5 mm |
| swell | 1000 m | 5° | 50210 | 244 | **90 mm** |
| swell | 2000 m | 5° | 2520 | 21 | **83 mm** |
| swell | 3000 m | 2.5° | 11889 | 347 | **133 mm** |
| swell | 6000 m | 2.5° | 1997 | 69 | **156 mm** |

## Reproduction
```
cargo test -p eng-bevy --lib -- --ignored --nocapture every_lens
cargo test -p eng-bevy --lib -- --ignored --nocapture every_sea
```
Both fail until this is solved. Two tests that always run guard what passes today.

## Likely cures, not tried
- **Within 150 m in a breeze:** aim for less than the 35 mm that `NEAR_ERROR` in `grid.rs` allows for the drawn triangles.
- **Spyglass and breeze:** more rings where the lens looks when it zooms in. They must not move while the camera tilts or bobs, or distant water twitches again; a test guards that.
- **Beside a hull:** this swell carries water up to 2.5 m sideways, so water from the patch's blended edge probably ends up within 5 m of the hull. Making the patch wider by that much should be enough.
- **More than eight hulls:** a larger limit, or say in the gate that eight is the most.

## Done when
- [ ] Both ignored tests pass and always run
- [ ] `water_holds_still_while_the_camera_moves` still passes

## Result
[PR #65](https://github.com/SAAF1/Game-engine/pull/65). The tables above are from before it. Gate 5 is judged on the test sea, `m1.sea.ron`, and there it now **passes**. This stays open for the other two seas.

**The test sea,** worst of all water pixels at 1920 x 1080, over three camera heights and four directions, on the code of #65:

| Where | 50° | 5° | 2.5° | Within 150 m, any lens |
|---|---|---|---|---|
| Origin | 0.902 pixels | 0.205 | 0.207 | 22 mm |
| 100 km out | 0.902 pixels | 0.207 | 0.212 | 22 mm |

Within 5 m of a hull, 200 m to 6 km away, water is at most 20 mm off, at both places. The breeze gives the same at the origin.

Looking at the horizon from as low as the crests is the hardest view through a spyglass: 0.173 pixels at worst, in all three seas.

**The other seas**

| Sea | Where | 50° | 5° | 2.5° | Within 150 m, 50° |
|---|---|---|---|---|---|
| breeze | origin | 0.988 | to measure | to measure | 50 mm |
| breeze | 100 km out | **1.037** | to measure | to measure | 50 mm |
| swell | origin | 0.708 | to measure | to measure | 27 mm |
| swell | 100 km out | 0.707 | to measure | to measure | 27 mm |

The rows at 100 km were measured before the last changes to #65, which only touch the spyglass.

**Still to do**
- [ ] Breeze, normal lens, 100 km out: 1.037 pixels, and 1.011 from 70 m up. The mesh has no triangles to spare.
- [ ] Both seas through a spyglass. Before the last changes the swell was once 4.72 pixels off, because rays near the horizon ran out of steps. That is cured in the views tested since, but the whole table hasn't been measured again.
- [ ] Beside hulls in the swell, which was up to 196 mm off. All of its failures were through a spyglass, where water is now exact, so it should pass. Not measured.
- [ ] More than eight hulls: solved through a spyglass by design, not tested. A normal lens still has eight patches.
- [x] **A sea made by a wind** (`m2.sea.ron`). The mesh missed the gate beyond 150 m. Now the waves are worked out once per picture on a grid in view (`view_grid.rs`), and it passes. At the origin, 1920 x 1080, worst pixel over three camera heights and four directions:

  | Lens | Within 150 m | 99% | Worst | Worst before |
  |---|---|---|---|---|
  | 50° | 4 mm | 0.13 pixels | **0.44 pixels** | 1.9 |
  | 5° | 3 mm | 0.26 | **0.64** | 18.5 |
  | 2.5° | 3 mm | 0.45 | **0.80** | 33.6 |

  Its own test: `cargo test -p eng-bevy --features dev --lib -- --nocapture open_water_in_a_wind`. 100 km out it is the same: at most 0.43, 0.63 and 0.85 pixels. Beside hulls from 200 m to 6 km: at most 39 mm, at the origin and 100 km out. 

  Other winds, worst pixel at the origin. Loading a sea like the last two warns about it.

  | Wind and fetch | Within 150 m | 50° | 5° | 2.5° |
  |---|---|---|---|---|
  | 15 m/s, 10 km | 14 mm | 0.48 | 0.79 | 0.90 |
  | 20 m/s, 500 km | 5 mm | 0.31 (a reviewer's, before the last change) | 0.61 | 0.75 |
  | 20 m/s, 20 km | 6 mm | 0.47 | 0.89 | **1.32** |
  | 30 m/s, 1500 km | 10 mm | **1.17** (a reviewer's, before the last change) | **2.48** | **3.94** |

- [ ] Seas close to folding, where the sum of k * amplitude * steepness is above 0.8, keep the mesh through a spyglass and log a warning. A reviewer's copy of the shader on a CPU gave, at 0.81: 30 to 62 pixels off at 5 degrees, 66 to 97 at 2.5, and 2.4 to 5.9 through a normal lens. Our seas are at 0.07 to 0.22.
- [ ] A wind of 20 m/s close to a coast, and storms, miss the gate through a spyglass (last two rows above): the grid has no room for more points.
- [ ] Steep seas below that limit can miss it through a spyglass too: two rounds don't quite undo the sideways motion. For one 60 m wave at steepness 1: 1.3 pixels at a sum of 0.4, 4 at 0.5, 23 at 0.8. Eight rounds give 0.2 at 0.5.
- [ ] **The rough sea of the physics gates** (`m1_rough.sea.ron`, waves twice as high) through a normal lens: **1.92 pixels** at worst, 99% within 1.18, and 26 mm within 150 m. Through 5 and 2.5 degrees it passes with 0.21. A hand-written sea still uses the mesh through a normal lens; the grid of a wind's sea would cure that too.
- [ ] A wind's sea in a scene with a shore keeps the mesh, because the shore's own waves are drawn on it. There it misses the gate beyond 150 m as before, by up to 1.9 pixels through a normal lens and 34 through a spyglass. Beside a hull it is up to 0.29 m off from 200 m to 6 km away, where 0.05 is allowed.
- [ ] With the mirror on: reflections end 3 km away, where a ship is still large through a spyglass, and water far in front of a ship only looks 80 m along the reflected ray.
