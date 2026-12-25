# R1: Bevy bridge and screenshots

- **Status:** OPEN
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
- [ ] `shot` works on the fake frames, then on S1's scenarios
- [ ] The same shot twice is within tolerance
- [ ] No jitter 100 km from the origin, shown with pictures
- [ ] The external project builds in CI

## Known facts
- Start the Bevy build first; it takes about 12 minutes.
- Models load over several frames. Wait for "ready", not a fixed frame count.

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
