# R2: Compare, snapshot and video

- **Status:** IN REVIEW
- **Owner:** Render lane, same thread as R1
- **Gates:** 10, 11
- **Owns:** `xtask/src/visual/`, dev tools in `crates/eng-bevy/`
- **Depends on:** R1

## Goal
Tools that let agents judge their own work, and let `@saaf1` see it without downloading anything.

## Build
- `compare`: before, after and difference pictures, with metric changes.
- Many pictures from one loaded scene: change the camera, light or a material value and shoot again without restarting.
- Cheap looks for iterating: small size, a crop around one object, one object alone, effects off by name.
- `sheet`: one labelled picture of many shots. `video`: a short MP4 of a scenario.
- The silent F9 snapshot and the command that reopens it. Nothing on screen.
- Bevy Remote Protocol in dev builds, localhost only, with a short example for agents.
- A benchmark that writes a report, and a ready-to-run Mac build kept by CI.

## Done when
- [x] A deliberate color change is caught by `compare`, and an unchanged scene passes
- [x] A snapshot reopens to a matching picture
- [x] Release builds contain no snapshot key or remote access
- [ ] The video plays on a phone (H.264)
- [ ] The Mac build is downloadable from CI (built once in the PR; kept on every push to `main` from the first one on), with a note on opening an unsigned app

## Progress and result
Pictures: [`render/` on `m1/evidence`](https://github.com/SAAF1/Game-engine/tree/m1/evidence/render).

- `compare`: an unchanged scene was identical. A changed color on the sailor, a very small object, was caught.
- `reopen`: a view saved with F9 while flying around came back pixel for pixel. The same snapshot with another time failed.
- `package`: the player build has no F9, refuses remote access, and none of the tools' names are in the program.
- `video`: H.264, `yuv420p`, index first, which is what phones play. **Not tried on a real phone.**
- `studio` and `snap` (asked for by `@saaf1`): the scene stays loaded. Most changes take about 2 s at 640 x 360 without a GPU,
  a new light or going back in time up to 5 s.
- The benchmark runs and writes its report. Speed on a real M1: **not measured**.

- `compare` builds older code under a version of its own, and every picture carries a stamp of the code that drew it. Before,
  Cargo could run the wrong program, because both checkouts share one build folder.
- Remote access and the studio need a random token from `out/`, so a web page can't use them. The studio only saves in `out/`.
- Models use BC or ASTC textures, whichever the graphics card reads. ASTC wasn't tried on a real Mac.

Open:
- The Mac package was built in CI, but nobody has opened it on a Mac.
- The benchmark still plays the made-up scene. It should play the real ships once S2 has merged.
- `snap --paint` only changes plain materials, not our own shaders.

Where it stands, 25 December 09:05 UTC: the review's two last races in `source::build` are fixed and tested. The branch also has the two film fixes (camera paths, hit marks on the drawn planks) and #28, whose code they need. Next: review of this diff, then L1 on `m2/l1-benchmark`.
