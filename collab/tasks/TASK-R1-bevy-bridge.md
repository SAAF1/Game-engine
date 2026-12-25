# R1: Bevy bridge and screenshots

- **Status:** IN REVIEW
- **Owner:** Render lane
- **Gates:** 1, 10
- **Owns:** `crates/eng-bevy/` except `water/` and `character/`, `xtask/src/visual/`
- **Depends on:** Foundation

## Goal
Show any `Frame` in Bevy, in a window or without one.

## Build
- A plugin that turns `Frame`s into smoothly interpolated transforms, with a floating origin.
- Projectiles and impacts from the `Frame`, and all three camera follow modes.
- Cooked models by name, choosing one detail level from the manifest. Collision shapes when there is no model.
- Sun, sky, shadows, fog, exposure, tone mapping and anti-aliasing with sensible outdoor defaults, the scenario's `light`, and the Low and Medium presets.
- `cargo xtask shot <scenario>`: every shot as PNG, plus JSON with triangles, draws and texture memory.
- **Pictures must be easy without a GPU**, a request from `@saaf1`. One command, nothing beyond `tools/setup-vm.sh`. `shot` prints seconds for start-up, loading and drawing. Every shader runs on Lavapipe, or has a fallback and says what is missing. Aims until measured: a quick look in 10 s, a 1280 × 720 review picture in 60 s, on 4 cores.
- A window with a free camera, for people.
- A tiny external project that depends on the engine by git and shows an engine shader.

## Done when
- [x] `shot` works on the fake frames, then on S1's scenarios
- [x] The same shot twice is within tolerance
- [x] No jitter 100 km from the origin, shown with pictures
- [ ] The external project builds in CI (added to `ci.yml`, waiting for its first run)

## Known facts
- Start the Bevy build first; it takes about 12 minutes.
- Models load over several frames. Wait for "ready", not a fixed frame count.

## Progress and result
Pictures: [`render/` on `m1/evidence`](https://github.com/SAAF1/Game-engine/tree/m1/evidence/render).

- `shot` works on the fake frames, and on S1's and S2's scenarios with the real simulation (a trial merge, not on `main` yet).
- The same shot twice was byte-identical (8 pictures).
- 100 km away, at most 0.37% of pixels differ by more than 4 of 255. With the floating origin switched off it was 17 to 81%.
- `cargo xtask external` builds a separate project through git, also from a shallow clone like CI's.
- Models: the cooked test character (A1) draws one detail level, near 26,018 and far 6,282 triangles. No cooked ship yet.
- Speed on 4 cores without a GPU: one quick picture (`--quick --camera deck`) 5 s, three 1280 x 720 pictures 16 s. Start-up is
  0.1 s; nearly all of it is drawing and compiling shaders.
- Hit marks were checked with made-up hits, because the fake simulation reports none.
- The window was checked on a virtual screen: camera switching, mouse look, flying and quitting.

Different from the blueprint, both presets: SMAA instead of TAA, because moving water has no motion vectors yet and would smear.
Medium has no screen-space reflections, because Bevy only offers them with deferred rendering, and no volumetric fog.

Known flaws: shadow edges are blocky at a low sun. Ambient occlusion draws faint specks on the water near the horizon.
