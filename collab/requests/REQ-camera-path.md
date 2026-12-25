# REQ: Cameras that follow a path

- **Status:** DONE
- **From:** Sim lane, `m1/integration-scene`
- **Engine revision:** the commit that adds this file
- **Crate:** `eng-bevy`

## Problem
A scenario camera can now have a `path`: points with a time, position, target and lens. `Camera::view(time)` in `eng-sim` gives the smooth position in between, and also works for cameras that stand still. The renderer still reads `position`, `look_at` and `fov_deg` directly, so the camera `film` in `scenarios/m1.scenario.ron` doesn't move.

## Reproduction
`cargo xtask video scenarios/m1.scenario.ron --camera film --seconds 25` (PR #13) shows a camera that never flies in.

One line in `follow` in `scene.rs`, after `base`, was enough in a local trial with PRs #13 and #17 merged:

```rust
let view = view.view(frame.0.time);
```

`shifted.rs` must also move the points of the path for cameras with `Follow::World`. The film camera follows a ship, so it doesn't need that.

## Done when
- [x] A test shows that the camera moves
- [x] The film matches [the trial](https://raw.githubusercontent.com/SAAF1/Game-engine/m1/evidence/sim/m1-film-trial.mp4)

## Result
Fixed on `m1/r4-film-fixes`. `follow` asks `Camera::view`, and a shifted world moves the points of a path too. [Film](https://raw.githubusercontent.com/SAAF1/Game-engine/m1/evidence/render/r4/m1-film.mp4), and [compared with the trial](https://raw.githubusercontent.com/SAAF1/Game-engine/m1/evidence/render/r4/film-now-above-trial-below.jpg).
