# REQ: Gate 5: water through a spyglass, and beside hulls in a long swell

- **Status:** OPEN
- **From:** Ocean lane, `m1/gate-5-far-water`
- **Engine revision:** `main` at 0ec8a89
- **Crate:** `eng-bevy`, `src/water/`

## Problem
[Gate 5](../../docs/specs/SPEC-M1-sea-legs-and-iron.md) allows 5 cm up to 150 m from the camera and within 5 m of every hull, and one pixel at 1080 lines elsewhere, also through a spyglass.

| Part | Result |
|---|---|
| Within 150 m of the camera | **Pass**: worst 48 mm |
| Open water, normal lens | **Pass** in the milestone's sea (0.92 pixels) and a long swell (0.73). **Fail**, narrowly, in a steep breeze (1.010) |
| Open water, spyglass | **Fail** in every sea: up to 12 pixels at 5 degrees, up to 21 at 2.5 |
| Within 5 m of a hull | **Pass** in the milestone's sea (36 mm) and the breeze (18 mm), out to 6 km. **Fail** in the long swell: up to 196 mm |
| A ninth hull in view | **Fail** by design: only the nearest eight get exact water |

### Open water
1920 × 1080, three seas, four directions for each row. The worst counts every water pixel. "Not edge-on" leaves out those where the surface is seen at less than 0.6 degrees; it hardly matters, so the failures are real and not a flaw of the measurement.

| Sea | Lens | Camera height | Worst within 150 m | 99% | 99.9% | Worst, pixels | Not edge-on |
|---|---|---|---|---|---|---|---|
| m1 | 50° | 3 m | 22 mm | 0.55 | 0.69 | 0.820 | 0.820 |
| m1 | 50° | 18 m | 23 mm | 0.56 | 0.72 | 0.884 | 0.863 |
| m1 | 50° | 70 m | 22 mm | 0.57 | 0.72 | 0.917 | 0.917 |
| breeze | 50° | 3 m | 48 mm | 0.60 | 0.77 | 0.967 | 0.967 |
| breeze | 50° | 18 m | 48 mm | 0.62 | 0.79 | **1.010** | 1.010 |
| breeze | 50° | 70 m | 47 mm | 0.61 | 0.77 | **1.009** | 1.009 |
| swell | 50° | 3 m | 27 mm | 0.43 | 0.53 | 0.625 | 0.625 |
| swell | 50° | 18 m | 26 mm | 0.47 | 0.57 | 0.714 | 0.714 |
| swell | 50° | 70 m | 27 mm | 0.47 | 0.58 | 0.730 | 0.730 |
| m1 | 5° | 3 m | 19 mm | 5.58 | 6.86 | **8.767** | 8.767 |
| m1 | 5° | 18 m | none in view | 6.04 | 7.65 | **9.183** | 9.161 |
| m1 | 5° | 70 m | none in view | 7.18 | 8.41 | **9.360** | 9.360 |
| breeze | 5° | 3 m | 19 mm | 6.27 | 8.04 | **10.047** | 10.047 |
| breeze | 5° | 18 m | none in view | 6.78 | 8.53 | **10.492** | 10.492 |
| breeze | 5° | 70 m | none in view | 5.04 | 6.45 | **8.017** | 8.017 |
| swell | 5° | 3 m | 34 mm | 4.87 | 5.56 | **6.367** | 6.367 |
| swell | 5° | 18 m | none in view | 5.08 | 5.96 | **12.204** | 12.204 |
| swell | 5° | 70 m | none in view | 5.33 | 6.68 | **7.601** | 7.601 |
| m1 | 2.5° | 3 m | 18 mm | 11.15 | 13.72 | **16.089** | 16.089 |
| m1 | 2.5° | 18 m | none in view | 13.06 | 16.07 | **18.502** | 18.257 |
| m1 | 2.5° | 70 m | none in view | 15.14 | 17.36 | **18.809** | 18.809 |
| breeze | 2.5° | 3 m | 18 mm | 12.40 | 15.59 | **20.045** | 20.025 |
| breeze | 2.5° | 18 m | none in view | 14.49 | 17.98 | **20.603** | 20.603 |
| breeze | 2.5° | 70 m | none in view | 5.04 | 6.52 | **8.588** | 8.588 |
| swell | 2.5° | 3 m | 22 mm | 9.40 | 10.91 | **11.552** | 11.552 |
| swell | 2.5° | 18 m | none in view | 10.77 | 12.43 | **15.203** | 15.166 |
| swell | 2.5° | 70 m | none in view | 11.67 | 13.84 | **15.182** | 15.182 |

### Beside a hull
Eight poses at each distance, 40 m up.

| Sea | Hull away | Lens | Pixels | More than 5 cm off | Worst |
|---|---|---|---|---|---|
| m1 | 200 m | 50° | 40757 | 0 | 4 mm |
| m1 | 1000 m | 5° | 41908 | 0 | 14 mm |
| m1 | 3000 m | 2.5° | 8224 | 0 | 36 mm |
| m1 | 6000 m | 2.5° | 1172 | 0 | 21 mm |
| breeze | 200 m | 50° | 40195 | 0 | 17 mm |
| breeze | 1000 m | 5° | 39110 | 0 | 18 mm |
| breeze | 3000 m | 2.5° | 6377 | 0 | 16 mm |
| breeze | 6000 m | 2.5° | 1300 | 0 | 17 mm |
| swell | 200 m | 50° | 38633 | 0 | 7 mm |
| swell | 1000 m | 5° | 55195 | 134 | **113 mm** |
| swell | 3000 m | 2.5° | 10601 | 359 | **196 mm** |
| swell | 6000 m | 2.5° | 2108 | 2 | **54 mm** |

## Reproduction
```
cargo test -p eng-bevy --lib -- --ignored --nocapture every_lens
cargo test -p eng-bevy --lib -- --ignored --nocapture every_sea
```
Both fail until this is solved. Two tests that always run guard what passes today.

## Likely cures, not tried
- **Spyglass and breeze:** more rings where the lens looks when it zooms in. They must not move while the camera tilts or bobs, or distant water twitches again; a test guards that.
- **Beside a hull:** this swell carries water up to 2.5 m sideways, so water from the patch's blended edge probably ends up within 5 m of the hull. Making the patch wider by that much should be enough.
- **More than eight hulls:** a larger limit, or say in the gate that eight is the most.

## Done when
- [ ] Both ignored tests pass and always run
- [ ] `water_holds_still_while_the_camera_moves` still passes

## Result
Open.
