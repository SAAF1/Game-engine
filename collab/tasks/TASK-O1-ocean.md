# O1: Waves and buoyancy

- **Status:** IN REVIEW
- **Owner:** Ocean lane
- **Gates:** 4
- **Owns:** `crates/eng-ocean/`
- **Depends on:** Foundation

## Goal
`GerstnerOcean` and `buoyancy` from the [interfaces](../../docs/specs/M1-INTERFACES.md). Pure math, no physics engine.

## Build
- Wave sampling that solves for Gerstner's sideways displacement.
- Correct normals and water velocity.
- Multi-point buoyancy with drag relative to the moving water.
- A helper that makes evenly spaced `FloatColumn`s for a box-like hull, and one that calculates the expected waterline.

## Done when
- [x] Sampled height matches a densely displaced mesh within 1 cm
- [x] Normals match numerical slopes
- [x] A floating box settles at the calculated depth in a small built-in integrator
- [x] No NaNs for extreme waves, fully submerged or airborne hulls
- [x] Sampling speed is benchmarked for 60 columns

## Known facts
- An early 60-column version with simplified waves settled about 1 mm from the calculated height.
- Apply each column's force at the **centre of its submerged part**. In a test, the ballasted hull recovered from a 20° heel that way. With the force at the column's bottom, the same hull capsized.

## Progress and result
Built on branch `m1/O1-ocean`. Measured on a cloud machine:

| Check | Result |
|---|---|
| Height against a displaced mesh with 10 cm cells, up to 100 km out | 0.03 mm in `m1.sea.ron`, 0.24 mm in a sea at 95% of folding |
| Normals and velocity against numerical ones | Within 0.001 |
| Test hull in calm water, 60 s | Under 0.001 mm from `waterline` |
| Test hull released at a 20° heel | Returns to level |
| Test hull in `m1.sea.ron`, 10 min | Bounded, no NaNs, most heave 2.3 m |
| 60 samples / `buoyancy` with 60 columns | 16 to 22 µs / 39 to 46 µs, under 0.3% of a step (another build was running) |

**For S2 and P2:** the test hull's own roll takes about 7 s, close to the waves in `m1.sea.ron`, so it rolls a lot. The number of columns doesn't change this, but `drag_vertical` does:

| `drag_vertical` | p99 tilt | Most tilt in 10 min |
|---|---|---|
| 0.4 | 26.8° | 30.5° |
| 0.8 | 18.1° | 19.7° |
| 1.6 | 11.7° | 12.2° |

This is with the test's small integrator and no physics engine. The early test in SPEC-M1 saw 7.8° with simplified waves.
