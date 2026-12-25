# TASK-L1: Real numbers

- **Status:** IN REVIEW
- **Owner:** Render lane
- **Reviewer:** a different agent
- **Milestone / gate:** Milestone 2, gates 3 and 4 need it. Trial work until the plan is accepted
- **Crates touched:** `eng-bevy`, `xtask/src/visual`, `scenarios/benchmark.scenario.ron`
- **Depends on:** TASK-R2

## Goal
One program to double-click on a Mac or PC. After about four minutes there is one text file to paste back: whole-frame times, the graphics card's time per part, the machine, and what the scene holds.

## Done when
- [x] The packaged program runs here, on CI's Mac and on CI's Windows, started by the file people double-click
- [x] The report has no user name, computer name, path or serial number
- [x] `cargo xtask check --all` passes
- [ ] `@saaf1`'s M1 report is pasted into this file. Until then real speed is **not measured**

## Result
Where it stands, 25 December 17:45 UTC. The report has three parts:
1. **The plain ships**, in Low: four cameras. Then the deck again in Medium, one line each: 1920 x 1080, 2560 x 1600, and without corner shading, smooth edges, sky light, shadows and the sea's `discard`.
2. **The detailed ship** (`benchmark-detailed.scenario.ron`), in Medium: the deck, 2560 x 1600, once without her surfaces' noise and once without shadows. She has to be made first, see `tools/cooker`.
3. **The processor**, without a window: `eng-view --processor`.

The report is saved after every step. Nothing is measured before every shader is ready. A camera whose window keeps disappearing is left out after five tries.
**Not proven:** the graphics card's time per part on a Mac, and the exact words of the Mac's warnings in README.txt.
**Left:** `eng-view` doesn't end on GitHub's Windows machine after the report is saved. Mend that before Windows is published. Then five people within 4 m of the camera as a scene of its own.
