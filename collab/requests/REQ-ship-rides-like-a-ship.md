# REQ: The ship doesn't ride the water like a ship

- **Status:** points 1 to 3 done on `night/hull`: [what was built](../../crates/eng-ocean/README.md#the-water-around-a-hull), [measured before and after, with sources](../../sandboxes/naval/README.md#how-movements-die-out-in-calm-water). Points 4 and 5 are for Splash and Swell
- **From:** `@saaf1`, 2026-12-28: "I'm also suspicious that the ship isn't sitting in the water like a normal ship would and is suffering as a result". Splash had just found her pitching far too much in a light wind
- **Engine revision:** `d6c8efda`
- **Crates:** `eng-ocean` (`buoyancy.rs`, `HullFloat`), `eng-sim`, and the ship's file (`tools/cooker/make-ship.mjs`, `src/ship.mjs`)

## What is right
345 t, 2.9 m deep, and she floats at the line she was drawn for. 136 columns each push up with the water they displace, and waves push along the slope of their pressure. Center of mass 0.9 m below the metacentre.

## What is wrong, measured
`cargo run --release -p eng-sim --example rides -- scenarios/<scene>.scenario.ron 180`:

| Scene | Slides aside, angle between where she points and where she goes | Pitch | Swing |
|---|---|---|---|
| `seas_calm`, after 60 s | mean 28 to 46°, up to 75° | ±2° | 3.1 s |
| `breeze`, after 100 s | mean 14 to 21°, up to 34° | up to 7.9° at 160 s | 3.6 s |
| `seas_storm`, after 60 s | mean 30 to 50°, up to 90° | up to 14° | 4 to 8 s |

1. **She slides like a puck.** `drag_horizontal` is the same ahead and sideways, 0.15 per second. A real hull and keel grip the water: a brig under sail slips aside by some 5 to 10° (from memory, find a source).
2. **She bobs like a cork.** Nothing makes her carry water along when she heaves and pitches, which roughly doubles what has to be moved, and too little holds the swing back: 0.8 per second is about a sixth of the damping that stops it at once, a real hull has about a third (estimates). The same number also holds back rolling, where a real hull has very little, so raising it is not the cure.
3. **Drag grows with speed, not with its square**, so she is held back too much when slow and too little when fast.
4. **Water aboard weighs nothing.** Splash does this (A3 in [WATER-ABOARD](../../docs/specs/WATER-ABOARD.md)).
5. **The sea she sits in doesn't give way.** Apart from bow wave and wake the water beside her is as if she weren't there. Swell does this ([ONE-WATER](../../docs/specs/ONE-WATER.md)).

## Rules
- Forces come from the shape: slices of the hull with their width, depth and side, not from a number tuned for a scene. Any hull can use it, up to a first-rate and down to a boat.
- [Capsizing stays possible](./REQ-capsize-holds-and-falling-decks.md). No limit on roll or pitch, and no hidden help.
- Files without the new values act as before, to the last bit. Physics gates stay as they are.
- Scenes whose push and helm were tuned to the old drag are tuned again, in a commit of its own.

## Done when
- Heave, pitch and roll die out in calm water each at a rate with a source, and so do speed ahead and sideways
- The table again, with slip and pitch in the range of a real brig, sources beside it
- `breeze` and `seas_storm` filmed from beside before and after
- Cost for one step and hull, before and after
