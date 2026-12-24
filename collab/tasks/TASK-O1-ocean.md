# O1: Waves and buoyancy

- **Status:** OPEN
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
- [ ] Sampled height matches a densely displaced mesh within 1 cm
- [ ] Normals match numerical slopes
- [ ] A floating box settles at the calculated depth in a small built-in integrator
- [ ] No NaNs for extreme waves, fully submerged or airborne hulls
- [ ] Sampling speed is benchmarked for 60 columns

## Known facts
- An early 60-column version with simplified waves settled about 1 mm from the calculated height.
- Apply each column's force at the **centre of its submerged part**. In a test, the ballasted hull recovered from a 20° heel that way. With the force at the column's bottom, the same hull capsized.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
