# REQ: The ship pitches too much when waves meet her in step

- **Status:** OPEN
- **From:** Splash, while looking for the flood in a light wind (2026-12-28). The lead read the code; the estimates below are not measured
- **Engine revision:** `a6d47363`
- **Crate:** `eng-ocean` (`buoyancy.rs`), the ship's file (`tools/cooker/src/ship.mjs`)

## Problem
In `breeze` (10 m/s wind) she turns into the seas after about 110 s. At 160 to 170 s she pitches by up to 7° each way every 4 s and heaves half a meter. That is steeper than the waves themselves should make her: they are about as long as she is, and a hull lying over a whole wave follows only part of its slope.

## Likely cause
Up and down there is one drag, `drag_vertical: 0.8` per second. By estimate that is about a fifth of the damping that stops a swing at once. A real hull loses more, about a third, because it makes waves of its own when it heaves and pitches. It also drags water along, which slows the swing. We have neither.

Raising the one number is **not** the cure: the same drag holds back rolling, and a real ship rolls with very little damping. The up and down speed of a whole cross-section should be held back more than the difference between its two sides.

## Done when
- A test shows heave, pitch and roll of the brig dying out in calm water, each at its own rate, with a source for the rates
- `breeze` for 180 s: pitch stays below the slope of the waves
- She can still capsize ([the rule](./REQ-capsize-holds-and-falling-decks.md)), and rolls in the storm as before
- Old files load and act as before without the new value
