# R2: Compare, snapshot and video

- **Status:** OPEN
- **Owner:** Render lane, same thread as R1
- **Gates:** 10, 11
- **Owns:** `xtask/src/visual/`, dev tools in `crates/eng-bevy/`
- **Depends on:** R1

## Goal
Tools that let agents judge their own work, and let `@saaf1` see it without downloading anything.

## Build
- `compare`: before, after and difference pictures, with metric changes.
- `sheet`: one labelled picture of many shots. `video`: a short MP4 of a scenario.
- The silent F9 snapshot and the command that reopens it. Nothing on screen.
- Bevy Remote Protocol in dev builds, localhost only, with a short example for agents.
- A benchmark that writes a report, and a ready-to-run Mac build kept by CI.

## Done when
- [ ] A deliberate color change is caught by `compare`, and an unchanged scene passes
- [ ] A snapshot reopens to a matching picture
- [ ] Release builds contain no snapshot key or remote access
- [ ] The video plays on a phone (H.264)
- [ ] The Mac build is downloadable from CI, with a note on opening an unsigned app

## Progress and result
*(keep this current: what is done, what is next, PR link, evidence)*
