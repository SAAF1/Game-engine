# O2: Water visuals and dry hull

- **Status:** OPEN
- **Owner:** Ocean lane, same thread as O1
- **Gates:** 5, 9
- **Owns:** `crates/eng-bevy/src/water/`
- **Depends on:** O1, R1

## Goal
An ocean that looks good, matches the simulated one, and never appears inside a ship.

## Build
- A camera-centred water mesh, displaced in the shader from the same `SeaState`.
- Color by depth and angle, sky reflection, sun glints, small ripples, foam near crests and around the hull.
- An interior mask, so water isn't drawn inside a hull. It must work from the deck, from below deck and from outside.
- An ID-mask render for gate 9.
- Shaders embedded in the crate.

## Done when
- [ ] Gate 5: rendered and simulated heights agree within 5 cm, measured from rendered positions
- [ ] Gate 9: 0 water pixels inside the hull from three cameras while the ship moves
- [ ] Pictures at noon, sunset and overcast pass review: no visible tiling, seams or popping

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
