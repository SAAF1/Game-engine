# O2: Water visuals and dry hull

- **Status:** IN REVIEW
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
- [ ] Gate 5 (passes within 150 m of the camera, fails beyond; the owner decides on the limit): rendered and simulated heights agree within 5 cm, measured from rendered positions, at the origin, 100 km away, and across a floating-origin shift
- [x] Gate 9: 0 water pixels inside the hull from three cameras (outside, on deck, below deck) while the ship moves
- [x] From outside, no missing ocean pixels around the hull
- [ ] Pictures at noon, sunset and overcast pass review: no visible tiling, seams or popping

## Known facts
- Without the phase shift, waves would be drawn in the wrong place once the origin moves, because Bevy only knows positions relative to it. Rounding alone is a smaller problem: about 1 mm of wave height at 100 km in a quick calculation.

## Progress and result
Branch `m1/O2-water-visuals`, stacked on O1 and R1. How it works is in the [water README](../../crates/eng-bevy/src/water/README.md). Pictures are in `ocean/` on `m1/evidence`.

| Check | Result |
|---|---|
| Gate 5, five views, about 180,000 pixels each, up to 150 m from the camera | Worst 40 mm, also 100 km out |
| Same water before and after the origin moves 1 km | Within 3 mm |
| Gate 9, three cameras at four moments, moving hull | 0 water pixels inside, 0 missing outside |
| Same, curved hull at up to a 69° list, 100 km out, also seen from inside | 0 inside, 0 missing |
| Same, overlapping and mirrored mask parts, and the mask of A2's test ship (3,890 triangles, tried once) | 0 inside, 0 missing |
| Holes left where water is hidden, with the game's depth prepass | 0 |
| 2 s film at 12 frames per second | No popping: change per frame stays between 2.3 and 3.8 of 255 |

- **Gate 5 passes within 150 m of the camera and fails beyond.** The owner has since set the limit there to one pixel, see [`REQ-gate-5-water`](../requests/REQ-gate-5-water.md). The follow-up is on `m1/O3-water-far`.
- The DirectX shader check gave texture arrays overlapping registers, which broke it for the water. Fixed here in `tools/shader-check`, with the coordinator's approval.
- The mask test is a signed point-in-volume count in the shader instead of back faces or entry and exit depth. It needs no extra passes and has no special case for a camera inside.
- Pixels within 2 cm of the mask's surface aren't judged, because rounding decides those.
- The last box is for the reviewer: do the pictures pass?
- Built and measured on R1's branch, with its sky, `bevy_plugins()` and `SceneStatus`. Water takes part in the depth prepass, moved by the same waves.
- Water ignores ambient occlusion, so the specks R1 saw near the horizon don't appear.
- Speed on a real GPU is not measured.
