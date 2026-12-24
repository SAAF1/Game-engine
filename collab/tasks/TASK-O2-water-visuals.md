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
- Wave phases shifted on the CPU in `f64`, per wave, relative to the floating origin: `(phase + k * dot(D, origin_xz) - ω * t).rem_euclid(TAU)`. The shader then only sees small numbers.
- An interior mask from the manifest's closed `interior_mask`, so water isn't drawn inside a hull:
  - It must work with the **camera inside the volume**, where front faces are behind the camera. Use back faces or entry and exit depth, not a simple front-face stencil.
  - It hides only water that is inside the volume. Ocean seen past or through the ship, such as through a gun port, still draws.
  - Keep it slightly inside the outer planking, so it never cuts a visible gap in the ocean along the hull.
- An ID-mask render for gate 9.
- Shaders embedded in the crate.

## Done when
- [ ] Gate 5: rendered and simulated heights agree within 5 cm, measured from rendered positions, at the origin, 100 km away, and across a floating-origin shift
- [ ] Gate 9: 0 water pixels inside the hull from three cameras (outside, on deck, below deck) while the ship moves
- [ ] From outside, no missing ocean pixels around the hull
- [ ] Pictures at noon, sunset and overcast pass review: no visible tiling, seams or popping

## Known facts
- Without the phase shift, waves would be drawn in the wrong place once the origin moves, because Bevy only knows positions relative to it. Rounding alone is a smaller problem: about 1 mm of wave height at 100 km in a quick calculation.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
