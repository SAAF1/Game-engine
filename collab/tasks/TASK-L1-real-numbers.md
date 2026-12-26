# TASK-L1: Real numbers

- **Status:** MERGED and published, waiting for `@saaf1`'s report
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
**Published for the Mac** on 25 December 19:19 UTC: https://github.com/SAAF1/Game-engine/releases/tag/speed-test, built from `eb64598` by [this run](https://github.com/SAAF1/Game-engine/actions/runs/51827803611). The file at the real address has the checksum that is in the line for Terminal.

The report has three parts:
1. **The plain ships**, in Low: four cameras. Then the deck again in Medium, one line each: 1920 x 1080, 2560 x 1600, and without corner shading, smooth edges, sky light, shadows and the sea's `discard`.
2. **The detailed ship** (`benchmark-detailed.scenario.ron`), in Medium: the deck, 2560 x 1600, once without her surfaces' noise and once without shadows. She has to be made first, see `tools/cooker`.
3. **The processor**, without a window: `eng-view --processor`.

The report is saved after every step. Nothing is measured before every shader is ready. A camera whose window keeps disappearing is left out after five tries.
**Not proven:** real speed, the graphics card's time per part on a Mac (GitHub's has no timer), the exact words of the Mac's warnings, and whether a 2560 x 1600 window fits a laptop's screen.

## The second speed test, not published yet
On `m2/l1-second`. New: five people within 4 m of the camera, crates with their contacts merged and not, at least ten pictures before anything is timed, and shaders asked for again at the end. The program ends itself if its window is still there 10 s after the report is saved.

Software drawing here says about view A, as shares and not as M1 speed: 55% ships, sea and sky, 21% depth, 13% corner shading, sky light and reflections, 6% glow and smooth edges, 5% shadows. 98% more pixels cost 76% more. No single effect saved more than 4%.

## Left, in this order
1. Paste `@saaf1`'s report of the first test here and say what it means.
2. One Mac trial of the second test, asked from the coordinator, then publish it.
3. Windows: why the window doesn't close by itself on GitHub's machine isn't known, only that ending the program works. Then publish Windows too, and let its trial fail if the program still runs at the time limit.

If GitHub has no free Mac, a job gives up after 15 minutes; "Re-run failed jobs" tries again. Branch `m2/speed-test-macos-26` would build on macos-26 instead. Never tried.
